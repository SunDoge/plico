use super::*;

use plico::{ShaderAsset, SvgAsset};

const GRID: SvgAsset = plico::svg_asset!("../../../assets/showcase-grid.svg");
static RIBBONS: ShaderAsset = plico::shader_asset!("../../../assets/shaders/card_ribbons.wgsl");

#[rustfmt::skip]
pub(super) fn grid_backdrop(ui: &mut Ui<'_>, dark: bool) {
    column().absolute(0., 0.).size_full().clip(true).align(Align::Center).justify(Justify::Center).show(ui, |ui| {
        svg(&GRID).size(520., 280.).color(Color::Literal(if dark { 0xffffff } else { 0x000000 })).show(ui);
    });
}

pub(super) fn play(ui: &mut Ui<'_>, demo: &mut Showcase, pulse: Option<u64>) {
    let (label, icon) = if demo.playing {
        ("Pause", &crate::icons::PAUSE)
    } else {
        ("Play", &crate::icons::PLAY)
    };
    let response = liquid::clear_button_with_pulse(ui, label, icon, pulse);
    if response.clicked || response.pulse_finished {
        demo.playing = response.pulse_finished || !demo.playing;
        ui.request_rebuild();
    }
}

#[rustfmt::skip]
pub(super) fn weather(ui: &mut Ui<'_>, width: f32, height: f32, demo: &mut Showcase) {
    row().size(width, height).gap(20.).align(Align::Center).justify(Justify::Center).show(ui, |ui| {
        let animated = !ui.display_preferences().reduce_motion;
        let _ = shader(&RIBBONS).absolute(0., 0.).size(width, height).animated(animated).show(ui);
        liquid::frosted_card(ui, 176., 176., 16., |ui| {
            column().gap(2.).show(ui, |ui| {
                row().gap(4.).align(Align::Center).show(ui, |ui| {
                    text("Istanbul").font_size(13.).weight(600).show(ui);
                    svg(&crate::icons::NAVIGATION).size(10., 10.).show(ui);
                });
                text("16°").font_size(44.).weight(300).show(ui);
            });
            column().gap(2.).show(ui, |ui| {
                row().size(16., 16.).show(ui, |ui| {
                    svg(&crate::icons::CLOUD).size(16., 16.).show(ui);
                });
                text("Cloudy").font_size(12.).weight(600).show(ui);
                text("H:19° L:15°").font_size(12.).weight(600).color(Color::Muted).show(ui);
            });
        });
        if width >= 452. {
            calendar(ui, demo);
        }
    });
}

#[rustfmt::skip]
fn calendar(ui: &mut Ui<'_>, demo: &mut Showcase) {
    const DAYS: [&str; 7] = [
        "Monday",
        "Tuesday",
        "Wednesday",
        "Thursday",
        "Friday",
        "Saturday",
        "Sunday",
    ];
    liquid::frosted_card(ui, 256., 176., 20., |ui| {
        row().justify(Justify::SpaceBetween).align(Align::Baseline).show(ui, |ui| {
            let (weekday, day) = demo.card_date.unwrap_or((0, 24));
            text(DAYS[weekday]).font_size(14.).weight(600).show(ui);
            text(day.to_string()).font_size(34.).weight(600).show(ui);
        });
        column().gap(8.).show(ui, |ui| {
            for (title, note, url, accent) in [
                (
                    "Visit my GitHub",
                    "github.com/bilalgursen",
                    "https://github.com/bilalgursen",
                    0x0a84ff,
                ),
                (
                    "Star liquid-glass",
                    "Leave a star on the repo",
                    "https://github.com/bilalgursen/liquid-glass",
                    0xff6b3d,
                ),
            ] {
                let clicked = button_base(title).key(title).width_full().gap(10.).show_children(ui, |ui| {
                    box_().size(4., 32.).radius(2.).background(Color::Literal(accent)).show(ui);
                    column().show(ui, |ui| {
                        text(title).font_size(13.).weight(600).show(ui);
                        text(note).font_size(11.).color(Color::Muted).show(ui);
                    });
                }).clicked();
                if clicked {
                    demo.card_link = Some(url);
                    ui.request_rebuild();
                }
            }
        });
    });
}

#[rustfmt::skip]
pub(super) fn reflection(ui: &mut Ui<'_>, palette: &mut bool) {
    let colors = if *palette {
        [0x255ca7, 0x9248bb, 0xd06469, 0xc28437, 0x4e9168]
    } else {
        [0xb44573, 0xcf7040, 0xdb9949, 0x427f76, 0x345aa8]
    };
    row().absolute(0., 0.).size_full().radius(28.).clip(true).show(ui, |ui| {
        for (index, color) in colors.into_iter().enumerate() {
            box_().key(index).width(0.).grow(1.).height_full().background(Color::Literal(color)).show(ui);
        }
    });
    if button("Change backdrop").height(48.).radius(24.).text_color(Color::Literal(0xffffff)).material(LiquidGlass {
        tint: Color::Literal(0x111218),
        tint_opacity: 0.68,
        fallback: Color::Literal(0x22242b),
        ..LiquidGlass::reflection()
    }).show(ui).clicked()
    {
        *palette = !*palette;
        ui.request_rebuild();
    }
}
