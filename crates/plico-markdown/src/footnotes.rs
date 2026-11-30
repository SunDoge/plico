//! Document-order numbering and first-definition wins follow MyGO ui/markdown/view.go.
use super::{Block, BlockKind, options};
use pulldown_cmark::{Event, Parser, Tag};
use std::collections::{HashMap, HashSet};

#[derive(Default)]
pub(super) struct Notes(HashMap<String, (usize, usize)>);

impl Notes {
    pub fn read(source: &str, offset: usize) -> Self {
        let mut notes = HashMap::new();
        if source.contains("[^") {
            for (event, raw) in Parser::new_ext(source, options()).into_offset_iter() {
                if let Event::Start(Tag::FootnoteDefinition(label)) = event {
                    let number = notes.len() + 1;
                    notes
                        .entry(key(&label))
                        .or_insert((number, offset + raw.start));
                }
            }
        }
        Self(notes)
    }

    pub fn get(&self, label: &str) -> Option<(usize, usize)> {
        self.0.get(&key(label)).copied()
    }
}

pub(super) fn key(label: &str) -> String {
    label
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .to_lowercase()
}

pub(super) fn all_definitions(blocks: &[Block]) -> Vec<&Block> {
    fn collect<'a>(blocks: &'a [Block], out: &mut Vec<&'a Block>) {
        for block in blocks {
            if block.kind == BlockKind::Footnote {
                out.push(block);
            }
            collect(&block.children, out);
        }
    }
    let mut out = Vec::new();
    collect(blocks, &mut out);
    out
}

pub(super) fn definitions(blocks: &[Block]) -> Vec<&Block> {
    let mut seen = HashSet::new();
    all_definitions(blocks)
        .into_iter()
        .filter(|block| {
            block
                .footnote_label
                .as_deref()
                .is_some_and(|label| seen.insert(label))
        })
        .collect()
}
