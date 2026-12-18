//! Text representations used by desktop clipboards and native drag offers.
use super::{HTML, TEXT};

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum TextEncoding {
    DeclaredUtf8,
    DefaultUtf8,
    LegacyUtf8,
    Latin1,
}

impl TextEncoding {
    pub fn decode(self, bytes: Vec<u8>) -> Option<String> {
        match self {
            Self::Latin1 => Some(bytes.into_iter().map(char::from).collect()),
            _ => String::from_utf8(bytes).ok(),
        }
    }
}

pub fn preferred_text_offer<'a>(
    names: impl Iterator<Item = &'a String>,
    kind: &str,
) -> Option<(&'a String, TextEncoding)> {
    names
        .filter_map(|name| {
            let (media_type, encoding) = text_offer(name)?;
            (media_type == kind).then_some((name, encoding))
        })
        .min_by_key(|(_, encoding)| *encoding)
}

pub fn text_offer(name: &str) -> Option<(&'static str, TextEncoding)> {
    use TextEncoding::*;
    if name.eq_ignore_ascii_case("UTF8_STRING") || name.eq_ignore_ascii_case("TEXT") {
        return Some((TEXT, LegacyUtf8));
    }
    if name.eq_ignore_ascii_case("STRING") {
        return Some((TEXT, Latin1));
    }

    let (media_type, parameters) = name.split_once(';').unwrap_or((name, ""));
    let kind = if media_type.trim().eq_ignore_ascii_case(TEXT) {
        TEXT
    } else if media_type.trim().eq_ignore_ascii_case(HTML) {
        HTML
    } else {
        return None;
    };
    if parameters.is_empty() {
        return Some((kind, DefaultUtf8));
    }
    let (parameter, charset) = parameters.trim().split_once('=')?;
    if !parameter.trim().eq_ignore_ascii_case("charset") {
        return None;
    }
    let charset = charset.trim();
    let charset = charset
        .strip_prefix('"')
        .and_then(|value| value.strip_suffix('"'))
        .unwrap_or(charset);
    if charset.eq_ignore_ascii_case("utf-8") {
        Some((kind, DeclaredUtf8))
    } else if charset.eq_ignore_ascii_case("iso-8859-1") {
        Some((kind, Latin1))
    } else {
        None
    }
}
