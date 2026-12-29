//! Compare the same artwork across the three Kubai families.
use std::time::Duration;

use plico::Localizer;
use plico_kubai::{duotone, icon as kubai, layered, line};
use plico_tree::prelude::*;

use crate::{i18n, icons, page};

struct Sample {
    id: &'static str,
    name: &'static str,
    color: Color,
    line: fn() -> &'static line::Icon,
    duo: fn() -> &'static duotone::Icon,
    layered: fn() -> &'static layered::Icon,
}

#[derive(Clone, Copy)]
enum Family {
    Line(line::Variant),
    Duotone,
    Layered(layered::Variant),
}

// Function pointers keep decompression lazy. No registry of the full packs.
macro_rules! sample {
    ($icon:ident, $name:literal, $color:literal) => {
        Sample {
            id: concat!("kubai-", stringify!($icon)),
            name: $name,
            color: Color::Literal($color),
            line: line::$icon,
            duo: duotone::$icon,
            layered: layered::$icon,
        }
    };
}

const SAMPLES: [Sample; 6] = [
    sample!(folder, "Folder", 0x3478ff),
    sample!(lock, "Lock", 0x6858e8),
    sample!(copy, "Copy", 0x009e99),
    sample!(settings, "Settings", 0x677da4),
    sample!(bell, "Bell", 0xf9951d),
    sample!(trash, "Trash", 0xf24768),
];

const LINES: [line::Variant; 4] = [
    line::Variant::Outline,
    line::Variant::LineDuo,
    line::Variant::Fill,
    line::Variant::SolidTint,
];

#[derive(Default)]
struct State {
    line: usize,
    soft: bool,
    saved: bool,
    play_until: Option<Duration>,
}

#[component]
#[rustfmt::skip]
pub(super) fn show(ui: &mut Ui<'_>, language: i18n::Language, collapsed: bool) {
    let locale = i18n::catalog(language);
    let narrow = ui.viewport_width() - if collapsed { 64. } else { 224. } < 640.;
    ui.local(State::default, |state, ui| {
        page::scroll().show_content(ui, page::body(24.), |ui| {
            let now = ui.now();
            state.play_until = state.play_until.filter(|end| *end > now);
            control_row(12.).justify(Justify::SpaceBetween).wrap(true).show(ui, |ui| {
                page::title(locale.text("kubai-icons", "Kubai Icons")).show(ui);
                if button(locale.text("kubai-play", "Play all")).icon(&icons::PLAY).primary()
                    .disabled(state.play_until.is_some()).show(ui).clicked()
                {
                    state.play_until = Some(now + Duration::from_millis(900));
                    ui.request_rebuild();
                }
            });
            if let Some(end) = state.play_until {
                ui.request_rebuild_at(end);
            }
            for samples in SAMPLES.chunks(if narrow { 3 } else { 6 }) {
                column().key(samples[0].id).width_full().show(ui, |ui| {
                    state.compare(ui, locale, samples, narrow);
                });
            }
            divider().show(ui);
            state.controls(ui, locale);
        });
    });
}

impl State {
    #[component]
    #[rustfmt::skip]
    fn compare(&self, ui: &mut Ui<'_>, locale: &dyn Localizer, samples: &[Sample], narrow: bool) {
        let (width, height, side) = if narrow { (76., 78., 36.) } else { (100., 116., 44.) };
        let palette = if self.soft { layered::Variant::Soft } else { layered::Variant::Color };
        let playing = self.play_until.is_some();
        for (title, family) in [
            ("Line", Family::Line(LINES[self.line])),
            ("Duotone", Family::Duotone),
            ("Layered", Family::Layered(palette)),
        ] {
            column().key(title).width_full().show(ui, |ui| {
                divider().show(ui);
                control_row(0.).width_full().height(height).show(ui, |ui| {
                    column().width(width).shrink(0.).child(text(title).font_size(15.).weight(600)).show(ui);
                    for sample in samples {
                        column().key(sample.id).flex_width().center().show(ui, |ui| {
                            let label =
                                format!("{title} {}", locale.text(sample.id, sample.name));
                            match family {
                                Family::Line(style) => kubai((sample.line)()).variant(style).color(sample.color)
                                    .square(side).aria_label(label).when(playing, |i| i.hovered(true)).show(ui),
                                Family::Duotone => kubai((sample.duo)()).color(sample.color).square(side)
                                    .aria_label(label).when(playing, |i| i.hovered(true)).show(ui),
                                Family::Layered(style) => kubai((sample.layered)()).variant(style)
                                    .color(sample.color).square(side).aria_label(label)
                                    .when(playing, |i| i.hovered(true)).show(ui),
                            }
                        });
                    }
                });
            });
        }
        row().width_full().padding_left(width).show(ui, |ui| {
            for sample in samples {
                column().key(sample.id).flex_width().center().show(ui, |ui| {
                    page::caption(locale.text(sample.id, sample.name)).show(ui);
                });
            }
        });
    }

    #[component]
    #[rustfmt::skip]
    fn controls(&mut self, ui: &mut Ui<'_>, l: &dyn Localizer) {
        control_row(24.).wrap(true).justify(Justify::SpaceBetween).show(ui, |ui| {
            column().gap(10.).show(ui, |ui| {
                let style = l.text("kubai-line", "Line style");
                page::caption(style.as_ref()).show(ui);
                control_row(0.).height(36.).show(ui, |ui| {
                    segmented(
                        &mut self.line,
                        &["Outline", "Line Duo", "Fill", "Solid Tint"],
                    ).aria_label(&style).show(ui);
                });
            });
            column().gap(10.).show(ui, |ui| {
                page::caption(l.text("kubai-palette", "Layered palette")).show(ui);
                control_row(0.).height(36.).show(ui, |ui| {
                    switch(l.text("kubai-soft", "Soft colors"), &mut self.soft).show(ui);
                });
            });
            column().gap(10.).show(ui, |ui| {
                page::caption(l.text("kubai-toggle", "Toggle button")).show(ui);
                let label = l.text("kubai-bookmark", "Bookmark");
                if button_base(label.as_ref()).toggle_state(self.saved).radius(9.).border(1., Color::Border)
                    .background(Color::Control).hover_background(Color::ControlHover).height(36.)
                    .padding_x(12.).show_children(ui, |ui| {
                        let hovered = ui.hover_within();
                        control_row(6.).show(ui, |ui| {
                            kubai(layered::bookmark()).selected(self.saved).hovered(hovered)
                                .color(Color::Literal(0x6858e8)).square(24.).show(ui);
                            text(label.as_ref()).semantic_hidden().show(ui);
                        });
                    }).clicked()
                {
                    self.saved = !self.saved;
                    ui.request_rebuild();
                }
            });
        });
    }
}
