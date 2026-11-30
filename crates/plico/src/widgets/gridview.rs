//! Virtual grid following MyGO ui/gridview.go at
//! 74c3f26d8725e839a611e7ce0ef38388a906db20 (third_party/mygo-LICENSE).
use super::collection::{DraggedItems, PrefixSearch};
use crate::{CollectionEvent, Key, Layout, VisibleRegion, WidgetRole, prelude::*};
use std::{borrow::Cow, collections::HashSet, ops::Range, time::Duration};

/// A vertically virtualized grid. Only the cells near the viewport are built.
pub fn grid_view<'u, 'e>(
    cx: &'u mut UiContext<'e>,
    count: usize,
    min_width: f32,
    cell_height: f32,
) -> GridView<'u, 'e, 'static> {
    assert!(min_width.is_finite() && min_width > 0.);
    assert!(cell_height.is_finite() && cell_height > 0.);
    let gap = f32::from(cx.theme().metrics.space(2));
    let direction = cx.inherited.layout.direction;
    GridView {
        layout: column(cx)
            .width_percent(100.)
            .min_width(0.)
            .semantic_role(WidgetRole::List),
        count,
        min_width,
        cell_height,
        viewport: 240.,
        fill: false,
        direction,
        gap,
        selection: None,
        reveal: None,
        reorder: false,
    }
}

struct Selection<'a> {
    cursor: &'a mut Option<usize>,
    chosen: Option<&'a mut HashSet<Key>>,
}

#[derive(Clone, Default, PartialEq)]
struct State {
    columns: usize,
    stride: f32,
    pivot: Option<usize>,
    search: PrefixSearch,
    drag: Option<Drag>,
}

#[must_use = "call cells or cells_labeled to declare the grid"]
pub struct GridView<'u, 'e, 's> {
    layout: Layout<'u, 'e>,
    count: usize,
    min_width: f32,
    cell_height: f32,
    viewport: f32,
    fill: bool,
    direction: Direction,
    gap: f32,
    selection: Option<Selection<'s>>,
    reveal: Option<usize>,
    reorder: bool,
}

impl ImplicitKey for GridView<'_, '_, '_> {
    fn key_of(&self) -> Key {
        self.layout.key_of()
    }

    fn set_key(mut self, key: Key) -> Self {
        self.layout = self.layout.set_key(key);
        self
    }
}

impl<'u, 'e> GridView<'u, 'e, 'static> {
    pub fn select<'s>(self, cursor: &'s mut Option<usize>) -> GridView<'u, 'e, 's> {
        self.with_selection(Selection {
            cursor,
            chosen: None,
        })
    }

    pub fn multi_select<'s>(
        self,
        cursor: &'s mut Option<usize>,
        chosen: &'s mut HashSet<Key>,
    ) -> GridView<'u, 'e, 's> {
        self.with_selection(Selection {
            cursor,
            chosen: Some(chosen),
        })
    }

    fn with_selection<'s>(self, selection: Selection<'s>) -> GridView<'u, 'e, 's> {
        GridView {
            layout: self.layout,
            count: self.count,
            min_width: self.min_width,
            cell_height: self.cell_height,
            viewport: self.viewport,
            fill: self.fill,
            direction: self.direction,
            gap: self.gap,
            selection: Some(selection),
            reveal: self.reveal,
            reorder: self.reorder,
        }
    }
}

impl GridView<'_, '_, '_> {
    pub fn height(mut self, viewport: f32) -> Self {
        assert!(viewport.is_finite() && viewport > 0.);
        self.viewport = viewport;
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

    pub fn direction(mut self, direction: Direction) -> Self {
        self.layout = self.layout.direction(direction);
        self.direction = direction;
        self
    }

    pub fn gap(mut self, gap: f32) -> Self {
        assert!(gap.is_finite() && gap >= 0.);
        self.gap = gap;
        self
    }

    pub fn aria_label(mut self, label: &str) -> Self {
        self.layout = self.layout.aria_label(label);
        self
    }

    /// Request that this item be scrolled into view with minimal movement.
    pub fn reveal(mut self, item: Option<usize>) -> Self {
        self.reveal = item;
        self
    }

    /// Report a drop in `GridViewResponse::reordered` so the application
    /// can move its data. A drag of a selected tile moves the entire selection.
    pub fn reorderable(mut self, enabled: bool) -> Self {
        self.reorder = enabled;
        self
    }

    pub fn cells<K: Into<Key>>(
        self,
        key: impl Fn(usize) -> K,
        build: impl FnMut(&mut UiContext<'_>, usize),
    ) -> GridViewResponse {
        self.show(
            |index| key(index).into(),
            None::<fn(usize) -> Cow<'static, str>>,
            build,
        )
    }

    /// Labels name the items for assistive technology and enable prefix search.
    pub fn cells_labeled<'label, K: Into<Key>, L: Into<Cow<'label, str>>>(
        self,
        key: impl Fn(usize) -> K,
        label: impl Fn(usize) -> L,
        build: impl FnMut(&mut UiContext<'_>, usize),
    ) -> GridViewResponse {
        self.show(
            |index| key(index).into(),
            Some(|index| label(index).into()),
            build,
        )
    }

    fn show<'label>(
        self,
        key: impl Fn(usize) -> Key,
        label: Option<impl Fn(usize) -> Cow<'label, str>>,
        mut build: impl FnMut(&mut UiContext<'_>, usize),
    ) -> GridViewResponse {
        let Self {
            layout,
            count,
            min_width,
            cell_height,
            viewport,
            fill,
            direction,
            gap,
            mut selection,
            reveal,
            reorder,
        } = self;
        let layout = layout.collection(
            selection.is_some(),
            selection.is_some() && label.is_some(),
            selection.as_ref().is_some_and(|mode| mode.chosen.is_some()),
            reorder,
        );
        let stride = cell_height + gap;
        assert!((count as f64 * f64::from(stride)) <= f64::from(f32::MAX));
        layout
            .height(if fill { 0. } else { viewport })
            .grow(if fill { 1. } else { 0. })
            .shrink(0.)
            .scroll_y(true)
            .clip(true)
            .children(|cx| {
                let width = cx
                    .layout_size()
                    .map_or(cx.viewport_size()[0], |size| size[0]);
                let columns = (((width + gap) / (min_width + gap)).floor() as usize).max(1);
                let cell_width = ((width - gap * (columns - 1) as f32) / columns as f32).max(0.);
                let rows = count.div_ceil(columns);
                let [scroll, viewport] = cx.scroll_viewport().unwrap_or([0., viewport]);
                let max_scroll = (rows as f32 * stride - viewport).max(0.);
                let state = cx.state(State::default);
                let mut current = state.get();
                let mut offset = scroll.min(max_scroll);
                if current.columns != 0 && (columns != current.columns || stride != current.stride)
                {
                    let top = ((scroll / current.stride).floor() as usize)
                        .saturating_mul(current.columns);
                    offset = ((top / columns) as f32 * stride).min(max_scroll);
                }
                current.columns = columns;
                current.stride = stride;
                let mut response = GridViewResponse {
                    rendered: 0..0,
                    columns,
                    changed: false,
                    submitted: None,
                    reordered: None,
                };
                let geometry = GridGeometry {
                    count,
                    columns,
                    width,
                    cell_width,
                    cell_height,
                    gap,
                    direction,
                };
                let now = cx.time().now;
                if !reorder {
                    current.drag = None;
                }
                let mut reveal = reveal;
                for event in cx.engine.take_collection_events(cx.parent) {
                    match event {
                        CollectionEvent::Rename => {
                            if let Some(index) = selection
                                .as_ref()
                                .and_then(|selection| *selection.cursor)
                                .filter(|&index| index < count)
                            {
                                cx.engine.collection_rename.insert(cx.parent, index);
                                reveal = Some(index);
                            }
                        }
                        CollectionEvent::ReorderStarted(index) if reorder && index < count => {
                            current.drag = Some(Drag::new(index, &key, selection.as_ref(), now));
                        }
                        CollectionEvent::ReorderMoved(position) => {
                            if let Some(drag) = &mut current.drag {
                                drag.position = position;
                            }
                        }
                        CollectionEvent::ReorderFinished(position) => {
                            if let (Some(drag), Some([x, y])) = (current.drag.take(), position) {
                                response.reordered =
                                    drag.finish(&key, count, geometry.target(x, y + offset).before);
                            }
                        }
                        CollectionEvent::ReorderStarted(_) => {}
                        event => {
                            if let Some(selection) = &mut selection {
                                reveal = apply_event(
                                    selection,
                                    &mut current,
                                    event,
                                    Navigation {
                                        count,
                                        direction,
                                        now: cx.time().now,
                                    },
                                    &key,
                                    label.as_ref(),
                                    &mut response,
                                )
                                .or(reveal);
                            }
                        }
                    }
                }
                if let Some(index) = reveal.filter(|&i| i < count) {
                    let top = (index / columns) as f32 * stride;
                    offset = offset
                        .max(top + stride - viewport)
                        .min(top)
                        .clamp(0., max_scroll);
                }
                let marker = current.drag.as_mut().and_then(|drag| {
                    let [x, y] = drag.position?;
                    let elapsed = now.saturating_sub(drag.last_scroll).as_secs_f32().min(0.05);
                    drag.last_scroll = now;
                    let edge = 32.0_f32.min(viewport * 0.5);
                    let speed = ((edge - (viewport - y)).max(0.) - (edge - y).max(0.)) * 30.;
                    if (speed > 0. && offset < max_scroll) || (speed < 0. && offset > 0.) {
                        offset = (offset + speed * elapsed).clamp(0., max_scroll);
                        cx.request_animation_frame();
                    }
                    geometry.target(x, y + offset).marker
                });
                if scroll != offset {
                    cx.scroll_to_y(offset);
                    cx.engine.set_scroll_viewport(cx.parent, offset, viewport);
                }
                let drag = current.drag.clone();
                if reorder {
                    cx.engine.set_collection_drag_count(
                        cx.parent,
                        drag.as_ref().map(|drag| drag.items.count()),
                    );
                }
                state.commit(current);
                let range = VisibleRegion::from_rect([
                    0.,
                    offset,
                    width.max(1.),
                    offset + viewport.max(1.),
                ])
                .rows(rows, stride, 1);
                response.rendered = range.start.saturating_mul(columns)
                    ..range.end.saturating_mul(columns).min(count);
                let focused = cx.is_focused();
                let focus_visible = cx.engine.focus_visible_at(cx.parent);
                let metrics = cx.theme().metrics;
                // Keep the full scroll extent while mounting only the viewport.
                column(cx)
                    .key("grid-extent")
                    .width_percent(100.)
                    .height(rows as f32 * stride)
                    .shrink(0.)
                    .semantic_hidden(true)
                    .end();
                let keep = cx
                    .engine
                    .collection_edits
                    .get(&cx.parent)
                    .and_then(|&(row, _)| {
                        let identity = cx.engine.nodes.get(row)?.identity.key;
                        let index = cx
                            .engine
                            .node(row)?
                            .style
                            .collection_item?
                            .0
                            .saturating_sub(1);
                        if index < count && key(index) == identity {
                            Some(index)
                        } else {
                            (0..count).find(|&index| key(index) == identity)
                        }
                    });
                let visible = response.rendered.clone();
                // Rows describe placement. Business keys belong to the grid
                // so a change of row never replaces a mounted cell.
                cx.keyed("grid-items", |cx| {
                    let mut cell = |cx: &mut UiContext<'_>, index: usize| {
                        let item_key = key(index);
                        let [x, y] = geometry.origin(index);
                        let cursor = selection.as_ref().is_some_and(|s| *s.cursor == Some(index));
                        let chosen = selection.as_ref().map(|s| {
                            s.chosen
                                .as_ref()
                                .map_or(cursor, |keys| keys.contains(&item_key))
                        });
                        let mut cell = column(cx)
                            .key(item_key)
                            .absolute(x, y)
                            .width(cell_width)
                            .height(cell_height)
                            .min_width(0.)
                            .shrink(0.)
                            .clip(true)
                            .radius(f32::from(metrics.radius))
                            .semantic_role(WidgetRole::ListItem)
                            .collection_item(index + 1, count, chosen, cursor, reorder);
                        if drag
                            .as_ref()
                            .is_some_and(|drag| drag.items.source == item_key)
                        {
                            cell = cell.opacity(0.4);
                        }
                        if let Some(label) = &label {
                            cell = cell.aria_label(&label(index));
                        }
                        if chosen == Some(true) {
                            cell = if focused {
                                cell.background(Color::Accent)
                                    .background_alpha(0.2)
                                    .border(2., Color::Accent)
                            } else {
                                cell.background(Color::ControlPressed)
                                    .border(2., Color::Border)
                            };
                        } else if cursor && focus_visible {
                            cell = cell.border(2., Color::Focus);
                        } else {
                            cell = cell.padding(2.);
                            if chosen.is_some() && cell.previous_hovered_within() {
                                cell = cell.background(Color::ControlHover);
                            }
                        }
                        cell.children(|cx| build(cx, index));
                    };
                    if let Some(index) = keep.filter(|&index| index < visible.start) {
                        cell(cx, index);
                    }
                    for index in visible.clone() {
                        cell(cx, index);
                    }
                    if let Some(index) = keep.filter(|&index| index >= visible.end) {
                        cell(cx, index);
                    }
                });
                if let Some([x, y]) = marker {
                    column(cx)
                        .key("grid-insertion-marker")
                        .absolute(x - 1., y + 4.)
                        .width(2.)
                        .height((cell_height - 8.).max(1.))
                        .radius(1.)
                        .background(Color::Accent)
                        .semantic_hidden(true)
                        .end();
                }
                response
            })
            .inner
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GridViewResponse {
    pub rendered: Range<usize>,
    pub columns: usize,
    pub changed: bool,
    pub submitted: Option<usize>,
    /// Drop delivered once on release inside the grid.
    pub reordered: Option<GridReorder>,
}

/// Source indices in display order, and the insertion index before removal.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GridReorder {
    pub items: Vec<usize>,
    /// Insert before this index in the original collection. `count` appends.
    pub before: usize,
}

#[derive(Clone, PartialEq)]
struct Drag {
    items: DraggedItems,
    position: Option<[f32; 2]>,
    last_scroll: Duration,
}

impl Drag {
    fn new(
        index: usize,
        key: &impl Fn(usize) -> Key,
        selection: Option<&Selection<'_>>,
        now: Duration,
    ) -> Self {
        Self {
            items: DraggedItems::new(
                index,
                key(index),
                selection.and_then(|mode| mode.chosen.as_deref()),
            ),
            position: None,
            last_scroll: now,
        }
    }

    fn finish(
        self,
        key: &impl Fn(usize) -> Key,
        count: usize,
        before: usize,
    ) -> Option<GridReorder> {
        let items = self.items.finish(count, before, |index| Some(key(index)))?;
        Some(GridReorder { items, before })
    }
}

struct GridGeometry {
    count: usize,
    columns: usize,
    width: f32,
    cell_width: f32,
    cell_height: f32,
    gap: f32,
    direction: Direction,
}

struct DropTarget {
    before: usize,
    marker: Option<[f32; 2]>,
}

impl GridGeometry {
    fn origin(&self, index: usize) -> [f32; 2] {
        let x = (index % self.columns) as f32 * (self.cell_width + self.gap);
        let x = if self.direction == Direction::Rtl {
            (self.width - self.cell_width - x).max(0.)
        } else {
            x
        };
        let y = (index / self.columns) as f32 * (self.cell_height + self.gap) + self.gap * 0.5;
        [x, y]
    }

    fn target(&self, x: f32, y: f32) -> DropTarget {
        let stride = self.cell_height + self.gap;
        let row = (y / stride).floor() as usize;
        let first = row.saturating_mul(self.columns);
        let inset_y = self.gap * 0.5;
        let within = y - row as f32 * stride;
        let rtl = self.direction == Direction::Rtl;
        let logical_x = if rtl { self.width - x } else { x };
        let pitch = (self.cell_width + self.gap).max(f32::EPSILON);
        let (index, after) =
            if first < self.count && within >= inset_y && within < inset_y + self.cell_height {
                let occupied = (self.count - first).min(self.columns);
                let column = (((logical_x - self.cell_width * 0.5) / pitch).round() as usize)
                    .min(occupied - 1);
                (
                    first + column,
                    logical_x >= column as f32 * pitch + self.cell_width * 0.5,
                )
            } else if let Some(last) = self.count.checked_sub(1) {
                (last, true)
            } else {
                return DropTarget {
                    before: 0,
                    marker: None,
                };
            };
        let column = index % self.columns;
        let logical_edge = column as f32 * pitch
            + if after {
                self.cell_width + self.gap * 0.5
            } else {
                -self.gap * 0.5
            };
        let marker_x = if rtl {
            self.width - logical_edge
        } else {
            logical_edge
        };
        DropTarget {
            before: index + usize::from(after),
            marker: Some([
                marker_x.clamp(1., self.width.max(2.) - 1.),
                self.origin(index)[1],
            ]),
        }
    }
}

struct Navigation {
    count: usize,
    direction: Direction,
    now: Duration,
}

fn apply_event<'label>(
    selection: &mut Selection<'_>,
    state: &mut State,
    event: CollectionEvent,
    navigation: Navigation,
    key: &impl Fn(usize) -> Key,
    label: Option<&impl Fn(usize) -> Cow<'label, str>>,
    response: &mut GridViewResponse,
) -> Option<usize> {
    let Navigation {
        count,
        direction,
        now,
    } = navigation;
    if count == 0 {
        return None;
    }
    let at = (*selection.cursor).filter(|&i| i < count);
    let (target, extend, toggle) = match event {
        CollectionEvent::Activate {
            index,
            modifiers,
            submitted,
        } if index < count => {
            if submitted {
                response.submitted = Some(index);
            }
            (index, modifiers.shift(), modifiers.primary_shortcut())
        }
        CollectionEvent::Activate { .. } | CollectionEvent::SetNumericValue(_) => return None,
        CollectionEvent::Rename
        | CollectionEvent::RenameClick { .. }
        | CollectionEvent::TableColumn { .. }
        | CollectionEvent::TableCell { .. }
        | CollectionEvent::TableHeaderMenu { .. }
        | CollectionEvent::TableCellMenu { .. }
        | CollectionEvent::Disclosure { .. }
        | CollectionEvent::TreeExpansion(_)
        | CollectionEvent::DragRows(_)
        | CollectionEvent::ReorderStarted(_)
        | CollectionEvent::ReorderMoved(_)
        | CollectionEvent::ReorderFinished(_)
        | CollectionEvent::ReorderRowsFinished(_) => return None,
        CollectionEvent::Key(event) => {
            let target = match event.key.as_str() {
                "Home" => 0,
                "End" => count - 1,
                "Enter" => {
                    response.submitted = at;
                    return None;
                }
                "ArrowLeft" | "ArrowRight" | "ArrowUp" | "ArrowDown" => {
                    let forward = (event.key == "ArrowRight") != (direction == Direction::Rtl);
                    let next = at
                        .map(|i| match event.key.as_str() {
                            "ArrowDown" if i / state.columns < (count - 1) / state.columns => {
                                i.saturating_add(state.columns).min(count - 1)
                            }
                            "ArrowUp" => i.checked_sub(state.columns).unwrap_or(i),
                            "ArrowDown" => i,
                            _ if forward => i.saturating_add(1).min(count - 1),
                            _ => i.saturating_sub(1),
                        })
                        .unwrap_or(0);
                    if Some(next) == at {
                        return None;
                    }
                    next
                }
                _ if event.modifiers.primary_shortcut()
                    && event.key_without_modifiers.eq_ignore_ascii_case("a") =>
                {
                    if let Some(keys) = &mut selection.chosen {
                        let before = keys.len();
                        keys.extend((0..count).map(key));
                        response.changed |= before != keys.len();
                    }
                    return None;
                }
                typed => {
                    let label = label?;
                    state.search.find(typed, now, at, count, |i, prefix| {
                        label(i).to_lowercase().starts_with(prefix)
                    })?
                }
            };
            (
                target,
                event.modifiers.shift() && event.key.starts_with("Arrow"),
                false,
            )
        }
    };
    response.changed |= *selection.cursor != Some(target);
    *selection.cursor = Some(target);
    if let Some(keys) = &mut selection.chosen {
        if extend {
            let pivot = state.pivot.filter(|&i| i < count).or(at).unwrap_or(target);
            state.pivot = Some(pivot);
            let range = pivot.min(target)..=pivot.max(target);
            let new: HashSet<_> = range.map(key).collect();
            response.changed |= **keys != new;
            **keys = new;
            return Some(target);
        }
        let item = key(target);
        if toggle {
            if !keys.remove(&item) {
                keys.insert(item);
            }
            response.changed = true;
        } else if keys.len() != 1 || !keys.contains(&item) {
            keys.clear();
            keys.insert(item);
            response.changed = true;
        }
    }
    state.pivot = Some(target);
    Some(target)
}
