//! Gallery supplies the sample data, controls and presentation around Sakuga.
use plico::NumericRange;
use plico_tree::prelude::*;

const PAPER: Color = Color::Literal(0xffffff);
const INK: Color = Color::Literal(0x1d1a4a);

fn sample(ui: &mut Ui<'_>, x: f32, y: f32, draw: impl FnOnce(&mut Ui<'_>)) {
    column()
        .size(264., 218.)
        .background(PAPER)
        .radius(14.)
        .clip(true)
        .show(ui, |ui| {
            column().absolute(x, y).show(ui, draw);
        });
}

#[component]
pub(super) fn retained_impact_demo(ui: &mut Ui<'_>) {
    sample(ui, 57., 91., |ui| {
        plico_sakuga::impact_button("Confirm", false).show(ui);
    });
}

#[component]
pub(super) fn retained_checkbox_demo(ui: &mut Ui<'_>) {
    sample(ui, 48., 93., |ui| {
        ui.local_value(false, |value, ui| {
            plico_sakuga::slash_checkbox("Remember me", value).show(ui);
        });
    });
}

#[component]
pub(super) fn retained_switch_demo(ui: &mut Ui<'_>) {
    column()
        .size(198., 218.)
        .background(PAPER)
        .radius(14.)
        .show(ui, |ui| {
            column().absolute(45., 92.).show(ui, |ui| {
                ui.local_value(false, |value, ui| {
                    plico_sakuga::splash_switch("Notifications", value).show(ui);
                });
            });
        });
}

#[component]
pub(super) fn retained_slider_demo(ui: &mut Ui<'_>) {
    sample(ui, 16., 68., |ui| {
        ui.local_value(30., |value, ui| {
            plico_sakuga::speed_slider("Volume", value).show(ui);
        });
    });
}

#[component]
pub(super) fn retained_radio_demo(ui: &mut Ui<'_>) {
    sample(ui, 52., 53., |ui| {
        ui.local_value(0usize, |value, ui| {
            plico_sakuga::pop_radio(&["Small", "Medium", "Large"], value).show(ui);
        });
    });
}

#[component]
pub(super) fn retained_rating_demo(ui: &mut Ui<'_>) {
    sample(ui, 22., 99., |ui| {
        ui.local_value(0usize, |value, ui| {
            plico_sakuga::stars_rating("Rating", value).show(ui);
        });
    });
}

#[component]
pub(super) fn retained_input_demo(ui: &mut Ui<'_>) {
    sample(ui, 20., 91., |ui| {
        ui.local(String::new, |value, ui| {
            plico_sakuga::dust_input("Message", value, "Type something…").show(ui);
        });
    });
}

#[component]
pub(super) fn retained_tooltip_demo(ui: &mut Ui<'_>) {
    sample(ui, 111., 130., |ui| {
        plico_sakuga::speech_tooltip("Help", "Helpful hint!").show(ui);
    });
}

#[component]
pub(super) fn retained_tabs_demo(ui: &mut Ui<'_>) {
    sample(ui, 20., 95., |ui| {
        ui.local_value(0usize, |index, ui| {
            plico_sakuga::streak_tabs("Project", &["Overview", "Files", "Notes"], index).show(ui);
            let panels = ["Project overview", "Project files", "Project notes"];
            column()
                .absolute(0., 63.)
                .child(text(panels[*index]).font_size(13.).color(INK))
                .show(ui);
        });
    });
}

#[component]
pub(super) fn retained_toast_demo(ui: &mut Ui<'_>) {
    ui.local(plico_sakuga::StreakToast::default, |toast, ui| {
        column()
            .size(264., 218.)
            .background(PAPER)
            .radius(14.)
            .clip(true)
            .show(ui, |ui| {
                if button("Notify")
                    .absolute(77., 168.)
                    .size(110., 44.)
                    .show(ui)
                    .clicked()
                {
                    toast.notify("Saved successfully!");
                }
                column()
                    .absolute(23., 83.)
                    .show(ui, |ui| toast.show(ui, "Dismiss toast"));
            });
    });
}

fn ease_out(t: f64) -> f64 {
    1. - (1. - t.clamp(0., 1.)).powi(3)
}

const PLAY_SECONDS: f64 = 3.5;

#[derive(Default)]
struct Playback {
    playing_since: Option<(Duration, f64)>,
    value: f64,
    target: f64,
    manual: Option<(Duration, f64)>,
}

impl Playback {
    fn sample(&mut self, now: Duration, calm: bool) {
        if let Some((start, base)) = self.playing_since {
            let elapsed = (base + now.saturating_sub(start).as_secs_f64()).min(PLAY_SECONDS);
            self.value = ease_out(elapsed / PLAY_SECONDS);
            self.target = self.value;
            if elapsed >= PLAY_SECONDS {
                self.playing_since = None;
            }
        } else if let Some((at, from)) = self.manual {
            let t = if calm {
                1.
            } else {
                (now.saturating_sub(at).as_secs_f64() / 0.13).min(1.)
            };
            self.value = from + (self.target - from) * ease_out(t);
            if t >= 1. {
                self.value = self.target;
                self.manual = None;
            }
        }
    }

    fn toggle_play(&mut self, now: Duration) {
        if self.playing_since.take().is_some() {
            return;
        }
        if self.target >= 1. {
            self.value = 0.;
            self.target = 0.;
        }
        let elapsed = PLAY_SECONDS * (1. - (1. - self.value).cbrt());
        self.playing_since = Some((now, elapsed));
        self.manual = None;
    }
}

#[component]
#[rustfmt::skip]
pub(crate) fn retained_progress_demo(ui: &mut Ui<'_>) {
    ui.local(Playback::default, |state, ui| {
        let now = ui.now();
        let calm = ui.reduced_motion();
        let previous = state.value;
        state.sample(now, calm);
        if state.value == 1. && previous < 1. {
            ui.announce("Upload complete");
        }
        if state.playing_since.is_some() && calm {
            ui.request_rebuild_at(now + Duration::from_millis(150));
        } else if state.playing_since.is_some() || state.manual.is_some() {
            ui.request_animation_frame();
        }

        column().size(264., 218.).position(Position::Relative).background(PAPER).radius(14.).show(ui, |ui| {
            column().absolute(22., 107.).show(ui, |ui| {
                plico_sakuga::storm_progress("Upload", state.value).show(ui);
            });
            column().absolute(22., 133.).show(ui, |ui| {
                if state.value == 1. {
                    text("Complete ✓").font_size(14.).weight(760).color(INK).show(ui);
                } else {
                    fmt!("{:.0}%", state.value * 100.).font_size(14.).weight(760).color(INK).show(ui);
                }
            });
            let range = NumericRange::new(state.target, 0. ..=1., 0.01);
            let mut desired = range.snap_to_grid(state.target);
            if slider("Upload completion", &mut desired, range.min..=range.max).step(range.step).absolute(91., 163.)
                .size(149., 43.).show(ui).changed()
            {
                state.playing_since = None;
                state.target = desired;
                state.manual = Some((now, state.value));

                ui.request_rebuild();
            }
            button(if state.playing_since.is_some() { "Pause" } else { "Play" }).absolute(23., 165.).size(60., 40.)
                .on_click(|| state.toggle_play(now)).show(ui);
        });
    });
}

#[plico_tree::component]
#[rustfmt::skip]
pub(super) fn retained_page(ui: &mut plico_tree::Ui<'_>) {
    use plico_tree::prelude::*;
    type Demo = fn(&mut Ui<'_>);
    let demos: [(&str, Demo); 11] = [
        ("Button", retained_impact_demo),
        ("Switch", retained_switch_demo),
        ("Slider", retained_slider_demo),
        ("Checkbox", retained_checkbox_demo),
        ("Radio", retained_radio_demo),
        ("Input", retained_input_demo),
        ("Tabs", retained_tabs_demo),
        ("Progress", retained_progress_demo),
        ("Rating", retained_rating_demo),
        ("Toast", retained_toast_demo),
        ("Tooltip", retained_tooltip_demo),
    ];
    scroll().size_full().show(ui, |ui| {
        column().width_full().padding(24.).gap(18.).show(ui, |ui| {
            text("Sakuga VFX").font_size(28.).weight(750).show(ui);
            row().gap(12.).wrap(true).show(ui, |ui| {
                for (name, demo) in demos {
                    column().key(name).width(264.).gap(7.).padding_bottom(7.).show(ui, |ui| {
                        text(name).font_size(13.).weight(650).color(Color::Muted).show(ui);
                        column().width(264.).align(Align::Center).show(ui, |ui| {
                            demo(ui);
                        });
                    });
                }
            });
        });
    });
}
