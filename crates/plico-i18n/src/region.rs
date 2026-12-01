//! Regional format composition from MyGO i18n/region.go (MIT, 2b2ff53d).
use crate::locale::{likely_script, parse};
use icu_locale_core::{LanguageIdentifier, langid};
use plico::WeekStart;

/// Regional settings supplied by the host or explicitly chosen by a reader.
#[derive(Clone, Copy, Debug, Default)]
pub struct Region<'a> {
    /// Only an explicitly named territory changes the reader's territory.
    pub locale: &'a str,
    /// Custom calendar and clock settings, when known.
    pub preferences: Option<(WeekStart, HourCycle)>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum HourCycle {
    Twelve,
    TwentyFour,
}

impl Region<'_> {
    /// Compose the reader's language and script with regional date and number conventions.
    pub fn format_locale(&self, language: &str) -> String {
        let mut id = parse(language)
            .ok()
            .map(|tag| tag.id)
            .filter(|id| *id != langid!("en-XA") && *id != langid!("ar-XB"))
            .unwrap_or(langid!("en"));
        if let Some(region) = parse(self.locale).ok().and_then(|tag| tag.id.region) {
            let mut regional = LanguageIdentifier::from(id.language);
            regional.region = Some(region);
            let script = likely_script(&id);
            if id.script.is_some() || likely_script(&regional) != script {
                regional.script = script;
            }
            id = regional;
        }
        let mut tag = id.to_string();
        if let Some((day, cycle)) = self.preferences {
            let day = match day {
                WeekStart::Sunday => "sun",
                WeekStart::Monday => "mon",
                WeekStart::Tuesday => "tue",
                WeekStart::Wednesday => "wed",
                WeekStart::Thursday => "thu",
                WeekStart::Friday => "fri",
                WeekStart::Saturday => "sat",
            };
            let hour = match cycle {
                HourCycle::Twelve => "h12",
                HourCycle::TwentyFour => "h23",
            };
            tag.push_str(&format!("-u-fw-{day}-hc-{hour}"));
        }
        tag
    }
}
