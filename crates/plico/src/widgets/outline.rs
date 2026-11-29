//! Virtual tree based on MyGO ui/outline.go at
//! 74c3f26d8725e839a611e7ce0ef38388a906db20 (third_party/mygo-LICENSE).
mod outline_table;
use super::collection::PrefixSearch;
use crate::{CollectionEvent, Key, Layout, VisibleRegion, prelude::*};
pub use outline_table::{OutlineTable, OutlineTableResponse, OutlineTableState, outline_table};
use std::{
    borrow::Cow,
    collections::{HashMap, HashSet},
    hash::Hash,
    ops::Range,
    time::Duration,
};

#[derive(Clone, Debug)]
struct Item<K> {
    key: K,
    depth: usize,
    parent: Option<usize>,
    branch: bool,
}

/// Controlled outline selection and expansion, keyed by item identity.
#[derive(Clone, Debug)]
pub struct OutlineState<K> {
    pub selected: Option<K>,
    pub selection: Option<HashSet<K>>,
    opened: HashSet<K>,
    flattened: Vec<Item<K>>,
    indices: HashMap<K, usize>,
    cached_roots: Vec<K>,
    cached_generation: Option<u64>,
    pivot: Option<K>,
    search: PrefixSearch,
}

impl<K: Eq + Hash> PartialEq for OutlineState<K> {
    fn eq(&self, other: &Self) -> bool {
        self.selected == other.selected
            && self.selection == other.selection
            && self.opened == other.opened
    }
}

fn event_index(event: &mut CollectionEvent) -> Option<&mut usize> {
    match event {
        CollectionEvent::Activate { index, .. } | CollectionEvent::Disclosure { index, .. } => {
            Some(index)
        }
        _ => None,
    }
}

impl<K> Default for OutlineState<K> {
    fn default() -> Self {
        Self {
            selected: None,
            selection: None,
            opened: HashSet::new(),
            flattened: Vec::new(),
            indices: HashMap::new(),
            cached_roots: Vec::new(),
            cached_generation: None,
            pivot: None,
            search: PrefixSearch::default(),
        }
    }
}

impl<K: Clone + Eq + Hash> OutlineState<K> {
    pub fn is_expanded(&self, key: &K) -> bool {
        self.opened.contains(key)
    }

    pub fn set_expanded(&mut self, key: K, expanded: bool) -> bool {
        let modified = if expanded {
            self.opened.insert(key)
        } else {
            self.opened.remove(&key)
        };
        if modified {
            self.cached_generation = None;
        }
        modified
    }

    pub fn row_count(&self) -> usize {
        self.flattened.len()
    }

    pub fn item(&self, index: usize) -> Option<&K> {
        self.flattened.get(index).map(|row| &row.key)
    }

    pub fn depth(&self, index: usize) -> Option<usize> {
        self.flattened.get(index).map(|row| row.depth)
    }

    fn refresh<'a>(
        &mut self,
        roots: &'a [K],
        children: &impl Fn(&K) -> Option<&'a [K]>,
        generation: Option<u64>,
    ) -> bool
    where
        K: 'a,
    {
        if generation.is_some()
            && generation == self.cached_generation
            && roots == self.cached_roots
        {
            return false;
        }
        self.cached_generation = generation;
        if generation.is_some() && roots != self.cached_roots {
            self.cached_roots.clear();
            self.cached_roots.extend_from_slice(roots);
        }
        let mut parents = Vec::new();
        if let Some(mut at) = self
            .selected
            .as_ref()
            .and_then(|key| self.indices.get(key).copied())
        {
            while let Some(parent) = self.flattened[at].parent {
                parents.push(self.flattened[parent].key.clone());
                at = parent;
            }
        }
        self.flattened.clear();
        self.indices.clear();
        let mut levels = vec![(roots.iter(), None)];
        while let Some((items, parent)) = levels.last_mut() {
            let Some(key) = items.next() else {
                levels.pop();
                continue;
            };
            if self.indices.contains_key(key) {
                continue;
            }
            let descendants = children(key);
            let index = self.flattened.len();
            let depth = parent.map_or(0, |p: usize| self.flattened[p].depth + 1);
            self.indices.insert(key.clone(), index);
            self.flattened.push(Item {
                key: key.clone(),
                depth,
                parent: *parent,
                branch: descendants.is_some(),
            });
            if self.opened.contains(key)
                && let Some(items) = descendants
            {
                levels.push((items.iter(), Some(index)));
            }
        }
        if self
            .selected
            .as_ref()
            .is_some_and(|key| !self.indices.contains_key(key))
            && let Some(parent) = parents
                .into_iter()
                .find(|parent| self.indices.contains_key(parent))
        {
            if let Some(selection) = &mut self.selection {
                selection.clear();
                selection.insert(parent.clone());
            }
            self.pivot = Some(parent.clone());
            self.selected = Some(parent);
            return true;
        }
        false
    }

    fn disclose<'a>(
        &mut self,
        index: usize,
        expanded: Option<bool>,
        recursive: bool,
        children: &impl Fn(&K) -> Option<&'a [K]>,
    ) -> bool
    where
        K: 'a,
    {
        let Some(item) = self.flattened.get(index).filter(|item| item.branch) else {
            return false;
        };
        let key = item.key.clone();
        let expanded = expanded.unwrap_or_else(|| !self.opened.contains(&key));
        let mut changed = self.set_expanded(key.clone(), expanded);
        if recursive {
            let mut seen = HashSet::from([key.clone()]);
            let mut stack: Vec<_> = children(&key).into_iter().flatten().collect();
            while let Some(key) = stack.pop() {
                if seen.insert(key.clone())
                    && let Some(items) = children(key)
                {
                    changed |= self.set_expanded(key.clone(), expanded);
                    stack.extend(items);
                }
            }
        }
        changed
    }

    fn select(&mut self, index: usize, modifiers: Modifiers) -> bool {
        let item = self.flattened[index].key.clone();
        let mut changed = self.selected.as_ref() != Some(&item);
        if let Some(keys) = &mut self.selection {
            if modifiers.shift() {
                let pivot = self
                    .pivot
                    .as_ref()
                    .or(self.selected.as_ref())
                    .and_then(|pivot| self.indices.get(pivot).copied())
                    .unwrap_or(index);
                self.pivot = Some(self.flattened[pivot].key.clone());
                let next: HashSet<_> = self.flattened[pivot.min(index)..=pivot.max(index)]
                    .iter()
                    .map(|row| row.key.clone())
                    .collect();
                changed |= next != *keys;
                *keys = next;
            } else if modifiers.primary_shortcut() {
                if !keys.remove(&item) {
                    keys.insert(item.clone());
                }
                changed = true;
            } else if keys.len() != 1 || !keys.contains(&item) {
                keys.clear();
                keys.insert(item.clone());
                changed = true;
            }
        }
        if !modifiers.shift() {
            self.pivot = Some(item.clone());
        }
        self.selected = Some(item);
        changed
    }
}

/// A vertically virtualized hierarchical list.
pub fn outline<'u, 'e>(cx: &'u mut UiContext<'e>) -> Outline<'u, 'e> {
    let metrics = cx.theme().metrics;
    Outline {
        layout: column(cx).width_percent(100.).min_width(0.).outline_root(),
        height: 240.,
        row_height: f32::from(metrics.space(7)),
        indent: f32::from(metrics.space(4)),
        fill: false,
        selectable: true,
        generation: None,
        direction: Direction::Ltr,
        prefix: None,
    }
}

#[must_use = "call rows to declare the outline"]
pub struct Outline<'u, 'e> {
    layout: Layout<'u, 'e>,
    height: f32,
    row_height: f32,
    indent: f32,
    fill: bool,
    selectable: bool,
    generation: Option<u64>,
    direction: Direction,
    prefix: Option<Box<Prefix<'u>>>,
}

type Prefix<'a> = dyn FnMut(&mut UiContext<'_>, OutlineRow) + 'a;

/// Description supplied to a custom outline row prefix.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct OutlineRow {
    pub depth: usize,
    pub branch: bool,
    pub open: bool,
}

impl OutlineRow {
    /// Declare the disclosure hit target and supply its visual content.
    pub fn arrow(
        self,
        cx: &mut UiContext<'_>,
        width: f32,
        height: f32,
        build: impl FnOnce(&mut UiContext<'_>),
    ) {
        if self.branch {
            button_base(cx, "")
                .key("outline-disclosure")
                .collection_disclosure()
                .width(width)
                .height(height)
                .min_width(0.)
                .min_height(0.)
                .shrink(0.)
                .justify(Justify::Center)
                .align(Align::Center)
                .children(build);
        } else {
            column(cx)
                .key("outline-empty-disclosure")
                .width(width)
                .height(height)
                .shrink(0.)
                .children(build);
        }
    }
}

impl ImplicitKey for Outline<'_, '_> {
    fn key_of(&self) -> Key {
        self.layout.key_of()
    }
    fn set_key(mut self, key: Key) -> Self {
        self.layout = self.layout.set_key(key);
        self
    }
}

impl<'u> Outline<'u, '_> {
    /// Replace the default indentation and disclosure visuals.
    pub fn prefix(mut self, build: impl FnMut(&mut UiContext<'_>, OutlineRow) + 'u) -> Self {
        self.prefix = Some(Box::new(build));
        self
    }
    pub fn height(mut self, height: f32) -> Self {
        assert!(height.is_finite() && height > 0.);
        self.height = height;
        self
    }
    pub fn width(mut self, width: impl Into<Length>) -> Self {
        self.layout = self.layout.width(width);
        self
    }
    pub fn fill(mut self) -> Self {
        self.fill = true;
        self
    }
    pub fn row_height(mut self, height: f32) -> Self {
        assert!(height.is_finite() && height > 0.);
        self.row_height = height;
        self
    }
    pub fn indent(mut self, indent: f32) -> Self {
        assert!(indent.is_finite() && indent >= 0.);
        if indent > 0. {
            self.indent = indent;
        }
        self
    }
    pub fn selectable(mut self, enabled: bool) -> Self {
        self.selectable = enabled;
        self
    }
    pub fn direction(mut self, direction: Direction) -> Self {
        self.direction = direction;
        self
    }
    pub fn aria_label(mut self, name: &str) -> Self {
        self.layout = self.layout.aria_label(name);
        self
    }

    /// Cache the flattened rows while this revision and expansion are unchanged.
    /// Increment the revision when the children callback changes its results.
    pub fn generation(mut self, revision: u64) -> Self {
        self.generation = Some(revision);
        self
    }

    pub fn rows<'a, 'label, K, L>(
        self,
        state: &mut OutlineState<K>,
        roots: &'a [K],
        children: impl Fn(&K) -> Option<&'a [K]>,
        key: impl Fn(&K) -> Key,
        label: impl Fn(&K) -> L,
        mut build: impl FnMut(&mut UiContext<'_>, &K),
    ) -> OutlineResponse<K>
    where
        K: Clone + Eq + Hash + 'a,
        L: Into<Cow<'label, str>>,
    {
        let Self {
            layout,
            height,
            row_height,
            indent,
            fill,
            selectable,
            generation,
            direction,
            mut prefix,
        } = self;
        let label = |item: &K| label(item).into();
        layout
            .collection(
                selectable,
                selectable,
                selectable && state.selection.is_some(),
                false,
            )
            .height(if fill { 0. } else { height })
            .grow(if fill { 1. } else { 0. })
            .shrink(0.)
            .scroll_y(true)
            .clip(true)
            .children(|cx| {
                let [scroll, viewport] = cx.scroll_viewport().unwrap_or([0., height]);
                let old_top = (scroll / row_height).floor() as usize;
                let anchor = state.item(old_top).cloned();
                let events: Vec<_> = cx
                    .engine
                    .take_collection_events(cx.parent)
                    .into_iter()
                    .map(|mut event| {
                        let key = event_index(&mut event)
                            .and_then(|&mut index| state.item(index))
                            .cloned();
                        (event, key)
                    })
                    .collect();
                let mut response = OutlineResponse {
                    rendered: 0..0,
                    changed: state.refresh(roots, &children, generation),
                    expansion_changed: false,
                    submitted: None,
                };
                let mut rename = None;
                for (mut event, item) in events {
                    if !selectable && !matches!(event, CollectionEvent::Disclosure { .. }) {
                        continue;
                    }
                    if matches!(event, CollectionEvent::Rename) {
                        rename = state
                            .selected
                            .as_ref()
                            .and_then(|key| state.indices.get(key))
                            .copied();
                        continue;
                    }
                    if let Some(index) = event_index(&mut event) {
                        let Some(new_index) = item.as_ref().and_then(|key| state.indices.get(key))
                        else {
                            continue;
                        };
                        *index = *new_index;
                    }
                    let expanded = handle_event(
                        state,
                        event,
                        &children,
                        &label,
                        direction,
                        cx.time().now,
                        &mut response,
                    );
                    if expanded {
                        response.expansion_changed = true;
                        response.changed |= state.refresh(roots, &children, generation);
                    }
                }
                let count = state.row_count();
                let maximum = (count as f32 * row_height - viewport).max(0.);
                let mut offset = scroll.clamp(0., maximum);
                if let Some(new_top) = anchor
                    .as_ref()
                    .and_then(|key| state.indices.get(key))
                    .copied()
                    && new_top != old_top
                {
                    offset = (offset + (new_top as f32 - old_top as f32) * row_height)
                        .clamp(0., maximum);
                }
                if let Some(index) = rename.or_else(|| {
                    response
                        .changed
                        .then(|| {
                            state
                                .selected
                                .as_ref()
                                .and_then(|key| state.indices.get(key))
                                .copied()
                        })
                        .flatten()
                }) {
                    let top = index as f32 * row_height;
                    offset = offset
                        .max(top + row_height - viewport)
                        .min(top)
                        .clamp(0., maximum);
                }
                if let Some(index) = rename {
                    cx.engine.collection_rename.insert(cx.parent, index);
                }
                if offset != scroll {
                    cx.scroll_to_y(offset);
                    cx.engine.set_scroll_viewport(cx.parent, offset, viewport);
                }
                let range = VisibleRegion::from_rect([0., offset, 1., offset + viewport.max(1.)])
                    .rows(count, row_height, 1);
                let focused = cx.is_focused();
                let metrics = cx.theme().metrics;
                column(cx)
                    .key("outline-before")
                    .height(range.start as f32 * row_height)
                    .shrink(0.)
                    .end();
                let keep = cx
                    .engine
                    .collection_edits
                    .get(&cx.parent)
                    .and_then(|&(row, _)| {
                        let identity = cx.engine.nodes.get(row)?.identity.key;
                        state
                            .flattened
                            .iter()
                            .position(|item| key(&item.key) == identity)
                    });
                cx.keyed("outline-rows", |cx| {
                    let mut row = |cx: &mut UiContext<'_>, index: usize, retained: bool| {
                        let item = &state.flattened[index];
                        let cursor = state.selected.as_ref() == Some(&item.key);
                        let chosen = state
                            .selection
                            .as_ref()
                            .map_or(cursor, |items| items.contains(&item.key));
                        let open = item.branch.then(|| state.is_expanded(&item.key));
                        let mut line = row(cx)
                            .key(key(&item.key))
                            .width_percent(100.)
                            .height(row_height)
                            .flex_direction(FlexDirection::Row)
                            .shrink(0.)
                            .clip(true)
                            .direction(direction)
                            .align(Align::Center)
                            .radius(f32::from(metrics.radius))
                            .outline_item(item.depth, open)
                            .collection_item(
                                index + 1,
                                count,
                                selectable.then_some(chosen),
                                cursor,
                                false,
                            )
                            .aria_label(&label(&item.key));
                        if retained {
                            line = line.absolute(0., index as f32 * row_height);
                        }
                        if prefix.is_none() {
                            line = line.padding_x(metrics.space(2)).gap(metrics.space(1));
                        }
                        if selectable && chosen {
                            line = if focused {
                                line.background(Color::Accent).foreground(Color::OnAccent)
                            } else {
                                line.background(Color::ControlPressed)
                            };
                        } else if selectable && line.previous_hovered_within() {
                            line = line.background(Color::ControlHover);
                        }
                        line.children(|cx| {
                            let details = OutlineRow {
                                depth: item.depth,
                                branch: item.branch,
                                open: open.unwrap_or(false),
                            };
                            if let Some(prefix) = &mut prefix {
                                prefix(cx, details);
                            } else {
                                outline_prefix(
                                    cx,
                                    details,
                                    indent,
                                    row_height,
                                    direction,
                                    if selectable && chosen && focused {
                                        Color::OnAccent
                                    } else {
                                        Color::Muted
                                    },
                                );
                            }
                            build(cx, &item.key);
                        });
                    };
                    for index in range.clone() {
                        row(cx, index, false);
                    }
                    if let Some(index) = keep.filter(|index| !range.contains(index)) {
                        row(cx, index, true);
                    }
                });
                column(cx)
                    .key("outline-after")
                    .height((count - range.end) as f32 * row_height)
                    .shrink(0.)
                    .end();
                response.rendered = range;
                response
            })
            .inner
    }
}

fn outline_prefix(
    cx: &mut UiContext<'_>,
    details: OutlineRow,
    indent: f32,
    height: f32,
    direction: Direction,
    color: Color,
) {
    let indentation = details.depth as f32 * indent;
    if indentation > 0. {
        column(cx)
            .key("outline-indent")
            .width(indentation)
            .height(1.)
            .shrink(0.)
            .end();
    }
    let size = f32::from(cx.theme().metrics.space(4));
    details.arrow(cx, size, height, |cx| {
        if details.branch {
            // MyGO ui/collapsible.go disclosurePath. Bake the rotated points
            // into the path so native renderers receive the same stroke.
            let angle = cx.animate(
                "disclosure-angle",
                if details.open {
                    std::f32::consts::FRAC_PI_2
                } else {
                    0.
                },
                Duration::from_millis(150),
            );
            disclosure_chevron(cx, size, angle, direction, color, true);
        }
    });
}

/// Draw the shared MyGO disclosure path, reserving its slot while hidden.
pub(super) fn disclosure_chevron(
    cx: &mut UiContext<'_>,
    size: f32,
    angle: f32,
    direction: Direction,
    color: Color,
    visible: bool,
) {
    let direction = if direction == Direction::Rtl { -1. } else { 1. };
    let (sin, cos) = (angle * direction).sin_cos();
    let mid = size * 0.5;
    let d = size * 0.125;
    let point = |x: f32, y: f32| {
        let x = x * direction;
        (mid + x * cos - y * sin, mid + x * sin + y * cos)
    };
    let (x0, y0) = point(-d, -2. * d);
    let (x1, y1) = point(d, 0.);
    let (x2, y2) = point(-d, 2. * d);
    svg_source(cx, format!(
                r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {size} {size}"><path d="M{x0:.3} {y0:.3} L{x1:.3} {y1:.3} L{x2:.3} {y2:.3}" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round"/></svg>"#
            )).size(size, size).color(color).opacity(if visible { 1. } else { 0. });
}

enum HorizontalNavigation {
    Disclose { expanded: bool, recursive: bool },
    Select(usize),
}

impl<K: Clone + Eq + Hash> OutlineState<K> {
    fn horizontal_navigation(
        &self,
        index: usize,
        key: &str,
        direction: Direction,
        recursive: bool,
    ) -> Option<HorizontalNavigation> {
        let item = self.flattened.get(index)?;
        let forward = (key == "ArrowRight") != (direction == Direction::Rtl);
        let open = self.is_expanded(&item.key);
        if item.branch && if forward { !open || recursive } else { open } {
            Some(HorizontalNavigation::Disclose {
                expanded: forward,
                recursive,
            })
        } else if forward
            && open
            && self
                .flattened
                .get(index + 1)
                .is_some_and(|row| row.parent == Some(index))
        {
            Some(HorizontalNavigation::Select(index + 1))
        } else if !forward {
            item.parent.map(HorizontalNavigation::Select)
        } else {
            None
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OutlineResponse<K> {
    pub rendered: Range<usize>,
    pub changed: bool,
    pub expansion_changed: bool,
    pub submitted: Option<K>,
}

fn handle_event<'a, 'label, K: Clone + Eq + Hash + 'a>(
    state: &mut OutlineState<K>,
    event: CollectionEvent,
    children: &impl Fn(&K) -> Option<&'a [K]>,
    label: &impl Fn(&K) -> Cow<'label, str>,
    direction: Direction,
    now: Duration,
    response: &mut OutlineResponse<K>,
) -> bool {
    let count = state.row_count();
    if count == 0 {
        return false;
    }
    let at = state
        .selected
        .as_ref()
        .and_then(|item| state.indices.get(item))
        .copied();
    let (target, modifiers, submitted) = match event {
        CollectionEvent::Disclosure {
            index,
            expanded,
            recursive,
        } => return state.disclose(index, expanded, recursive, children),
        CollectionEvent::Activate {
            index,
            modifiers,
            submitted,
        } if index < count => (index, modifiers, submitted),
        CollectionEvent::Key(event) => {
            let mut modifiers = event.modifiers;
            let target = match event.key.as_str() {
                "ArrowLeft" | "ArrowRight" => {
                    let Some(index) = at else { return false };
                    match state.horizontal_navigation(
                        index,
                        &event.key,
                        direction,
                        !modifiers.is_empty(),
                    ) {
                        Some(HorizontalNavigation::Disclose {
                            expanded,
                            recursive,
                        }) => {
                            return state.disclose(index, Some(expanded), recursive, children);
                        }
                        Some(HorizontalNavigation::Select(index)) => {
                            modifiers = Modifiers::empty();
                            index
                        }
                        None => return false,
                    }
                }
                "ArrowUp" => at.map_or(0, |index| index.saturating_sub(1)),
                "ArrowDown" => at.map_or(0, |index| (index + 1).min(count - 1)),
                "Home" => 0,
                "End" => count - 1,
                "Enter" => {
                    response.submitted = at.and_then(|index| state.item(index)).cloned();
                    return false;
                }
                _ if modifiers.primary_shortcut() => {
                    if let Some(keys) = &mut state.selection {
                        let old = keys.len();
                        keys.extend(state.flattened.iter().map(|row| row.key.clone()));
                        response.changed |= old != keys.len();
                    }
                    return false;
                }
                typed => {
                    modifiers = Modifiers::empty();
                    let Some(target) = state.search.find(typed, now, at, count, |index, prefix| {
                        label(&state.flattened[index].key)
                            .to_lowercase()
                            .starts_with(prefix)
                    }) else {
                        return false;
                    };
                    target
                }
            };
            (target, modifiers, false)
        }
        _ => return false,
    };
    response.changed |= state.select(target, modifiers);
    if submitted {
        response.submitted = state.selected.clone();
    }
    false
}
