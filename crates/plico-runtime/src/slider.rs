use super::recipe;
use super::*;
use kurbo::{Affine, Rect, RoundedRect, Stroke};
use peniko::{Color as PaintColor, Fill};
use plico_renderer::{Point, style::PaintFlags};

/// Kept for one pointer grab and cleared on release or cancellation.
#[derive(Clone, Copy)]
pub(crate) enum SliderPointerAnchor {
    Surface {
        origin: f64,
        target: f64,
        scale: f64,
    },
    CoincidentThumbs {
        fraction: f64,
    },
}

/// MyGO's slider proportions: a 5x4-unit capsule knob on a 1.5-unit track.
/// The 5-unit axis follows the track, so the knob's centre stops half that
/// length from each end.
struct SliderTrack {
    knob_width: f32,
    knob_height: f32,
    margin: f32,
    travel: f32,
    increasing_from_end: bool,
}

impl SliderTrack {
    fn new(theme: Theme, length: f32, increasing_from_end: bool) -> Self {
        let unit = theme.metrics.spacing.max(1) as f32;
        let knob_width = 5. * unit;
        let margin = (knob_width / 2.).min(length / 2.);
        Self {
            knob_width,
            knob_height: 4. * unit,
            margin,
            travel: (length - 2. * margin).max(0.),
            increasing_from_end,
        }
    }

    fn position(&self, fraction: f64) -> f32 {
        let fraction = fraction as f32;
        self.margin
            + self.travel
                * if self.increasing_from_end {
                    1. - fraction
                } else {
                    fraction
                }
    }

    fn fraction(&self, point: f64) -> f64 {
        let fraction = if self.travel > 0. {
            (point - f64::from(self.margin)) / f64::from(self.travel)
        } else {
            0.
        };
        if self.increasing_from_end {
            1. - fraction
        } else {
            fraction
        }
    }
}

fn grows_from_end(vertical: bool, direction: plico::Direction) -> bool {
    vertical || direction == plico::Direction::Rtl
}

fn paint_color(rgb: u32, alpha: f32) -> PaintColor {
    PaintColor::from_rgba8(
        ((rgb >> 16) & 255) as u8,
        ((rgb >> 8) & 255) as u8,
        (rgb & 255) as u8,
        (alpha.clamp(0., 1.) * 255.).round() as u8,
    )
}

impl Adapter {
    pub(super) fn align_sliders(&mut self, engine: &Engine) {
        for &entity in &self.slider_nodes {
            let Some(index) = self
                .nodes
                .get(&entity)
                .and_then(|n| self.placed_indices.get(&n.id))
                .copied()
            else {
                continue;
            };
            self.stats.slider_visits += 1;
            let node = &mut self.placed[index];
            if node.paint.widget.is_some() {
                continue;
            }
            let n = engine.node(entity).unwrap();
            if !matches!(n.kind, Kind::Slider | Kind::ValueControl) || !n.style.control_chrome {
                continue;
            }
            let Some(range) = n.numeric else {
                continue;
            };
            let theme = engine.theme();
            let [w, h] = node.content_size;
            let vertical = range.vertical;
            let length = if vertical { h } else { w };
            let cross = if vertical { w } else { h };
            let from_end = grows_from_end(vertical, n.style.layout.direction);
            let track = SliderTrack::new(theme, length, from_end);
            let at = track.position(range.fraction());
            let high_at = range.high.map(|v| track.position(range.fraction_of(v)));
            let unit = theme.metrics.spacing.max(1) as f32;
            let ticks = range.tick_count();
            let center = if ticks > 0 {
                (cross / 2.).min(2.5 * unit)
            } else {
                cross / 2.
            };
            let thickness = (1.5 * theme.metrics.spacing.max(1) as f32).min(cross);
            let radius = thickness / 2.;
            let held = self.motions.checked(entity, false).clamp(0., 1.);
            let span = |start: f32, end: f32| {
                if vertical {
                    Rect::new(
                        (center - thickness / 2.) as f64,
                        start as f64,
                        (center + thickness / 2.) as f64,
                        end as f64,
                    )
                } else {
                    Rect::new(
                        start as f64,
                        (center - thickness / 2.) as f64,
                        end as f64,
                        (center + thickness / 2.) as f64,
                    )
                }
            };
            let knob_rect = |at: f32, held: f32| {
                let grow = 1. + 0.35 * held;
                let (nw, nh) = if vertical {
                    (track.knob_height * grow, track.knob_width * grow)
                } else {
                    (track.knob_width * grow, track.knob_height * grow)
                };
                let (cx, cy) = if vertical { (center, at) } else { (at, center) };
                Rect::new(
                    (cx - nw / 2.) as f64,
                    (cy - nh / 2.) as f64,
                    (cx + nw / 2.) as f64,
                    (cy + nh / 2.) as f64,
                )
            };
            let mut scene = Scene::default();
            let track_rect = span(0., length);
            let mut ink = track_rect;
            for i in 0..ticks {
                let pos =
                    f64::from(track.position(i as f64 / ticks.saturating_sub(1).max(1) as f64));
                let start = f64::from(center + track.knob_height / 2. + unit);
                let end = start + f64::from(1.5 * unit);
                let tick = if vertical {
                    Rect::new(start, pos - 0.5, end, pos + 0.5)
                } else {
                    Rect::new(pos - 0.5, start, pos + 0.5, end)
                };
                ink = ink.union(tick);
                scene.fill(
                    Fill::NonZero,
                    Affine::IDENTITY,
                    paint_color(theme.muted, 0.6),
                    None,
                    &tick,
                );
            }
            // Held, the knob becomes a lens: the track shows through it, so
            // the lightening layer sits under the track (MyGO paintKnob).
            let active = self.slider_thumbs.get(&entity).copied().unwrap_or(0);
            if held > 0.
                && let Some(knob_at) = std::iter::once(at).chain(high_at).nth(active)
            {
                let k = knob_rect(knob_at, held);
                let lens = PaintColor::from_rgba8(255, 255, 255, (0.1 * held * 255.).round() as u8);
                scene.fill(
                    Fill::NonZero,
                    Affine::IDENTITY,
                    lens,
                    None,
                    &k.to_rounded_rect(k.width().min(k.height()) / 2.),
                );
            }
            scene.fill(
                Fill::NonZero,
                Affine::IDENTITY,
                rgb(theme.border),
                None,
                &track_rect.to_rounded_rect(radius as f64),
            );
            let fill = if let Some(high_at) = high_at {
                span(at.min(high_at), at.max(high_at))
            } else {
                let from_max = range.reversed ^ from_end;
                if from_max {
                    span(at, length)
                } else {
                    span(0., at)
                }
            };
            scene.fill(
                Fill::NonZero,
                Affine::IDENTITY,
                rgb(theme.accent),
                None,
                &fill.to_rounded_rect(radius as f64),
            );
            let face = recipe::thumb_face(theme);
            for (i, knob_at) in std::iter::once(at).chain(high_at).enumerate() {
                let held = if high_at.is_none() || i == active {
                    held
                } else {
                    0.
                };
                let resting_rim = recipe::knob_resting_rim_alpha(theme);
                let held_rim = recipe::knob_rim_alpha(theme);
                let rim_alpha = resting_rim + (held_rim - resting_rim) * held;
                let rim = paint_color(0, rim_alpha);
                let k = knob_rect(knob_at, held);
                ink = ink.union(k.inflate(0.5, 0.5));
                let rad = k.width().min(k.height()) / 2.;
                if held < 1. {
                    let shadow_rect = Rect::new(k.x0, k.y0 + 1., k.x1, k.y1 + 1.);
                    ink = ink.union(shadow_rect);
                    scene.fill(
                        Fill::NonZero,
                        Affine::IDENTITY,
                        paint_color(0, 0.08 * (1. - held)),
                        None,
                        &shadow_rect.to_rounded_rect(rad),
                    );
                    scene.fill(
                        Fill::NonZero,
                        Affine::IDENTITY,
                        paint_color(face, 1. - held),
                        None,
                        &k.to_rounded_rect(rad),
                    );
                }
                scene.stroke(
                    &Stroke::new(1.),
                    Affine::IDENTITY,
                    rim,
                    None,
                    &k.to_rounded_rect(rad),
                );
                if held > 0. {
                    scene.stroke(
                        &Stroke::new(1.),
                        Affine::IDENTITY,
                        paint_color(0xffffff, 0.25 * held),
                        None,
                        &RoundedRect::new(
                            k.x0 + 1.,
                            k.y0 + 1.,
                            k.x1 - 1.,
                            k.y1 - 1.,
                            (rad - 1.).max(0.),
                        ),
                    );
                }
            }
            let fragment = Arc::new(scene.with_local_ink_bounds(ink.inflate(1., 1.)));
            // The pressed lens grows past the slider box at either end.
            node.paint.flags.insert(PaintFlags::WIDGET_OVERFLOW);
            node.paint.widget = Some(fragment.clone());
            let paint = self.tree.get_node_context_mut(node.node_id).unwrap();
            paint.flags.insert(PaintFlags::WIDGET_OVERFLOW);
            paint.widget = Some(fragment);
        }
        self.align_range_thumb_bounds(engine);
    }

    /// The semantic thumb nodes are layout-neutral overlays. Resolve their
    /// final bounds to the painted knobs so hit testing and accessibility do
    /// not expose two full-track controls on top of each other.
    fn align_range_thumb_bounds(&mut self, engine: &Engine) {
        let mut changed = false;
        for &owner in &self.range_slider_nodes {
            let Some(node) = engine.node(owner) else {
                continue;
            };
            let Some(range) = node.numeric else {
                continue;
            };
            let Some(high) = range.high else {
                continue;
            };
            let Some(&owner_index) = self
                .nodes
                .get(&owner)
                .and_then(|node| self.placed_indices.get(&node.id))
            else {
                continue;
            };
            let owner_placed = &self.placed[owner_index];
            let [w, h] = owner_placed.content_size;
            let length = if range.vertical { h } else { w };
            let track = SliderTrack::new(
                engine.theme(),
                length,
                grows_from_end(range.vertical, node.style.layout.direction),
            );
            let origin = owner_placed.content_origin;
            let bounds = owner_placed.rect;
            for (thumb, value) in [
                (plico::SliderThumb::Minimum, range.value),
                (plico::SliderThumb::Maximum, high),
            ] {
                let Some(entity) = engine.range_thumb(owner, thumb) else {
                    continue;
                };
                let at = track.position(range.fraction_of(value));
                let rect = if range.vertical {
                    let center = origin[1] + at;
                    [
                        bounds[0],
                        center - track.knob_width / 2.,
                        bounds[2],
                        center + track.knob_width / 2.,
                    ]
                } else {
                    let center = origin[0] + at;
                    [
                        center - track.knob_width / 2.,
                        bounds[1],
                        center + track.knob_width / 2.,
                        bounds[3],
                    ]
                };
                let Some(index) = self
                    .nodes
                    .get(&entity)
                    .and_then(|node| self.placed_indices.get(&node.id))
                    .copied()
                else {
                    continue;
                };
                let placed = &mut self.placed[index];
                changed |= placed.rect != rect;
                placed.rect = rect;
                placed.content_origin = [rect[0], rect[1]];
                placed.content_size = [rect[2] - rect[0], rect[3] - rect[1]];
            }
        }
        if changed {
            self.hit.get_mut().invalidate_bounds();
            self.invalidate_semantics();
        }
    }
    pub(super) fn slider_at(&self, engine: &Engine, point: Point) -> Option<Entity> {
        let hit = self.hit(engine, point.x, point.y)?;
        let entity = engine.range_owner(hit).map_or(hit, |(owner, _)| owner);
        self.slider_is_live(engine, entity).then_some(entity)
    }

    pub(super) fn slider_is_live(&self, engine: &Engine, entity: Entity) -> bool {
        self.modal_allows(engine, entity)
            && engine.node(entity).is_some_and(|node| {
                !node.style.disabled
                    && (node.kind == Kind::Slider
                        || (node.kind == Kind::ValueControl
                            && node.numeric.is_some_and(|range| range.high.is_some())))
            })
    }

    pub(super) fn slider_event(
        &mut self,
        engine: &mut Engine,
        event: &UiEvent,
    ) -> Option<EventResponse> {
        let response = || EventResponse {
            handled: true,
            request_redraw: true,
            consume_key_text: true,
            text_input: Some(false),
            ..EventResponse::IGNORED
        };
        let enabled = |adapter: &Self, e| {
            adapter.modal_allows(engine, e)
                && engine.node(e).is_some_and(|n| {
                    matches!(n.kind, Kind::Slider | Kind::ValueControl) && !n.style.disabled
                })
        };
        match event {
            UiEvent::Focus(false) => {
                self.slider_drag = None;
                self.slider_pointer_anchor = None;
                None
            }
            UiEvent::Pointer(pointer) => {
                if !pointer.position.x.is_finite() || !pointer.position.y.is_finite() {
                    return Some(EventResponse::IGNORED);
                }
                let start = pointer.phase == PointerPhase::Down
                    && pointer.button == Some(PointerButton::Primary);
                if self
                    .slider_drag
                    .is_some_and(|(_, id)| id != pointer.properties.id)
                {
                    return Some(response());
                }
                let entity = if start {
                    self.slider_at(engine, pointer.position)
                } else {
                    self.slider_drag
                        .map(|(entity, _)| entity)
                        .filter(|&entity| self.slider_is_live(engine, entity))
                }?;
                if matches!(pointer.phase, PointerPhase::Down | PointerPhase::Up)
                    && pointer.button != Some(PointerButton::Primary)
                {
                    return Some(response());
                }
                if start {
                    if let Some((buffer, _)) = self
                        .focused
                        .filter(|old| *old != entity)
                        .and_then(|old| engine.input(old))
                        && buffer.is_composing()
                    {
                        buffer.edit(plico::InputEdit::ClearPreedit);
                    }
                    self.slider_drag = Some((entity, pointer.properties.id));
                    self.slider_pointer_anchor = None;
                    self.pressed = Some(entity);
                }
                if matches!(pointer.phase, PointerPhase::Cancel | PointerPhase::Leave) {
                    self.slider_drag = None;
                    self.slider_pointer_anchor = None;
                    self.pressed = None;
                    return Some(response());
                }
                if matches!(
                    pointer.phase,
                    PointerPhase::Down | PointerPhase::Move | PointerPhase::Up
                ) {
                    let node = engine.node(entity)?;
                    let range = node.numeric?;
                    let placed = &self.placed[self.placed_indices[&self.nodes[&entity].id]];
                    let vertical = range.vertical;
                    let length = if vertical {
                        placed.content_size[1]
                    } else {
                        placed.content_size[0]
                    };
                    let from_end = grows_from_end(vertical, node.style.layout.direction);
                    let point =
                        self.layout_point(placed.node_id, pointer.position.x, pointer.position.y)?;
                    let point = if vertical {
                        point.y - placed.content_origin[1] as f64
                    } else {
                        point.x - placed.content_origin[0] as f64
                    };
                    let t = if let Some(grab_width) = node.style.slider_grab_width
                        && range.high.is_none()
                        && length > 0.
                    {
                        let half = f64::from(grab_width.min(length)) * 0.5;
                        let length = f64::from(length);
                        let coordinate = if from_end { length - point } else { point };
                        let pointer_axis = if vertical {
                            pointer.position.y
                        } else {
                            pointer.position.x
                        };
                        let pointer_axis = if from_end {
                            -pointer_axis
                        } else {
                            pointer_axis
                        };
                        if start {
                            let value = range.fraction();
                            let center = (value * length).clamp(half, length - half);
                            let target = if (coordinate - center).abs() <= half {
                                value
                            } else {
                                coordinate / length
                            };
                            let scale =
                                self.visual_bounds(placed.node_id).map_or(length, |bounds| {
                                    let span = if vertical {
                                        bounds[3] - bounds[1]
                                    } else {
                                        bounds[2] - bounds[0]
                                    };
                                    f64::from(span).max(1.)
                                });
                            // Focus outlines can change the track's content origin
                            // after Down. Keep the pointer's grabbed origin fixed.
                            self.slider_pointer_anchor = Some(SliderPointerAnchor::Surface {
                                origin: pointer_axis,
                                target,
                                scale,
                            });
                        }
                        match self.slider_pointer_anchor {
                            Some(SliderPointerAnchor::Surface {
                                origin,
                                target,
                                scale,
                            }) => target + (pointer_axis - origin) / scale,
                            _ => coordinate / length,
                        }
                    } else if node.style.layout.slider_content_box {
                        let fraction = if length > 0. {
                            point / f64::from(length)
                        } else {
                            let current = range.fraction();
                            if from_end { 1. - current } else { current }
                        };
                        if from_end { 1. - fraction } else { fraction }
                    } else {
                        SliderTrack::new(engine.theme(), length, from_end).fraction(point)
                    };
                    let value = range.min + t.clamp(0., 1.) * (range.max - range.min);
                    if let Some(high) = range.high {
                        let low = engine.pending_value(entity).unwrap_or(range.value);
                        let high = engine.pending_high_value(entity).unwrap_or(high);
                        let track = SliderTrack::new(engine.theme(), length, from_end);
                        if start
                            && low == high
                            && (point - f64::from(track.position(range.fraction_of(low)))).abs()
                                <= f64::from(track.knob_width / 2.)
                        {
                            // Both thumbs occupy the hit box. Show the upper one held
                            // until motion from the actual press reaches a new value.
                            self.slider_pointer_anchor =
                                Some(SliderPointerAnchor::CoincidentThumbs { fraction: t });
                            self.slider_thumbs.insert(entity, 1);
                        }
                        let picked = match self.slider_pointer_anchor {
                            Some(SliderPointerAnchor::CoincidentThumbs { fraction }) => {
                                let to = range
                                    .snap_to_grid(low + (t - fraction) * (range.max - range.min));
                                (to != low).then_some(usize::from(to > low))
                            }
                            _ if start => Some(usize::from(
                                (value - high).abs() < (value - low).abs() || value > high,
                            )),
                            _ => self.slider_thumbs.get(&entity).copied(),
                        };
                        if let Some(thumb) = picked {
                            if start || self.slider_pointer_anchor.is_some() {
                                self.slider_pointer_anchor = None;
                                self.slider_thumbs.insert(entity, thumb);
                                let endpoint = if thumb == 0 {
                                    plico::SliderThumb::Minimum
                                } else {
                                    plico::SliderThumb::Maximum
                                };
                                self.focused =
                                    engine.range_thumb(entity, endpoint).or(Some(entity));
                                self.focus_visible = false;
                            }
                            let value = range.snap_to_grid(value);
                            if thumb == 0 {
                                engine.queue_value(entity, value.clamp(range.min, high));
                            } else {
                                engine.queue_high_value(entity, value.clamp(low, range.max));
                            }
                        }
                    } else {
                        if start {
                            self.focused = Some(entity);
                            self.focus_visible = false;
                        }
                        engine.queue_value(
                            entity,
                            if node.kind == Kind::Slider {
                                range.snap_to_grid(value)
                            } else {
                                range.normalize(value)
                            },
                        );
                    }
                }
                if pointer.phase == PointerPhase::Up {
                    self.slider_drag = None;
                    self.slider_pointer_anchor = None;
                    self.pressed = None;
                }
                Some(response())
            }
            UiEvent::Key(key) if key.phase == KeyPhase::Down => {
                let focused = self.focused.filter(|e| enabled(self, *e))?;
                let (entity, focused_thumb) = engine
                    .range_owner(focused)
                    .map_or((focused, None), |(owner, thumb)| (owner, Some(thumb)));
                let node = engine.node(entity)?;
                if node.style.split_axis.is_some() {
                    return None;
                }
                let range = node.numeric?;
                let low = engine.pending_value(entity).unwrap_or(range.value);
                if node.style.role == Some(plico::WidgetRole::SpinButton) {
                    if !key.modifiers.is_empty() {
                        return None;
                    }
                    let (forward, backward) =
                        if node.style.layout.direction == plico::Direction::Rtl {
                            ("ArrowLeft", "ArrowRight")
                        } else {
                            ("ArrowRight", "ArrowLeft")
                        };
                    let raw = match key.key.as_str() {
                        "ArrowUp" => low + range.step,
                        "ArrowDown" => low - range.step,
                        key if key == forward => low + range.step,
                        key if key == backward => low - range.step,
                        "Home" => range.min,
                        "End" => range.max,
                        _ => return None,
                    };
                    self.focus_visible = true;
                    engine.queue_value(entity, range.normalize_stepper(raw));
                    return Some(response());
                }
                let arrows_only = range.high.is_some()
                    || (node.kind == Kind::ValueControl
                        && node.style.role == Some(plico::WidgetRole::Slider));
                if (node.kind == Kind::Slider || arrows_only) && !key.modifiers.is_empty() {
                    return None;
                }
                let high = engine.pending_high_value(entity).or(range.high);
                let thumb = focused_thumb.map_or_else(
                    || {
                        high.map_or(0, |_| {
                            self.slider_thumbs.get(&entity).copied().unwrap_or(0).min(1)
                        })
                    },
                    |thumb| usize::from(thumb == plico::SliderThumb::Maximum),
                );
                if high.is_some() {
                    self.slider_thumbs.insert(entity, thumb);
                }
                let value = if thumb == 0 { low } else { high.unwrap_or(low) };
                let delta = range.increment();
                let large_step =
                    if node.kind == Kind::Slider && node.style.slider_grab_width.is_none() {
                        delta.max((range.max - range.min) / 10.)
                    } else if node.style.slider_grab_width.is_some() {
                        (range.max - range.min) / 10.
                    } else {
                        delta * 10.
                    };
                let horizontal_rtl =
                    !range.vertical && grows_from_end(false, node.style.layout.direction);
                let value = match key.key.as_str() {
                    "ArrowLeft" if horizontal_rtl => value + delta,
                    "ArrowRight" if horizontal_rtl => value - delta,
                    "ArrowRight" | "ArrowUp" => value + delta,
                    "ArrowLeft" | "ArrowDown" => value - delta,
                    "PageUp" if !arrows_only => value + large_step,
                    "PageDown" if !arrows_only => value - large_step,
                    "Home" => range.min,
                    "End" => range.max,
                    _ => return None,
                };
                self.focus_visible = true;
                if let Some(high) = high {
                    if thumb == 0 {
                        engine
                            .queue_value(entity, range.snap_to_grid(value).clamp(range.min, high));
                    } else {
                        engine.queue_high_value(
                            entity,
                            range
                                .snap_to_grid(value)
                                .max(low)
                                .clamp(range.min, range.max),
                        );
                    }
                } else {
                    engine.queue_value(
                        entity,
                        if node.kind == Kind::Slider {
                            range.snap_to_grid(value)
                        } else {
                            range.normalize(value)
                        },
                    );
                }
                Some(response())
            }
            _ => None,
        }
    }
}
