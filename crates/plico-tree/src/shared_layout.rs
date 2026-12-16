//! Taffy computes directly over retained widget identities. Custom layout widgets
//! delimit constraint domains and are measured through the normal Widget API.

use std::cell::OnceCell;
use taffy::{
    AvailableSpace, Cache, CacheTree, Display, Layout, LayoutContainingBlock,
    LayoutFlexboxContainer, LayoutGridContainer, LayoutInput, LayoutOutput, LayoutPartialTree,
    RoundTree, RunMode, Style, TraversePartialTree, TraverseTree, compute_cached_layout,
    compute_flexbox_layout, compute_grid_layout, compute_hidden_layout, compute_oof_layout,
    compute_root_layout, round_layout,
};

use crate::{BoxConstraints, DirtyFlags, LayoutCx, NodeId, Point, Size};

// Rounding and placement only need these flags. Avoid materializing a
// complete Taffy style again after measurement (including grid tracks).
#[derive(Clone, Copy, PartialEq)]
enum Flow {
    Hidden,
    Normal,
    Independent,
    Positioned,
}

impl From<&Style> for Flow {
    fn from(style: &Style) -> Self {
        if style.display == Display::None {
            Self::Hidden
        } else if style.position.is_out_of_flow() {
            Self::Positioned
        } else {
            Self::Normal
        }
    }
}

// Only widgets participating in a Taffy constraint domain need this storage.
// Style lookup often precedes measurement and only has shared access to the pod.
#[derive(Default)]
pub(crate) struct LayoutSlot(OnceCell<Box<LayoutData>>);

#[derive(Default)]
struct LayoutData {
    state: NodeLayout,
    style: OnceCell<Style>,
}

// Keep a bounded amount of scratch storage for short-lived rows. A slot
// returns with no style, layout results, child IDs or heap-backed grid data.
#[derive(Default)]
pub(crate) struct LayoutPool(Vec<LayoutSlot>);

impl LayoutPool {
    const LIMIT: usize = 128;

    pub(crate) fn acquire(&mut self) -> LayoutSlot {
        self.0.pop().unwrap_or_default()
    }

    pub(crate) fn release(&mut self, mut slot: LayoutSlot) {
        if self.0.len() < Self::LIMIT
            && let Some(data) = slot.0.get_mut()
        {
            **data = LayoutData::default();
            self.0.push(slot);
        }
    }
}

impl LayoutSlot {
    pub(crate) fn get(&self) -> Option<&NodeLayout> {
        self.0.get().map(|data| &data.state)
    }

    pub(crate) fn get_mut(&mut self) -> Option<&mut NodeLayout> {
        self.0.get_mut().map(|data| &mut data.state)
    }

    fn state_mut(&mut self) -> &mut NodeLayout {
        self.0.get_or_init(Box::default);
        &mut self.0.get_mut().unwrap().state
    }

    fn style(&self, init: impl FnOnce() -> Style) -> &Style {
        self.0.get_or_init(Box::default).style.get_or_init(init)
    }

    pub(crate) fn invalidate(&mut self) {
        if let Some(data) = self.0.get_mut() {
            data.style.take();
            data.state.invalidate();
        }
    }
}

struct PlacementAnchor {
    raw: Point,
    placed: Point,
    padding: taffy::Rect<f32>,
}

pub(crate) struct NodeLayout {
    flow: Option<Flow>,
    cache: Cache,
    unrounded: Layout,
    // The first resolved placement is the glyph sampling origin across layout ticks.
    placement_anchor: Option<PlacementAnchor>,
    rounded: Layout,
    hoisted: Vec<taffy::NodeId>,
    applied_baselines: Option<[Option<f32>; 2]>,
    grid: taffy::DetailedLayoutInfo<String>,
}

impl Default for NodeLayout {
    fn default() -> Self {
        Self {
            flow: None,
            cache: Cache::new(),
            unrounded: Layout::new(),
            placement_anchor: None,
            rounded: Layout::new(),
            hoisted: Vec::new(),
            applied_baselines: None,
            grid: taffy::DetailedLayoutInfo::None,
        }
    }
}

impl NodeLayout {
    // Normalize only the cache key. Taffy always gets the original input,
    // including the known dimensions and available space on each axis.
    fn cache_key(&self, mut input: LayoutInput) -> LayoutInput {
        if self.flow == Some(Flow::Independent) {
            input.parent_size = taffy::Size::NONE;
        }
        input
    }

    pub(crate) fn invalidate(&mut self) {
        self.flow = None;
        self.cache.clear();
        self.hoisted.clear();
    }

    pub(crate) fn clear_applied_baselines(&mut self) {
        self.applied_baselines = None;
    }

    pub(crate) fn baselines(&self) -> Option<[Option<f32>; 2]> {
        self.applied_baselines
    }
}

pub(crate) fn run(
    mut style: Style,
    cx: &mut LayoutCx<'_>,
    constraints: BoxConstraints,
    children: &[NodeId],
) -> (Size, [Option<f32>; 2]) {
    use taffy::util::ResolveOrZero;

    let mut insets = taffy::Size::ZERO;
    if style.box_sizing == taffy::BoxSizing::ContentBox {
        let width = constraints
            .max
            .width
            .is_finite()
            .then_some(constraints.max.width);
        let padding = style.padding.resolve_or_zero(width, |_, _| 0.);
        let border = style.border.resolve_or_zero(width, |_, _| 0.);
        insets.width = padding.horizontal_axis_sum() + border.horizontal_axis_sum();
        insets.height = padding.vertical_axis_sum() + border.vertical_axis_sum();
    }
    if constraints.max.width.is_finite()
        && (constraints.max.width - constraints.min.width).abs() < 0.01
    {
        style.size.width = taffy::Dimension::length((constraints.max.width - insets.width).max(0.));
    }
    if constraints.max.height.is_finite()
        && (constraints.max.height - constraints.min.height).abs() < 0.01
    {
        style.size.height =
            taffy::Dimension::length((constraints.max.height - insets.height).max(0.));
    }

    let available = |value: f32| {
        if value.is_finite() {
            AvailableSpace::Definite(value)
        } else {
            AvailableSpace::MaxContent
        }
    };
    let mut graph = WidgetLayout {
        root: cx.node_id,
        cx,
        style,
        children,
        root_layout: NodeLayout::default(),
    };
    let root = graph.root.raw().into();
    compute_root_layout(
        &mut graph,
        root,
        taffy::Size {
            width: available(constraints.max.width),
            height: available(constraints.max.height),
        },
    );
    let round = !graph.cx.tree.fractional_layout;
    if round {
        round_layout(&mut graph, root);
    }
    let size = graph.result(root, round).size;
    let mut baselines = [None; 2];
    for &child in children {
        graph.place(
            child,
            round,
            &mut baselines,
            graph.root_layout.unrounded.padding,
            graph.root_layout.unrounded.size,
        );
    }
    (
        constraints.constrain(Size::new(size.width, size.height)),
        baselines,
    )
}

struct WidgetLayout<'a, 'tree> {
    cx: &'a mut LayoutCx<'tree>,
    root: NodeId,
    style: Style,
    children: &'a [NodeId],
    // A custom widget can be both a measured item in its parent's layout and
    // the root of its own constraint domain. Its root never replaces the outer
    // layout rectangle or cache on the widget pod.
    root_layout: NodeLayout,
}

fn widget_id(id: taffy::NodeId) -> NodeId {
    NodeId::from_raw(id.into()).expect("Taffy uses retained widget identities")
}

impl WidgetLayout<'_, '_> {
    fn state(&self, id: taffy::NodeId) -> Option<&NodeLayout> {
        let id = widget_id(id);
        if id == self.root {
            Some(&self.root_layout)
        } else {
            self.cx.tree.pod(id).taffy.get()
        }
    }

    fn state_mut(&mut self, id: taffy::NodeId) -> &mut NodeLayout {
        let id = widget_id(id);
        if id == self.root {
            &mut self.root_layout
        } else {
            self.cx.tree.pod_mut(id).taffy.state_mut()
        }
    }

    fn style(&self, id: taffy::NodeId) -> &Style {
        let id = widget_id(id);
        if id == self.root {
            &self.style
        } else {
            self.cx
                .tree
                .pod(id)
                .taffy
                .style(|| self.cx.child_taffy_style(id))
        }
    }

    fn flow(&self, id: taffy::NodeId) -> Flow {
        self.state(id)
            .and_then(|s| s.flow)
            .unwrap_or_else(|| Flow::from(self.style(id)))
    }

    fn classify(&self, id: taffy::NodeId) -> Flow {
        let flow = Flow::from(self.style(id));
        let node = widget_id(id);
        if flow != Flow::Normal || node == self.root {
            return flow;
        }
        // Custom leaves receive only their own constraints. Flex containers
        // additionally resolve percentages against the parent's size.
        if !self.container(node)
            || self
                .cx
                .tree
                .pod(node)
                .widget
                .as_deref()
                .and_then(|widget| widget.as_any().downcast_ref::<crate::widgets::FlexWidget>())
                .is_some_and(|flex| !flex.box_style().uses_parent_size())
        {
            return Flow::Independent;
        }
        flow
    }

    fn container(&self, id: NodeId) -> bool {
        let pod = self.cx.tree.pod(id);
        id == self.root
            || (!pod.children.is_empty()
                && (pod.widget_type == std::any::TypeId::of::<crate::widgets::FlexWidget>()
                    || pod.widget_type == std::any::TypeId::of::<crate::widgets::GridWidget>()))
    }

    fn result(&self, id: taffy::NodeId, round: bool) -> Layout {
        self.state(id).map_or(Layout::new(), |state| {
            if round {
                state.rounded
            } else {
                state.unrounded
            }
        })
    }

    fn place(
        &mut self,
        id: NodeId,
        round: bool,
        baselines: &mut [Option<f32>; 2],
        padding: taffy::Rect<f32>,
        parent_size: taffy::Size<f32>,
    ) {
        let layout_id = id.raw().into();
        let layout = self.result(layout_id, round);
        let size = Size::new(layout.size.width, layout.size.height);
        let constraints = BoxConstraints::tight(size);
        let flow = self.flow(layout_id);
        let state = self.state_mut(layout_id);
        let raw = state.unrounded.location;
        let child_padding = state.unrounded.padding;
        let child_size = state.unrounded.size;
        // Preserve rounded sizes and normal alignment. Only explicit placement
        // changes should carry a fractional displacement into text painting.
        let placed = Point::new(layout.location.x, layout.location.y);
        let raw = Point::new(raw.x, raw.y);
        let anchor = state.placement_anchor.get_or_insert(PlacementAnchor {
            raw,
            placed,
            padding,
        });
        // Padding can move a centered child by half its change, or leave an
        // end-aligned child fixed. Use the displacement resolved by Taffy.
        // A positioned child flush with either edge must share Taffy's rounded
        // edge. The initial snap error belongs to the glyph anchor, not the track.
        let axis = |pos: f32, rest: f32, delta: f32, inset_changed: bool, flush: bool| {
            if flow == Flow::Positioned && flush {
                (pos, pos)
            } else if (flow == Flow::Positioned || inset_changed) && delta != 0. {
                (rest + delta, rest)
            } else {
                (pos, pos)
            }
        };
        let (x, rest_x) = axis(
            placed.x,
            anchor.placed.x,
            raw.x - anchor.raw.x,
            padding.left != anchor.padding.left || padding.right != anchor.padding.right,
            raw.x == 0. || raw.x + child_size.width == parent_size.width,
        );
        let (y, rest_y) = axis(
            placed.y,
            anchor.placed.y,
            raw.y - anchor.raw.y,
            padding.top != anchor.padding.top || padding.bottom != anchor.padding.bottom,
            raw.y == 0. || raw.y + child_size.height == parent_size.height,
        );
        let origin = Point::new(x, y);
        if flow != Flow::Hidden && self.container(id) {
            let mut child_baselines = [None; 2];
            let count = self.child_count(layout_id);
            for index in 0..count {
                let child = widget_id(self.get_child_id(layout_id, index));
                self.place(
                    child,
                    round,
                    &mut child_baselines,
                    child_padding,
                    child_size,
                );
            }
            self.state_mut(layout_id).applied_baselines = Some(child_baselines);
            let pod = self.cx.tree.pod_mut(id);
            if pod.size != size {
                pod.cached_scene = None;
                pod.dirty.insert(DirtyFlags::PAINT);
            }
            pod.size = size;
            pod.last_constraints = Some(constraints);
            pod.dirty.remove(DirtyFlags::LAYOUT);
        } else {
            self.cx.layout_child(id, constraints);
        }
        self.cx
            .tree
            .set_child_placement(id, origin, Point::new(rest_x, rest_y));

        if flow != Flow::Positioned
            && let Some(widget) = self.cx.tree.pod(id).widget.as_deref()
            && !widget.is_overlay()
        {
            let [first, last] = self
                .state(layout_id)
                .and_then(NodeLayout::baselines)
                .unwrap_or_else(|| widget.layout_baselines());
            if let Some(first) = first {
                baselines[0].get_or_insert(first + origin.y);
            }
            if let Some(last) = last.or(first) {
                baselines[1] = Some(last + origin.y);
            }
        }
    }

    fn hide(&mut self, id: taffy::NodeId) -> LayoutOutput {
        let state = self.state_mut(id);
        state.rounded = Layout::new();
        state.hoisted.clear();
        state.applied_baselines = None;
        compute_hidden_layout(self, id)
    }
}

enum Children<'a> {
    Root(std::slice::Iter<'a, NodeId>),
    Retained(std::slice::Iter<'a, (crate::Key, NodeId)>),
}

impl Iterator for Children<'_> {
    type Item = taffy::NodeId;

    fn next(&mut self) -> Option<Self::Item> {
        let child = match self {
            Self::Root(children) => *children.next()?,
            Self::Retained(children) => children.next()?.1,
        };
        Some(child.raw().into())
    }
}

impl TraversePartialTree for WidgetLayout<'_, '_> {
    type ChildIter<'a>
        = Children<'a>
    where
        Self: 'a;

    fn child_ids(&self, id: taffy::NodeId) -> Self::ChildIter<'_> {
        let id = widget_id(id);
        if id == self.root {
            Children::Root(self.children.iter())
        } else if self.container(id) {
            Children::Retained(self.cx.tree.pod(id).children.iter())
        } else {
            Children::Root([].iter())
        }
    }

    fn child_count(&self, id: taffy::NodeId) -> usize {
        let id = widget_id(id);
        if id == self.root {
            self.children.len()
        } else if self.container(id) {
            self.cx.tree.pod(id).children.len()
        } else {
            0
        }
    }

    fn get_child_id(&self, id: taffy::NodeId, index: usize) -> taffy::NodeId {
        let id = widget_id(id);
        let child = if id == self.root {
            self.children[index]
        } else {
            self.cx.tree.pod(id).children[index].1
        };
        child.raw().into()
    }
}

impl TraverseTree for WidgetLayout<'_, '_> {}

impl LayoutPartialTree for WidgetLayout<'_, '_> {
    type CustomIdent = String;
    type CoreContainerStyle<'a>
        = &'a Style
    where
        Self: 'a;

    fn get_core_container_style(&self, id: taffy::NodeId) -> &Style {
        self.style(id)
    }

    fn set_unrounded_layout(&mut self, id: taffy::NodeId, layout: &Layout) {
        self.state_mut(id).unrounded = *layout;
    }

    fn compute_child_layout(&mut self, id: taffy::NodeId, inputs: LayoutInput) -> LayoutOutput {
        if inputs.run_mode == RunMode::PerformHiddenLayout {
            return self.hide(id);
        }
        compute_cached_layout(self, id, inputs, |graph, id, inputs| {
            let display = graph.style(id).display;
            if graph.state(id).is_none_or(|state| state.flow.is_none()) {
                let flow = graph.classify(id);
                graph.state_mut(id).flow = Some(flow);
            }
            let mut output = match (display, graph.child_count(id) > 0) {
                (Display::None, _) => return graph.hide(id),
                (Display::Flex, true) => compute_flexbox_layout(graph, id, inputs),
                (Display::Grid, true) => compute_grid_layout(graph, id, inputs),
                (_, _) if widget_id(id) == graph.root => taffy::compute_leaf_layout(
                    inputs,
                    graph.style(id),
                    |_, _| 0.,
                    |_, _| taffy::Size::ZERO,
                ),
                _ => {
                    let min = |known: Option<f32>| known.unwrap_or(0.);
                    let max = |known: Option<f32>, available| {
                        known.unwrap_or(match available {
                            AvailableSpace::Definite(value) => value,
                            AvailableSpace::MinContent => 0.,
                            AvailableSpace::MaxContent => f32::INFINITY,
                        })
                    };
                    let measured = graph.cx.measure_child_layout(
                        widget_id(id),
                        BoxConstraints {
                            min: Size::new(
                                min(inputs.known_dimensions.width),
                                min(inputs.known_dimensions.height),
                            ),
                            max: Size::new(
                                max(inputs.known_dimensions.width, inputs.available_space.width),
                                max(
                                    inputs.known_dimensions.height,
                                    inputs.available_space.height,
                                ),
                            ),
                        },
                    );
                    return LayoutOutput {
                        baselines: taffy::Baselines {
                            first: measured.baselines[0],
                            last: measured.baselines[1],
                        },
                        ..LayoutOutput::from_outer_size(taffy::Size {
                            width: measured.size.width,
                            height: measured.size.height,
                        })
                    };
                }
            };
            if inputs.run_mode == RunMode::PerformLayout {
                compute_oof_layout(graph, id, &mut output);
            }
            output
        })
    }
}

impl CacheTree for WidgetLayout<'_, '_> {
    fn cache_get(&self, id: taffy::NodeId, inputs: &LayoutInput) -> Option<LayoutOutput> {
        let state = self.state(id)?;
        state.cache.get(&state.cache_key(*inputs))
    }

    fn cache_store(&mut self, id: taffy::NodeId, inputs: &LayoutInput, output: LayoutOutput) {
        let state = self.state_mut(id);
        state.cache.store(&state.cache_key(*inputs), output);
    }

    fn cache_clear(&mut self, id: taffy::NodeId) {
        let id = widget_id(id);
        if id == self.root {
            self.root_layout.cache.clear();
        } else if let Some(state) = self.cx.tree.pod_mut(id).taffy.get_mut() {
            state.cache.clear();
        }
    }
}

impl LayoutFlexboxContainer for WidgetLayout<'_, '_> {
    type FlexboxContainerStyle<'a>
        = &'a Style
    where
        Self: 'a;
    type FlexboxItemStyle<'a>
        = &'a Style
    where
        Self: 'a;

    fn get_flexbox_container_style(&self, id: taffy::NodeId) -> &Style {
        self.style(id)
    }
    fn get_flexbox_child_style(&self, id: taffy::NodeId) -> &Style {
        self.style(id)
    }
}

impl LayoutGridContainer for WidgetLayout<'_, '_> {
    type GridContainerStyle<'a>
        = &'a Style
    where
        Self: 'a;
    type GridItemStyle<'a>
        = &'a Style
    where
        Self: 'a;

    fn get_grid_container_style(&self, id: taffy::NodeId) -> &Style {
        self.style(id)
    }
    fn get_grid_child_style(&self, id: taffy::NodeId) -> &Style {
        self.style(id)
    }

    fn set_detailed_grid_info(&mut self, id: taffy::NodeId, info: taffy::DetailedGridInfo<String>) {
        self.state_mut(id).grid = taffy::DetailedLayoutInfo::Grid(Box::new(info));
    }
}

impl LayoutContainingBlock for WidgetLayout<'_, '_> {
    type OofItemStyle<'a>
        = &'a Style
    where
        Self: 'a;

    fn get_oof_item_style(&self, id: taffy::NodeId) -> &Style {
        self.style(id)
    }

    fn clear_hoisted_children(&mut self, id: taffy::NodeId) {
        self.state_mut(id).hoisted.clear();
    }

    fn add_hoisted_children(&mut self, id: taffy::NodeId, children: &[taffy::NodeId]) {
        self.state_mut(id).hoisted.extend_from_slice(children);
    }

    fn get_detailed_layout_info(&self, id: taffy::NodeId) -> &taffy::DetailedLayoutInfo<String> {
        self.state(id)
            .map_or(&taffy::DetailedLayoutInfo::None, |state| &state.grid)
    }
}

impl RoundTree for WidgetLayout<'_, '_> {
    fn get_unrounded_layout(&self, id: taffy::NodeId) -> Layout {
        self.state(id)
            .map_or(Layout::new(), |state| state.unrounded)
    }

    fn set_final_layout(&mut self, id: taffy::NodeId, layout: &Layout) {
        self.state_mut(id).rounded = *layout;
    }

    fn is_out_of_flow(&self, id: taffy::NodeId) -> bool {
        self.flow(id) == Flow::Positioned
    }

    fn hoisted_child_count(&self, id: taffy::NodeId) -> usize {
        self.state(id).map_or(0, |state| state.hoisted.len())
    }

    fn get_hoisted_child_id(&self, id: taffy::NodeId, index: usize) -> taffy::NodeId {
        self.state(id).expect("hoisted child state").hoisted[index]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn recycled_layout_keeps_storage_but_forgets_the_previous_node() {
        let mut pool = LayoutPool::default();
        let mut slot = pool.acquire();
        slot.style(|| Style {
            display: Display::None,
            ..Style::DEFAULT
        });
        let state = slot.state_mut();
        state.flow = Some(Flow::Hidden);
        state.rounded.size.width = 123.;
        state.unrounded.size.height = 45.;
        state.applied_baselines = Some([Some(12.), None]);
        state.hoisted.push(taffy::NodeId::from(7_u64));
        let address = std::ptr::from_ref(state);
        pool.release(slot);

        let slot = pool.acquire();
        let state = slot.get().unwrap();
        assert_eq!(address, std::ptr::from_ref(state));
        assert!(state.flow.is_none());
        assert_eq!(state.rounded, Layout::new());
        assert_eq!(state.unrounded, Layout::new());
        assert!(state.applied_baselines.is_none());
        assert!(state.hoisted.is_empty());
        assert_eq!(slot.style(Style::default).display, Display::Flex);
    }

    #[test]
    fn layout_pool_skips_unused_slots_and_bounds_retained_storage() {
        let mut pool = LayoutPool::default();
        pool.release(LayoutSlot::default());
        assert!(pool.0.is_empty());
        for _ in 0..=LayoutPool::LIMIT {
            let mut slot = LayoutSlot::default();
            slot.state_mut();
            pool.release(slot);
        }
        assert_eq!(pool.0.len(), LayoutPool::LIMIT);
    }
}
