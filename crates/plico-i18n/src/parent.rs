//! CLDR message inheritance following MyGO i18n/parent.go (MIT, 2b2ff53d).
use crate::locale::parse;
use std::{collections::HashMap, sync::LazyLock};

static PARENTS: LazyLock<HashMap<&'static str, &'static str>> = LazyLock::new(|| {
    include_str!("../data/parents.txt")
        .lines()
        .map(|row| row.split_once(' ').expect("generated CLDR parent"))
        .collect()
});

/// Immediate CLDR message parent, with extensions removed before lookup.
/// A non-default script stops at root to avoid inheriting another writing system.
pub fn parent(locale: &str) -> Option<String> {
    parent_of(&parse(locale).ok()?.id.to_string()).map(str::to_owned)
}

/// Canonical language identifier and its CLDR parents, nearest first, excluding root.
pub fn chain(locale: &str) -> Vec<String> {
    let Ok(locale) = parse(locale) else {
        return Vec::new();
    };
    let mut tag = Some(locale.id.to_string());
    let mut result = Vec::new();
    // Match MyGO's bound for application-supplied variant chains.
    while let Some(current) = tag.filter(|_| result.len() < 8) {
        tag = parent_of(&current).map(str::to_owned);
        result.push(current);
    }
    result
}

fn parent_of(tag: &str) -> Option<&str> {
    if let Some(&parent) = PARENTS.get(tag) {
        return (!matches!(parent, "und" | "root")).then_some(parent);
    }
    let (parent, last) = tag.rsplit_once('-')?;
    if !parent.contains('-')
        && last.len() == 4
        && last.as_bytes()[0].is_ascii_uppercase()
        && likely_script(parent).is_some_and(|script| script != last.as_bytes())
    {
        return None;
    }
    Some(parent)
}

// CLDR lists 7,208 two- and three-letter languages. A bitmap stores presence;
// sparse three-byte entries identify non-Latin scripts without a full ICU expander.
fn likely_script(language: &str) -> Option<&'static [u8]> {
    const LETTERS: usize = 26;
    const TWO: usize = LETTERS * LETTERS;
    const BITMAP_LEN: usize = (TWO + TWO * LETTERS).div_ceil(8);
    if !matches!(language.len(), 2 | 3) || !language.bytes().all(|c| c.is_ascii_lowercase()) {
        return None;
    }
    let mut ordinal = language
        .bytes()
        .fold(0, |n, c| n * LETTERS + usize::from(c - b'a'));
    if language.len() == 3 {
        ordinal += TWO;
    }
    let (count, data) = include_bytes!("../data/language-scripts.bin").split_first()?;
    let (scripts, data) = data.split_at(usize::from(*count) * 4);
    let (known, exceptions) = data.split_at(BITMAP_LEN);
    if known[ordinal / 8] & (1 << (ordinal % 8)) == 0 {
        return None;
    }
    let records = exceptions.as_chunks::<3>().0;
    let index =
        records.binary_search_by_key(&(ordinal as u16), |r| u16::from_be_bytes([r[0], r[1]]));
    Some(match index {
        Ok(i) => &scripts.as_chunks::<4>().0[usize::from(records[i][2])],
        Err(_) => b"Latn",
    })
}
