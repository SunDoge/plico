//! Local demonstration credentials. Only a revealed key can be copied.
use std::time::Duration;

use plico_tree::{
    prelude::*,
    widgets::{DisclosurePose, TextHighlight, disclosure_panel, interaction::interaction_card},
};

use super::{action, beat, caption, heading, primary};

const MASK_AT: f32 = 1.06;
const COLLAPSE_AT: f32 = 1.665;

const KEYS: &[(&str, &str, &str)] = &[
    (
        "Mobile app",
        "demo_live_L7PtMP4c3D2tZE4bhwNEy0h",
        "Created just now · Last used just now",
    ),
    (
        "Production server",
        "demo_live_sunstone_8f2a",
        "Created Oct 2 · Last used 3h ago",
    ),
    (
        "Staging",
        "demo_test_wildflower_c41d",
        "Created Sep 14 · Never used",
    ),
];

#[derive(Default)]
pub(super) struct Credentials {
    selected: Option<usize>,
    copied: Option<usize>,
    extra: bool,
}

impl Credentials {
    #[component]
    #[rustfmt::skip]
    pub(super) fn show(
        &mut self,
        ui: &mut Ui<'_>,
        phase: Option<f32>,
        clipboard: &mut Option<String>,
    ) {
        let selected = phase.map_or(self.selected, |p| (p < MASK_AT).then_some(0));
        let reduced = ui.display_preferences().reduce_motion;
        let recorded = phase.filter(|_| !reduced).map(KeyPose::recorded);
        let card_height = if phase.is_some() {
            339. + 54. * recorded.map_or(f32::from(selected.is_some()), |pose| pose.extent)
        } else {
            393.
        };
        let motion = Animation {
            spring: SpringOptions {
                duration: Duration::from_millis(220),
                ..SpringOptions::SMOOTH
            },
            ..Animation::SMOOTH
        };
        interaction_card(496.).height(card_height).padding_x(6.).padding_top(24.).padding_bottom(10.).gap(23.)
            .radius(24.).show(ui, |ui| {
                row().width_full().padding_x(18.).align(Align::Center).show(ui, |ui| {
                    column().grow(1.).gap(4.).show(ui, |ui| {
                        heading("API keys").font_size(17.).show(ui);
                        caption(if self.extra { "4 of 4 keys active" } else { "3 of 4 keys active" }).font_size(14.)
                            .show(ui);
                    });
                    if action("+ Create key").height(32.).background(Color::Surface).disabled(
                        self.extra
                            || selected.is_some()
                            || phase.is_some_and(|p| p < COLLAPSE_AT),
                    ).show(ui).clicked()
                    {
                        self.extra = true;
                        self.selected = Some(3);
                        self.copied = None;
                        ui.request_rebuild();
                    }
                });
                scroll().width_full().height(0.).grow(1.).show(ui, |ui| {
                    column().width_full().gap(2.).show(ui, |ui| {
                        let extra = self.extra.then_some((
                            "Development",
                            "demo_test_sage_e025",
                            "Created today · Never used",
                        ));
                        for (index, (name, key, detail)) in
                            KEYS.iter().copied().chain(extra).enumerate()
                        {
                            let exposed = selected == Some(index);
                            let copied = self.copied == Some(index)
                                || phase.is_some_and(|p| index == 0 && p > 0.04);
                            let pose = match phase {
                                Some(_) if index == 0 => recorded
                                    .unwrap_or_else(|| KeyPose::interactive(f32::from(exposed))),
                                Some(_) => KeyPose::interactive(f32::from(exposed)),
                                None => KeyPose::interactive(ui.animate_to_keyed(("key expansion", index),
                                    f32::from(exposed), motion)),
                            };
                            let expanded = pose.extent > 0.002;
                            let prefix = if index < 2 { "demo_live_" } else { "demo_test_" };
                            let suffix = &key[key.len() - 4..];
                            let masked = format!("{prefix}••••{suffix}");
                            column().key(name).width_full().position(Position::Relative).padding_y(8.).gap(0.)
                                .radius(13.).background(ui.theme().with_alpha(Color::Surface, pose.plate))
                                .show(ui, |ui| {
                                    row().width_full().height(31.).padding_x(18.).align(Align::Center).gap(7.)
                                        .show(ui, |ui| {
                                            text(name).font_size(15.).weight(575).grow(1.).show(ui);
                                            if exposed {
                                                if primary(if copied { "✓ Copied" } else { "Copy" }).width(110.)
                                                    .height(29.).show(ui).clicked()
                                                {
                                                    *clipboard = Some(key.into());
                                                    self.copied = Some(index);
                                                    ui.request_rebuild();
                                                }
                                            } else if pose.actions > 0.005 && (copied || expanded) {
                                                column().width(110.).height(29.).radius(9.).justify(Justify::Center)
                                                    .align(Align::Center).opacity(pose.actions)
                                                    .background(Color::Literal(0x1c1d1b)).show(ui, |ui| {
                                                        text(if copied { "✓ Copied" } else { "Copy" }).font_size(13.)
                                                            .color(Color::Literal(0xffffff)).semantic_hidden().show(ui);
                                                    });
                                            } else if index == 1
                                                && let Some(p) = phase
                                            {
                                                let hover = beat(p, 1.26, 0.15)
                                                    * (1. - beat(p, 1.76, 0.16));
                                                if hover > 0.005 {
                                                    column().height(24.).padding_x(8.).radius(6.)
                                                        .border(1., Color::Border).background(Color::Panel)
                                                        .justify(Justify::Center).opacity(hover).show(ui, |ui| {
                                                            text("Revoke").font_size(12.).color(Color::Muted)
                                                                .semantic_hidden().show(ui);
                                                        });
                                                }
                                            }
                                        });
                                    disclosure_panel(
                                        ui,
                                        exposed,
                                        DisclosurePose {
                                            extent: pose.extent,
                                            opacity: pose.ink,
                                        },
                                        |ui| {
                                            component_view(|ui| {
                                                key_strip(ui, if exposed { key } else { &masked }, exposed, pose)
                                            }).show(ui);
                                        },
                                    );
                                    row().width_full().height(27.).padding_x(18.).align(Align::Center).gap(5.)
                                        .show(ui, |ui| {
                                            let note = copied && expanded && pose.actions > 0.12;
                                            text(if note { "Copied. Keep it somewhere safe." } else { detail })
                                                .font_size(13.).color(Color::Muted).opacity(if note {
                                                pose.actions
                                            } else if expanded { 1. - pose.plate } else { 1. }).grow(1.).show(ui);
                                            if exposed {
                                                if action("Done").height(26.).background(Color::Panel)
                                                    .border(1., Color::Border).show(ui).clicked()
                                                {
                                                    self.selected = None;
                                                    ui.request_rebuild();
                                                }
                                            } else if pose.actions > 0.005 {
                                                column().height(26.).padding_x(12.).radius(7.).border(1., Color::Border)
                                                    .background(Color::Panel).opacity(pose.actions)
                                                    .justify(Justify::Center).show(ui, |ui| {
                                                        text("Done").font_size(12.).semantic_hidden().show(ui);
                                                    });
                                            } else if !expanded
                                                && button_base(masked.as_str()).aria_label(format!("Reveal {name}"))
                                                    .padding(0.).height(25.).radius(6.).show_children(ui, |ui| {
                                                        text(masked.as_str()).font_family("monospace").font_size(14.)
                                                            .show(ui);
                                                    }).clicked()
                                            {
                                                self.selected = Some(index);
                                                self.copied = None;
                                                ui.request_rebuild();
                                            }
                                        });
                                    if pose.transferring && expanded {
                                        column().absolute(0., 45.).width_full().padding_x(18.).align(Align::End)
                                            .translate(0., 7. * pose.extent).show(ui, |ui| {
                                                key_text(&masked).semantic_hidden().show(ui);
                                            });
                                    }
                                });
                        }
                    });
                });
            });
    }
}

#[derive(Clone, Copy)]
struct KeyPose {
    extent: f32,
    plate: f32,
    actions: f32,
    ink: f32,
    transferring: bool,
    mask: Option<f32>,
    selection: f32,
}

impl KeyPose {
    fn interactive(extent: f32) -> Self {
        let extent = extent.clamp(0., 1.);
        Self {
            extent,
            plate: extent,
            actions: extent,
            ink: 1.,
            transferring: false,
            mask: None,
            selection: 0.,
        }
    }

    fn recorded(time: f32) -> Self {
        Self {
            extent: 1.
                - Easing::cubic_bezier(0.17, 0.37, 0.25, 1.)
                    .sample(f64::from((time - COLLAPSE_AT) / 0.18)) as f32,
            plate: 1. - beat(time, COLLAPSE_AT, 0.18),
            actions: 1. - beat(time, 1.63, 0.17),
            ink: 1. - beat(time, 1.72, 0.12),
            transferring: time >= COLLAPSE_AT,
            mask: (time >= MASK_AT).then(|| beat(time, MASK_AT, 0.32)),
            selection: beat(time, 0.01, 0.07) * (1. - beat(time, 0.17, 0.17)),
        }
    }
}

#[component]
#[rustfmt::skip]
fn key_strip(ui: &mut Ui<'_>, value: &str, exposed: bool, pose: KeyPose) {
    let selection = [TextHighlight {
        range: 0..value.len(),
        color: ui.theme().with_alpha(Color::Literal(0xb4c4ed), 0.55 * pose.selection),
        radius: 2.,
    }];
    column().width_full().padding_x(8.).padding_top(3.).padding_bottom(15.).show(ui, |ui| {
        column().width_full().height(36.).padding_x(9.).radius(8.).border(1., Color::Border)
            .background(Color::Panel).align(Align::End).justify(Justify::Center).show(ui, |ui| {
                if let Some(progress) = pose.mask.filter(|progress| *progress < 1.) {
                    let (prefix, suffix) = value.split_once("••••").unwrap_or_default();
                    row().max_width(Length::Percent(100.)).clip(true).height(24.).align(Align::Center)
                        .show(ui, |ui| {
                            key_text(prefix).semantic_hidden().show(ui);
                            // Only synthetic glyphs are present while the masked parts move.
                            mask_segment(ui, "r2Xp7mQ3s", progress, false);
                            key_text("••••").opacity(0.42 + 0.58 * progress).semantic_hidden().show(ui);
                            mask_segment(ui, "hB9N2twx4", progress, true);
                            key_text(suffix).semantic_hidden().show(ui);
                        });
                } else if !pose.transferring {
                    key_text(value).ellipsis(true).selectable(exposed).highlights(&selection).show(ui);
                }
            });
    });
}

#[component]
fn mask_segment(ui: &mut Ui<'_>, glyphs: &str, progress: f32, right: bool) {
    const NATURAL_WIDTH: f32 = 76.;
    let width = NATURAL_WIDTH * (1. - progress);
    column()
        .width(width)
        .height(22.)
        .position(Position::Relative)
        .clip(true)
        .show(ui, |ui| {
            column()
                .absolute(if right { width - NATURAL_WIDTH } else { 0. }, 0.)
                .width(NATURAL_WIDTH)
                .blur(2.3 * progress)
                .opacity(1. - 0.45 * progress)
                .show(ui, |ui| {
                    key_text(glyphs).semantic_hidden().show(ui);
                });
        });
}

fn key_text(value: &str) -> plico_tree::widgets::Text<'_> {
    text(value)
        .font_family("monospace")
        .font_size(14.)
        .wrap(false)
}
