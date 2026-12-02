use super::rules::RULES;
use crate::locale::{maximize, parse};
use icu_locale_core::{LanguageIdentifier, Locale, subtags::Language};

pub(super) struct Candidate {
    pub tag: Locale,
    pub max: LanguageIdentifier,
    private_only: bool,
}

impl Candidate {
    pub fn parse(input: &str) -> Option<Self> {
        let input = input.trim();
        let (tag, modifier) = input.split_once('@').unwrap_or((input, ""));
        let tag = tag
            .split('.')
            .next()?
            .replace('_', "-")
            .to_ascii_lowercase();
        if tag == "c" || tag == "posix" {
            return None;
        }
        let alias = RULES.aliases.get(tag.as_str()).copied().unwrap_or(&tag);
        let mut canonical = if alias.starts_with("x-") {
            format!("und-{alias}")
        } else {
            alias.to_owned()
        };
        if !modifier.is_empty() {
            canonical.push('@');
            canonical.push_str(modifier);
        }
        let mut tag = parse(&canonical).ok()?;
        // ICU and x/text canonicalize some macrolanguages differently. Keep
        // the original language for the source matcher's exact-language tie break.
        let primary = alias.split('-').next()?;
        if let Ok(language) = primary.parse::<Language>()
            && !RULES.aliases.contains_key(primary)
        {
            tag.id.language = language;
        }
        if !registered(tag.id.language.as_str())
            || !tag
                .id
                .variants
                .iter()
                .all(|v| RULES.variants.contains(v.as_str()))
        {
            return None;
        }
        let private_only =
            tag.id == LanguageIdentifier::UNKNOWN && !tag.extensions.private.is_empty();
        let mut max = maximize(&tag.id);
        if let Some(&(script, region, profile)) = RULES.defaults.get(tag.id.language.as_str()) {
            let inferred = match (&tag.id.script, &tag.id.region) {
                (None, Some(region)) => RULES
                    .exceptions
                    .get(&(profile, region.as_str()))
                    .copied()
                    .unwrap_or((script, *region)),
                (Some(script), None) => RULES
                    .exceptions
                    .get(&(profile, script.as_str()))
                    .copied()
                    .unwrap_or((*script, region)),
                (Some(script), Some(region)) => {
                    let specialized = RULES
                        .exceptions
                        .get(&(profile, region.as_str()))
                        .filter(|(s, _)| s == script);
                    (*script, specialized.map_or(*region, |(_, r)| *r))
                }
                (None, None) => (script, region),
            };
            max.script = Some(inferred.0);
            max.region = Some(inferred.1);
        }
        Some(Self {
            tag,
            max,
            private_only,
        })
    }
    pub fn language(&self) -> Language {
        if self.tag.id.language == Language::UNKNOWN && !self.private_only {
            self.max.language
        } else {
            self.tag.id.language
        }
    }
    pub fn same_rest(&self, other: &Self) -> bool {
        self.tag.id.script == other.tag.id.script
            && self.tag.id.region == other.tag.id.region
            && self.tag.id.variants == other.tag.id.variants
            && self.tag.extensions == other.tag.extensions
    }
    pub fn exact_only(&self) -> bool {
        self.tag.id == LanguageIdentifier::UNKNOWN
    }
    pub fn region(&self) -> &str {
        self.max.region.as_ref().map_or("", |r| r.as_str())
    }
    pub fn script(&self) -> &str {
        self.max.script.as_ref().map_or("", |s| s.as_str())
    }
}

fn registered(name: &str) -> bool {
    let base = match name.len() {
        2 => 0,
        3 => 26 * 26,
        _ => return false,
    };
    let n = base + name.bytes().fold(0, |n, b| n * 26 + usize::from(b - b'a'));
    include_bytes!("../../data/match-languages.bin")[n / 8] & (1 << (n % 8)) != 0
}
