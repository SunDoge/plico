//! Compiled CLDR written-language rules from golang.org/x/text v0.43.0.
use icu_locale_core::subtags::{Region, Script};
use std::{
    collections::{HashMap, HashSet},
    sync::LazyLock,
};

#[derive(Default)]
pub(super) struct Rules {
    pub aliases: HashMap<&'static str, &'static str>,
    pub variants: HashSet<&'static str>,
    pub exceptions: HashMap<(&'static str, &'static str), (Script, Region)>,
    pub defaults: HashMap<&'static str, (Script, Region, &'static str)>,
    pub alternate: HashMap<(&'static str, &'static str), &'static str>,
    languages: HashMap<(&'static str, &'static str), (u16, u8)>,
    groups: HashMap<&'static str, u16>,
    paradigms: HashSet<(&'static str, &'static str)>,
    regions: Vec<RegionRule>,
}

struct RegionRule {
    lang: &'static str,
    script: &'static str,
    mask: u16,
    inverted: bool,
    distance: u8,
}

pub(super) static RULES: LazyLock<Rules> = LazyLock::new(|| {
    let mut rules = Rules::default();
    for row in include_str!("../../data/match.txt").lines() {
        let mut words = row.split_ascii_whitespace();
        let fields: [Option<&str>; 5] = std::array::from_fn(|_| words.next());
        match fields {
            [Some("V"), Some(name), ..] => {
                rules.variants.insert(name);
            }
            [Some("A"), Some(name), Some(canonical), ..] => {
                rules.aliases.insert(name, canonical);
            }
            [Some("E"), Some(lang), Some(key), Some(script), Some(region)] => {
                rules.exceptions.insert(
                    (lang, key),
                    (script.parse().unwrap(), region.parse().unwrap()),
                );
            }
            [Some("S"), Some(lang), Some(have), Some(want), ..] => {
                rules.alternate.insert((lang, have), want);
            }
            [
                Some("N"),
                Some(lang),
                Some(script),
                Some(region),
                Some(profile),
            ] => {
                rules.defaults.insert(
                    lang,
                    (script.parse().unwrap(), region.parse().unwrap(), profile),
                );
            }
            [
                Some("L"),
                Some(want),
                Some(have),
                Some(confidence),
                Some(rank),
            ] => {
                rules.languages.insert(
                    (want, have),
                    (rank.parse().unwrap(), confidence.parse().unwrap()),
                );
            }
            [Some("G"), Some(region), Some(mask), ..] => {
                rules
                    .groups
                    .insert(region, mask.parse::<u16>().unwrap() << 1);
            }
            [Some("P"), Some(lang), Some(first), Some(second), ..] => {
                rules.paradigms.extend([(lang, first), (lang, second)]);
            }
            [
                Some("R"),
                Some(lang),
                Some(script),
                Some(group),
                Some(distance),
            ] => {
                let group: u8 = group.parse().unwrap();
                rules.regions.push(RegionRule {
                    lang,
                    script,
                    mask: 1 << (group & 0x7f),
                    inverted: group & 0x80 != 0,
                    distance: distance.parse().unwrap(),
                });
            }
            _ => panic!("invalid generated locale match record"),
        }
    }
    rules
});

impl Rules {
    pub(super) fn relation(&self, desired: &str, supported: &str) -> Option<(u16, u8)> {
        if desired == supported {
            Some((0, 3))
        } else {
            self.languages.get(&(desired, supported)).copied()
        }
    }
    pub(super) fn paradigm(&self, lang: &str, region: &str) -> bool {
        self.paradigms.contains(&(lang, region))
    }
    pub(super) fn distance(&self, language: &str, script: &str, a: &str, b: &str) -> u8 {
        let a = self.groups.get(a).copied().unwrap_or(0);
        let b = self.groups.get(b).copied().unwrap_or(0);
        self.regions
            .iter()
            .find(|rule| {
                rule.lang == language
                    && (rule.script == "*" || rule.script == script)
                    && if rule.inverted {
                        (a | b) & rule.mask == 0
                    } else {
                        a & b & rule.mask != 0
                    }
            })
            .map_or(4, |rule| rule.distance)
    }
}
