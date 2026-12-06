//! Overlay scrollbar visibility is presentation state, driven by the host clock.
use crate::Adapter;
use plico::Engine;
use plico_renderer::{
    Point, PointerPhase, UiEvent,
    layout::{PlacedNode, ScrollMetrics},
    scrollbar::{self, ScrollAxis},
};
use std::{
    collections::{BTreeMap, HashMap, HashSet, btree_map::Entry},
    ops::Bound::{Excluded, Unbounded},
    ops::Range,
    time::Duration,
};
use taffy::NodeId;

#[cfg(test)]
mod deadline_tests;
#[cfg(test)]
mod pointer_tests;

pub(super) fn themed_scrollbar(
    theme: plico::Theme,
) -> std::sync::Arc<plico_renderer::style::ScrollbarStyle> {
    let [r, g, b] = [
        (theme.muted >> 16) as u8,
        (theme.muted >> 8) as u8,
        theme.muted as u8,
    ];
    std::sync::Arc::new(plico_renderer::style::ScrollbarStyle {
        thumb_color: peniko::Color::from_rgba8(r, g, b, 150),
        hover_color: peniko::Color::from_rgb8(r, g, b),
        active_color: peniko::Color::from_rgb8(r, g, b),
        ..Default::default()
    })
}

const IDLE: Duration = Duration::from_millis(800);
const FADE: Duration = Duration::from_millis(200);
#[derive(Default)]
pub(super) struct Scrollbars {
    states: HashMap<NodeId, Visibility>,
    fades: BTreeMap<Duration, HashSet<NodeId>>,
    active_pointer: Vec<NodeId>,
    pointer: Option<(f64, f64)>,
    revealed: HashSet<NodeId>,
    pointer_changes: HashSet<NodeId>,
    dirty: bool,
    reduced_motion: bool,
}
struct Visibility {
    offset: [f32; 2],
    range: [f32; 2],
    inside: bool,
    pinned: bool,
    since: Option<Duration>,
    opacity: f32,
}
impl Visibility {
    fn new(offset: [f32; 2], range: [f32; 2]) -> Self {
        Self {
            offset,
            range,
            inside: false,
            pinned: false,
            since: None,
            opacity: 0.,
        }
    }
    fn reveal(&mut self, now: Duration) {
        self.since = Some(now);
    }
    fn fade_at(&self) -> Option<Duration> {
        if self.pinned || self.opacity <= 0. {
            return None;
        }
        self.since?.checked_add(IDLE)
    }
    fn sample(
        &mut self,
        now: Duration,
        offset: [f32; 2],
        range: [f32; 2],
        inside: bool,
        pinned: bool,
        moving: bool,
    ) -> f32 {
        if self.offset != offset
            || self.range != range
            || self.inside != inside
            || self.pinned != pinned
            || moving
            || pinned
        {
            self.reveal(now);
        }
        self.offset = offset;
        self.range = range;
        self.inside = inside;
        self.pinned = pinned;
        self.opacity = self.opacity_at(now);
        self.opacity
    }

    fn opacity_at(&self, now: Duration) -> f32 {
        self.since.map_or(0., |since| {
            let age = now.saturating_sub(since);
            let t = (age.saturating_sub(IDLE).as_secs_f32() / FADE.as_secs_f32()).clamp(0., 1.);
            1. - t * t * (3. - 2. * t)
        })
    }
}

fn update_fades(
    fades: &mut BTreeMap<Duration, HashSet<NodeId>>,
    id: NodeId,
    previous: Option<Duration>,
    next: Option<Duration>,
) {
    if previous == next {
        return;
    }
    if let Some(previous) = previous
        && let Entry::Occupied(mut entry) = fades.entry(previous)
    {
        entry.get_mut().remove(&id);
        if entry.get().is_empty() {
            entry.remove();
        }
    }
    if let Some(next) = next {
        fades.entry(next).or_default().insert(id);
    }
}

impl Scrollbars {
    pub(super) fn set_reduced_motion(&mut self, reduced: bool) {
        self.dirty |= self.reduced_motion != reduced;
        self.reduced_motion = reduced;
    }

    pub(super) fn needs_frame(&self, now: Duration) -> bool {
        self.dirty
            || self.has_pending_samples()
            || self
                .fades
                .first_key_value()
                .is_some_and(|(&deadline, _)| deadline <= now)
    }
    fn has_pending_samples(&self) -> bool {
        !self.revealed.is_empty() || !self.pointer_changes.is_empty()
    }

    pub(super) fn wake_deadline(&self, now: Duration) -> Option<Duration> {
        self.fades
            .range((Excluded(now), Unbounded))
            .next()
            .map(|(&deadline, _)| deadline)
    }
    pub(super) fn event(&mut self, event: &UiEvent) {
        match event {
            UiEvent::Pointer(p) => {
                self.pointer = match p.phase {
                    PointerPhase::Leave | PointerPhase::Cancel => None,
                    _ => Some((p.position.x, p.position.y)),
                }
            }
            UiEvent::Wheel(w) => self.pointer = Some((w.position.x, w.position.y)),
            UiEvent::Focus(false) => self.pointer = None,
            _ => {}
        }
    }
    pub(super) fn reveal(&mut self, id: NodeId, now: Duration) {
        if let Some(state) = self.states.get_mut(&id) {
            let previous = state.fade_at();
            state.reveal(now);
            update_fades(&mut self.fades, id, previous, state.fade_at());
            self.revealed.insert(id);
        }
    }

    pub(super) fn remove(&mut self, id: NodeId) {
        self.revealed.remove(&id);
        self.pointer_changes.remove(&id);
        if let Some(state) = self.states.remove(&id) {
            update_fades(&mut self.fades, id, state.fade_at(), None);
        }
    }

    pub(super) fn retain(&mut self, mut keep: impl FnMut(&NodeId) -> bool) {
        self.states.retain(|id, state| {
            let keep = keep(id);
            if !keep {
                update_fades(&mut self.fades, *id, state.fade_at(), None);
            }
            keep
        });
        self.revealed.retain(|id| self.states.contains_key(id));
        self.pointer_changes
            .retain(|id| self.states.contains_key(id));
    }

    #[cfg(test)]
    pub(super) fn has_state(&self, id: NodeId) -> bool {
        self.states.contains_key(&id)
    }

    fn sample(
        &mut self,
        id: NodeId,
        now: Duration,
        scroll: ScrollMetrics,
        (inside, pinned): (bool, bool),
        moving: bool,
    ) -> f32 {
        let state = self
            .states
            .entry(id)
            .or_insert_with(|| Visibility::new(scroll.offset, scroll.range));
        let previous = state.fade_at();
        if scroll.range.iter().any(|&range| range > 0.5) {
            state.sample(now, scroll.offset, scroll.range, inside, pinned, moving);
            if self.reduced_motion
                && !pinned
                && state.fade_at().is_some_and(|deadline| deadline <= now)
            {
                state.opacity = 0.;
            }
        } else {
            *state = Visibility {
                inside,
                ..Visibility::new(scroll.offset, scroll.range)
            };
        }
        update_fades(&mut self.fades, id, previous, state.fade_at());
        if state.inside || state.pinned {
            self.active_pointer.push(id);
        }
        state.opacity
    }

    fn fade(&mut self, id: NodeId, now: Duration) -> f32 {
        let state = self.states.get_mut(&id).unwrap();
        let previous = state.fade_at();
        state.opacity = if self.reduced_motion {
            0.
        } else {
            state.opacity_at(now)
        };
        update_fades(&mut self.fades, id, previous, state.fade_at());
        state.opacity
    }

    fn finish_sampling(&mut self) {
        self.dirty = false;
        self.revealed.clear();
        self.pointer_changes.clear();
    }
}
impl Adapter {
    fn scrollbar_pointer(&self, engine: &Engine, index: usize) -> (bool, bool) {
        let node = &self.placed[index];
        let dragging = self
            .scrollbar_drag
            .is_some_and(|(id, ..)| id == node.node_id);
        let Some((x, y)) = self.scrollbars.pointer else {
            return (false, dragging);
        };
        if !self.modal_allows(engine, self.reverse[&node.node_id])
            || !self.visual_contains(node.node_id, x, y)
        {
            return (false, dragging);
        }
        self.scrollbar_pointer_in_node(node, Point { x, y }, dragging)
    }

    fn scrollbar_pointer_in_node(
        &self,
        node: &PlacedNode,
        point: Point,
        dragging: bool,
    ) -> (bool, bool) {
        let Some(point) = self.layout_point(node.node_id, point.x, point.y) else {
            return (false, dragging);
        };
        let [x0, y0, x1, y1] = node.scroll.port;
        let inside = point.x >= f64::from(x0)
            && point.x < f64::from(x1)
            && point.y >= f64::from(y0)
            && point.y < f64::from(y1);
        let edge = inside
            && [ScrollAxis::Vertical, ScrollAxis::Horizontal]
                .into_iter()
                .any(|axis| scrollbar::track(node, axis).is_some_and(|rect| rect.contains(point)));
        (inside, dragging || edge)
    }

    fn uses_indexed_scrollbar_pointer(&self) -> bool {
        self.scroll_indices.len() + self.input_align_indices.len() > 16
    }

    fn scrollbar_pointer_hits(&self, engine: &Engine) -> HashMap<NodeId, (bool, bool)> {
        let mut hits = HashMap::new();
        let drag = self.scrollbar_drag.map(|(id, ..)| id);
        if let Some((x, y)) = self.scrollbars.pointer {
            let point = Point { x, y };
            // Every overlapping port gets its own hover state, including
            // an enclosing port or one behind another scrollable surface.
            self.find_visual_at(point, |node| {
                if node.scroll.scrollable.contains(&true)
                    && self.modal_allows(engine, self.reverse[&node.node_id])
                {
                    let state =
                        self.scrollbar_pointer_in_node(node, point, drag == Some(node.node_id));
                    if state != (false, false) {
                        hits.insert(node.node_id, state);
                    }
                }
                None::<()>
            });
        }
        if let Some(id) = drag {
            hits.entry(id).or_insert((false, true));
        }
        hits
    }

    pub(super) fn scrollbar_pointer_changed(&mut self, engine: &Engine) -> bool {
        // Compare with the last sampled state. Multiple input events before a
        // frame leave only the transitions needed for the final pointer.
        let mut changed = std::mem::take(&mut self.scrollbars.pointer_changes);
        changed.clear();
        if self.uses_indexed_scrollbar_pointer() {
            let hits = self.scrollbar_pointer_hits(engine);
            changed.extend(hits.iter().filter_map(|(&id, &hit)| {
                self.scrollbar_needs_pointer_sample(id, hit).then_some(id)
            }));
            changed.extend(
                self.scrollbars
                    .active_pointer
                    .iter()
                    .copied()
                    .filter(|id| self.scrollbars.states.contains_key(id) && !hits.contains_key(id)),
            );
        } else {
            changed.extend(self.scrollbars.states.keys().copied().filter(|&id| {
                self.placed_indices.get(&id).is_some_and(|&index| {
                    self.scrollbar_needs_pointer_sample(id, self.scrollbar_pointer(engine, index))
                })
            }));
        }
        self.scrollbars.pointer_changes = changed;
        self.scrollbars.dirty || self.scrollbars.has_pending_samples()
    }

    fn scrollbar_needs_pointer_sample(&self, id: NodeId, hit: (bool, bool)) -> bool {
        let Some(state) = self.scrollbars.states.get(&id) else {
            return false;
        };
        (state.inside, state.pinned) != hit
            || self.placed_indices.get(&id).is_some_and(|&index| {
                self.placed[index].scroll.interaction != self.scrollbar_interaction(id, hit.1)
            })
    }

    fn scrollbar_interaction(&self, id: NodeId, pinned: bool) -> u8 {
        if self
            .scrollbar_drag
            .is_some_and(|(dragged, ..)| id == dragged)
        {
            2
        } else {
            u8::from(pinned)
        }
    }

    pub(super) fn update_scrollbar_frame(
        &mut self,
        engine: &Engine,
        geometry_changed: bool,
        scroll_patches: &[Range<usize>],
    ) {
        if self.scrollbars.dirty || geometry_changed && scroll_patches.is_empty() {
            self.update_scrollbars(engine);
        } else if !scroll_patches.is_empty()
            || self.scrollbars.has_pending_samples()
            || self.scrollbar_drag.is_some()
            || !self.scroll_motions.is_empty()
        {
            self.update_changed_scrollbars(engine, scroll_patches);
        } else {
            self.advance_scrollbar_fades(engine.time().now, &[], None);
        }
    }

    fn update_changed_scrollbars(&mut self, engine: &Engine, patches: &[Range<usize>]) {
        let now = engine.time().now;
        let in_patch = |index| patches.iter().any(|patch| patch.contains(index));
        let mut extra = std::mem::take(&mut self.scrollbars.pointer_changes);
        extra.extend(self.scrollbars.revealed.iter().copied());
        extra.extend(self.scroll_motions.keys().map(|&(id, _)| id));
        extra.extend(self.scrollbar_drag.map(|(id, ..)| id));
        extra.retain(|id| self.placed_indices.get(id).is_some_and(|i| !in_patch(i)));

        self.scrollbars.active_pointer.retain(|id| {
            !extra.contains(id) && self.placed_indices.get(id).is_some_and(|i| !in_patch(i))
        });
        let mut hits = (extra.len() > 16).then(|| self.scrollbar_pointer_hits(engine));
        for patch in patches {
            let slots = |indices: &[usize]| {
                let start = indices.partition_point(|index| *index < patch.start);
                let end = indices.partition_point(|index| *index < patch.end);
                start..end
            };
            let ports = slots(&self.scroll_indices);
            let inputs = slots(&self.input_align_indices);
            if hits.is_none() && ports.len() + inputs.len() > 16 {
                hits = Some(self.scrollbar_pointer_hits(engine));
            }
            for slot in ports {
                self.sample_scrollbar(engine, now, self.scroll_indices[slot], hits.as_ref());
            }
            for slot in inputs {
                self.sample_scrollbar(engine, now, self.input_align_indices[slot], hits.as_ref());
            }
        }
        for &id in &extra {
            self.sample_scrollbar(engine, now, self.placed_indices[&id], hits.as_ref());
        }
        self.scrollbars.finish_sampling();
        self.advance_scrollbar_fades(now, patches, Some(&extra));
        extra.clear();
        self.scrollbars.pointer_changes = extra;
    }

    fn update_scrollbars(&mut self, engine: &Engine) {
        let now = engine.time().now;
        let hits = self
            .uses_indexed_scrollbar_pointer()
            .then(|| self.scrollbar_pointer_hits(engine));
        self.scrollbars.active_pointer.clear();
        for slot in 0..self.scroll_indices.len() {
            self.sample_scrollbar(engine, now, self.scroll_indices[slot], hits.as_ref());
        }
        for slot in 0..self.input_align_indices.len() {
            self.sample_scrollbar(engine, now, self.input_align_indices[slot], hits.as_ref());
        }
        self.scrollbars.finish_sampling();
    }

    fn sample_scrollbar(
        &mut self,
        engine: &Engine,
        now: Duration,
        index: usize,
        hits: Option<&HashMap<NodeId, (bool, bool)>>,
    ) {
        if !self.placed[index].scroll.scrollable.contains(&true) {
            return;
        }
        self.stats.scroll_visits += 1;
        let id = self.placed[index].node_id;
        let (inside, pinned) = match hits {
            Some(hits) => hits.get(&id).copied().unwrap_or_default(),
            None => self.scrollbar_pointer(engine, index),
        };
        let interaction = self.scrollbar_interaction(id, pinned);
        let scroll = &mut self.placed[index].scroll;
        let moving = scroll.range.iter().any(|&range| range > 0.5)
            && [0, 1]
                .into_iter()
                .any(|axis| self.scroll_motions.contains_key(&(id, axis)));
        let opacity = self
            .scrollbars
            .sample(id, now, *scroll, (inside, pinned), moving);
        if scroll.opacity != opacity || scroll.interaction != interaction {
            scroll.opacity = opacity;
            scroll.interaction = interaction;
            self.stats.paint_writes += 1;
            self.scene_dirty_nodes.insert(id);
        }
    }

    fn advance_scrollbar_fades(
        &mut self,
        now: Duration,
        patches: &[Range<usize>],
        extra: Option<&HashSet<NodeId>>,
    ) {
        if !self.scrollbars.needs_frame(now) {
            return;
        }
        let due: Vec<_> = self
            .scrollbars
            .fades
            .range(..=now)
            .flat_map(|(_, ids)| ids.iter().copied())
            .collect();
        for id in due {
            let Some(&index) = self.placed_indices.get(&id) else {
                self.scrollbars.remove(id);
                continue;
            };
            if extra.is_some_and(|ids| ids.contains(&id))
                || patches.iter().any(|patch| patch.contains(&index))
            {
                continue;
            }
            self.stats.scroll_visits += 1;
            let opacity = self.scrollbars.fade(id, now);
            let scroll = &mut self.placed[index].scroll;
            if scroll.opacity != opacity {
                scroll.opacity = opacity;
                self.stats.paint_writes += 1;
                self.scene_dirty_nodes.insert(id);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn idle_fade_hover_drag_and_offset_changes_use_injected_time() {
        let mut v = Visibility::new([0.; 2], [0., 100.]);
        let ms = Duration::from_millis;
        assert_eq!(
            v.sample(ms(0), [0.; 2], [0., 100.], false, false, false),
            0.
        );
        assert_eq!(
            v.sample(ms(100), [0.; 2], [0., 100.], true, false, false),
            1.
        );
        assert_eq!(
            v.sample(ms(899), [0.; 2], [0., 100.], true, false, false),
            1.
        );
        assert!((v.sample(ms(1000), [0.; 2], [0., 100.], true, false, false) - 0.5).abs() < 1e-6);
        assert_eq!(
            v.sample(ms(1100), [0.; 2], [0., 100.], true, false, false),
            0.
        );
        assert_eq!(
            v.sample(ms(1200), [0., 10.], [0., 100.], true, false, false),
            1.
        );
        assert_eq!(
            v.sample(ms(5000), [0., 10.], [0., 100.], true, true, false),
            1.
        );
        assert_eq!(
            v.sample(ms(9000), [0., 10.], [0., 100.], false, true, false),
            1.
        );
        assert_eq!(
            v.sample(ms(9100), [0., 10.], [0., 100.], false, false, false),
            1.
        );
        assert_eq!(
            v.sample(ms(10100), [0., 10.], [0., 100.], false, false, false),
            0.
        );
    }
}

#[cfg(test)]
mod integration {
    use super::*;
    use crate::{HostView, Source};
    use kurbo::Point;
    use plico::{VirtualClock, prelude::*};
    use plico_renderer::{
        FrameSource, Modifiers, PointerButton, PointerEvent, PointerProperties, Scene, TextContext,
    };
    struct Demo {
        calls: usize,
        mounted: bool,
        scrollable: bool,
        observe: bool,
    }
    impl HostView for Demo {
        fn show(&mut self, cx: &mut UiContext<'_>) {
            self.calls += 1;
            if self.mounted {
                column(cx)
                    .width(200.)
                    .height(160.)
                    .scroll_y(self.scrollable)
                    .children(|cx| {
                        if self.observe {
                            let _ = cx.scroll_viewport();
                        }
                        for i in 0..20 {
                            text(cx, format!("Row {i}")).height(30.);
                        }
                    });
            }
        }
    }
    fn frame(s: &mut Source<Demo>, text: &mut TextContext) -> Scene {
        let mut scene = Scene::new();
        s.render_frame(&mut scene, text, (320, 240), 1.).unwrap();
        scene
    }
    fn pointer(s: &mut Source<Demo>, phase: PointerPhase, point: Point) {
        s.handle_event(UiEvent::Pointer(PointerEvent {
            phase,
            position: plico_renderer::Point {
                x: point.x,
                y: point.y,
            },
            button: matches!(phase, PointerPhase::Down | PointerPhase::Up)
                .then_some(PointerButton::Primary),
            buttons: u32::from(matches!(phase, PointerPhase::Down)),
            modifiers: Modifiers::empty(),
            properties: PointerProperties::default(),
        }));
    }
    fn scroll(s: &Source<Demo>) -> plico_renderer::layout::ScrollMetrics {
        s.adapter
            .placed
            .iter()
            .find(|n| n.scroll.range[1] > 0.)
            .unwrap()
            .scroll
    }
    #[test]
    fn overlay_scrollbar_uses_the_edge_lane_without_narrowing_content() {
        struct Overlay;
        impl HostView for Overlay {
            fn show(&mut self, cx: &mut UiContext<'_>) {
                column(cx)
                    .width(200.)
                    .height(160.)
                    .scroll_y(true)
                    .children(|cx| {
                        column(cx)
                            .width_percent(100.)
                            .height(320.)
                            .shrink(0.)
                            .children(|_| {});
                    });
            }
        }
        let mut source = Source::with_clock(Overlay, VirtualClock::default());
        source
            .render_frame(&mut Scene::new(), &mut TextContext::new(), (320, 240), 1.)
            .unwrap();
        let scroll = source
            .adapter
            .placed
            .iter()
            .find(|node| node.scroll.range[1] > 0.)
            .unwrap();
        let content = source
            .adapter
            .placed
            .iter()
            .find(|node| node.parent_node_id == Some(scroll.node_id))
            .unwrap();
        assert_eq!(content.rect[2] - content.rect[0], 200.);
        let thumb = scrollbar::thumb(scroll, ScrollAxis::Vertical).unwrap();
        assert_eq!((thumb.x0, thumb.x1), (191., 197.));
    }
    #[test]
    fn fade_changes_scene_without_declaring_or_layout_and_stops_when_hidden() {
        let clock = VirtualClock::default();
        let mut s = Source::with_clock(
            Demo {
                calls: 0,
                mounted: true,
                scrollable: true,
                observe: false,
            },
            clock.clone(),
        );
        let mut text = TextContext::new();
        frame(&mut s, &mut text);
        assert_eq!(scroll(&s).opacity, 0.);
        assert!(!s.has_anim());
        pointer(&mut s, PointerPhase::Move, Point::new(50., 50.));
        let shown = frame(&mut s, &mut text);
        assert_eq!(scroll(&s).opacity, 1.);
        assert!(
            !s.has_anim(),
            "the scrollbar hold is a timer, not an animation"
        );
        let hide = s.animation_deadline().expect("fade needs a delayed wake");
        clock.set(Duration::from_millis(799)).unwrap();
        frame(&mut s, &mut text);
        assert!(!s.has_anim());
        assert_eq!(s.animation_deadline(), Some(hide));
        clock.set(Duration::from_millis(800)).unwrap();
        frame(&mut s, &mut text);
        assert!(s.has_anim(), "the fade itself samples display frames");
        let calls = s.view.calls;
        clock.set(Duration::from_millis(900)).unwrap();
        let fading = frame(&mut s, &mut text);
        assert!((scroll(&s).opacity - 0.5).abs() < 1e-5);
        assert_ne!(shown, fading, "cached scene must reflect scrollbar opacity");
        assert_eq!(s.view.calls, calls);
        assert_eq!(s.adapter.stats.layout_runs, 0);
        clock.set(Duration::from_millis(1000)).unwrap();
        let hidden = frame(&mut s, &mut text);
        assert_ne!(fading, hidden);
        assert_eq!(scroll(&s).opacity, 0.);
        assert!(!s.has_anim());
        assert_eq!(s.animation_deadline(), None);
        let n = s
            .adapter
            .placed
            .iter()
            .find(|n| n.scroll.range[1] > 0.)
            .unwrap();
        let thumb = scrollbar::thumb(n, ScrollAxis::Vertical).unwrap();
        assert!(
            scrollbar::hit(n, thumb.center()).is_none(),
            "hidden thumb cannot capture a click"
        );
        pointer(&mut s, PointerPhase::Move, thumb.center());
        frame(&mut s, &mut text);
        assert_eq!(scroll(&s).opacity, 1.);
        assert_eq!(scroll(&s).interaction, 1);
        assert!(
            !s.has_anim(),
            "stationary hover does not need animation frames"
        );
        pointer(&mut s, PointerPhase::Down, thumb.center());
        frame(&mut s, &mut text);
        assert_eq!(scroll(&s).interaction, 2);
        clock.set(Duration::from_secs(5)).unwrap();
        frame(&mut s, &mut text);
        assert_eq!(scroll(&s).opacity, 1.);
        assert_eq!(
            s.view.calls, calls,
            "drag/hover presentation must not run show"
        );
        pointer(&mut s, PointerPhase::Up, thumb.center());
        pointer(&mut s, PointerPhase::Leave, Point::new(310., 230.));
        frame(&mut s, &mut text);
        clock.set(Duration::from_secs(6)).unwrap();
        frame(&mut s, &mut text);
        assert_eq!(scroll(&s).opacity, 0.);
        assert!(!s.has_anim());
        s.set_reduced_motion(true);
        pointer(&mut s, PointerPhase::Move, Point::new(50., 50.));
        frame(&mut s, &mut text);
        assert_eq!(scroll(&s).opacity, 1.);
        clock.set(Duration::from_millis(6900)).unwrap();
        frame(&mut s, &mut text);
        assert_eq!(
            scroll(&s).opacity,
            0.,
            "reduced motion skips the fading interval"
        );
        pointer(&mut s, PointerPhase::Move, Point::new(195., 50.));
        frame(&mut s, &mut text);
        s.update(|view| view.scrollable = false);
        frame(&mut s, &mut text);
        assert!(
            s.adapter.scrollbars.states.is_empty(),
            "turning scrolling off drops its timer"
        );
        assert!(!s.has_anim());
        s.update(|view| view.mounted = false);
        frame(&mut s, &mut text);
        assert!(s.adapter.scrollbars.states.is_empty());
    }
    #[test]
    fn dragging_keeps_explicit_scroll_observers_updated() {
        let mut s = Source::with_clock(
            Demo {
                calls: 0,
                mounted: true,
                scrollable: true,
                observe: true,
            },
            VirtualClock::default(),
        );
        let mut text = TextContext::new();
        frame(&mut s, &mut text);
        let node = s
            .adapter
            .placed
            .iter()
            .find(|n| n.scroll.range[1] > 0.)
            .unwrap();
        let at = scrollbar::thumb(node, ScrollAxis::Vertical)
            .unwrap()
            .center();
        pointer(&mut s, PointerPhase::Move, at);
        frame(&mut s, &mut text);
        pointer(&mut s, PointerPhase::Down, at);
        frame(&mut s, &mut text);
        let calls = s.view.calls;
        pointer(&mut s, PointerPhase::Move, at + (0., 20.));
        frame(&mut s, &mut text);
        assert!(scroll(&s).offset[1] > 0.);
        assert!(
            s.view.calls > calls,
            "virtual rows must still observe a drag offset change"
        );
    }
}
