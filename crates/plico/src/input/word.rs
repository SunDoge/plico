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

impl State {
    pub(super) fn word_edge(&self, forward: bool) -> usize {
        if self.secret {
            return if forward { self.value.len() } else { 0 };
        }
        if forward {
            self.head + distance(self.value[self.head..].graphemes(true))
        } else {
            self.head - distance(self.value[..self.head].graphemes(true).rev())
        }
    }

    pub(super) fn word_paragraph_rtl(&self) -> bool {
        if self.secret {
            return false;
        }
        let start = self.value[..self.head]
            .rmatch_indices(['\n', '\r', '\u{85}', '\u{2028}', '\u{2029}'])
            .next()
            .map_or(0, |(at, separator)| at + separator.len());
        unicode_bidi::get_base_direction(&self.value[start..]) == unicode_bidi::Direction::Rtl
    }
}
