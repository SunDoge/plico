use super::{
    INK, LAVENDER, PAPER, VIOLET,
    effects::{age, line, puff, ticks},
};
use plico::drawing::{Drawing, Point};
use plico_tree::prelude::*;

#[derive(Clone, Copy, PartialEq)]
struct Dust {
    start: Duration,
    x: f64,
}

#[derive(Default)]
struct InputState {
    focused: bool,
    focus_at: Option<Duration>,
    pending_dust: Option<Duration>,
    edited_at: Option<Duration>,
    dust: Vec<Dust>,
}

/// Text field with caret dust. Returns true when the text changes.
#[rustfmt::skip]
pub fn dust_input<'a>(
    label: &'a str,
    value: &'a mut String,
    placeholder: &'a str,
) -> impl Component<Response = bool> + 'a {
    component_view(move |ui| {
        let mut changed = false;
        ui.local(InputState::default, |state, ui| {
            let now = ui.now();
            let calm = ui.reduced_motion();
            crate::artwork(ui, [20., 91., 224., 50.], |ui| {
                box_().absolute(24., 96.).size(224., 50.).radius(14.).background(LAVENDER).show(ui);
                let scale = age(ui, state.edited_at, 0.24).map_or(1., |t| 1. - 0.018 * (t * 31.).sin() * (-t * 9.).exp())
                    as f32;
                column().absolute(20., 91.).size(224., 50.).scale(scale).show(ui, |ui| {
                    let (id, response) = text_input(label, value).size(224., 50.).padding_x(15.).radius(14.)
                        .border(2.7, if state.focused { VIOLET } else { INK }).background(PAPER).color(INK)
                        .font_size(16.).placeholder(placeholder).rebuild_on_focus(true).show_id(ui);

                    changed = response.changed();
                    if state.focused != response.focused {
                        state.focused = response.focused;
                        state.focus_at = (state.focused && !calm).then_some(now);
                        ui.request_rebuild();
                    }
                    if calm {
                        state.dust.clear();
                        state.pending_dust = None;
                        state.edited_at = None;
                        state.focus_at = None;
                        return;
                    }

                    if response.changed() {
                        state.pending_dust = Some(now);
                        state.edited_at = Some(now);
                        ui.request_animation_frame();
                    } else if let Some(start) = state.pending_dust {
                        if let Some([x, ..]) = ui.text_input_caret(id) {
                            state.dust.push(Dust {
                                start,
                                x: (20. + f64::from(x)).clamp(23., 241.),
                            });
                            state.pending_dust = None;
                        } else if now.saturating_sub(start) < Duration::from_millis(100) {
                            ui.request_animation_frame();
                        } else {
                            state.pending_dust = None;
                        }
                    }
                });
                let focus = age(ui, state.focus_at, 0.5);
                let mut dust = Vec::new();
                state.dust.retain(|particle| now.saturating_sub(particle.start) < Duration::from_millis(420));
                for particle in &state.dust {
                    if let Some(t) = age(ui, Some(particle.start), 0.42) {
                        dust.push((particle.x, t));
                    }
                }
                if focus.is_some() || !dust.is_empty() {
                    canvas((focus, dust), paint_dust).absolute(0., 0.).size(264., 218.).show(ui);
                }
            });
        });
        changed
    })
}

fn paint_dust(
    (focus, dust): &(Option<f64>, Vec<(f64, f64)>),
    _: CanvasFrame,
    art: &mut Drawing,
) -> bool {
    if let Some(t) = *focus {
        ticks(art, Point::new(236., 91.), t, -1.05);
    }
    for (i, &(x, t)) in dust.iter().enumerate() {
        let point = Point::new(x, 133.);
        puff(art, point, 6., t / 0.42, i);
        if i % 3 == 0 {
            line(
                art,
                point,
                Point::new(x + t * 24., point.y - 8.),
                VIOLET,
                (0.42 - t) * 3.,
            );
        }
    }
    false
}
