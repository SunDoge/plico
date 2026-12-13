//! Formatting for native Rust operator children and detection of the retired spelling.

use std::collections::BTreeSet;

use tree_sitter::{Node, Tree};

use super::{
    Formatter, compact, edit, function_attributes, is_component_attribute,
    is_multiline_literal_or_comment, nodes,
};
use crate::Result;

pub(super) fn uses_retired_children(tree: &Tree, source: &[u8]) -> bool {
    nodes(tree.root_node())
        .into_iter()
        .filter(|node| node.kind() == "block")
        .any(|block| {
            let mut cursor = block.walk();
            let children: Vec<_> = block
                .named_children(&mut cursor)
                .filter(|node| !matches!(node.kind(), "line_comment" | "block_comment"))
                .collect();
            if !children.windows(3).any(|three| {
                let (head, empty, body) = (three[0], three[1], three[2]);
                head.kind() == "expression_statement"
                    && empty.kind() == "empty_statement"
                    && (body.kind() == "block"
                        || body
                            .named_children(&mut body.walk())
                            .any(|node| node.kind() == "block"))
            }) {
                return false;
            }
            std::iter::successors(block.parent(), Node::parent)
                .find(|node| node.kind() == "function_item")
                .is_some_and(|function| {
                    function_attributes(function)
                        .any(|attr| is_component_attribute(&compact(&source[attr.byte_range()])))
                })
        })
}

fn operator_parts<'tree>(
    binary: Node<'tree>,
    source: &[u8],
) -> Option<(Node<'tree>, Node<'tree>, Node<'tree>)> {
    let left = binary.child_by_field_name("left")?;
    let right = binary.child_by_field_name("right")?;
    let body = right.child_by_field_name("body")?;
    (right.kind() == "closure_expression"
        && body.kind() == "block"
        && compact(&source[left.end_byte()..right.start_byte()]) == b"+")
        .then_some((left, right, body))
}

fn newline(source: &[u8]) -> &[u8] {
    if source.windows(2).any(|pair| pair == b"\r\n") {
        b"\r\n"
    } else {
        b"\n"
    }
}

fn line_start(source: &[u8], offset: usize) -> usize {
    source[..offset]
        .iter()
        .rposition(|byte| *byte == b'\n')
        .map_or(0, |i| i + 1)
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
                let Some((left, right, body)) = operator_parts(*binary, &source) else {
                    continue;
                };
                let indent =
                    |start: usize| source[start..].iter().take_while(|b| **b == b' ').count();
                let base = indent(line_start(&source, binary.start_byte()));
                let old = indent(line_start(&source, body.end_byte() - 1));
                let tail = &source[line_start(&source, left.end_byte())..left.end_byte()];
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
                    [newline(&source), &vec![b' '; base], b"+ "].concat()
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
        let newline = newline(&source);
        let mut edits = Vec::new();
        for binary in all.iter().filter(|node| node.kind() == "binary_expression") {
            let Some((_, right, body)) = operator_parts(*binary, &source) else {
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
                let line = line_start(&source, binary.start_byte());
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
