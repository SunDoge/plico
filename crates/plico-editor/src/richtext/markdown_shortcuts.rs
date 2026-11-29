// Markdown typing rules adapted from MyGO ui/richtext/edit.go.
use super::{Attributes, ListKind, ParagraphStyle, Text};

pub(super) struct Conversion {
    pub text: Text,
    pub caret: usize,
    pub typing: Option<Attributes>,
}

pub(super) fn typed(text: &Text, caret: usize, character: char) -> Option<Conversion> {
    if !matches!(character, ' ' | '*' | '_' | '`' | '~')
        || text.paragraph_style_at(caret).code_block
    {
        return None;
    }
    let start = text.paragraph_range(caret).start;
    let before = text.slice(start..caret).to_string();
    if character == ' ' {
        let change = block(before.strip_suffix(' ')?)?;
        let text = text
            .replace(start..caret, &Text::default())
            .format_paragraphs(start..start, |style| change.apply(style));
        return Some(Conversion {
            text,
            caret: start,
            typing: None,
        });
    }
    inline(text, start, &before.chars().collect::<Vec<_>>(), character)
}

enum Block {
    Heading(u8),
    List(ListKind, Option<bool>),
    Quote,
}

impl Block {
    fn apply(&self, style: &mut ParagraphStyle) {
        match *self {
            Self::Heading(level) => {
                style.heading = level;
                style.list = ListKind::None;
                style.checked = false;
            }
            Self::List(kind, checked) => {
                style.list = kind;
                style.heading = 0;
                if let Some(checked) = checked {
                    style.checked = checked;
                }
            }
            Self::Quote => style.quote = true,
        }
    }
}

fn block(prefix: &str) -> Option<Block> {
    Some(match prefix {
        "-" | "*" | "+" => Block::List(ListKind::Bullets, None),
        "[]" | "[ ]" | "- [ ]" | "-[ ]" => Block::List(ListKind::Tasks, Some(false)),
        "[x]" | "- [x]" | "[X]" => Block::List(ListKind::Tasks, Some(true)),
        ">" => Block::Quote,
        prefix if (1..=6).contains(&prefix.len()) && prefix.bytes().all(|b| b == b'#') => {
            Block::Heading(prefix.len() as u8)
        }
        prefix
            if prefix.strip_suffix(['.', ')']).is_some_and(|digits| {
                !digits.is_empty() && digits.bytes().all(|byte| byte.is_ascii_digit())
            }) =>
        {
            Block::List(ListKind::Numbers, None)
        }
        _ => return None,
    })
}

fn inline(text: &Text, start: usize, before: &[char], delimiter: char) -> Option<Conversion> {
    let double = delimiter != '`' && before.iter().rev().nth(1) == Some(&delimiter);
    if delimiter == '~' && !double {
        return None;
    }
    let count = 1 + usize::from(double);
    let close = before.len().checked_sub(count)?;
    if close == 0 || before[close - 1].is_whitespace() {
        return None;
    }
    let open = (0..close.saturating_sub(count)).rev().find(|&i| {
        let next = before[i + count];
        let previous = i.checked_sub(1).map(|i| before[i]);
        before[i..i + count].iter().all(|&c| c == delimiter)
            && previous != Some(delimiter)
            && next != delimiter
            && !next.is_whitespace()
            && !(delimiter == '_' && previous.is_some_and(char::is_alphanumeric))
    })?;
    let begin = start + open;
    let end = start + close;
    let formatted = text
        .format(begin + count..end, |attrs| match (delimiter, double) {
            ('*' | '_', true) => attrs.weight = 700,
            ('*' | '_', false) => attrs.italic = true,
            ('`', _) => attrs.code = true,
            ('~', _) => attrs.strikethrough = true,
            _ => unreachable!(),
        })
        .replace(end..end + count, &Text::default())
        .replace(begin..begin + count, &Text::default());
    let typing = if begin > start {
        text.attributes_at(begin - 1).extending()
    } else {
        Attributes::default()
    };
    Some(Conversion {
        text: formatted,
        caret: end - count,
        typing: Some(typing),
    })
}

pub(super) fn fence(text: &Text, start: usize, end: usize) -> Option<Text> {
    let line = text.slice(start..end).to_string();
    let language = line.strip_prefix("```")?;
    (!language.contains('`')).then(|| {
        text.replace(start..end, &Text::default())
            .format_paragraphs(start..start, |style| {
                *style = ParagraphStyle {
                    code_block: true,
                    indent: style.indent,
                    id: std::mem::take(&mut style.id),
                    ..ParagraphStyle::default()
                };
            })
    })
}
