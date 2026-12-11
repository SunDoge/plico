//! A code sample switcher with one selection indicator and linewise copy feedback.

use std::time::Duration;

use plico_tree::{
    prelude::*,
    widgets::interaction::{interaction_card, sliding_segments},
};

use super::{beat, caption, heading};

const LANGUAGES: &[&str] = &["Node.js", "Python", "Go", "cURL"];
const CODE: [&str; 4] = [
    "import { Pulse } from '@pulse/node'\n\nconst pulse = new Pulse()\nawait pulse.track('signup', {\n  plan: 'pro',\n  seats: 12,\n})",
    "from pulse import Pulse\n\nclient = Pulse()\nclient.track('signup', {\n    'plan': 'pro',\n    'seats': 12,\n})",
    "client := pulse.New()\n\nerr := client.Track(ctx, pulse.Event{\n    Name: \"signup\",\n    Props: map[string]any{\n        \"plan\": \"pro\",\n        \"seats\": 12,\n    },\n})",
    "curl -X POST /v1/track \\\n  -H 'Content-Type: application/json' \\\n  -d '{\"event\":\"signup\",\n       \"plan\":\"pro\",\"seats\":12}'",
];
const SWITCH: f32 = 0.113;
const COPY: f32 = 0.91;
const LABEL: f32 = 0.30;
const CODE_FONT: f32 = 13.;

#[derive(Default)]
pub(super) struct Snippet {
    language: usize,
    copied: Option<Duration>,
}

impl Snippet {
    #[component]
    #[rustfmt::skip]
    pub(super) fn show(
        &mut self,
        ui: &mut Ui<'_>,
        phase: Option<f32>,
        clipboard: &mut Option<String>,
    ) {
        let now = ui.now();
        let reduced = ui.display_preferences().reduce_motion;
        let mut selected = phase.map_or(self.language, |p| if p < SWITCH { 2 } else { 0 });
        let duration = Animation::tween(Duration::from_millis(230), Easing::EaseOut);
        let tab = if let Some(p) = phase {
            if reduced { selected as f32 } else { 2. * (1. - beat(p, SWITCH, 0.17)) }
        } else {
            ui.animate_to(selected as f32, duration)
        };
        let extra = if let Some(p) = phase {
            if reduced { f32::from(selected == 2) } else { 1. - beat(p, SWITCH, 0.27) }
        } else {
            ui.animate_to_keyed("snippet height", f32::from(selected == 2), duration)
        };
        let copy_age = if let Some(p) = phase {
            (p >= COPY).then_some(p - COPY)
        } else {
            self.copied.map(|start| now.saturating_sub(start).as_secs_f32()).filter(|p| *p < 2.)
        };
        if let Some(start) = self.copied.filter(|_| phase.is_none()) {
            let cutoff = start + Duration::from_secs(2);
            if now >= cutoff {
                self.copied = None;
            } else if copy_age.is_some_and(|p| p < 0.45) && !reduced {
                ui.request_rebuild_at(now + Duration::from_millis(16));
            } else {
                ui.request_rebuild_at(cutoff);
            }
        }

        interaction_card(496.).height(367. + 39. * extra).padding(21.).gap(10.).show(ui, |ui| {
            row().width_full().height(27.).align(Align::Center).gap(8.).show(ui, |ui| {
                heading("Send your first event").grow(1.).show(ui);
                caption("POST /v1/track").font_family("monospace").show(ui);
            });
            caption("The SDKs read PULSE_KEY from your environment.").show(ui);
            column().width_full().grow(1.).min_height(0.).padding(10.).gap(6.).background(Color::Surface)
                .radius(12.).clip(true).show(ui, |ui| {
                    row().width_full().height(30.).align(Align::Center).gap(8.).show(ui, |ui| {
                        column().width(260.).max_width(Length::Percent(73.)).height_full().show(ui, |ui| {
                            sliding_segments(ui, &mut selected, LANGUAGES, tab, 30., &[]);
                        });
                        spacer().grow(1.).show(ui);
                        let copied = copy_age.is_some_and(|age| reduced || age >= LABEL);
                        if component_view(|ui| copy_button(ui, copied, copy_age)).show(ui).clicked()
                            && phase.is_none()
                        {
                            *clipboard = Some(CODE[selected].into());
                            self.copied = Some(now);
                            ui.request_rebuild_at(now + Duration::from_millis(16));
                            ui.request_rebuild();
                        }
                    });
                    column().width_full().grow(1.).min_height(0.).position(Position::Relative).clip(true)
                        .show(ui, |ui| {
                            for (index, _) in CODE.iter().enumerate() {
                                let active = index == selected;
                                let layer = if phase.is_none() && !reduced {
                                    ui.animate_to_keyed(("snippet layer", index), f32::from(active), duration)
                                } else {
                                    f32::from(active)
                                };
                                let progress = if let Some(p) = phase.filter(|_| !reduced) {
                                    if index == 2 {
                                        1. - beat(p, SWITCH, 0.105)
                                    } else if index == 0 { beat(p, SWITCH + 0.073, 0.26) } else { 0. }
                                } else {
                                    layer
                                };
                                if active || progress > 0.005 {
                                    column().key(index).absolute(0., 0.).width_full().show(
                                        ui,
                                        |ui| {
                                            component_view(|ui| {
                                                code_rows(ui, index, active, progress, copy_age, reduced)
                                            }).show(ui);
                                        },
                                    );
                                }
                            }
                        });
                });
        });
        if phase.is_none() && self.language != selected {
            self.language = selected;
            self.copied = None;
            ui.request_rebuild();
        }
    }
}

#[component]
#[rustfmt::skip]
fn copy_button(ui: &mut Ui<'_>, copied: bool, age: Option<f32>) -> Response {
    let label = if copied { "Copied" } else { "Copy" };
    let check = age.is_some_and(|p| p >= 0.06);
    let visible_label = if ui.display_preferences().reduce_motion {
        label
    } else {
        match age {
            Some(p) if (0.20..0.31).contains(&p) => "Cop",
            Some(p) if (0.31..0.36).contains(&p) => "Copi",
            Some(p) if (0.36..0.40).contains(&p) => "Copie",
            _ => label,
        }
    };
    button_base(label).width(75.).height(28.).radius(8.).padding_x(6.).align(Align::Center).justify(Justify::Center)
        .background(if age.is_some() { Color::Panel } else { Color::Surface }).show_children(ui, |ui| {
            row().gap(5.).align(Align::Center).show(ui, |ui| {
                if check {
                    text("✓").font_size(13.).color(Color::Literal(0x5276c3)).semantic_hidden().show(ui);
                } else {
                    icon(&crate::icons::COPY).size(12., 12.).color(Color::Muted).show(ui);
                }
                text(visible_label).font_size(11.).color(Color::Foreground).semantic_hidden().show(ui);
            });
        }).response
}

#[component]
#[rustfmt::skip]
fn code_rows(
    ui: &mut Ui<'_>,
    index: usize,
    active: bool,
    progress: f32,
    copy_age: Option<f32>,
    reduced: bool,
) {
    column().width_full().align(Align::Start).gap(0.).show(ui, |ui| {
        for (row, line) in CODE[index].split('\n').enumerate() {
            let opacity = if reduced {
                f32::from(active)
            } else if active {
                beat(progress, row as f32 * 0.035, 0.68)
            } else {
                beat(progress, 0.10 + row as f32 * 0.020, 0.76)
            };
            let selection = if active {
                copy_age.map_or(0., |p| {
                    if reduced { 1. } else { beat(p, row as f32 * 0.024, 0.14) }
                })
            } else {
                0.
            };
            let line = if line.is_empty() { " " } else { line };
            let quoted = quoted_strings(line);
            column().key(row).height(22.).position(Position::Relative).justify(Justify::Center)
                .translate(0., if reduced { 0. } else { 3. * (1. - opacity) }).opacity(opacity).show(ui, |ui| {
                    if selection > 0. {
                        box_().absolute(0., 1.).width(Length::Percent(100. * selection)).height(20.).radius(3.)
                            .background(Color::Rgba(0x94aff25f)).show(ui);
                    }
                    let code = text(line).font_family("monospace").font_size(CODE_FONT).spans(&quoted);
                    if active {
                        code.show(ui);
                    } else {
                        code.semantic_hidden().show(ui);
                    }
                });
        }
    });
}

fn quoted_strings(line: &str) -> Vec<plico::TextSpan> {
    let mut spans = Vec::new();
    let mut open = None;
    for (at, character) in line.char_indices() {
        if !matches!(character, '\'' | '"') {
            continue;
        }
        if let Some((start, delimiter)) = open {
            if character == delimiter {
                spans.push(plico::TextSpan {
                    range: start..at + character.len_utf8(),
                    weight: 550,
                    italic: false,
                    font_size_percent: None,
                    strikethrough: false,
                    color: Some(Color::Literal(0x4166aa)),
                });
                open = None;
            }
        } else {
            open = Some((at, character));
        }
    }
    spans
}
