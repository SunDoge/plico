//! App-owned Fluent resources and ICU4X formatters, initialized once per locale.
//! No global locale, system clock, browser APIs, or renderer dependencies.
pub use fluent_bundle::{FluentArgs, FluentValue};
use icu_calendar::{Gregorian, types::Weekday, week::WeekInformation};
use icu_datetime::{FixedCalendarDateTimeFormatter, fieldsets, options::YearStyle};
pub use icu_decimal::input::Decimal;
use icu_locale::fallback::LocaleFallbacker;
mod locale;
mod matching;
mod messages;
pub use matching::{base, match_locale};
mod parent;
mod plural;
pub use plural::{PluralCategory, PluralRuleType, PluralRules, plural_operands, plural_rules};
mod pseudo;
pub use pseudo::{PSEUDO_ACCENTS, PSEUDO_BIDI, is_pseudo};
mod region;
use icu_provider_adapters::fallback::LocaleFallbackProvider;
use icu_provider_blob::BlobDataProvider;
pub use locale::{direction, normalize};
pub use parent::{chain, parent};
use plico::{CalendarDate, DayPeriods, DecimalValidation, Localizer, TimeInputFormat, WeekStart};
pub use region::{HourCycle, Region};
mod time_format;
use snafu::Snafu;
use std::{
    borrow::Cow,
    sync::{Arc, Mutex},
};
use writeable::Writeable;

/// Optional built-in widget messages. Applications explicitly include only the
/// languages they ship, alongside their own resources.
pub mod widgets {
    pub const EN: &str = include_str!("../locales/en.ftl");
    pub const JA: &str = include_str!("../locales/ja.ftl");
    pub const ZH_HANT: &str = include_str!("../locales/zh-Hant.ftl");
    pub const ZH_CN: &str = include_str!("../locales/zh-CN.ftl");
}

#[derive(Debug, Snafu)]
pub enum Error {
    #[snafu(display("invalid decimal plural operand {input:?}"))]
    PluralOperand { input: String },
    #[snafu(display("invalid locale {locale}: {details}"))]
    Locale { locale: String, details: String },
    #[snafu(display("invalid Fluent resource: {details}"))]
    Resource { details: String },
    #[snafu(display("ICU4X data for {locale}: {details}"))]
    Data { locale: String, details: String },
    #[snafu(display("missing Fluent message {id}"))]
    Missing { id: String },
    #[snafu(display("cannot format Fluent message {id}: {details}"))]
    Format { id: String, details: String },
}

/// Parsed messages and cached formatting rules for one explicit locale.
/// Include only the message files your app uses. Missing messages can fall back
/// to another catalog; missing ICU data is an initialization error.
pub struct Catalog {
    locale: String,
    messages: messages::Messages,
    pseudo: Option<pseudo::Method>,
    fallback: Option<Arc<Catalog>>,
    number: icu_decimal::DecimalFormatter,
    month: FixedCalendarDateTimeFormatter<Gregorian, fieldsets::YM>,
    date: FixedCalendarDateTimeFormatter<Gregorian, fieldsets::YMD>,
    short_date: FixedCalendarDateTimeFormatter<Gregorian, fieldsets::YMD>,
    full_date: FixedCalendarDateTimeFormatter<Gregorian, fieldsets::YMD>,
    week_start: WeekStart,
    weekdays: [String; 7],
    months: [String; 12],
    time: TimeInputFormat<'static>,
    errors: Mutex<Vec<String>>,
}
impl Catalog {
    /// Use the bundled, trimmed English, Japanese and Chinese ICU4X data. Resources are parsed
    /// here, never during `show`. This constructor never guesses a system locale.
    #[cfg(feature = "embedded-data")]
    pub fn new<'a>(
        locale: &str,
        resources: impl IntoIterator<Item = &'a str>,
    ) -> Result<Self, Error> {
        Self::with_data(locale, resources, include_bytes!("../data/icu4x.postcard"))
    }
    /// Use a custom blob, typically generated for only your app's languages and
    /// formatters. Disable default features to omit the bundled formatting blob.
    pub fn with_data<'a>(
        locale: &str,
        resources: impl IntoIterator<Item = &'a str>,
        data: &'static [u8],
    ) -> Result<Self, Error> {
        Self::build(locale, resources, data, None)
    }

    /// Load resources in the reader's language and apply independent regional settings.
    #[cfg(feature = "embedded-data")]
    pub fn with_region<'a>(
        locale: &str,
        resources: impl IntoIterator<Item = &'a str>,
        region: Region<'_>,
    ) -> Result<Self, Error> {
        Self::with_data_and_region(
            locale,
            resources,
            include_bytes!("../data/icu4x.postcard"),
            region,
        )
    }

    /// Apply regional settings using app-supplied ICU data.
    pub fn with_data_and_region<'a>(
        locale: &str,
        resources: impl IntoIterator<Item = &'a str>,
        data: &'static [u8],
        region: Region<'_>,
    ) -> Result<Self, Error> {
        Self::build(locale, resources, data, Some(region))
    }

    fn build<'a>(
        locale: &str,
        resources: impl IntoIterator<Item = &'a str>,
        data: &'static [u8],
        region: Option<Region<'_>>,
    ) -> Result<Self, Error> {
        let invalid = |details: String| Error::Locale {
            locale: locale.into(),
            details,
        };
        let icu_locale = locale::parse(locale)?;
        let canonical_tag = icu_locale.to_string();
        let pseudo = pseudo::Method::for_id(&icu_locale.id);
        let icu_locale = if pseudo.is_some() {
            locale::parse("en")?
        } else {
            icu_locale
        };
        // Fluent needs the language identifier; Unicode formatting preferences
        // remain on the full ICU locale (e.g. en-US-u-nu-latn).
        let lang = icu_locale
            .id
            .to_string()
            .parse()
            .map_err(|e: unic_langid::LanguageIdentifierError| invalid(e.to_string()))?;
        let icu_locale = match region {
            Some(region) => locale::parse(&region.format_locale(&canonical_tag))?,
            None => icu_locale,
        };
        let fail = |details: String| Error::Data {
            locale: locale.into(),
            details,
        };
        let blob =
            BlobDataProvider::try_new_from_static_blob(data).map_err(|e| fail(e.to_string()))?;
        let fallbacker = LocaleFallbacker::try_new_with_buffer_provider(&blob)
            .map_err(|e| fail(e.to_string()))?;
        let provider = LocaleFallbackProvider::new(blob, fallbacker);
        let number = icu_decimal::DecimalFormatter::try_new_with_buffer_provider(
            &provider,
            icu_locale.clone().into(),
            Default::default(),
        )
        .map_err(|e| fail(e.to_string()))?;
        let month = FixedCalendarDateTimeFormatter::try_new_with_buffer_provider(
            &provider,
            icu_locale.clone().into(),
            fieldsets::YM::long(),
        )
        .map_err(|e| fail(e.to_string()))?;
        let date = FixedCalendarDateTimeFormatter::try_new_with_buffer_provider(
            &provider,
            icu_locale.clone().into(),
            fieldsets::YMD::medium(),
        )
        .map_err(|e| fail(e.to_string()))?;
        let format_date = |style| {
            FixedCalendarDateTimeFormatter::try_new_with_buffer_provider(
                &provider,
                icu_locale.clone().into(),
                style,
            )
            .map_err(|e| fail(e.to_string()))
        };
        let short_date = format_date(fieldsets::YMD::short().with_year_style(YearStyle::Full))?;
        let full_date = format_date(fieldsets::YMD::long())?;
        let week_start =
            WeekInformation::try_new_with_buffer_provider(&provider, icu_locale.clone().into())
                .map_or(WeekStart::Monday, |week| match week.first_weekday {
                    Weekday::Sunday => WeekStart::Sunday,
                    Weekday::Monday => WeekStart::Monday,
                    Weekday::Tuesday => WeekStart::Tuesday,
                    Weekday::Wednesday => WeekStart::Wednesday,
                    Weekday::Thursday => WeekStart::Thursday,
                    Weekday::Friday => WeekStart::Friday,
                    Weekday::Saturday => WeekStart::Saturday,
                });
        let time = FixedCalendarDateTimeFormatter::try_new_with_buffer_provider(
            &provider,
            icu_locale.clone().into(),
            fieldsets::T::hm(),
        )
        .map_or_else(
            |_| TimeInputFormat::default(),
            |formatter| time_format::resolve(&formatter),
        );
        let standalone =
            FixedCalendarDateTimeFormatter::<Gregorian, _>::try_new_with_buffer_provider(
                &provider,
                icu_locale.clone().into(),
                fieldsets::M::long(),
            )
            .map_err(|e| fail(e.to_string()))?;
        let months = std::array::from_fn(|month| {
            let date = icu_calendar::Date::try_new_gregorian(2026, month as u8 + 1, 1)
                .expect("valid reference month");
            standalone.format(&date).write_to_string().into_owned()
        });
        let weekday = FixedCalendarDateTimeFormatter::<Gregorian, _>::try_new_with_buffer_provider(
            &provider,
            icu_locale.into(),
            fieldsets::E::short(),
        )
        .map_err(|e| fail(e.to_string()))?;
        let weekdays = std::array::from_fn(|day| {
            let date = icu_calendar::Date::try_new_gregorian(2026, 1, 4 + day as u8)
                .expect("valid Sunday-first reference week");
            weekday.format(&date).write_to_string().into_owned()
        });
        let messages = messages::Messages::new(lang, resources)?;
        Ok(Self {
            locale: canonical_tag,
            pseudo,
            messages,
            fallback: None,
            number,
            month,
            date,
            short_date,
            full_date,
            week_start,
            weekdays,
            months,
            time,
            errors: Mutex::new(Vec::new()),
        })
    }
    /// Load tagged Fluent files for this catalog's locale and CLDR parents.
    /// Files for unrelated locales are skipped. Multiple files per language
    /// share a bundle; duplicate definitions within one language are errors.
    /// Lookup visits specific translations before parents, then the explicit fallback.
    pub fn with_inherited_resources<'a>(
        mut self,
        resources: impl IntoIterator<Item = (&'a str, &'a str)>,
    ) -> Result<Self, Error> {
        self.messages.inherit(
            if self.pseudo.is_some() {
                "en"
            } else {
                &self.locale
            },
            resources,
        )?;
        Ok(self)
    }
    /// Fallbacks are immutable after construction, so ownership cannot form a cycle.
    pub fn with_fallback(mut self, fallback: Arc<Catalog>) -> Self {
        self.fallback = Some(fallback);
        self
    }
    /// Writing direction derived from the catalog's canonical locale.
    pub fn direction(&self) -> plico::Direction {
        direction(self.locale())
    }
    pub fn locale(&self) -> &str {
        &self.locale
    }
    /// Fluent handles variables, selects and locale-sensitive plural categories.
    /// Formatting errors are returned; an invalid translation is not silently
    /// replaced by another language. Fluent's bidi isolation remains enabled.
    pub fn format<'a>(
        &'a self,
        id: &str,
        args: Option<&FluentArgs<'_>>,
    ) -> Result<Cow<'a, str>, Error> {
        self.format_for(id, args, self.pseudo)
    }

    fn format_for<'a>(
        &'a self,
        id: &str,
        args: Option<&FluentArgs<'_>>,
        method: Option<pseudo::Method>,
    ) -> Result<Cow<'a, str>, Error> {
        if let Some(text) = self.messages.format(id, args, method)? {
            return Ok(text);
        }
        if let Some(fallback) = &self.fallback {
            return fallback.format_for(id, args, method.or(fallback.pseudo));
        }
        Err(Error::Missing { id: id.into() })
    }
    pub fn number(&self, value: impl Into<icu_decimal::input::Decimal>) -> String {
        self.number.format_to_string(&value.into())
    }
    pub fn date(&self, date: CalendarDate) -> String {
        self.date
            .format(&icu_date(date))
            .write_to_string()
            .into_owned()
    }
    /// Runtime errors from widget messages. Missing keys use the
    /// widget's documented English fallback; malformed messages stay observable.
    pub fn take_errors(&self) -> Vec<String> {
        std::mem::take(&mut *self.errors.lock().expect("localization errors lock"))
    }

    fn widget_text<'a>(
        &'a self,
        id: &str,
        args: Option<&FluentArgs<'_>>,
        fallback: impl FnOnce() -> Cow<'static, str>,
    ) -> Cow<'a, str> {
        match self.format(id, args) {
            Ok(text) => text,
            Err(Error::Missing { .. }) => fallback(),
            Err(error) => {
                let message = error.to_string();
                let mut errors = self.errors.lock().expect("localization errors lock");
                if errors.len() < 64 && !errors.contains(&message) {
                    errors.push(message);
                }
                fallback()
            }
        }
    }
}
fn icu_date(date: CalendarDate) -> icu_calendar::Date<Gregorian> {
    icu_calendar::Date::try_new_gregorian(i32::from(date.year()), date.month(), date.day())
        .expect("CalendarDate is validated")
}
impl Localizer for Catalog {
    fn locale(&self) -> &str {
        &self.locale
    }
    fn text(&self, id: &str, fallback: &'static str) -> Cow<'_, str> {
        self.widget_text(id, None, || Cow::Borrowed(fallback))
    }
    fn remove_token(&self, token: &str) -> String {
        let mut args = FluentArgs::new();
        args.set("token", token);
        self.widget_text("remove-token-label", Some(&args), || {
            format!("{} {token}", self.text("token-remove", "Remove")).into()
        })
        .into_owned()
    }
    fn color_value(&self, saturation: u8, brightness: u8) -> String {
        let mut args = FluentArgs::new();
        args.set("saturation", self.number(saturation));
        args.set("brightness", self.number(brightness));
        self.widget_text("color-value", Some(&args), || {
            format!("{saturation}% saturation, {brightness}% brightness").into()
        })
        .into_owned()
    }
    fn find_matches(&self, current: usize, total: usize) -> String {
        let mut args = FluentArgs::new();
        args.set("current", self.number(current as u64));
        args.set("total", self.number(total as u64));
        self.widget_text("find-matches", Some(&args), || {
            format!("{current} of {total}").into()
        })
        .into_owned()
    }
    fn decimal_validation(&self, message: DecimalValidation<'_>) -> Cow<'_, str> {
        let mut args = FluentArgs::new();
        let id = match message {
            DecimalValidation::InvalidNumber => "decimal-invalid",
            DecimalValidation::WholeNumber => "decimal-whole",
            DecimalValidation::DecimalPlaces(places) => {
                args.set("n", places);
                "decimal-places"
            }
            DecimalValidation::AtLeast(min) => {
                args.set("min", min);
                "decimal-at-least"
            }
            DecimalValidation::AtMost(max) => {
                args.set("max", max);
                "decimal-at-most"
            }
        };
        self.widget_text(id, Some(&args), || message.english())
    }
    fn month_name(&self, date: CalendarDate) -> Cow<'_, str> {
        Cow::Borrowed(&self.months[usize::from(date.month() - 1)])
    }
    fn month_year(&self, date: CalendarDate) -> String {
        self.month
            .format(&icu_date(date))
            .write_to_string()
            .into_owned()
    }
    fn short_date(&self, date: CalendarDate) -> String {
        self.short_date
            .format(&icu_date(date))
            .write_to_string()
            .into_owned()
    }
    fn full_date(&self, date: CalendarDate) -> String {
        self.full_date
            .format(&icu_date(date))
            .write_to_string()
            .into_owned()
    }
    fn week_start(&self) -> WeekStart {
        self.week_start
    }
    fn time_input_format(&self) -> TimeInputFormat<'_> {
        TimeInputFormat {
            separator: Cow::Borrowed(&self.time.separator),
            day_periods: self.time.day_periods.as_ref().map(|periods| DayPeriods {
                am: Cow::Borrowed(&periods.am),
                pm: Cow::Borrowed(&periods.pm),
                first: periods.first,
            }),
        }
    }
    fn time_input_number(&self, value: u8, width: usize) -> String {
        let mut number = Decimal::from(value);
        number.pad_start(width.min(i16::MAX as usize) as i16);
        self.number.format_to_string(&number)
    }
    fn weekday(&self, sunday_index: usize) -> Cow<'_, str> {
        Cow::Borrowed(&self.weekdays[sunday_index % 7])
    }
}
