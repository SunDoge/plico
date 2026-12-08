//! Borrowed localization scopes. The core does not depend on a translation engine.
use crate::{CalendarDate, WeekStart};
use std::borrow::Cow;

/// Localized names and placement for the day-period segment of a 12-hour clock.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DayPeriods<'a> {
    pub am: Cow<'a, str>,
    pub pm: Cow<'a, str>,
    pub first: bool,
}

/// Regional display conventions for a segmented time input.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TimeInputFormat<'a> {
    pub separator: Cow<'a, str>,
    /// Omit the day period for a 24-hour clock.
    pub day_periods: Option<DayPeriods<'a>>,
}

impl Default for TimeInputFormat<'_> {
    fn default() -> Self {
        Self {
            separator: Cow::Borrowed(":"),
            day_periods: None,
        }
    }
}

/// Validation reported by an exact decimal editor. Bounds carry the complete
/// displayed decimal so a translation does not lose precision.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DecimalValidation<'a> {
    InvalidNumber,
    WholeNumber,
    DecimalPlaces(usize),
    AtLeast(&'a str),
    AtMost(&'a str),
}

impl DecimalValidation<'_> {
    /// The default validation message when no translation is available.
    pub fn english(self) -> Cow<'static, str> {
        match self {
            Self::InvalidNumber => "Enter a number".into(),
            Self::WholeNumber => "Enter a whole number".into(),
            Self::DecimalPlaces(1) => "Use at most 1 decimal place".into(),
            Self::DecimalPlaces(places) => format!("Use at most {places} decimal places").into(),
            Self::AtLeast(min) => format!("Enter {min} or more").into(),
            Self::AtMost(max) => format!("Enter {max} or less").into(),
        }
    }
}

/// App-owned messages and calendar labels, inherited by ordinary child builders
/// and portals. Implementations may use compiled messages or an external library.
/// Formatting must not read a system clock or change the selected locale.
pub trait Localizer {
    fn locale(&self) -> &str;
    /// The fallback is the widget's English label, not its identity.
    fn text(&self, id: &str, fallback: &'static str) -> Cow<'_, str>;
    /// Accessible name of the button that removes a particular tag or recipient.
    fn remove_token(&self, token: &str) -> String {
        format!("{} {token}", self.text("token-remove", "Remove"))
    }
    /// Accessible description of the two axes in a color picker's square.
    /// Both arguments are rounded percentages from zero to one hundred.
    fn color_value(&self, saturation: u8, brightness: u8) -> String {
        format!("{saturation}% saturation, {brightness}% brightness")
    }
    /// One-based position in a find bar's results.
    fn find_matches(&self, current: usize, total: usize) -> String {
        format!("{current} of {total}")
    }
    fn decimal_validation(&self, message: DecimalValidation<'_>) -> Cow<'_, str> {
        message.english()
    }
    /// Standalone wide month name for a picker.
    fn month_name(&self, date: CalendarDate) -> Cow<'_, str> {
        const MONTHS: [&str; 12] = [
            "January",
            "February",
            "March",
            "April",
            "May",
            "June",
            "July",
            "August",
            "September",
            "October",
            "November",
            "December",
        ];
        Cow::Borrowed(MONTHS[usize::from(date.month() - 1)])
    }
    fn month_year(&self, date: CalendarDate) -> String;
    /// Sunday is zero; callers pass a value in 0..7.
    fn weekday(&self, sunday_index: usize) -> Cow<'_, str>;
    /// Short numeric date used in a date field.
    fn short_date(&self, date: CalendarDate) -> String {
        date.to_string()
    }
    /// Date name used to distinguish days of different months in a grid.
    fn full_date(&self, date: CalendarDate) -> String {
        date.to_string()
    }
    fn week_start(&self) -> WeekStart {
        WeekStart::Monday
    }
    fn time_input_format(&self) -> TimeInputFormat<'_> {
        TimeInputFormat::default()
    }
    fn time_input_number(&self, value: u8, width: usize) -> String {
        format!("{value:0width$}")
    }
}

impl<T: Localizer + ?Sized> Localizer for std::sync::Arc<T> {
    fn locale(&self) -> &str {
        (**self).locale()
    }

    fn text(&self, id: &str, fallback: &'static str) -> Cow<'_, str> {
        (**self).text(id, fallback)
    }

    fn remove_token(&self, token: &str) -> String {
        (**self).remove_token(token)
    }

    fn color_value(&self, saturation: u8, brightness: u8) -> String {
        (**self).color_value(saturation, brightness)
    }

    fn find_matches(&self, current: usize, total: usize) -> String {
        (**self).find_matches(current, total)
    }

    fn decimal_validation(&self, message: DecimalValidation<'_>) -> Cow<'_, str> {
        (**self).decimal_validation(message)
    }

    fn month_name(&self, date: CalendarDate) -> Cow<'_, str> {
        (**self).month_name(date)
    }

    fn month_year(&self, date: CalendarDate) -> String {
        (**self).month_year(date)
    }

    fn weekday(&self, sunday_index: usize) -> Cow<'_, str> {
        (**self).weekday(sunday_index)
    }

    fn short_date(&self, date: CalendarDate) -> String {
        (**self).short_date(date)
    }

    fn full_date(&self, date: CalendarDate) -> String {
        (**self).full_date(date)
    }

    fn week_start(&self) -> WeekStart {
        (**self).week_start()
    }

    fn time_input_format(&self) -> TimeInputFormat<'_> {
        (**self).time_input_format()
    }

    fn time_input_number(&self, value: u8, width: usize) -> String {
        (**self).time_input_number(value, width)
    }
}

/// Standard labels supplied by the declaration that hosts a native text editor.
#[doc(hidden)]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TextEditMenuLabels {
    pub undo: String,
    pub cut: String,
    pub copy: String,
    pub paste: String,
    pub delete: String,
    pub select_all: String,
}

impl Default for TextEditMenuLabels {
    fn default() -> Self {
        Self {
            undo: "Undo".into(),
            cut: "Cut".into(),
            copy: "Copy".into(),
            paste: "Paste".into(),
            delete: "Delete".into(),
            select_all: "Select All".into(),
        }
    }
}

impl TextEditMenuLabels {
    /// Resolve the standard text edit menu labels through an application's localizer.
    pub fn localized(localizer: &dyn Localizer) -> Self {
        let mut labels = Self::default();
        labels.translate(localizer);
        labels
    }

    /// Build the standard platform-specific editing menu.
    pub fn items(
        &self,
        read_only: bool,
        secret: bool,
        selected: bool,
        can_undo: bool,
        has_text: bool,
    ) -> Vec<crate::ContextMenuItem> {
        use crate::ContextMenuItem::{Item, Separator};
        let item = |id: &str, label: &str, enabled| Item {
            id: id.into(),
            label: label.into(),
            enabled,
            checked: false,
        };
        let mut items = Vec::new();
        if !read_only {
            if cfg!(target_os = "windows") {
                items.push(item("undo", &self.undo, can_undo));
                items.push(Separator);
            }
            items.push(item("cut", &self.cut, selected && !secret));
        }
        items.push(item("copy", &self.copy, selected && !secret));
        if !read_only {
            items.push(item("paste", &self.paste, true));
            if !cfg!(target_os = "macos") {
                items.push(item("delete", &self.delete, selected));
            }
        }
        items.push(Separator);
        items.push(item("selectAll", &self.select_all, has_text));
        items
    }

    pub(crate) fn translate(&mut self, localizer: &dyn Localizer) {
        let labels = [
            (&mut self.undo, "text-edit-undo", "Undo"),
            (&mut self.cut, "text-edit-cut", "Cut"),
            (&mut self.copy, "selection-copy", "Copy"),
            (&mut self.paste, "text-edit-paste", "Paste"),
            (&mut self.delete, "text-edit-delete", "Delete"),
            (&mut self.select_all, "selection-select-all", "Select All"),
        ];
        for (label, id, fallback) in labels {
            let translated = localizer.text(id, fallback);
            if *label != translated {
                *label = translated.into_owned();
            }
        }
    }
}

/// The English fallback used when a view has no localizer.
pub fn english() -> &'static dyn Localizer {
    &ENGLISH
}

pub(crate) struct English;
pub(crate) static ENGLISH: English = English;
impl Localizer for English {
    fn locale(&self) -> &str {
        "en"
    }
    fn text(&self, _: &str, fallback: &'static str) -> Cow<'_, str> {
        Cow::Borrowed(fallback)
    }
    fn month_year(&self, date: CalendarDate) -> String {
        format!("{} {}", self.month_name(date), date.year())
    }
    fn weekday(&self, sunday_index: usize) -> Cow<'_, str> {
        Cow::Borrowed(["Su", "Mo", "Tu", "We", "Th", "Fr", "Sa"][sunday_index % 7])
    }
}
