//! Command ranking from MyGO ui/command/command.go, MIT, revision 2b2ff53d.
use super::CommandItem;
use regex_syntax::hir::{ClassUnicode, ClassUnicodeRange};
use std::cmp::Reverse;

struct Letter {
    literal: char,
    equivalents: ClassUnicode,
}

impl Letter {
    fn new(literal: char) -> Self {
        let mut equivalents = ClassUnicode::new([ClassUnicodeRange::new(literal, literal)]);
        equivalents.case_fold_simple();
        Self {
            literal,
            equivalents,
        }
    }

    fn matches(&self, ch: char) -> bool {
        ch == self.literal
            || self
                .equivalents
                .ranges()
                .iter()
                .any(|r| r.start() <= ch && ch <= r.end())
    }
}

pub(super) fn rank(items: &[CommandItem], query: &str) -> Vec<usize> {
    let terms: Vec<Vec<_>> = query
        .split_whitespace()
        .map(|term| term.chars().map(Letter::new).collect())
        .collect();
    if terms.is_empty() {
        return (0..items.len()).collect();
    }
    let mut matches: Vec<_> = items
        .iter()
        .enumerate()
        .filter_map(|(i, item)| {
            let score = terms.iter().try_fold(0, |sum, term| {
                let title = fuzzy(&item.title, term).map(|s| s + 500);
                let alias = fuzzy(&item.keywords, term);
                title.max(alias).map(|s| sum + s)
            })?;
            Some((i, score))
        })
        .collect();
    matches.sort_by_key(|&(_, score)| Reverse(score));
    matches.into_iter().map(|(index, _)| index).collect()
}

fn fuzzy(text: &str, query: &[Letter]) -> Option<i64> {
    let mut previous = ' ';
    let chars: Vec<_> = text
        .chars()
        .map(|ch| {
            let boundary =
                !previous.is_alphanumeric() || previous.is_lowercase() && ch.is_uppercase();
            previous = ch;
            (ch, boundary)
        })
        .collect();
    let score_from = |start: usize| {
        let mut score = -(chars.len() as i64) / 4;
        let mut matched = 0;
        let mut first = 0;
        let mut previous = None;
        for (i, &(ch, boundary)) in chars.iter().enumerate().skip(start) {
            if !query[matched].matches(ch) {
                continue;
            }
            if matched == 0 {
                first = i;
            }
            score += 10 - i as i64
                + 24 * i64::from(boundary)
                + 14 * i64::from(previous == i.checked_sub(1) && i > 0);
            previous = Some(i);
            matched += 1;
            if matched == query.len() {
                if first == 0 && i + 1 == matched {
                    score += if matched == chars.len() { 4000 } else { 2000 };
                }
                return Some(score);
            }
        }
        None
    };
    chars
        .iter()
        .enumerate()
        .filter(|(_, (ch, boundary))| *boundary && query[0].matches(*ch))
        .filter_map(|(start, _)| score_from(start))
        .max()
        .or_else(|| score_from(0))
}
