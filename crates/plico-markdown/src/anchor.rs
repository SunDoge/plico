// Slug generation follows MyGO ui/markdown/view.go.
use super::{Block, BlockKind, Document, TableRow};
use percent_encoding::percent_decode_str;
use unicode_general_category::{GeneralCategory as Category, get_general_category};

pub(super) fn slug(text: &str) -> String {
    text.trim()
        .chars()
        .map(lowercase)
        .filter_map(|ch| match ch {
            ' ' => Some('-'),
            '-' | '_' => Some(ch),
            _ if matches!(
                get_general_category(ch),
                Category::LowercaseLetter
                    | Category::UppercaseLetter
                    | Category::TitlecaseLetter
                    | Category::ModifierLetter
                    | Category::OtherLetter
                    | Category::DecimalNumber
            ) =>
            {
                Some(ch)
            }
            _ => None,
        })
        .collect()
}

pub(super) fn normalize(name: &str) -> Option<String> {
    let name = name.strip_prefix('#').unwrap_or(name);
    let decoded = percent_decode_str(name).decode_utf8().ok()?;
    (!decoded.is_empty() && !decoded.chars().any(char::is_control)).then(|| decoded.into_owned())
}

/// A node in the currently displayed document that can be revealed by an anchor.
/// Table rows and cells reveal their enclosing table.
#[derive(Clone, Copy, Debug)]
pub enum AnchorBlock<'doc> {
    Block(&'doc Block),
    TableRow(&'doc TableRow),
}

impl<'doc> From<&'doc Block> for AnchorBlock<'doc> {
    fn from(block: &'doc Block) -> Self {
        Self::Block(block)
    }
}

impl<'doc> From<&'doc TableRow> for AnchorBlock<'doc> {
    fn from(row: &'doc TableRow) -> Self {
        Self::TableRow(row)
    }
}

pub type AnchorResolver<'a> =
    &'a dyn for<'doc> Fn(&'doc Document, &str) -> Option<AnchorBlock<'doc>>;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) struct Target {
    start: usize,
    kind: BlockKind,
}

impl From<&Block> for Target {
    fn from(block: &Block) -> Self {
        Self {
            start: block.source.start,
            kind: block.kind,
        }
    }
}

pub(super) fn custom(blocks: &[Block], target: AnchorBlock<'_>) -> Option<Target> {
    blocks.iter().find_map(|block| {
        let matches = match target {
            AnchorBlock::Block(target) => {
                std::ptr::eq(block, target)
                    || block.table.as_ref().is_some_and(|table| {
                        table
                            .rows
                            .iter()
                            .any(|row| row.cells.iter().any(|cell| std::ptr::eq(cell, target)))
                    })
            }
            AnchorBlock::TableRow(target) => block
                .table
                .as_ref()
                .is_some_and(|table| table.rows.iter().any(|row| std::ptr::eq(row, target))),
        };
        if matches {
            Some(block.into())
        } else {
            custom(&block.children, target)
        }
    })
}

pub(super) fn heading(blocks: &[Block], name: &str, open_end: Option<usize>) -> Option<Target> {
    fn find(blocks: &[Block], slug: &str, open_end: Option<usize>) -> Option<Target> {
        blocks.iter().find_map(|block| {
            if block.heading_anchor.as_deref() == Some(slug) && open_end != Some(block.source.end) {
                return Some(block.into());
            }
            find(&block.children, slug, open_end)
        })
    }

    let slug: String = name.chars().map(lowercase).collect();
    find(blocks, &slug, open_end)
}

fn lowercase(ch: char) -> char {
    // Go's unicode.ToLower uses simple (single-codepoint) case mapping.
    ch.to_lowercase().next().unwrap()
}
