//! Android-style pseudolocalization from MyGO i18n/pseudo.go (MIT, 2b2ff53d).
use crate::{FluentValue, locale};
use fluent_bundle::{FluentResource, concurrent::FluentBundle};
use std::{borrow::Cow, cell::Cell, sync::Arc};

/// Accent and expand the source language to exercise layout and localization.
pub const PSEUDO_ACCENTS: &str = "en-XA";
/// Show source words right-to-left and exercise a mirrored layout.
pub const PSEUDO_BIDI: &str = "ar-XB";

/// Identify either pseudo locale after normalization, ignoring extensions.
pub fn is_pseudo(tag: &str) -> bool {
    locale::parse(tag)
        .ok()
        .is_some_and(|tag| Method::for_id(&tag.id).is_some())
}

#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub(super) enum Method {
    Accents,
    Bidi,
}

thread_local! {
    // Fluent's text-fragment transform is a function pointer. Scope its count
    // to this format call so concurrent and reentrant messages stay independent.
    static LITERAL_LENGTH: Cell<usize> = const { Cell::new(0) };
}

impl Method {
    pub(super) fn for_id(id: &icu_locale_core::LanguageIdentifier) -> Option<Self> {
        if *id == icu_locale_core::langid!("en-XA") {
            Some(Self::Accents)
        } else if *id == icu_locale_core::langid!("ar-XB") {
            Some(Self::Bidi)
        } else {
            None
        }
    }

    pub(super) fn configure(self, bundle: &mut FluentBundle<Arc<FluentResource>>) {
        bundle.set_use_isolating(false);
        match self {
            Self::Accents => bundle.set_transform(Some(accented)),
            Self::Bidi => {
                bundle.set_transform(Some(bidi));
                bundle.set_formatter(Some(|value, memoizer| {
                    let text = match value {
                        FluentValue::String(s) => s.clone(),
                        FluentValue::Number(n) => n.as_string(),
                        FluentValue::Custom(v) => v.as_string_threadsafe(memoizer),
                        _ => return None,
                    };
                    Some(format!("\u{200f}{text}\u{200f}"))
                }));
            }
        }
    }

    pub(super) fn wrap(self, format: impl FnOnce() -> String) -> String {
        if self == Self::Bidi {
            return format();
        }
        struct Restore(usize);
        impl Drop for Restore {
            fn drop(&mut self) {
                LITERAL_LENGTH.set(self.0);
            }
        }
        let _restore = Restore(LITERAL_LENGTH.replace(0));
        let rendered = format();
        let mut result = String::from("[");
        result.push_str(&rendered);
        let mut remaining = (LITERAL_LENGTH.get() * 2).div_ceil(5);
        const WORDS: [&str; 20] = [
            "one",
            "two",
            "three",
            "four",
            "five",
            "six",
            "seven",
            "eight",
            "nine",
            "ten",
            "eleven",
            "twelve",
            "thirteen",
            "fourteen",
            "fifteen",
            "sixteen",
            "seventeen",
            "eighteen",
            "nineteen",
            "twenty",
        ];
        for word in WORDS.iter().cycle() {
            if remaining == 0 {
                break;
            }
            result.push(' ');
            result.push_str(word);
            remaining = remaining.saturating_sub(1 + word.len());
        }
        result.push(']');
        result
    }
}

fn accented(text: &str) -> Cow<'_, str> {
    const LOWER: [char; 26] = [
        'å', 'ƀ', 'ç', 'ð', 'é', 'ƒ', 'ĝ', 'ĥ', 'î', 'ĵ', 'ķ', 'ļ', 'ɱ', 'ñ', 'ö', 'þ', 'ǫ', 'ŕ',
        'š', 'ţ', 'û', 'ṽ', 'ŵ', 'ẋ', 'ý', 'ž',
    ];
    const UPPER: [char; 26] = [
        'Å', 'Ɓ', 'Ç', 'Ð', 'É', 'Ƒ', 'Ĝ', 'Ĥ', 'Î', 'Ĵ', 'Ķ', 'Ļ', 'Ṁ', 'Ñ', 'Ö', 'Þ', 'Ǫ', 'Ŕ',
        'Š', 'Ţ', 'Û', 'Ṽ', 'Ŵ', 'Ẋ', 'Ý', 'Ž',
    ];
    let mut length = 0;
    let result = text
        .chars()
        .map(|ch| {
            length += 1;
            match ch {
                'a'..='z' => LOWER[(ch as u8 - b'a') as usize],
                'A'..='Z' => UPPER[(ch as u8 - b'A') as usize],
                _ => ch,
            }
        })
        .collect();
    LITERAL_LENGTH.set(LITERAL_LENGTH.get() + length);
    Cow::Owned(result)
}

fn bidi(text: &str) -> Cow<'_, str> {
    let mut result = String::new();
    let mut word = false;
    for ch in text.chars() {
        let next = !ch.is_whitespace();
        if next != word {
            result.push_str(if next {
                "\u{200f}\u{202e}"
            } else {
                "\u{202c}\u{200f}"
            });
            word = next;
        }
        result.push(ch);
    }
    if word {
        result.push_str("\u{202c}\u{200f}");
    }
    Cow::Owned(result)
}
