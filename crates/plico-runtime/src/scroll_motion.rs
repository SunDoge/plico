//! Host-owned scroll interpolation driven exclusively by the injected frame clock.
use std::time::Duration;

use plico_renderer::{Point, layout::PlacedNode};
use taffy::NodeId;

// MyGO ui/touch.go and ui/draggable.go.
const VELOCITY_WINDOW: Duration = Duration::from_millis(100);
const FLING_DECAY: f64 = 0.998;
const FLING_STOP: f64 = 20.;
const MAX_FLING: f64 = 8000.;
const BAND_FACTOR: f64 = 0.55;
const SPRING_OMEGA: f64 = 14.14;
const BOUNCE_SPEED: f64 = 4000.;
const REFRESH_PULL: f32 = 60.;
const REFRESH_SPOKES: u32 = 12;

fn refresh_spoke(now: Duration) -> u32 {
    (u64::from(now.subsec_nanos()) * u64::from(REFRESH_SPOKES) / 1_000_000_000) as u32
}

pub(super) struct ScrollElastic {
    pub port: NodeId,
    raw: [f64; 2],
    visible: [f32; 2],
    refreshing: bool,
    bounce: Option<Bounce>,
}

struct Bounce {
    from: [f32; 2],
    to: [f32; 2],
    velocity: [f64; 2],
    start: Duration,
}

fn rubber_band(raw: f64, span: f64) -> f32 {
    (raw.signum() * span * (BAND_FACTOR * raw.abs()) / (span + BAND_FACTOR * raw.abs())) as f32
}

fn port_spans(port: [f32; 4]) -> [f64; 2] {
    [f64::from(port[2] - port[0]), f64::from(port[3] - port[1])]
}

impl ScrollElastic {
    fn new(port: NodeId) -> Self {
        Self {
            port,
            raw: [0.; 2],
            visible: [0.; 2],
            refreshing: false,
            bounce: None,
        }
    }

    fn rest(&self) -> [f32; 2] {
        [0., if self.refreshing { -REFRESH_PULL } else { 0. }]
    }

    fn spring(&mut self, velocity: [f64; 2], now: Duration) {
        self.raw = [0.; 2];
        let to = self.rest();
        self.bounce = (self.visible != to || velocity != [0.; 2]).then_some(Bounce {
            from: self.visible,
            to,
            velocity,
            start: now,
        });
    }

    pub fn projection(&self) -> Option<(NodeId, [f32; 2])> {
        (self.visible != [0.; 2]).then_some((self.port, self.visible))
    }

    pub fn animating(&self) -> bool {
        self.bounce.is_some()
    }
}

impl Bounce {
    fn sample(&self, now: Duration) -> [f32; 2] {
        let t = now.saturating_sub(self.start).as_secs_f64();
        let decay = (-SPRING_OMEGA * t).exp();
        std::array::from_fn(|axis| {
            let x = f64::from(self.from[axis] - self.to[axis]);
            let b = self.velocity[axis] + SPRING_OMEGA * x;
            let next = (x + b * t) * decay;
            let speed = (b - SPRING_OMEGA * (x + b * t)) * decay;
            if next.abs() < 0.1 && speed.abs() < 5. {
                self.to[axis]
            } else {
                self.to[axis] + next as f32
            }
        })
    }
}

#[derive(Default)]
pub(super) struct TouchSamples {
    recent: [(Duration, Point); 6],
    count: usize,
}

impl TouchSamples {
    pub fn push(&mut self, time: Duration, point: Point) {
        self.recent.rotate_right(1);
        self.recent[0] = (time, point);
        self.count = (self.count + 1).min(self.recent.len());
    }

    pub fn clear(&mut self) {
        self.count = 0;
    }

    fn velocity(&self, axes: [bool; 2]) -> [f64; 2] {
        let (last_time, last) = self.recent[0];
        let (first_time, first) = self.recent[..self.count]
            .iter()
            .take_while(|(time, _)| last_time.saturating_sub(*time) <= VELOCITY_WINDOW)
            .last()
            .copied()
            .unwrap_or((last_time, last));
        let dt = last_time.saturating_sub(first_time).as_secs_f64();
        if dt == 0. {
            return [0.; 2];
        }
        let dx = (first.x - last.x) / dt;
        let dy = (first.y - last.y) / dt;
        let speed = dx.hypot(dy);
        if !speed.is_finite() {
            return [0.; 2];
        }
        std::array::from_fn(|axis| {
            if axes[axis] {
                [dx, dy][axis] * (MAX_FLING / speed.max(MAX_FLING))
            } else {
                0.
            }
        })
    }
}

pub(super) struct ScrollFling {
    pub(super) port: NodeId,
    velocity: [f64; 2],
    at: Duration,
}

pub(super) struct ScrollMotion {
    from: f32,
    pub target: f32,
    start: Duration,
    spring: Option<plico_motion::Animated>,
}
impl ScrollMotion {
    pub fn new(from: f32, target: f32, start: Duration) -> Self {
        Self {
            from,
            target,
            start,
            spring: None,
        }
    }
    pub(super) fn rebase_snap(&mut self, delta: f32) {
        if let Some(spring) = &mut self.spring {
            spring.shift(f64::from(delta));
            self.target += delta;
        }
    }
    pub fn sample(&self, now: Duration) -> (f32, bool) {
        if let Some(spring) = &self.spring {
            return (spring.value(now) as f32, spring.active(now));
        }
        let t = (now.saturating_sub(self.start).as_secs_f64() / 0.16).clamp(0., 1.);
        let value = self.from + (self.target - self.from) * (1. - (1. - t).powi(3)) as f32;
        (if t == 1. { self.target } else { value }, t < 1.)
    }
}
#[derive(Default)]
pub(super) struct ScrollAdvance {
    pub changed: bool,
    pub declarations: bool,
}
impl crate::Adapter {
    pub(super) fn refresh_at(&self, engine: &plico::Engine, port: NodeId) -> Option<bool> {
        let &entity = self.reverse.get(&port)?;
        let node = engine.node(entity)?;
        (node.style.scroll_y && !node.style.disabled && self.modal_allows(engine, entity))
            .then_some(node.style.pull_refresh)
            .flatten()
    }

    pub(super) fn request_scroll_refresh(
        &mut self,
        engine: &mut plico::Engine,
        port: NodeId,
    ) -> bool {
        if self.refresh_at(engine, port) != Some(false) {
            return false;
        }
        if let Some(elastic) = &mut self.scroll_elastic
            && elastic.port == port
            && !elastic.refreshing
            && elastic.visible[1] <= -REFRESH_PULL
        {
            elastic.refreshing = true;
            engine.queue_click(self.reverse[&port]);
            return true;
        }
        false
    }

    pub(super) fn sync_scroll_refresh(&mut self, engine: &plico::Engine) {
        if let Some(mut elastic) = self.scroll_elastic.take() {
            let refreshing = self.refresh_at(engine, elastic.port) == Some(true);
            if elastic.refreshing != refreshing {
                elastic.refreshing = refreshing;
                self.set_refresh_rest(&mut elastic, engine.time().now);
            }
            self.scroll_elastic = Some(elastic);
        } else if let Some(port) = self
            .refresh_nodes
            .iter()
            .filter_map(|entity| self.backend_id(*entity))
            .filter(|&port| self.refresh_at(engine, port) == Some(true))
            .filter_map(|id| self.placed_indices.get(&id).map(|i| (*i, id)))
            .min_by_key(|(index, _)| *index)
            .map(|(_, port)| port)
        {
            let mut elastic = ScrollElastic::new(port);
            elastic.refreshing = true;
            self.set_refresh_rest(&mut elastic, engine.time().now);
            self.scroll_elastic = Some(elastic);
        }
    }

    fn set_refresh_rest(&mut self, elastic: &mut ScrollElastic, now: Duration) {
        if self.smooth_scroll_enabled {
            elastic.spring([0.; 2], now);
        } else {
            elastic.visible = elastic.rest();
            elastic.raw = [0.; 2];
            elastic.bounce = None;
            self.scroll_dirty = true;
        }
    }

    pub(super) fn elastic_allowed(&self, engine: &plico::Engine, port: NodeId) -> bool {
        self.refresh_at(engine, port).is_some()
            || (self.smooth_scroll_enabled
                && self.reverse.get(&port).is_some_and(|&entity| {
                    self.modal_allows(engine, entity)
                        && engine.node(entity).is_some_and(|node| {
                            node.style.scroll_overscroll
                                && (node.style.scroll_x || node.style.scroll_y)
                                && !node.style.disabled
                        })
                }))
    }

    pub(super) fn clear_scroll_elastic(&mut self) {
        if let Some(elastic) = self.scroll_elastic.take() {
            self.scroll_dirty |= elastic.visible != [0.; 2];
        }
    }

    pub(super) fn catch_scroll_elastic(&mut self, target: NodeId) {
        let Some(elastic) = self
            .scroll_elastic
            .as_mut()
            .filter(|elastic| elastic.port == target)
        else {
            return;
        };
        if elastic.bounce.take().is_none() && (!elastic.refreshing || elastic.raw != [0.; 2]) {
            return;
        }
        let Some(&index) = self.placed_indices.get(&target) else {
            self.clear_scroll_elastic();
            return;
        };
        let port = self.placed[index].scroll.port;
        let spans = port_spans(port);
        elastic.raw = std::array::from_fn(|axis| {
            let visible = f64::from(elastic.visible[axis]);
            let span = spans[axis];
            let fraction = if span > 0. {
                (visible.abs() / span).min(0.999)
            } else {
                0.
            };
            visible.signum() * span * fraction / (BAND_FACTOR * (1. - fraction))
        });
    }

    pub(super) fn release_scroll_elastic(
        &mut self,
        axis: Option<[bool; 2]>,
        now: Duration,
    ) -> bool {
        let Some(mut elastic) = self.scroll_elastic.take() else {
            return false;
        };
        if elastic.animating() {
            self.scroll_elastic = Some(elastic);
            return false;
        }
        if elastic.visible == [0.; 2] && !elastic.refreshing {
            return false;
        }
        let Some(&index) = self.placed_indices.get(&elastic.port) else {
            self.scroll_dirty = true;
            return false;
        };
        let port = self.placed[index].scroll.port;
        let spans = port_spans(port);
        let velocity = axis.map_or([0.; 2], |axes| self.touch_scroll_samples.velocity(axes));
        let velocity = std::array::from_fn(|axis| {
            if elastic.raw[axis] == 0. || spans[axis] <= 0. {
                0.
            } else {
                let slope = 1. / (1. + BAND_FACTOR * elastic.raw[axis].abs() / spans[axis]).powi(2);
                (velocity[axis] * slope).clamp(-BOUNCE_SPEED, BOUNCE_SPEED)
            }
        });
        if self.smooth_scroll_enabled {
            elastic.spring(velocity, now);
        } else {
            self.set_refresh_rest(&mut elastic, now);
        }
        if elastic.animating() || elastic.refreshing {
            self.scroll_elastic = Some(elastic);
        }
        true
    }

    fn advance_scroll_elastic(&mut self, now: Duration, engine: &plico::Engine) -> bool {
        let Some(mut elastic) = self.scroll_elastic.take() else {
            return false;
        };
        let previous = elastic.visible;
        let valid = self.elastic_allowed(engine, elastic.port)
            && self
                .placed_indices
                .get(&elastic.port)
                .is_some_and(|&index| {
                    let range = self.placed[index].scroll.range;
                    (previous[0] == 0. || range[0] > 0.)
                        && (previous[1] == 0.
                            || range[1] > 0.
                            || self.refresh_at(engine, elastic.port).is_some())
                });
        if !valid {
            return previous != [0.; 2];
        }
        if let Some(bounce) = &elastic.bounce {
            if now > bounce.start {
                elastic.visible = bounce.sample(now);
            }
            if elastic.visible == bounce.to && now > bounce.start {
                if !elastic.refreshing {
                    return previous != [0.; 2];
                }
                elastic.bounce = None;
            }
        }
        let changed = elastic.visible != previous;
        self.scroll_elastic = Some(elastic);
        changed
    }

    pub(super) fn drag_scroll_touch(
        &mut self,
        engine: &plico::Engine,
        index: usize,
        mut delta: [f32; 2],
    ) -> bool {
        let placed = &self.placed[index];
        let port = placed.node_id;
        if !self.elastic_allowed(engine, port) {
            return self.scroll_chain(engine, index, delta, false, false).1;
        }
        let spans = port_spans(placed.scroll.port);
        let range = placed.scroll.range;
        let previous = self
            .scroll_elastic
            .as_ref()
            .and_then(ScrollElastic::projection);
        let mut elastic = self
            .scroll_elastic
            .take()
            .filter(|elastic| elastic.port == port)
            .unwrap_or_else(|| ScrollElastic::new(port));
        for (raw, delta) in elastic.raw.iter_mut().zip(&mut delta) {
            if *raw != 0. && *delta != 0. {
                let next = *raw + f64::from(*delta);
                if next * *raw > 0. {
                    *raw = next;
                    *delta = 0.;
                } else {
                    *raw = 0.;
                    *delta = next as f32;
                }
            }
        }
        let (_, declares) = self.scroll_from(engine, index, &mut delta, false, false, false);
        for axis in 0..2 {
            let refresh_pull = axis == 1
                && delta[axis] + (elastic.raw[axis] as f32) < 0.
                && self.refresh_at(engine, port).is_some();
            if (range[axis] > 0. || refresh_pull) && spans[axis] > 0. {
                elastic.raw[axis] += if delta[axis].abs() > 0.001 {
                    f64::from(delta[axis])
                } else {
                    0.
                };
                elastic.visible[axis] = rubber_band(elastic.raw[axis], spans[axis]);
            } else {
                elastic.raw[axis] = 0.;
                elastic.visible[axis] = 0.;
            }
        }
        if elastic.visible != [0.; 2] || elastic.refreshing {
            self.scroll_elastic = Some(elastic);
            self.scrollbars.reveal(port, engine.time().now);
        }
        self.scroll_dirty |= self
            .scroll_elastic
            .as_ref()
            .and_then(ScrollElastic::projection)
            != previous;
        declares
    }

    pub(super) fn start_scroll_fling(&mut self, port: NodeId, axes: [bool; 2], now: Duration) {
        let velocity = self.touch_scroll_samples.velocity(axes);
        if self.smooth_scroll_enabled && velocity[0].hypot(velocity[1]) > FLING_STOP {
            self.scroll_fling = Some(ScrollFling {
                port,
                velocity,
                at: now,
            });
        }
    }

    pub(super) fn stop_scroll_fling(&mut self, port: NodeId) {
        if self
            .scroll_fling
            .as_ref()
            .is_some_and(|fling| fling.port == port)
        {
            self.scroll_fling = None;
        }
    }

    fn advance_scroll_fling(&mut self, now: Duration, engine: &plico::Engine) -> (bool, bool) {
        let Some(mut fling) = self.scroll_fling.take() else {
            return (false, false);
        };
        let Some(index) = self.placed_indices.get(&fling.port).copied().filter(|_| {
            self.reverse.get(&fling.port).is_some_and(|&entity| {
                self.modal_allows(engine, entity) && engine.node(entity).is_some()
            })
        }) else {
            return (false, false);
        };
        let elapsed = now.saturating_sub(fling.at).as_secs_f64();
        let decay = -FLING_DECAY.ln() * 1000.;
        // Integrate only up to the stop speed so the final offset is independent
        // of whether a frame lands just before or after the stop time.
        let stop_after = (fling.velocity[0].hypot(fling.velocity[1]) / FLING_STOP).ln() / decay;
        let exponent = -decay * elapsed.min(stop_after);
        let distance = fling
            .velocity
            .map(|speed| speed * -exponent.exp_m1() / decay);
        if distance[0].hypot(distance[1]) < 0.001 && elapsed < stop_after {
            self.scroll_fling = Some(fling);
            return (false, false);
        }
        let elastic = self.elastic_allowed(engine, fling.port);
        let mut delta = distance.map(|value| value as f32);
        let (moved, declarations) =
            self.scroll_from(engine, index, &mut delta, false, !elastic, false);
        fling.velocity = fling.velocity.map(|speed| speed * exponent.exp());
        if moved && elapsed < stop_after {
            fling.at = now;
            self.scroll_fling = Some(fling);
        } else if !moved && elastic {
            let velocity = std::array::from_fn(|axis| {
                if delta[axis].abs() > 0.001 {
                    fling.velocity[axis].clamp(-BOUNCE_SPEED, BOUNCE_SPEED)
                } else {
                    0.
                }
            });
            if velocity != [0.; 2] {
                let mut elastic = ScrollElastic::new(fling.port);
                elastic.spring(velocity, now);
                self.scroll_elastic = Some(elastic);
            }
        }
        (moved, declarations)
    }

    pub(super) fn scroll_start_at(&self, engine: &plico::Engine, point: Point) -> Option<usize> {
        self.find_scroll_port_at(engine, point, |index, _| Some(index))
    }

    pub(super) fn find_scroll_port_at<T>(
        &self,
        engine: &plico::Engine,
        point: Point,
        target: impl Fn(usize, &PlacedNode) -> Option<T>,
    ) -> Option<T> {
        let eligible = |index, node: &PlacedNode| {
            if self.modal_allows(engine, self.reverse[&node.node_id]) {
                target(index, node)
            } else {
                None
            }
        };
        // A small list of ports is cheaper to check directly and avoids
        // building the broader hit index for an otherwise idle window.
        if self.scroll_indices.len() <= 16 || !self.shared_matches.flights.is_empty() {
            return self.scroll_indices.iter().rev().find_map(|&index| {
                let node = &self.placed[index];
                self.visual_contains_node(node, point.x, point.y)
                    .then(|| eligible(index, node))
                    .flatten()
            });
        }
        self.find_visual_at(point, |node| {
            let index = *self.placed_indices.get(&node.node_id)?;
            self.scroll_indices.binary_search(&index).ok()?;
            eligible(index, node)
        })
    }

    /// Apply precise input from the innermost port outwards, passing any
    /// leftover delta to enclosing scrollers. Wheel and touch share this path.
    pub(super) fn scroll_chain(
        &mut self,
        engine: &plico::Engine,
        start: usize,
        mut remaining: [f32; 2],
        smooth: bool,
        notched: bool,
    ) -> (bool, bool) {
        self.scroll_from(engine, start, &mut remaining, smooth, true, notched)
    }

    fn scroll_from(
        &mut self,
        engine: &plico::Engine,
        start: usize,
        remaining: &mut [f32; 2],
        smooth: bool,
        bubble: bool,
        notched: bool,
    ) -> (bool, bool) {
        let now = engine.time().now;
        let contact_only = !smooth && *remaining == [0.; 2];
        if contact_only && self.scroll_motions.is_empty() && self.tracked_scroll_motions.is_empty()
        {
            return (false, false);
        }
        let mut handled = false;
        let mut declare = false;
        let mut cursor = Some(start);
        while let Some(index) = cursor {
            let node = &self.placed[index];
            let id = node.node_id;
            let scroll = node.scroll;
            cursor = node
                .parent_node_id
                .and_then(|id| self.placed_indices.get(&id).copied());
            let entity = self.reverse[&id];
            if let Some(editor) = self.input_scrollbar(id) {
                if self.modal_allows(engine, editor)
                    && engine.node(editor).is_some_and(|node| !node.style.disabled)
                {
                    let moved = self.scroll_input(editor, *remaining);
                    for (remaining, moved) in remaining.iter_mut().zip(moved) {
                        *remaining -= moved;
                        handled |= moved != 0.;
                    }
                }
                if !bubble || (!contact_only && remaining.iter().all(|delta| delta.abs() < 0.01)) {
                    break;
                }
                continue;
            }
            if scroll.scrollable.contains(&true) {
                handled |= self.tracked_scroll_motions.remove(&id).is_some();
            }
            let old = self
                .scroll_offsets
                .get(&id)
                .copied()
                .unwrap_or(scroll.offset);
            if !smooth && !self.scroll_motions.is_empty() {
                // MyGO's direct scroll clears the port's wheel glide before
                // applying the new delta, including on the other axis.
                for axis in 0..2 {
                    let key = (id, axis);
                    if self.scroll_motions.remove(&key).is_some() {
                        if let Some(rest) = self.scroll_snap_rest.get_mut(&key) {
                            *rest = None;
                        }
                        handled = true;
                    }
                }
            }
            for (axis, remaining) in remaining.iter_mut().enumerate() {
                if !scroll.scrollable[axis] || *remaining == 0. {
                    continue;
                }
                let destination = if smooth {
                    self.scroll_motions
                        .get(&(id, axis))
                        .map_or(old[axis], |motion| motion.target)
                } else {
                    old[axis]
                };
                let at = (destination + *remaining).clamp(0., scroll.range[axis]);
                let snap = if notched && at != destination {
                    self.snap_destination(engine, index, axis, at, Some(destination))
                } else {
                    None
                };
                let next = snap.map_or(at, |point| point.offset);
                if next != destination {
                    if snap.is_some() {
                        *remaining = 0.;
                    } else {
                        *remaining -= next - destination;
                    }
                    declare |=
                        !smooth && next != old[axis] && engine.observes_scroll_axis(entity, axis);
                    self.scrollbars.reveal(id, now);
                    if let Some(point) = snap {
                        self.apply_snap(id, axis, point, smooth, now);
                    } else {
                        self.scroll_to(id, axis, next, smooth, now);
                        if !notched {
                            self.schedule_scroll_snap(engine, id, axis);
                        }
                    }
                    handled = true;
                }
            }
            if !bubble || (!contact_only && remaining.iter().all(|delta| delta.abs() < 0.01)) {
                break;
            }
        }
        (handled, declare)
    }

    pub(super) fn advance_scroll(
        &mut self,
        now: Duration,
        engine: &plico::Engine,
    ) -> ScrollAdvance {
        self.advance_input_scrolls(now, engine);
        let mut result = self.advance_tracked_scrolls(now, engine);
        self.scroll_motions.retain(|&(id, axis), motion| {
            let (value, active) = motion.sample(now);
            if self.scroll_offsets.set_axis(id, axis, value) {
                result.changed = true;
                result.declarations |= self
                    .reverse
                    .get(&id)
                    .is_some_and(|entity| engine.observes_scroll_axis(*entity, axis));
            }
            active
        });
        let (flung, declares_fling) = self.advance_scroll_fling(now, engine);
        result.changed |= self.advance_scroll_elastic(now, engine);
        result.declarations |= declares_fling;
        self.settle_scroll_snap(now, engine, &mut result);
        if let Some(port) = self.advance_text_selection_scroll(now, engine) {
            result.changed = true;
            result.declarations |= self
                .reverse
                .get(&port)
                .is_some_and(|&entity| engine.observes_scroll_axis(entity, 1));
        }
        let cell_scrolled = self.advance_table_cell_scroll(now, engine);
        let drag_scrolled = self.advance_collection_drag(now, engine);
        if cell_scrolled || drag_scrolled {
            result.changed = true;
            result.declarations = true;
        }
        self.scroll_dirty |= result.changed;
        // Container flings already mark layout in scroll_to. An editor-only
        // fling instead queues a retained input paint update.
        result.changed |= flung;
        result
    }
    pub(super) fn scroll_to(
        &mut self,
        id: taffy::NodeId,
        axis: usize,
        target: f32,
        smooth: bool,
        now: Duration,
    ) {
        self.scroll_snap_quiet.remove(&(id, axis));
        if let Some(rest) = self.scroll_snap_rest.get_mut(&(id, axis)) {
            *rest = None;
        }
        let current = self.scroll_offsets.get(&id).map_or(0., |p| p[axis]);
        if smooth && self.smooth_scroll_enabled && current != target {
            self.scroll_motions
                .insert((id, axis), ScrollMotion::new(current, target, now));
        } else {
            self.scroll_motions.remove(&(id, axis));
            self.scroll_offsets.set_axis(id, axis, target);
            self.scroll_dirty |= current != target;
        }
    }
    pub(super) fn scroll_to_snap(&mut self, id: NodeId, axis: usize, target: f32, now: Duration) {
        self.scroll_snap_quiet.remove(&(id, axis));
        let current = self
            .scroll_offsets
            .get(&id)
            .map_or(0., |offset| offset[axis]);
        let motion = self
            .scroll_motions
            .entry((id, axis))
            .or_insert_with(|| ScrollMotion::new(current, target, now));
        let spring = motion
            .spring
            .get_or_insert_with(|| plico_motion::Animated::new(f64::from(current)));
        spring.retarget_spring(
            now,
            f64::from(target),
            plico::SpringOptions {
                duration: Duration::from_millis(400),
                ..plico::SpringOptions::SMOOTH
            }
            .physics(),
        );
        motion.target = target;
    }

    pub(super) fn finish_scroll(&mut self) {
        self.scroll_fling = None;
        self.clear_scroll_elastic();
        for ((id, axis), motion) in self.scroll_motions.drain() {
            self.scroll_offsets.set_axis(id, axis, motion.target);
            self.scroll_dirty = true;
        }
    }

    fn scroll_refresh_animating(&self) -> bool {
        self.smooth_scroll_enabled
            && self
                .scroll_elastic
                .as_ref()
                .is_some_and(|elastic| elastic.refreshing)
    }

    pub(super) fn scroll_refresh_deadline(&self, now: Duration) -> Option<Duration> {
        // The spoke pattern changes twelve times a second. The bounce itself
        // still samples at presentation rate while the content moves.
        self.scroll_refresh_animating().then(|| {
            let next = (u64::from(refresh_spoke(now) + 1) * 1_000_000_000)
                .div_ceil(u64::from(REFRESH_SPOKES));
            now.saturating_add(Duration::from_nanos(next - u64::from(now.subsec_nanos())))
        })
    }

    pub(super) fn paint_scroll_refresh(
        &self,
        engine: &plico::Engine,
        scene: &mut plico_renderer::Scene,
        scale: f64,
    ) {
        use kurbo::{Affine, Line, Rect, Stroke};

        let Some(elastic) = &self.scroll_elastic else {
            return;
        };
        if self.refresh_at(engine, elastic.port).is_none() || elastic.visible[1] >= 0. {
            return;
        }
        let Some(&index) = self.placed_indices.get(&elastic.port) else {
            return;
        };
        let node = &self.placed[index];
        let [left, top, right, bottom] = node.scroll.port.map(f64::from);
        let transform = Affine::scale(scale) * node.world_transform;
        let pull = -f64::from(elastic.visible[1]);
        let progress = (pull / f64::from(REFRESH_PULL)).min(1.);
        let spokes = if elastic.refreshing {
            REFRESH_SPOKES
        } else {
            (progress * f64::from(REFRESH_SPOKES)) as u32
        };
        if spokes == 0 {
            return;
        }
        let turn = if self.scroll_refresh_animating() {
            refresh_spoke(engine.time().now)
        } else {
            0
        };
        let cx = (left + right) / 2.;
        let cy = top + pull / 2.;
        let color = engine.theme().muted;
        scene.push_clip_layer(transform, &Rect::new(left, top, right, bottom));
        for i in 0..spokes {
            let angle = f64::from(i) * std::f64::consts::TAU / f64::from(REFRESH_SPOKES)
                - std::f64::consts::FRAC_PI_2;
            let (sin, cos) = angle.sin_cos();
            let alpha = if elastic.refreshing {
                0.2 + 0.8 * f64::from((i + REFRESH_SPOKES - turn) % REFRESH_SPOKES)
                    / f64::from(REFRESH_SPOKES)
            } else if progress >= 1. {
                0.6
            } else {
                0.25
            };
            let brush = peniko::Color::from_rgba8(
                (color >> 16) as u8,
                (color >> 8) as u8,
                color as u8,
                (alpha * 255.) as u8,
            );
            let line = Line::new(
                (cx + cos * 5., cy + sin * 5.),
                (cx + cos * 10., cy + sin * 10.),
            );
            scene.stroke(&Stroke::new(2.), transform, brush, None, &line);
        }
        scene.pop_layer();
    }
}

/// MyGO edge auto-scroll speed at 60 Hz (ui/dragselect.go).
pub(crate) fn edge_scroll_speed(at: f32, start: f32, end: f32) -> f32 {
    let edge = 32_f32.min((end - start) * 0.5);
    if at < start + edge {
        -(start + edge - at).min(64.) * 0.5
    } else if at > end - edge {
        (at - (end - edge)).min(64.) * 0.5
    } else {
        0.
    }
}
