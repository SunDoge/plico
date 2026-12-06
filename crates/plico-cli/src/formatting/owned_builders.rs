//! Formatting rules for functions declaring the owned retained tree.

use super::{Edit, Formatter, edit, nodes};
use crate::Result;
use tree_sitter::Node;

pub(super) fn has_ui_param(function: Node<'_>, source: &[u8]) -> bool {
    let Some(params) = function.child_by_field_name("parameters") else {
        return false;
    };
    let mut cursor = params.walk();
    params
        .named_children(&mut cursor)
        .filter(|param| param.kind() == "parameter")
        .filter_map(|param| param.child_by_field_name("type"))
        .any(|reference| {
            if reference.kind() != "reference_type" {
                return false;
            }
            let mut cursor = reference.walk();
            if !reference
                .named_children(&mut cursor)
                .any(|child| child.kind() == "mutable_specifier")
            {
                return false;
            }
            let Some(mut ty) = reference.child_by_field_name("type") else {
                return false;
            };
            if ty.kind() == "generic_type" {
                let Some(base) = ty.child_by_field_name("type") else {
                    return false;
                };
                ty = base;
            }
            if ty.kind() == "scoped_type_identifier" {
                let Some(name) = ty.child_by_field_name("name") else {
                    return false;
                };
                ty = name;
            }
            ty.kind() == "type_identifier" && &source[ty.byte_range()] == b"Ui"
        })
}

fn line_start(source: &[u8], position: usize) -> usize {
    source[..position]
        .iter()
        .rposition(|&byte| byte == b'\n')
        .map_or(0, |end| end + 1)
}

fn indentation(line: &[u8]) -> &[u8] {
    let len = line
        .iter()
        .take_while(|&&byte| matches!(byte, b' ' | b'\t'))
        .count();
    &line[..len]
}

fn columns(line: &[u8]) -> usize {
    String::from_utf8_lossy(line.strip_suffix(b"\r").unwrap_or(line))
        .chars()
        .map(|ch| if ch == '\t' { 4 } else { 1 })
        .sum()
}

/// The last argument is a children closure and its own line closes the block.
/// Match the terminal method even when the builder spans multiple lines.
fn children_call<'t>(args: Node<'t>, source: &[u8]) -> Option<(Node<'t>, Node<'t>)> {
    let mut function = args.parent()?.child_by_field_name("function")?;
    if function.kind() == "generic_function" {
        function = function.child_by_field_name("function")?;
    }
    let method = function.child_by_field_name("field")?;
    if !matches!(&source[method.byte_range()], b"show" | b"show_children") {
        return None;
    }
    let mut cursor = args.walk();
    let closure = args
        .named_children(&mut cursor)
        .filter(|child| !child.is_extra())
        .last()?;
    if closure.kind() != "closure_expression" {
        return None;
    }
    let block = closure.child_by_field_name("body")?;
    // Only a block opened on the method line can be indented from that line.
    // A vertically wrapped argument list already anchors the block to the
    // closure line, which stays exactly where rustfmt put it.
    (block.kind() == "block" && block.start_position().row == method.start_position().row)
        .then_some((method, block))
}

impl Formatter<'_> {
    pub(super) fn align_owned_children(&mut self, mut source: Vec<u8>) -> Result<Vec<u8>> {
        // Parents change the indentation inherited by nested builders. Visit
        // each call once, from parent to child, with fresh coordinates.
        let mut next = 0;
        loop {
            let tree = self.parse(&source)?;
            let all = nodes(tree.root_node());
            let opaque: Vec<_> = all
                .iter()
                .filter(|node| {
                    matches!(
                        node.kind(),
                        "string_literal" | "raw_string_literal" | "block_comment" | "token_tree"
                    )
                })
                .map(Node::byte_range)
                .collect();
            let mut changed = false;
            for (index, (method, block)) in all
                .iter()
                .copied()
                .filter(|node| node.kind() == "arguments")
                .filter_map(|args| children_call(args, &source))
                .enumerate()
                .skip(next)
            {
                let close = block.end_byte() - 1;
                let base = line_start(&source, close);
                if base <= block.start_byte() {
                    continue;
                }
                let before = &source[base..close];
                if indentation(before) != before {
                    continue;
                }
                let after = indentation(&source[line_start(&source, method.start_byte())..]);
                if before == after {
                    continue;
                }
                let mut edits: Vec<Edit> = Vec::new();
                let change = columns(after) as isize - columns(before) as isize;
                for (offset, &byte) in source[block.start_byte()..close].iter().enumerate() {
                    if byte != b'\n' {
                        continue;
                    }
                    let start = block.start_byte() + offset + 1;
                    if opaque
                        .iter()
                        .any(|range| range.start < start && range.contains(&start))
                    {
                        continue;
                    }
                    let line = source[start..].split(|&byte| byte == b'\n').next().unwrap();
                    if !line.starts_with(before) || line.trim_ascii().is_empty() {
                        continue;
                    }
                    let length = columns(line);
                    if length <= self.width && length.saturating_add_signed(change) > self.width {
                        // The builder's base indentation still describes the
                        // children when moving the entire block would overflow.
                        edits.clear();
                        break;
                    }
                    edits.push((start, start + before.len(), after.to_vec()));
                }
                if !edits.is_empty() {
                    edit(&mut source, edits);
                    next = index + 1;
                    changed = true;
                    break;
                }
            }
            if !changed {
                break;
            }
        }
        Ok(source)
    }
}
