//! Formatting rules for functions declaring the owned retained tree.

use super::{Formatter, edit, is_multiline_literal_or_comment, nodes};
use crate::Result;
use std::borrow::Cow;
use tree_sitter::Node;

pub(super) fn has_ui_param(function: Node<'_>, source: &[u8]) -> bool {
    has_ui_binding(function, source, None)
}

fn has_ui_binding(function: Node<'_>, source: &[u8], name: Option<&[u8]>) -> bool {
    let Some(params) = function.child_by_field_name("parameters") else {
        return false;
    };
    let mut cursor = params.walk();
    params
        .named_children(&mut cursor)
        .filter(|param| param.kind() == "parameter")
        .filter(|param| {
            name.is_none_or(|name| {
                param
                    .child_by_field_name("pattern")
                    .is_some_and(|pattern| &source[pattern.byte_range()] == name)
            })
        })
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

fn call_method(args: Node<'_>) -> Option<Node<'_>> {
    let mut function = args.parent()?.child_by_field_name("function")?;
    if function.kind() == "generic_function" {
        function = function.child_by_field_name("function")?;
    }
    (function.kind() == "field_expression").then_some(function)
}

fn arguments(node: Node<'_>) -> impl Iterator<Item = Node<'_>> {
    (0..node.named_child_count() as u32)
        .filter_map(move |index| node.named_child(index))
        .filter(|child| !child.is_extra())
}

fn closure_uses_context(
    closure: Node<'_>,
    parameter: Node<'_>,
    parameters: &[Node<'_>],
    source: &[u8],
) -> bool {
    let Some(args) = closure.parent().filter(|node| node.kind() == "arguments") else {
        return false;
    };
    let mut call_arguments = arguments(args);
    let first = call_arguments.next();
    if matches!(first, Some(first) if first != closure) && call_arguments.last() != Some(closure) {
        return false;
    }

    if let Some(method) = call_method(args)
        && let Some(receiver) = method.child_by_field_name("value")
        && let Some(field) = method.child_by_field_name("field")
    {
        match &source[field.byte_range()] {
            b"local" => {
                return parameters.len() == 2
                    && parameters[1] == parameter
                    && is_ui_context(receiver, source);
            }
            b"scope" | b"keyed" | b"memo" | b"provide" => {
                return parameters == [parameter] && is_ui_context(receiver, source);
            }
            _ => {}
        }
    }

    // Builders and free widget helpers conventionally take the context first
    // and pass the child context as the callback's first parameter.
    parameters.first() == Some(&parameter)
        && first.is_some_and(|context| is_ui_context(context, source))
}

// Recognize a context from an explicit Ui parameter or the context passed by
// an enclosing builder. Method names by themselves also match ordinary APIs.
fn is_ui_context(node: Node<'_>, source: &[u8]) -> bool {
    if node.kind() != "identifier" {
        return false;
    }
    let name = &source[node.byte_range()];
    let mut scope = node.parent();
    while let Some(parent) = scope {
        if parent.kind() == "function_item" {
            return has_ui_binding(parent, source, Some(name));
        }
        if parent.kind() == "closure_expression"
            && let Some(parameters) = parent.child_by_field_name("parameters")
        {
            let parameters: Vec<_> = arguments(parameters).collect();
            let binding = parameters.iter().find(|parameter| {
                let pattern = parameter
                    .child_by_field_name("pattern")
                    .unwrap_or(**parameter);
                &source[pattern.byte_range()] == name
            });
            if let Some(binding) = binding {
                return closure_uses_context(parent, *binding, &parameters, source);
            }
        }
        scope = parent.parent();
    }
    false
}

/// The last argument is a children closure and its own line closes the block.
/// Match the terminal method even when the builder spans multiple lines.
fn children_call<'t>(args: Node<'t>, source: &[u8]) -> Option<(Node<'t>, Node<'t>)> {
    let method = call_method(args)?.child_by_field_name("field")?;
    if !matches!(&source[method.byte_range()], b"show" | b"show_children") {
        return None;
    }
    let mut args = arguments(args);
    let context = args.next()?;
    let closure = args.next()?;
    if closure.kind() != "closure_expression"
        || args.next().is_some()
        || arguments(closure.child_by_field_name("parameters")?).count() != 1
        || !is_ui_context(context, source)
    {
        return None;
    }
    let block = closure.child_by_field_name("body")?;
    // A vertically wrapped argument list already anchors the block to the
    // closure line, which stays exactly where rustfmt put it.
    (block.kind() == "block" && block.start_position().row == method.start_position().row)
        .then_some((method, block))
}

struct Line<'s> {
    start: usize,
    original_indent: &'s [u8],
    indent: Cow<'s, [u8]>,
    content: &'s [u8],
    protected: bool,
}

impl Line<'_> {
    fn can_move(&self, base: &[u8]) -> bool {
        !self.protected && self.indent.starts_with(base) && !self.content.trim_ascii().is_empty()
    }
}

impl Formatter<'_> {
    pub(super) fn align_owned_children(&mut self, mut source: Vec<u8>) -> Result<Vec<u8>> {
        let tree = self.parse(&source)?;
        let all = nodes(tree.root_node());
        // These ranges can be nested, for example a raw string in a macro.
        // Keep the outermost active end as we walk line starts in source order.
        let mut opaque = all
            .iter()
            .filter(|node| is_multiline_literal_or_comment(node) || node.kind() == "token_tree")
            .map(Node::byte_range)
            .peekable();
        let mut offset = 0;
        let mut protected_until = 0;
        let mut lines: Vec<_> = source
            .split(|&byte| byte == b'\n')
            .map(|text| {
                let start = offset;
                offset += text.len() + 1;
                while opaque.peek().is_some_and(|range| range.start < start) {
                    protected_until = protected_until.max(opaque.next().unwrap().end);
                }
                let original_indent = indentation(text);
                Line {
                    start,
                    original_indent,
                    indent: Cow::Borrowed(original_indent),
                    content: &text[original_indent.len()..],
                    protected: start < protected_until,
                }
            })
            .collect();

        // Tree order puts the outer block first. Record indentation changes
        // against original line indices so children see the updated indentation
        // without reparsing or changing byte ranges.
        for (method, block) in all
            .into_iter()
            .filter(|node| node.kind() == "arguments")
            .filter_map(|args| children_call(args, &source))
        {
            let opening = method.start_position().row;
            let closing = block.end_position().row;
            if opening == closing || !lines[closing].content.starts_with(b"}") {
                continue;
            }
            let before = &lines[closing].indent;
            let after = &lines[opening].indent;
            if before == after {
                continue;
            }
            let change = columns(after) as isize - columns(before) as isize;
            let body = &lines[opening + 1..=closing];
            if body
                .iter()
                .filter(|line| line.can_move(before))
                .any(|line| {
                    let width = columns(&line.indent) + columns(line.content);
                    width <= self.width && width.saturating_add_signed(change) > self.width
                })
            {
                continue;
            }
            let before = before.clone();
            let after = after.clone();
            for line in &mut lines[opening + 1..=closing] {
                if line.can_move(&before) {
                    line.indent
                        .to_mut()
                        .splice(..before.len(), after.iter().copied());
                }
            }
        }

        let edits = lines
            .into_iter()
            .filter(|line| line.indent != line.original_indent)
            .map(|line| {
                (
                    line.start,
                    line.start + line.original_indent.len(),
                    line.indent.into_owned(),
                )
            })
            .collect();
        edit(&mut source, edits);
        Ok(source)
    }
}
