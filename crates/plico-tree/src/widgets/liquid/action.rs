//! Action optics migrated from Plico's original Liquid Glass control.

use std::time::Duration;

use plico::{Easing, OpticalSpring, materials::action_icon_shader};

use crate::{
    Align, Color, Justify, LiquidGlass, NodeId, Ui,
    widgets::{button_base, column, glass_surface::paint_glass, row, shader, text},
};

use super::{ActionState, spring};

/// Morphing glass action button with idle, working and success states.
pub fn action_button(ui: &mut Ui<'_>, label: &str, state: ActionState) -> bool {
    let display = match state {
        ActionState::Idle => label,
        ActionState::Pending => "Working…",
        ActionState::Success => "Done",
    };
    show(ui, label, display, state, state == ActionState::Pending)
}

/// Morphing glass action button with an application-supplied label for each state.
pub fn action_button_with_label(ui: &mut Ui<'_>, label: &str, state: ActionState) -> bool {
    show(ui, label, label, state, state != ActionState::Idle)
}

struct Motion {
    id: Option<NodeId>,
    state: ActionState,
    started: Option<Duration>,
    previous: Duration,
    hovered: bool,
    pressed: bool,
    width: OpticalSpring,
    height: OpticalSpring,
    pressure: OpticalSpring,
    scale: OpticalSpring,
    nod: f32,
    closing: f32,
}

impl Motion {
    fn new(state: ActionState, now: Duration) -> Self {
        Self {
            id: None,
            state,
            started: (state == ActionState::Pending).then_some(now),
            previous: now,
            hovered: false,
            pressed: false,
            width: OpticalSpring::default(),
            height: OpticalSpring::default(),
            pressure: OpticalSpring::default(),
            scale: OpticalSpring::default(),
            nod: 0.,
            closing: f32::from(state != ActionState::Idle),
        }
    }

    fn update(&mut self, state: ActionState, now: Duration, width: f32, reduced: bool) -> Optics {
        if self.state != state {
            self.started = Some(now);
            self.state = state;
            if !reduced && self.hovered {
                self.width.velocity += 24.;
                self.height.velocity += 20.;
            } else if !reduced && state != ActionState::Success {
                self.nod = 0.16;
            }
        }
        let dt = now
            .saturating_sub(self.previous)
            .as_secs_f32()
            .min(1. / 30.);
        self.previous = now;
        let elapsed = self
            .started
            .map_or(1., |start| now.saturating_sub(start).as_secs_f32());
        let apart = state == ActionState::Idle && !self.pressed;
        if reduced {
            self.width = OpticalSpring::default();
            self.height = OpticalSpring::default();
            self.pressure = OpticalSpring::default();
            self.scale = OpticalSpring::default();
            self.nod = 0.;
            self.closing = f32::from(!apart);
            return Optics {
                apart,
                elapsed: 2.,
                closing: self.closing,
                ..Optics::default()
            };
        }
        let swelling = state == ActionState::Success && self.started.is_some() && elapsed < 1.14;
        let hover = f32::from(self.hovered || swelling || self.nod > 0.);
        self.nod = (self.nod - dt).max(0.);
        let down = self.pressed || swelling;
        let max_scale = 12. / width.max(1.);
        let target = if down { 0.08_f32 } else { 0.04 * hover };
        let moving = self.scale.step(target.min(max_scale), 16., 0.6, dt)
            | self.pressure.step(f32::from(down), 16., 0.6, dt)
            | self.width.step(hover, 17., 0.42, dt)
            | self.height.step(hover, 12., 0.34, dt);
        self.closing = (self.closing + (if apart { -12. } else { 12. }) * dt).clamp(0., 1.);
        let closing = self.closing != f32::from(!apart);
        let scale = 1. + self.scale.x;
        let k = (1. + 0.08_f32.min(max_scale) * self.pressure.x.clamp(-0.12, 1.15)) / scale;
        Optics {
            apart,
            elapsed,
            scale,
            grow: [
                width * 0.5 * (k - 1.) + 3.84 * self.width.x / scale,
                24. * (k - 1.) + 3.84 * self.height.x / scale,
            ],
            k,
            closing: self.closing,
            pressure: self.pressure.x,
            active: moving
                || closing
                || self.nod > 0.
                || swelling
                || elapsed < 0.54
                || state == ActionState::Pending,
        }
    }
}

struct Optics {
    apart: bool,
    elapsed: f32,
    scale: f32,
    grow: [f32; 2],
    k: f32,
    closing: f32,
    pressure: f32,
    active: bool,
}

impl Default for Optics {
    fn default() -> Self {
        Self {
            apart: true,
            elapsed: 1.,
            scale: 1.,
            grow: [0.; 2],
            k: 1.,
            closing: 0.,
            pressure: 0.,
            active: false,
        }
    }
}

#[rustfmt::skip]
fn show(ui: &mut Ui<'_>, label: &str, display: &str, state: ActionState, disabled: bool) -> bool {
    let now = ui.now();
    let reduced = ui.display_preferences().reduce_motion;
    ui.local(
        || Motion::new(state, now),
        |motion, ui| {
            let width = motion.id.and_then(|id| ui.rect_of(id)).map_or(200., |rect| rect.width() as f32);
            let optics = motion.update(state, now, width, reduced);
            if optics.active {
                ui.request_animation_frame();
            }
            let motion_params = if optics.apart { spring(5., 0.72) } else { spring(13., 0.7) };
            let separation = ui.animate_to(f32::from(optics.apart), motion_params).clamp(0., 1.06);
            let swap = Easing::cubic_bezier(0.2, 0.8, 0.2, 1.).sample(f64::from((optics.elapsed / 0.38).min(1.))) as f32;
            let spacer = match state {
                ActionState::Idle => swap,
                ActionState::Pending => 1. - swap,
                ActionState::Success => 0.,
            };
            let (id, activation) = button_base(label).height(48.).radius(24.).padding(0.).track_hover().track_press()
                .disabled(disabled).show_children_id(ui, |ui| {
                row().height(48.).align(Align::Center).padding_left(24.).padding_right(42. + 36. * spacer)
                    .scale(optics.scale).show(ui, |ui| {
                        let material = LiquidGlass {
                            tint: Color::Foreground,
                            tint_opacity: 1.,
                            fallback: Color::Foreground,
                            ..LiquidGlass::lens()
                        };
                        paint_glass(ui, material, 24., 0., |ui, glass| {
                            glass.droplet_shader_surface(ui.theme(), separation, optics.grow,
                                [optics.k, optics.closing, optics.pressure])
                        }).expect("valid glass action shader");
                        text(display).wrap(false).font_size(15.).weight(600).color(Color::Surface).opacity(swap)
                            .semantic_hidden().show(ui);
                        action_icon(ui, state, optics.elapsed, swap, spacer, reduced);
                    });
            });
            motion.id = Some(id);
            let changed = motion.hovered != activation.response.hovered()
                || motion.pressed != activation.response.pressed();
            motion.hovered = activation.response.hovered();
            motion.pressed = activation.response.pressed();
            if changed {
                ui.request_rebuild();
            }
            activation.clicked()
        },
    )
}

#[rustfmt::skip]
fn action_icon(
    ui: &mut Ui<'_>,
    state: ActionState,
    elapsed: f32,
    opacity: f32,
    spacer: f32,
    reduced: bool,
) {
    let phase = match state {
        ActionState::Idle => 0.,
        ActionState::Pending if reduced => 0.,
        ActionState::Pending => elapsed.rem_euclid(0.8) / 0.8,
        ActionState::Success => Easing::cubic_bezier(0.65, 0., 0.35, 1.)
            .sample(f64::from(((elapsed - 0.12) / 0.42).clamp(0., 1.)))
            as f32,
    };
    let tone = ui.theme().surface;
    let channel = |shift: u32| ((tone >> shift) & 255) as f32 / 255.;
    column().absolute_right(3. * (1. - spacer), 0.).size(48., 48.).align(Align::Center).justify(Justify::Center)
        .translate(0., 4. * (1. - opacity)).opacity(opacity).show(ui, |ui| {
            shader(action_icon_shader()).size(18., 18.).values(&[
                state as u8 as f32,
                phase,
                channel(16),
                channel(8),
                channel(0),
            ]).show(ui).expect("valid glass action icon shader");
        });
}
