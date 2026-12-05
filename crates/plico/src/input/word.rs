//! Word movement and deletion from MyGO ui/textbuffer.go and internal/text/word.go,
//! revision 2b2ff53df70eea8fe5edf74e05b941e6e44cb4dc (licenses/MyGo-MIT.txt).
use super::State;
use unicode_general_category::{GeneralCategory, get_general_category};
use unicode_script::{Script, UnicodeScript};
use unicode_segmentation::UnicodeSegmentation;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Class {
    Separator,
    Word,
    Standalone,
}

fn class(grapheme: &str) -> Class {
    let first = grapheme.chars().next().unwrap();
    use GeneralCategory::*;
    if first != '_'
        && !matches!(
            get_general_category(first),
            UppercaseLetter
                | LowercaseLetter
                | TitlecaseLetter
                | ModifierLetter
                | OtherLetter
                | DecimalNumber
        )
    {
        return Class::Separator;
    }
    if matches!(first, 'ー' | 'ｰ')
        || matches!(
            first.script(),
            Script::Han | Script::Hiragana | Script::Katakana
        )
    {
        return Class::Standalone;
    }
    Class::Word
}

// Consume separators, then a word. Walk whole graphemes so an accent, emoji
// sequence or variation selector can never become an independent caret stop.
fn distance<'a>(graphemes: impl Iterator<Item = &'a str>) -> usize {
    let mut entered_word = false;
    let mut bytes = 0;
    for grapheme in graphemes {
        let kind = class(grapheme);
        if entered_word && kind != Class::Word {
            break;
        }
        bytes += grapheme.len();
        if kind == Class::Standalone {
            break;
        }
        entered_word = kind == Class::Word;
    }
    bytes
}

/// Return the next word boundary in the visual direction of the arrow.
/// The starting offset must be a UTF-8 grapheme boundary.
pub fn visual_word_boundary(text: &str, byte: usize, right: bool) -> Option<usize> {
    let before = text.get(..byte)?;
    let start = before
        .rmatch_indices(['\n', '\r', '\u{85}', '\u{2028}', '\u{2029}'])
        .next()
        .map_or(0, |(at, separator)| at + separator.len());
    let rtl = unicode_bidi::get_base_direction(&text[start..]) == unicode_bidi::Direction::Rtl;
    Some(word_edge(text, byte, right != rtl))
}

fn word_edge(text: &str, byte: usize, forward: bool) -> usize {
    if forward {
        byte + distance(text[byte..].graphemes(true))
    } else {
        byte - distance(text[..byte].graphemes(true).rev())
    }
}

impl State {
    pub(super) fn word_at(&self, byte: usize) -> std::ops::Range<usize> {
        let text = self.value.as_str();
        let at = if byte == text.len() {
            text.grapheme_indices(true)
                .next_back()
                .map_or(0, |(i, _)| i)
        } else {
            byte
        };
        let mut after = text[at..].graphemes(true);
        let Some(hit) = after.next() else {
            return at..at;
        };
        let kind = class(hit);
        if kind == Class::Standalone {
            return at..at + hit.len();
        }
        let same_run = |g: &&str| !super::hard_separator(g) && class(g) == kind;
        let before: usize = text[..at]
            .graphemes(true)
            .rev()
            .take_while(same_run)
            .map(str::len)
            .sum();
        let length = if super::hard_separator(hit) {
            0
        } else {
            hit.len() + after.take_while(same_run).map(str::len).sum::<usize>()
        };
        at - before..at + length
    }

    pub(super) fn word_edge(&self, forward: bool) -> usize {
        if self.secret {
            return if forward { self.value.len() } else { 0 };
        }
        word_edge(&self.value, self.head, forward)
    }

    pub(super) fn visual_word_edge(&self, right: bool) -> usize {
        if self.secret {
            return self.word_edge(right);
        }
        visual_word_boundary(&self.value, self.head, right).unwrap_or(self.head)
    }
}
