//! Rules for the component DSL while its remaining declarations migrate.

use std::collections::BTreeSet;

use tree_sitter::{Node, Tree};

use super::{Formatter, compact, edit, is_multiline_literal_or_comment, nodes};
use crate::Result;

pub(super) fn is_component_attribute(source: &[u8]) -> bool {
    matches!(source, b"#[component]" | b"#[plico::component]")
}

fn is_component(node: Node<'_>, source: &[u8]) -> bool {
    let mut previous = node.prev_named_sibling();
    while let Some(attr) = previous {
        match attr.kind() {
            "attribute_item" => {
                let text = compact(&source[attr.byte_range()]);
                if is_component_attribute(&text) {
                    return true;
                }
            }
            "line_comment" | "block_comment" => {}
            _ => break,
        }
        previous = attr.prev_named_sibling();
    }
    false
}
fn markers(tree: &Tree) -> Vec<(Node<'_>, Node<'_>, Node<'_>)> {
    let mut result = Vec::new();
    for node in nodes(tree.root_node())
        .into_iter()
        .filter(|n| n.kind() == "block")
    {
        let mut cursor = node.walk();
        let children: Vec<_> = node
            .named_children(&mut cursor)
            .filter(|n| !matches!(n.kind(), "line_comment" | "block_comment"))
            .collect();
        for three in children.windows(3) {
            let (head, empty, body) = (three[0], three[1], three[2]);
            let block = if body.kind() == "block" {
                Some(body)
            } else {
                let mut cursor = body.walk();
                body.named_children(&mut cursor)
                    .find(|n| n.kind() == "block")
            };
            if head.kind() == "expression_statement"
                && empty.kind() == "empty_statement"
                && let Some(block) = block
            {
                result.push((head, empty, block));
            }
        }
    }
    result.sort_by_key(|(_, empty, _)| empty.start_byte());
    result
}
pub(super) fn uses_retired_children(tree: &Tree, source: &[u8]) -> bool {
    markers(tree).into_iter().any(|(_, empty, _)| {
        let mut parent = empty.parent();
        while let Some(node) = parent {
            if node.kind() == "function_item" {
                return is_component(node, source);
            }
            parent = node.parent();
        }
        false
    })
}

impl Formatter<'_> {
    // Native Rust operator children (`+` + closure): whitespace only, never syntax.
    pub(super) fn align_operator_children(&mut self, mut source: Vec<u8>) -> Result<Vec<u8>> {
        let mut aligned = BTreeSet::new();
        loop {
            let tree = self.parse(&source)?;
            let all = nodes(tree.root_node());
            let opaque: Vec<_> = all
                .iter()
                .filter(|node| is_multiline_literal_or_comment(node))
                .map(Node::byte_range)
                .collect();
            let mut changed = false;
            for (index, binary) in all
                .iter()
                .filter(|n| n.kind() == "binary_expression")
                .enumerate()
            {
                if aligned.contains(&index) {
                    continue;
                }
                let (Some(left), Some(right)) = (
                    binary.child_by_field_name("left"),
                    binary.child_by_field_name("right"),
                ) else {
                    continue;
                };
                let operator = compact(&source[left.end_byte()..right.start_byte()]);
                if right.kind() != "closure_expression" || operator != b"+" {
                    continue;
                }
                let Some(body) = right
                    .child_by_field_name("body")
                    .filter(|n| n.kind() == "block")
                else {
                    continue;
                };
                let line_start = |offset: usize| {
                    source[..offset]
                        .iter()
                        .rposition(|b| *b == b'\n')
                        .map_or(0, |i| i + 1)
                };
                let indent =
                    |start: usize| source[start..].iter().take_while(|b| **b == b' ').count();
                let base = indent(line_start(binary.start_byte()));
                let old = indent(line_start(body.end_byte() - 1));
                let tail = &source[line_start(left.end_byte())..left.end_byte()];
                let header = &source[right.start_byte()..=body.start_byte()];
                let fits = !header.contains(&b'\n')
                    && String::from_utf8_lossy(tail).chars().count()
                        + 3
                        + String::from_utf8_lossy(header).chars().count()
                        <= self.width;
                // Keep the native addition spelling for children.
                let gap = if fits {
                    b" + ".to_vec()
                } else {
                    let newline: &[u8] = if source.windows(2).any(|w| w == b"\r\n") {
                        b"\r\n"
                    } else {
                        b"\n"
                    };
                    [newline, &vec![b' '; base], b"+ "].concat()
                };
                let mut edits = Vec::new();
                if source[left.end_byte()..right.start_byte()] != gap {
                    edits.push((left.end_byte(), right.start_byte(), gap));
                }
                let delta = if source[body.byte_range()].contains(&b'\n') {
                    base as isize - old as isize
                } else {
                    0
                };
                if delta != 0 {
                    for (offset, byte) in source[right.byte_range()].iter().enumerate() {
                        if *byte != b'\n' {
                            continue;
                        }
                        let start = right.start_byte() + offset + 1;
                        if opaque.iter().any(|range| range.contains(&start)) {
                            continue;
                        }
                        let old = indent(start);
                        if source
                            .get(start + old)
                            .is_none_or(|b| matches!(b, b'\r' | b'\n'))
                        {
                            continue;
                        }
                        // rustfmt can place argument continuations flush left inside
                        // nested operator closures. Do not underflow while shifting
                        // the surrounding closure; the argument pass aligns them.
                        let new = old.saturating_add_signed(delta);
                        edits.push((start, start + old, vec![b' '; new]));
                    }
                }
                if !edits.is_empty() {
                    aligned.insert(index);
                    edit(&mut source, edits);
                    changed = true;
                    break; // Reparse after each closure so nested offsets stay valid.
                }
            }
            if !changed {
                return Ok(source);
            }
        }
    }
    pub(super) fn align_operator_braces(&mut self, mut source: Vec<u8>) -> Result<Vec<u8>> {
        let tree = self.parse(&source)?;
        let all = nodes(tree.root_node());
        let newline: &[u8] = if source.windows(2).any(|w| w == b"\r\n") {
            b"\r\n"
        } else {
            b"\n"
        };
        let mut edits = Vec::new();
        for binary in all.iter().filter(|node| node.kind() == "binary_expression") {
            let (Some(left), Some(right)) = (
                binary.child_by_field_name("left"),
                binary.child_by_field_name("right"),
            ) else {
                continue;
            };
            let operator = compact(&source[left.end_byte()..right.start_byte()]);
            if right.kind() != "closure_expression" || operator != b"+" {
                continue;
            }
            let Some(body) = right
                .child_by_field_name("body")
                .filter(|node| node.kind() == "block")
            else {
                continue;
            };
            let mut end = body.start_byte();
            while end > right.start_byte() && source[end - 1].is_ascii_whitespace() {
                end -= 1;
            }
            // Ignore the old brace gap when deciding whether a short header can
            // collapse. A trailing line comment must keep the brace on a new line.
            let multiline = source[binary.start_byte()..end].contains(&b'\n')
                || all
                    .iter()
                    .any(|node| node.kind() == "line_comment" && node.end_byte() == end);
            let gap = if multiline {
                let line = source[..binary.start_byte()]
                    .iter()
                    .rposition(|b| *b == b'\n')
                    .map_or(0, |i| i + 1);
                let indent = source[line..]
                    .iter()
                    .take_while(|b| matches!(b, b' ' | b'\t'))
                    .count();
                [newline, &source[line..line + indent]].concat()
            } else {
                b" ".to_vec()
            };
            if source[end..body.start_byte()] != gap {
                edits.push((end, body.start_byte(), gap));
            }
        }
        edit(&mut source, edits);
        Ok(source)
    }
}
