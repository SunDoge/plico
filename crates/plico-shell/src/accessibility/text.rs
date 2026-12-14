//! Native text ranges for the window's hosted widget.
use super::{SemanticAction, SemanticSnapshot};
use accesskit::{
    Action, Color, Node, NodeId, Rect, Role, TextDecoration, TextDecorationStyle, TextDirection,
    TextPosition, TextSelection,
};
use plico_renderer::platform::accessibility::{SemanticText, SemanticTextRun};

fn first_run(text: &SemanticText) -> u64 {
    // Positions from a previous document revision must not name current runs.
    if text.revision & SemanticText::INPUT_REVISION != 0 {
        (1 << 63) | ((text.revision & 0x7fff_ffff) << 32)
    } else {
        (1 << 62) | ((text.revision & 0x0fff_ffff) << 32)
    }
}

fn run_id(text: &SemanticText, start: usize) -> NodeId {
    NodeId(first_run(text) + start as u64)
}

const LINK: u64 = 1 << 60;
const ATTACHMENT: u64 = 2 << 60;

fn object_id(text: &SemanticText, kind: u64, start: usize) -> NodeId {
    NodeId(first_run(text) + kind + start as u64)
}

fn attachment_or_run(text: &SemanticText, run: &SemanticTextRun) -> NodeId {
    run.attachment.as_ref().map_or_else(
        || run_id(text, run.start),
        |attachment| object_id(text, ATTACHMENT, attachment.start),
    )
}

fn inline_parent(text: &SemanticText, run: &SemanticTextRun) -> NodeId {
    run.link.as_ref().map_or_else(
        || attachment_or_run(text, run),
        |link| object_id(text, LINK, link.start),
    )
}

fn url_allowed(url: &str) -> bool {
    plico_renderer::platform::allowed_external_url(url).is_some()
}

fn native_bounds(
    text: &SemanticText,
    bounds: [f32; 4],
    offset_y: f32,
    scale: f64,
    offset: [f64; 2],
) -> Rect {
    let [x0, y0, x1, y1] = bounds;
    let x = f64::from(text.origin[0]) + offset[0];
    let y = f64::from(text.origin[1]) + offset[1];
    let zoom = f64::from(text.scale);
    Rect::new(
        (x + f64::from(x0) * zoom) * scale,
        (y + f64::from(y0 + offset_y) * zoom) * scale,
        (x + f64::from(x1) * zoom) * scale,
        (y + f64::from(y1 + offset_y) * zoom) * scale,
    )
}

fn inline_objects(
    text: &SemanticText,
    runs: &[ProjectedRun<'_>],
    scale: f64,
    offset: [f64; 2],
    disabled: bool,
) -> Vec<(NodeId, Node)> {
    let mut nodes = Vec::new();
    let mut remaining = runs;
    while let Some((first, tail)) = remaining.split_first() {
        let span = if let Some(link) = &first.link {
            let rest = tail
                .iter()
                .take_while(|run| run.link.as_ref() == Some(link))
                .count();
            let (span, following) = remaining.split_at(rest + 1);
            remaining = following;
            let mut node = Node::new(Role::Link);
            node.set_label(link.label.clone());
            let allowed = url_allowed(&link.url);
            if allowed {
                node.set_url(link.url.clone());
            }
            if disabled {
                node.set_disabled();
            } else if allowed || text.custom_links {
                node.add_action(Action::Click);
            }
            let bounds = span
                .iter()
                .filter_map(|run| {
                    let geometry = run.geometry.as_ref()?;
                    Some(native_bounds(
                        text,
                        geometry.bounds,
                        run.offset_y,
                        scale,
                        offset,
                    ))
                })
                .reduce(|bounds, next| bounds.union(next));
            if let Some(bounds) = bounds {
                node.set_bounds(bounds);
            }
            node.set_children(
                span.iter()
                    .map(|run| attachment_or_run(text, run))
                    .collect::<Vec<_>>(),
            );
            nodes.push((object_id(text, LINK, link.start), node));
            span
        } else {
            let span = &remaining[..1];
            remaining = tail;
            span
        };
        for run in span {
            if let Some(attachment) = &run.attachment {
                let mut node = Node::new(Role::Image);
                node.set_label(attachment.label.clone());
                if let Some(geometry) = &run.geometry {
                    node.set_bounds(native_bounds(
                        text,
                        geometry.bounds,
                        run.offset_y,
                        scale,
                        offset,
                    ));
                }
                node.set_children(vec![run_id(text, run.start)]);
                nodes.push((object_id(text, ATTACHMENT, attachment.start), node));
            }
        }
    }
    nodes
}

pub(super) fn link_action(snapshot: &SemanticSnapshot, node: NodeId) -> Option<SemanticAction> {
    snapshot.exposed_nodes().into_iter().find_map(|owner| {
        if owner.disabled {
            return None;
        }
        let target = owner.id;
        let text = input(snapshot, target).or_else(|| {
            hosted(snapshot)
                .filter(|(id, _)| *id == target)
                .map(|(_, text)| text)
        })?;
        let start =
            usize::try_from(node.0.checked_sub(first_run(text).checked_add(LINK)?)?).ok()?;
        let link = text
            .runs
            .iter()
            .filter_map(|run| run.link.as_ref())
            .find(|link| link.start == start)?;
        if !text.custom_links && !url_allowed(&link.url) {
            return None;
        }
        Some(SemanticAction::ActivateTextLink {
            target,
            revision: text.revision,
            start,
        })
    })
}

pub(super) fn hosted(snapshot: &SemanticSnapshot) -> Option<(u64, &SemanticText)> {
    let (id, text) = snapshot.hosted_text.as_ref()?;
    available(snapshot, text).then_some((*id, text))
}

pub(super) fn input(snapshot: &SemanticSnapshot, id: u64) -> Option<&SemanticText> {
    let text = snapshot.input_text.get(&id)?;
    available(snapshot, text).then_some(text)
}

fn available(snapshot: &SemanticSnapshot, text: &SemanticText) -> bool {
    // Don't overlay a node of the application or any other synthetic node.
    let end = text
        .runs
        .last()
        .map_or(0, |run| run.start + run.value.chars().count());
    let overlaps = |id| {
        let base = first_run(text);
        let own_run = (base..=base + end as u64).contains(&id);
        own_run
            || text.revision & SemanticText::INPUT_REVISION == 0
                && [LINK, ATTACHMENT].into_iter().any(|kind| {
                    let start = base + kind;
                    (start..=start + end as u64).contains(&id)
                })
    };
    !snapshot.nodes.iter().any(|node| overlaps(node.id))
}

fn color([red, green, blue, alpha]: [u8; 4]) -> Color {
    Color {
        red,
        green,
        blue,
        alpha,
    }
}

fn make_run(run: &SemanticTextRun) -> Node {
    let mut node = Node::new(Role::TextRun);
    node.set_value(run.value.clone());
    node.set_character_lengths(run.character_lengths.clone());
    node.set_word_starts(run.word_starts.clone());
    node.set_font_family(run.font_family.clone());
    node.set_font_size(run.font_size);
    node.set_font_weight(f32::from(run.font_weight));
    let foreground = color(run.foreground);
    node.set_foreground_color(foreground);
    if let Some(background) = run.background {
        node.set_background_color(color(background));
    }
    if run.italic {
        node.set_italic();
    }
    let decoration = TextDecoration {
        style: TextDecorationStyle::Solid,
        color: foreground,
    };
    if run.underline {
        node.set_underline(decoration);
    }
    if run.strikethrough {
        node.set_strikethrough(decoration);
    }
    node
}

#[derive(Clone, Copy)]
pub(super) struct ProjectedRun<'a> {
    run: &'a SemanticTextRun,
    offset_y: f32,
}

impl std::ops::Deref for ProjectedRun<'_> {
    type Target = SemanticTextRun;

    fn deref(&self) -> &SemanticTextRun {
        self.run
    }
}

pub(super) fn projected_runs(text: &SemanticText) -> Vec<ProjectedRun<'_>> {
    let mut runs = Vec::with_capacity(text.runs.len());
    let logical_run = |run| ProjectedRun { run, offset_y: 0. };
    let mut position = 0;
    for layout in &text.visible {
        if layout.replaces.start < position
            || layout.replaces.start > layout.replaces.end
            || layout.replaces.end > text.runs.len()
        {
            continue;
        }
        runs.extend(
            text.runs[position..layout.replaces.start]
                .iter()
                .map(logical_run),
        );
        runs.extend(layout.runs.iter().map(|run| ProjectedRun {
            run,
            offset_y: layout.offset_y,
        }));
        position = layout.replaces.end;
    }
    runs.extend(text.runs[position..].iter().map(logical_run));
    runs
}

fn neighbors(runs: &[ProjectedRun<'_>], index: usize) -> (Option<usize>, Option<usize>) {
    let previous = index
        .checked_sub(1)
        .and_then(|previous| (!runs[previous].ends_line).then_some(runs[previous].start));
    let next = runs
        .get(index + 1)
        .filter(|_| !runs[index].ends_line)
        .map(|next| next.start);
    (previous, next)
}

fn positioned_run(
    text: &SemanticText,
    runs: &[ProjectedRun<'_>],
    index: usize,
    scale: f64,
    offset: [f64; 2],
) -> (NodeId, Node) {
    let run = runs[index];
    let mut node = make_run(run.run);
    if let Some(geometry) = &run.geometry
        && geometry.positions.len() == run.character_lengths.len()
        && geometry.widths.len() == run.character_lengths.len()
    {
        let zoom = f64::from(text.scale);
        node.set_bounds(native_bounds(
            text,
            geometry.bounds,
            run.offset_y,
            scale,
            offset,
        ));
        node.set_text_direction(if geometry.right_to_left {
            TextDirection::RightToLeft
        } else {
            TextDirection::LeftToRight
        });
        node.set_character_positions(
            geometry
                .positions
                .iter()
                .map(|position| position * (scale * zoom) as f32)
                .collect::<Vec<_>>(),
        );
        node.set_character_widths(
            geometry
                .widths
                .iter()
                .map(|width| width * (scale * zoom) as f32)
                .collect::<Vec<_>>(),
        );
    }
    let (previous, next) = neighbors(runs, index);
    if let Some(start) = previous {
        node.set_previous_on_line(run_id(text, start));
    }
    if let Some(start) = next {
        node.set_next_on_line(run_id(text, start));
    }
    (run_id(text, run.start), node)
}

pub(super) fn append_runs(
    nodes: &mut Vec<(NodeId, Node)>,
    text: &SemanticText,
    runs: &[ProjectedRun<'_>],
    scale: f64,
    offset: [f64; 2],
    disabled: bool,
) {
    nodes.extend((0..runs.len()).map(|index| positioned_run(text, runs, index, scale, offset)));
    nodes.extend(inline_objects(text, runs, scale, offset, disabled));
}

/// Populate an input's projected text and send only the runs the consumer needs.
pub(super) fn attach_input_runs(
    parent: &mut Node,
    nodes: &mut Vec<(NodeId, Node)>,
    text: &SemanticText,
    old: Option<&SemanticText>,
    scale: f64,
    offset: [f64; 2],
) {
    let runs = projected_runs(text);
    attach(parent, text, &runs);
    let disabled = parent.is_disabled();
    if let Some(old) = old.filter(|old| {
        old.revision == text.revision && std::sync::Arc::ptr_eq(&old.runs, &text.runs)
    }) {
        if old.visible != text.visible || old.origin != text.origin || old.scale != text.scale {
            nodes.extend(changed_runs(old, text, &runs, scale, offset, [disabled; 2]));
        }
    } else {
        append_runs(nodes, text, &runs, scale, offset, disabled);
    }
}

pub(super) fn changed_runs(
    old: &SemanticText,
    text: &SemanticText,
    runs: &[ProjectedRun<'_>],
    scale: f64,
    offset: [f64; 2],
    disabled: [bool; 2],
) -> Vec<(NodeId, Node)> {
    let previous = projected_runs(old);
    let mut at = 0;
    let mut changed: Vec<_> = runs
        .iter()
        .enumerate()
        .filter_map(|(index, run)| {
            while previous.get(at).is_some_and(|old| old.start < run.start) {
                at += 1;
            }
            if let Some(old_run) = previous.get(at)
                && (std::ptr::eq(old_run.run, run.run) || old_run.run == run.run)
                && neighbors(&previous, at) == neighbors(runs, index)
                && (run.geometry.is_none()
                    || old_run.offset_y == run.offset_y
                        && old.origin == text.origin
                        && old.scale == text.scale)
            {
                return None;
            }
            Some(positioned_run(text, runs, index, scale, offset))
        })
        .collect();
    let old_objects: std::collections::HashMap<_, _> =
        inline_objects(old, &previous, scale, offset, disabled[0])
            .into_iter()
            .collect();
    changed.extend(
        inline_objects(text, runs, scale, offset, disabled[1])
            .into_iter()
            .filter(|(id, node)| old_objects.get(id) != Some(node)),
    );
    changed
}

pub(super) fn attach(parent: &mut Node, text: &SemanticText, runs: &[ProjectedRun<'_>]) {
    if runs.is_empty() {
        return;
    }
    let children = parent
        .children()
        .iter()
        .copied()
        .chain(runs.iter().map(|run| inline_parent(text, run)));
    let mut children: Vec<_> = children.collect();
    children.dedup();
    parent.set_children(children);
    if !parent.is_disabled() {
        parent.add_action(Action::SetTextSelection);
        parent.set_text_selection(TextSelection {
            anchor: position_at(text, runs, text.selection[0]),
            focus: position_at(text, runs, text.selection[1]),
        });
    }
}

fn position_at(text: &SemanticText, runs: &[ProjectedRun<'_>], offset: usize) -> TextPosition {
    let index = runs
        .partition_point(|run| run.start <= offset)
        .saturating_sub(1);
    let run = runs[index];
    let mut relative = 0;
    let mut character_index = 0;
    let mut byte = 0;
    for &length in &run.character_lengths {
        let end = byte + usize::from(length);
        let Some(character) = run.value.get(byte..end) else {
            break;
        };
        relative += character.chars().count();
        if run.start + relative > offset {
            break;
        }
        byte = end;
        character_index += 1;
    }
    TextPosition {
        node: run_id(text, run.start),
        character_index,
    }
}

fn offset_at(
    text: &SemanticText,
    runs: &[ProjectedRun<'_>],
    position: TextPosition,
) -> Option<usize> {
    let start = usize::try_from(position.node.0.checked_sub(first_run(text))?).ok()?;
    let index = runs.binary_search_by_key(&start, |run| run.start).ok()?;
    let run = runs[index];
    let byte = run
        .character_lengths
        .get(..position.character_index)?
        .iter()
        .map(|&length| usize::from(length))
        .sum();
    Some(run.start + run.value.get(..byte)?.chars().count())
}

pub(super) fn selection_action(
    snapshot: &SemanticSnapshot,
    target: u64,
    selection: TextSelection,
) -> Option<SemanticAction> {
    let text = input(snapshot, target).or_else(|| {
        hosted(snapshot)
            .filter(|(id, _)| *id == target)
            .map(|(_, text)| text)
    })?;
    if !snapshot
        .exposed_nodes()
        .iter()
        .any(|node| node.id == target && !node.disabled)
    {
        return None;
    }
    let runs = projected_runs(text);
    Some(SemanticAction::SetTextSelection {
        target,
        revision: text.revision,
        selection: [
            offset_at(text, &runs, selection.anchor)?,
            offset_at(text, &runs, selection.focus)?,
        ],
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn geometry_uses_slot_origin_zoom_and_scale_and_retires_scrolled_bounds() {
        use plico_renderer::platform::accessibility::{SemanticTextGeometry, SemanticTextLayout};
        let logical = SemanticTextRun {
            start: 0,
            value: "abc".into(),
            character_lengths: vec![1, 1, 1],
            word_starts: vec![0],
            font_family: "sans-serif".into(),
            font_size: 13.,
            font_weight: 400,
            italic: false,
            underline: false,
            strikethrough: false,
            foreground: [255; 4],
            background: None,
            ends_line: true,
            geometry: None,
            link: None,
            attachment: None,
        };
        let offscreen = SemanticText {
            revision: 1,
            selection: [0, 0],
            origin: [10., 20.],
            scale: 1.5,
            custom_links: false,
            runs: vec![logical.clone()].into(),
            visible: Vec::new(),
        };
        let mut visible = offscreen.clone();
        let mut positioned = logical;
        positioned.geometry = Some(SemanticTextGeometry {
            bounds: [3., 4., 23., 19.],
            positions: vec![0., 6., 14.],
            widths: vec![6., 8., 6.],
            right_to_left: false,
        });
        visible.visible.push(SemanticTextLayout {
            replaces: 0..1,
            runs: vec![positioned].into(),
            offset_y: 0.,
        });
        let runs = projected_runs(&visible);
        let changed = changed_runs(&offscreen, &visible, &runs, 2., [1., 2.], [false; 2]);
        assert_eq!(changed.len(), 1);
        let node = &changed[0].1;
        assert_eq!(node.bounds(), Some(Rect::new(31., 56., 91., 101.)));
        assert_eq!(node.character_positions(), Some(&[0., 18., 42.][..]));
        assert_eq!(node.character_widths(), Some(&[18., 24., 18.][..]));
        let mut translated = visible.clone();
        translated.visible[0].offset_y = 3.;
        let moved = changed_runs(
            &visible,
            &translated,
            &projected_runs(&translated),
            2.,
            [1., 2.],
            [false; 2],
        );
        assert_eq!(moved.len(), 1);
        assert_eq!(moved[0].0, changed[0].0);
        assert_eq!(moved[0].1.bounds(), Some(Rect::new(31., 65., 91., 110.)));
        let retired = changed_runs(
            &visible,
            &offscreen,
            &projected_runs(&offscreen),
            2.,
            [1., 2.],
            [false; 2],
        );
        assert_eq!(retired.len(), 1);
        assert_eq!(retired[0].0, changed[0].0);
        assert!(retired[0].1.bounds().is_none());
    }

    #[test]
    fn range_positions_reject_older_native_nodes_and_preserve_selection_direction() {
        use plico_renderer::platform::accessibility::SemanticTextLink;
        let run = SemanticTextRun {
            start: 0,
            value: "A😀e\u{301}".into(),
            character_lengths: vec![1, 4, 3],
            word_starts: vec![0, 2],
            font_family: "sans-serif".into(),
            font_size: 13.,
            font_weight: 700,
            italic: false,
            underline: true,
            strikethrough: false,
            foreground: [255; 4],
            background: None,
            ends_line: true,
            geometry: None,
            link: Some(std::sync::Arc::new(SemanticTextLink {
                start: 0,
                label: "A😀e\u{301}".into(),
                url: "https://example.com".into(),
            })),
            attachment: None,
        };
        let mut text = SemanticText {
            revision: 7,
            selection: [4, 1],
            runs: vec![run].into(),
            origin: [0.; 2],
            scale: 1.,
            custom_links: false,
            visible: Vec::new(),
        };
        let mut parent = Node::new(Role::MultilineTextInput);
        attach(&mut parent, &text, &projected_runs(&text));
        let range = *parent.text_selection().unwrap();
        assert_eq!(range.anchor.character_index, 3);
        assert_eq!(range.focus.character_index, 1);
        assert_eq!(
            offset_at(&text, &projected_runs(&text), range.anchor),
            Some(4)
        );
        assert_eq!(
            offset_at(&text, &projected_runs(&text), range.focus),
            Some(1)
        );
        let root = NodeId(42);
        let link = object_id(&text, LINK, 0);
        assert_eq!(parent.children(), &[link]);
        let mut nodes = vec![(root, parent)];
        append_runs(
            &mut nodes,
            &text,
            &projected_runs(&text),
            1.,
            [0.; 2],
            false,
        );
        let consumer = accesskit_consumer::Tree::new(
            accesskit::TreeUpdate {
                nodes,
                tree: Some(accesskit::Tree::new(root)),
                tree_id: accesskit::TreeId::ROOT,
                focus: root,
            },
            true,
        );
        let root = consumer.state().root();
        assert_eq!(root.document_range().text(), "A😀e\u{301}");
        assert_eq!(root.text_selection().unwrap().text(), "😀e\u{301}");
        let link = root.children().next().unwrap();
        assert_eq!(link.role(), Role::Link);
        assert!(link.data().supports_action(Action::Click));
        text.revision += 1;
        assert!(offset_at(&text, &projected_runs(&text), range.anchor).is_none());
    }
}
