//! The checkout example uses local payment fixtures and a retained card picker.

use std::time::Duration;

use plico_tree::{prelude::*, widgets::interaction::interaction_card};

use super::{action, beat, caption, heading};

const DECLINED: f32 = 0.80;
const CHANGE_START: f32 = 1.179;
const SELECT_CARD: f32 = 2.097;

#[derive(Clone, Copy)]
struct Card {
    brand: &'static str,
    digits: &'static str,
    tint: u32,
}

const CARDS: [Card; 4] = [
    Card {
        brand: "Mastercard",
        digits: "8210",
        tint: 0x82729e,
    },
    Card {
        brand: "Amex",
        digits: "1005",
        tint: 0xdaddef,
    },
    Card {
        brand: "Visa",
        digits: "4242",
        tint: 0xedeeeb,
    },
    Card {
        brand: "Visa",
        digits: "6032",
        tint: 0xa8c2cd,
    },
];
const FIRST_CARD: usize = 2;

#[derive(Clone, Copy)]
enum Payment {
    Ready,
    Processing(Duration),
    Declined,
    Paid,
}

pub(super) struct Checkout {
    selected: usize,
    choosing: bool,
    added: bool,
    year: usize,
    payment: Payment,
}

impl Default for Checkout {
    fn default() -> Self {
        Self {
            selected: FIRST_CARD,
            choosing: false,
            added: false,
            year: 1,
            payment: Payment::Ready,
        }
    }
}

impl Checkout {
    #[component]
    #[rustfmt::skip]
    pub(super) fn show(&mut self, ui: &mut Ui<'_>, phase: Option<f32>) {
        let now = ui.now();
        if let Payment::Processing(until) = self.payment {
            if now >= until {
                self.payment = if self.selected == FIRST_CARD { Payment::Declined } else { Payment::Paid };
            } else {
                ui.request_rebuild_at(until);
            }
        }
        let (selected, choosing, payment) =
            phase.map_or((self.selected, self.choosing, self.payment), |p| {
                let selected = if p < SELECT_CARD { FIRST_CARD } else { 0 };
                let choosing = (CHANGE_START..SELECT_CARD).contains(&p);
                let payment = if p < DECLINED {
                    Payment::Processing(Duration::ZERO)
                } else if p < SELECT_CARD { Payment::Declined } else { Payment::Ready };
                (selected, choosing, payment)
            });
        let motion = if let Some(p) = phase {
            if ui.display_preferences().reduce_motion { f32::from(choosing) } else { recorded_picker_progress(p) }
        } else {
            ui.animate_to(f32::from(choosing), Animation::tween(Duration::from_millis(220), Easing::EaseOut))
        };
        let busy = matches!(payment, Payment::Processing(_));
        let motion_enabled = !ui.display_preferences().reduce_motion;
        let recorded = phase.filter(|_| motion_enabled);
        let declined = recorded.map_or(f32::from(matches!(payment, Payment::Declined)), |p| {
            beat(p, DECLINED - 0.01, 0.18) * (1. - beat(p, SELECT_CARD, 0.10))
        });
        let waiting_for_card = choosing || phase.is_some_and(|p| p >= SELECT_CARD && motion > 0.12);
        let loading = recorded.map_or(f32::from(busy), |p| {
            beat(p, 0., 0.10) * (1. - beat(p, DECLINED - 0.02, 0.085))
        });
        let unavailable = recorded.map_or(f32::from(waiting_for_card), |p| {
            beat(p, CHANGE_START + 0.055, 0.34) * (1. - beat(p, SELECT_CARD + 0.075, 0.25))
        });
        let processing_progress = match payment {
            Payment::Processing(until) => phase.map_or_else(|| 1. - until.saturating_sub(now).as_secs_f32() / 0.65,
                |p| (p - 0.27) / 0.36),
            _ => 0.,
        };
        let sheen = (busy && motion_enabled && (0. ..1.).contains(&processing_progress)).then_some(processing_progress);
        let card_press = recorded.map_or(0., |p| 2.5 * beat(p, 1.94, 0.13));
        if busy && phase.is_none() && motion_enabled {
            ui.request_rebuild_at(now + Duration::from_millis(16));
        }
        interaction_card(432.).height(428.).radius(12.).padding(0.).gap(0.).clip(true).show(ui, |ui| {
            row().size_full().gap(0.).show(ui, |ui| {
                component_view(|ui| summary(ui, &mut self.year)).show(ui);
                column().width(0.).grow(1.).height_full().min_width(0.).padding(16.).gap(6.).show(ui, |ui| {
                    heading("Pay with card").font_size(14.).show(ui);
                    caption("Email").font_size(10.).show(ui);
                    text("studio@example.com").font_size(10.).show(ui);
                    divider().show(ui);
                    caption("Payment method").font_size(10.).show(ui);

                    if let Some(choice) = component_view(|ui| {
                        payment_cards(ui, selected, self.added, choosing, motion, card_press)
                    }).show(ui) {
                        self.selected = choice;
                        self.added |= choice == 3;
                        self.choosing = false;
                        self.payment = Payment::Ready;
                        ui.request_rebuild();
                    }
                    row().width_full().height(24.).align(Align::Center).show(ui, |ui| {
                        if choosing {
                            caption("Choose a card").font_size(10.).grow(1.).show(ui);
                        } else {
                            fmt!("{} ending {}", CARDS[selected].brand, CARDS[selected].digits).font_size(10.)
                                .color(Color::Muted).grow(1.).show(ui);
                        }
                        if !(choosing && phase.is_some())
                            && action(if choosing { "Cancel" } else { "Change" }).height(24.).padding_x(3.)
                                .font_size(10.).disabled(busy).show(ui).clicked()
                        {
                            self.choosing = !self.choosing;
                            ui.request_rebuild();
                        }
                    });
                    let button_shade = recorded.map_or(28., |p| {
                        45. - 11. * loading - 11. * beat(p, SELECT_CARD + 0.26, 0.12)
                    });
                    if component_view(|ui| submit_button(ui, busy, busy || waiting_for_card, button_shade, loading,
                        unavailable, sheen)).show(ui) {
                        let until = now + Duration::from_millis(650);
                        self.payment = Payment::Processing(until);
                        ui.request_rebuild_at(until);
                        ui.request_rebuild();
                    }
                    if declined > 0.005 {
                        column().width_full().height(25. * declined).padding_x(7.).radius(5.).clip(true)
                            .justify(Justify::Center).opacity(declined).background(Color::Literal(0xfbecee))
                            .show(ui, |ui| {
                                text("Visa • 4242 was declined").font_size(10.).color(Color::Literal(0x902338))
                                    .show(ui);
                            });
                    } else if matches!(payment, Payment::Paid) {
                        text("Payment confirmed").font_size(11.).color(Color::Success).show(ui);
                    }
                    caption("By subscribing, you authorize this demo charge. You can cancel at any time.")
                        .font_size(10.).show(ui);
                });
            });
        });
    }
}

fn recorded_picker_progress(phase: f32) -> f32 {
    let expand = Easing::cubic_bezier(0.273, 0.131, 0.257, 1.);
    let collapse = Easing::cubic_bezier(0.27, 0.232, 0.279, 0.86);
    (expand.sample(f64::from(phase - CHANGE_START) / 0.316)
        * (1. - collapse.sample(f64::from(phase - SELECT_CARD) * 1_000. / 318.))) as f32
}

#[component]
#[rustfmt::skip]
fn summary(ui: &mut Ui<'_>, year: &mut usize) {
    let annual = *year == 1;
    column().width(Length::Percent(43.)).height_full().min_width(0.).padding(16.).gap(7.).background(Color::Surface)
        .show(ui, |ui| {
            column().size(21., 21.).align(Align::Center).justify(Justify::Center).radius(7.).background(Color::Panel)
                .show(ui, |ui| {
                    text("✦").font_size(12.).color(Color::Literal(0x587cae)).show(ui);
                });
            caption("Subscribe to Studio Ultra").font_size(10.).show(ui);
            row().width_full().align(Align::End).gap(4.).show(ui, |ui| {
                heading(if annual { "$2,400.00" } else { "$250.00" }).font_size(23.).show(ui);
                caption(if annual { "per year" } else { "per month" }).font_size(9.).show(ui);
            });
            for item in [
                "Unlimited projects",
                "20 reports per workspace",
                "Priority support",
                "5 team seats",
            ] {
                fmt!("✓  {item}").key(item).font_size(10.).show(ui);
            }
            segmented(year, &["Monthly", "Yearly"]).fill_equally().show_custom(
                ui,
                row().width_full().padding(2.).gap(2.).radius(6.).background(Color::Surface),
                |item, active| {
                    item.height(22.).padding(0.).radius(5.)
                        .background(if active { Color::Panel } else { Color::Surface })
                },
                |ui, label, active| {
                    row().gap(3.).align(Align::Center).show(ui, |ui| {
                        text(label).font_size(9.).color(if active { Color::Foreground } else { Color::Muted })
                            .show(ui);
                        if active && label == "Yearly" {
                            text("−20%").font_size(8.).color(Color::Literal(0x137957)).show(ui);
                        }
                    });
                },
            );
            spacer().grow(1.).show(ui);
            text("Add promotion code").font_size(10.).weight(550).show(ui);
            for (label, amount) in [
                ("Subtotal", if annual { "$3,000.00" } else { "$250.00" }),
                ("Annual discount", if annual { "−$600.00" } else { "$0.00" }),
                ("Tax", "$0.00"),
            ] {
                row().key(label).width_full().show(ui, |ui| {
                    caption(label).font_size(10.).grow(1.).show(ui);
                    text(amount).font_size(10.).show(ui);
                });
            }
            divider().show(ui);
            row().width_full().show(ui, |ui| {
                text("Total due today").font_size(10.).weight(650).grow(1.).show(ui);
                text(if annual { "$2,400.00" } else { "$250.00" }).font_size(10.).weight(650).show(ui);
            });
            caption("Renews automatically").font_size(9.).show(ui);
        });
}

#[component]
#[rustfmt::skip]
fn payment_cards(
    ui: &mut Ui<'_>,
    selected: usize,
    added: bool,
    choosing: bool,
    progress: f32,
    card_press: f32,
) -> Option<usize> {
    let mut result = None;
    column().width_full().height(143.).position(Position::Relative).show(ui, |ui| {
        for index in (0..4).filter(|&i| i != selected).chain(std::iter::once(selected))
        {
            let active = index == selected;
            if !active && progress <= 0.005 {
                continue;
            }
            let slot_x = (index % 2) as f32 * 51.5;
            let slot_y = (index / 2) as f32 * 74.;
            let width = 100. - 51.5 * progress;
            let height = 139. - 70. * progress;
            let y = 4.5 + slot_y * progress + if index == 0 { card_press } else { 0. };
            let mut tile = column().key(index).absolute(Length::Percent(slot_x * progress), y)
                .width(Length::Percent(width)).height(height).radius(7.).clip(true)
                .opacity(if active { 1. } else { progress });
            if index == 3 && !added {
                tile = tile.background(Color::Surface).border(1., Color::Border);
            }
            tile.show(ui, |ui| {
                if index == 3 && !added {
                    column().size_full().align(Align::Center).justify(Justify::Center).gap(2.).show(ui, |ui| {
                        text("+").font_size(16.).show(ui);
                        caption("Add card").font_size(10.).show(ui);
                    });
                } else {
                    component_view(|ui| card_face(ui, index, progress)).show(ui);
                }
                if choosing && progress > 0.55 {
                    let name = if index == 3 && !added {
                        "Add card".into()
                    } else {
                        format!("{} ending {}", CARDS[index].brand, CARDS[index].digits)
                    };
                    if button_base(name).absolute(0., 0.).size_full().show(ui).clicked() {
                        result = Some(index);
                    }
                }
            });
        }
    });
    result
}

#[component]
#[rustfmt::skip]
fn card_face(ui: &mut Ui<'_>, index: usize, progress: f32) {
    let card = CARDS[index];
    let ink = Color::Literal(if index == 0 { 0xf4f0f5 } else { 0x33303a });
    column().size_full().position(Position::Relative).background(Color::Literal(card.tint)).show(ui, |ui| {
        #[cfg(not(target_arch = "wasm32"))]
        let _ = shader(&plico::shader_asset!(
            "../../assets/shaders/interaction/card-prism.wgsl"
        )).absolute(0., 0.).size_full().values(&[index as f32]).show(ui);
        column().size_full().padding(11. - 6. * progress).padding_top(15. - 10. * progress)
            .justify(Justify::SpaceBetween).show(ui, |ui| {
                row().width_full().align(Align::Center).show(ui, |ui| {
                    column().size(20. - 9. * progress, 15. - 6. * progress).radius(3.)
                        .background(Color::Literal(0xd0ba7e)).border(1., Color::Literal(0xd8cc9f)).show(ui, |_| {});
                    spacer().grow(1.).show(ui);
                    text(card.brand).font_size(12. - 5. * progress).weight(750).color(ink).show(ui);
                });
                fmt!("•••• •••• •••• {}", card.digits).font_size(12. - 6. * progress).color(ink).show(ui);
            });
    });
}

#[component]
#[rustfmt::skip]
fn submit_button(
    ui: &mut Ui<'_>,
    busy: bool,
    disabled: bool,
    shade: f32,
    loading: f32,
    unavailable: f32,
    sheen: Option<f32>,
) -> bool {
    let label = if busy { "Processing…" } else { "Subscribe" };
    let surface = gray(shade + (237. - shade) * unavailable);
    let ink = gray(255. - 112. * unavailable);
    button_base(label).width_full().height(36.).radius(8.).clip(true).disabled(disabled).background(surface)
        .position(Position::Relative).show_children(ui, |ui| {
            #[cfg(not(target_arch = "wasm32"))]
            if let Some(progress) = sheen {
                let _ = shader(&plico::shader_asset!(
                "../../assets/shaders/interaction/processing-sheen.wgsl"
            )).absolute(0., 0.).size_full().values(&[progress, shade / 255.]).show(ui);
            }
            #[cfg(target_arch = "wasm32")]
            let _ = sheen;
            if loading < 0.995 {
                row().absolute(0., 0.).size_full().align(Align::Center).justify(Justify::Center).gap(5.)
                    .opacity(1. - loading).show(ui, |ui| {
                        svg(&crate::icons::LOCK).size(12., 12.).color(ink).show(ui);
                        text("Subscribe").font_size(13.).color(ink).semantic_hidden().show(ui);
                    });
            }
            if loading > 0.005 {
                row().absolute(0., 0.).size_full().align(Align::Center).justify(Justify::Center).opacity(loading)
                    .show(ui, |ui| {
                        text("Processing…").font_size(13.).color(ink).semantic_hidden().show(ui);
                    });
            }
        }).clicked()
}

fn gray(level: f32) -> Color {
    Color::Literal(level.round() as u32 * 0x010101)
}
