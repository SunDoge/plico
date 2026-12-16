//! Formatting rules for functions declaring the owned retained tree.

use super::{Formatter, columns, edit, is_multiline_literal_or_comment, nodes};
use crate::Result;
use std::borrow::Cow;
use tree_sitter::Node;

pub(super) fn has_ui_param(function: Node<'_>, source: &[u8]) -> bool {
    has_ui_binding(function, source, None)
}

fn is_ui_parameter(parameter: Node<'_>, source: &[u8]) -> bool {
    let Some(reference) = parameter.child_by_field_name("type") else {
        return false;
    };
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
}

fn binds(pattern: Node<'_>, name: &[u8], source: &[u8]) -> bool {
    match pattern.kind() {
        "identifier" | "shorthand_field_identifier" => &source[pattern.byte_range()] == name,
        "field_pattern" => pattern
            .child_by_field_name("pattern")
            .or_else(|| pattern.child_by_field_name("name"))
            .is_some_and(|child| binds(child, name, source)),
        "captured_pattern"
        | "mut_pattern"
        | "ref_pattern"
        | "reference_pattern"
        | "tuple_pattern"
        | "tuple_struct_pattern"
        | "struct_pattern"
        | "slice_pattern"
        | "or_pattern"
        | "match_pattern" => {
            let ignored = pattern
                .child_by_field_name("type")
                .or_else(|| pattern.child_by_field_name("condition"));
            arguments(pattern)
                .filter(|child| Some(*child) != ignored)
                .any(|child| binds(child, name, source))
        }
        _ => false,
    }
}

fn binding_pattern(parameter: Node<'_>) -> Node<'_> {
    parameter
        .child_by_field_name("pattern")
        .unwrap_or(parameter)
}

fn has_ui_binding(function: Node<'_>, source: &[u8], name: Option<&[u8]>) -> bool {
    function
        .child_by_field_name("parameters")
        .is_some_and(|params| {
            arguments(params).any(|parameter| {
                is_ui_parameter(parameter, source)
                    && name.is_none_or(|name| binds(binding_pattern(parameter), name, source))
            })
        })
}

fn indentation(line: &[u8]) -> &[u8] {
    let len = line
        .iter()
        .take_while(|&&byte| matches!(byte, b' ' | b'\t'))
        .count();
    &line[..len]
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
    let method = call_method(args);
    let mut call_arguments = arguments(args);
    let first = call_arguments.next();
    if first != Some(closure) && arguments(args).last() != Some(closure) {
        // Split pane takes two children callbacks after the context. Rustfmt
        // owns the argument list, but nested builders in either pane use the
        // same context rules as an ordinary children block.
        let is_show = method
            .and_then(|method| method.child_by_field_name("field"))
            .is_some_and(|field| &source[field.byte_range()] == b"show");
        if !is_show
            || call_arguments.next() != Some(closure)
            || !matches!(call_arguments.next(), Some(other) if other.kind() == "closure_expression")
            || call_arguments.next().is_some()
        {
            return false;
        }
    }

    if let Some(method) = method
        && let Some(receiver) = method.child_by_field_name("value")
        && let Some(field) = method.child_by_field_name("field")
    {
        match &source[field.byte_range()] {
            b"local" => {
                return parameters.len() == 2
                    && parameters[1] == parameter
                    && is_ui_context(receiver, source);
            }
            b"scope" | b"keyed" | b"memo" | b"provide" | b"container" => {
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

fn condition_binds(condition: Node<'_>, name: &[u8], source: &[u8]) -> bool {
    match condition.kind() {
        "let_condition" => condition
            .child_by_field_name("pattern")
            .is_some_and(|pattern| binds(pattern, name, source)),
        "let_chain" => arguments(condition).any(|part| condition_binds(part, name, source)),
        _ => false,
    }
}

// Recognize a context from an explicit Ui parameter or the context passed by
// an enclosing builder. Method names by themselves also match ordinary APIs.
fn is_ui_context(node: Node<'_>, source: &[u8]) -> bool {
    if node.kind() != "identifier" {
        return false;
    }
    let name = &source[node.byte_range()];
    let mut child = node;
    while let Some(parent) = child.parent() {
        match parent.kind() {
            "function_item" => return has_ui_binding(parent, source, Some(name)),
            "closure_expression" => {
                if let Some(parameters) = parent.child_by_field_name("parameters") {
                    let parameters: Vec<_> = arguments(parameters).collect();
                    if let Some(binding) = parameters
                        .iter()
                        .find(|parameter| binds(binding_pattern(**parameter), name, source))
                    {
                        return if binding.kind() == "parameter" {
                            is_ui_parameter(*binding, source)
                        } else {
                            closure_uses_context(parent, *binding, &parameters, source)
                        };
                    }
                }
            }
            "block" => {
                let mut sibling = child.prev_named_sibling();
                while let Some(declaration) = sibling {
                    if declaration.kind() == "let_declaration"
                        && let Some(pattern) = declaration.child_by_field_name("pattern")
                        && binds(pattern, name, source)
                    {
                        // A type annotation is authoritative. For an untyped
                        // alias only follow direct identifier initializers.
                        return is_ui_parameter(declaration, source)
                            || (pattern.kind() == "identifier"
                                && declaration.child_by_field_name("type").is_none()
                                && declaration
                                    .child_by_field_name("value")
                                    .is_some_and(|value| is_ui_context(value, source)));
                    }
                    sibling = declaration.prev_named_sibling();
                }
            }
            "if_expression" | "while_expression"
                if (parent.child_by_field_name("consequence") == Some(child)
                    || parent.child_by_field_name("body") == Some(child))
                    && parent
                        .child_by_field_name("condition")
                        .is_some_and(|condition| condition_binds(condition, name, source)) =>
            {
                return false;
            }
            "let_chain"
                if arguments(parent)
                    .take_while(|part| *part != child)
                    .any(|part| condition_binds(part, name, source)) =>
            {
                return false;
            }
            "match_arm" | "for_expression"
                if (parent.kind() == "match_arm"
                    || parent.child_by_field_name("body") == Some(child))
                    && parent
                        .child_by_field_name("pattern")
                        .is_some_and(|pattern| binds(pattern, name, source)) =>
            {
                return false;
            }
            _ => {}
        }
        child = parent;
    }
    false
}

/// The last argument is a children closure and its own line closes the block.
/// Match the terminal method even when the builder spans multiple lines.
fn children_call<'t>(args: Node<'t>, source: &[u8]) -> Option<(Node<'t>, Node<'t>)> {
    let method = call_method(args)?.child_by_field_name("field")?;
    let intermediate_arguments = match &source[method.byte_range()] {
        b"show" | b"show_children" | b"show_with" | b"with" => 0,
        // Segmented controls take the track and an item-style callback before
        // the content callback. The item-style callback uses ordinary Rust.
        b"show_custom" => 2,
        _ => return None,
    };
    let mut args = arguments(args);
    let context = args.next()?;
    let closure = args.nth(intermediate_arguments)?;
    if closure.kind() != "closure_expression"
        || args.next().is_some()
        || arguments(closure.child_by_field_name("parameters")?)
            .next()
            .is_none()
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

/// Only pair a setter with its direct children call. A nested expression in
/// a setter argument can also end just before the same closing parenthesis.
pub(super) fn following_header(setter: Node<'_>, source: &[u8]) -> Option<usize> {
    let next = setter.parent()?;
    if setter.kind() != "call_expression"
        || next.kind() != "field_expression"
        || next.child_by_field_name("value")? != setter
    {
        return None;
    }
    let args = next.parent()?.child_by_field_name("arguments")?;
    let (method, block) = children_call(args, source)?;
    if block.start_position().row == block.end_position().row
        || source[setter.end_byte()..method.start_byte()].trim_ascii() != b"."
    {
        return None;
    }
    Some(1 + columns(&source[method.start_byte()..=block.start_byte()]))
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
            if change > 0
                && body
                    .iter()
                    .filter(|line| line.can_move(before))
                    .any(|line| {
                        columns(&line.indent) + columns(line.content) + change as usize > self.width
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
