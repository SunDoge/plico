//! A local chat preview with staged source and answer motion.
use std::time::Duration;

use plico::TextSpan;
use plico_tree::{
    prelude::*,
    widgets::{
        TextHighlight,
        interaction::{WordReveal, interaction_card},
    },
};

use super::{action, beat};

const CHAT: &str = concat!(
    "Usually from mid to late November. \u{a0}\u{a0}\u{a0}\u{a0}japan-guide\u{a0} Ohara and\n",
    "Kurama, up in the hills, turn about a week before the city.\n",
    "\u{a0}\u{a0}\u{a0}\u{a0}Inside\u{a0}Kyoto\u{a0} This year’s forecast puts the best week around\n",
    "November 22 to 30. \u{a0}\u{a0}\u{a0}\u{a0}tenki.jp\u{a0}+1\u{a0} Eikando and Tofukuji are the\n",
    "classic spots, and they get very busy on weekends, so go early.\n",
    "\u{a0}\u{a0}\u{a0}\u{a0}kyoto.travel\u{a0} Book a hotel soon: the last two weeks of November\n",
    "are the busiest of the year. \u{a0}\u{a0}\u{a0}\u{a0}Lonely\u{a0}Planet\u{a0} The night illuminations\n",
    "usually run until early December.",
);
const CITATIONS: [(&str, &str, u32, f32); 5] = [
    (
        "\u{a0}\u{a0}\u{a0}\u{a0}japan-guide\u{a0}",
        "J",
        0x966bb4,
        -0.085,
    ),
    (
        "\u{a0}\u{a0}\u{a0}\u{a0}Inside\u{a0}Kyoto\u{a0}",
        "I",
        0x60a77b,
        0.34,
    ),
    (
        "\u{a0}\u{a0}\u{a0}\u{a0}tenki.jp\u{a0}+1\u{a0}",
        "T",
        0x5a99a8,
        0.67,
    ),
    (
        "\u{a0}\u{a0}\u{a0}\u{a0}kyoto.travel\u{a0}",
        "K",
        0xb88356,
        1.12,
    ),
    (
        "\u{a0}\u{a0}\u{a0}\u{a0}Lonely\u{a0}Planet\u{a0}",
        "L",
        0xb3a351,
        1.54,
    ),
];
const WAVE: [u32; 7] = [
    0x68ac82, 0xb96eab, 0x79af9b, 0x83a6bf, 0xa971b3, 0x86ae69, 0x6b9da2,
];
const CHAT_SOURCES: &[(&str, u32)] = &[
    ("Japan Guide", 0xbf8d70),
    ("Inside Kyoto", 0x8aac99),
    ("Weather", 0x94b1c6),
    ("Kyoto Travel", 0xc49ea5),
    ("Lonely Planet", 0xa3a66a),
    ("Autumn walks", 0xa6abcc),
    ("Illuminations", 0xbd98a5),
];
const REVEAL: WordReveal = WordReveal {
    start: -0.15,
    stagger: 0.023,
    fade: 1.40,
    weight: 440,
    easing: Easing::EaseOut,
};

#[derive(Default)]
pub(super) struct Documents {
    input: String,
    prompt: Option<String>,
    reply: Option<Duration>,
    paused_at: Option<f32>,
}

impl Documents {
    #[component]
    #[rustfmt::skip]
    pub(super) fn chat(&mut self, ui: &mut Ui<'_>, phase: Option<f32>) {
        let now = ui.now();
        let reduced = ui.display_preferences().reduce_motion;
        let elapsed = phase.or(self.paused_at).or_else(|| {
            self.reply.map(|start| now.saturating_sub(start).as_secs_f32())
        });
        let end = REVEAL.end(CHAT);
        let writing = elapsed.is_some_and(|p| p < end) && self.paused_at.is_none();
        if phase.is_none() && writing && !reduced {
            ui.request_animation_frame();
        } else if phase.is_none()
            && writing
            && let Some(start) = self.reply
        {
            ui.request_rebuild_at(start + Duration::from_secs_f32(end));
        }
        interaction_card(486.).height(486.).padding(14.).padding_top(9.).gap(13.).radius(17.).show(ui, |ui| {
            row().width_full().height(24.).padding_x(6.).align(Align::Center).show(ui, |ui| {
                text("Kyoto trip").font_size(12.).weight(580).grow(1.).show(ui);
                if action("+ New chat").height(23.).font_size(11.).text_color(Color::Muted).show(ui).clicked() {
                    *self = Self::default();
                    ui.request_rebuild();
                }
            });
            divider().show(ui);
            row().width_full().height(53.).margin_top(8.).justify(Justify::End).show(ui, |ui| {
                if let Some(question) = self.prompt.as_deref()
                    .or(phase.map(|_| "When do the autumn leaves peak in Kyoto this year?"))
                {
                    column().width(290.).max_width(Length::Percent(75.)).height_full().padding(11.).radius(13.)
                        .background(Color::Surface).show(ui, |ui| {
                            text(question).font_size(13.).show(ui);
                        });
                }
            });
            column().width_full().grow(1.).position(Position::Relative).padding_x(6.).gap(12.).show(ui, |ui| {
                if let Some(age) = elapsed {
                    let source_row =
                        component_view(|ui| sources(ui, age, reduced)).show(ui);
                    let age = if reduced { end } else { age };
                    let (shades, highlights) = answer_ink(age, *ui.theme());
                    let answer = text(CHAT).font_size(13.).line_height(21.).weight(REVEAL.weight).spans(&shades)
                        .highlights(&highlights).show_id(ui);
                    citation_flights(ui, source_row, answer, &highlights, age, reduced);
                }
            });
            column().width_full().height(79.).padding(11.).gap(5.).radius(16.).border(1., Color::Border)
                .show(ui, |ui| {
                    let send = text_input("Message", &mut self.input)
                        .placeholder(if writing { "" } else { "Ask about Kyoto…" }).width_full().height(24.)
                        .borderless().padding_zero().background(Color::rgba(0, 0, 0, 0)).font_size(11.).show(ui)
                        .submitted;
                    row().width_full().gap(5.).align(Align::Center).show(ui, |ui| {
                        column().size(27., 27.).radius(9.).background(Color::Surface).align(Align::Center)
                            .justify(Justify::Center).show(ui, |ui| {
                                icon(&crate::icons::PLUS).size(13., 13.).show(ui);
                            });
                        column().height(27.).padding_x(10.).radius(14.).border(1., Color::Border)
                            .justify(Justify::Center).show(ui, |ui| {
                                text("◎  Search").font_size(11.).show(ui);
                            });
                        spacer().grow(1.).show(ui);
                        if writing {
                            let pressed = button_base("Stop response").height(32.).width(32.).padding(0.)
                                .radius(16.).align(Align::Center).justify(Justify::Center)
                                .background(ui.theme().blend(
                                Color::Surface,
                                Color::Literal(0xccb5df),
                                0.25 + 0.12 * f32::sin(4.1 * elapsed.unwrap_or(0.)),
                            )).show_children(ui, |ui| {
                                box_().size(8., 8.).radius(2.).background(Color::Foreground).show(ui);
                            }).clicked();
                            if pressed {
                                self.paused_at = elapsed;
                                ui.request_rebuild();
                            }
                        } else {
                            let send = action("↑").aria_label("Send").height(27.).width(28.).show(ui).clicked()
                                || send;
                            if send && !self.input.trim().is_empty() {
                                self.prompt = Some(std::mem::take(&mut self.input));
                                self.reply = Some(now);
                                self.paused_at = None;
                                ui.request_rebuild();
                            }
                        }
                    });
                });
        });
    }
}

#[component]
#[rustfmt::skip]
fn sources(ui: &mut Ui<'_>, age: f32, reduced: bool) -> plico_tree::NodeId {
    row().width_full().height(22.).gap(7.).align(Align::Center).show_id(ui, |ui| {
        row().gap(2.).align(Align::Center).show(ui, |ui| {
            for (index, (name, tint)) in CHAT_SOURCES.iter().enumerate() {
                let arrival = beat(age, -0.27 + index as f32 * 0.016, 0.18);
                let kept = source_presence(index, age);
                let opacity = if reduced { 0. } else { arrival * kept };
                if opacity > 0.005 {
                    column().key(*name).width(14. * kept).min_width(0.).height(14.).radius(7.).opacity(opacity)
                        .translate(0., -3. * (1. - kept)).clip(true).align(Align::Center).justify(Justify::Center)
                        .background(if index < CITATIONS.len() {
                        Color::rgba(0, 0, 0, 0)
                    } else {
                        Color::Literal(*tint)
                    }).show(ui, |ui| {
                        if index >= CITATIONS.len() {
                            text(&name[..1]).font_size(8.).weight(750).color(Color::Literal(0xffffff))
                                .semantic_hidden().show(ui);
                        }
                    });
                }
            }
        });
        text("◎").font_size(11.).color(Color::Muted).opacity(if reduced { 1. } else { beat(age, 1.13, 0.45) })
            .show(ui);
        text("Kept 6 of 9 pages").font_size(11.).color(Color::Muted).show(ui);
    }).0
}

fn source_presence(index: usize, age: f32) -> f32 {
    let start = CITATIONS.get(index).map_or(
        0.23 + (CHAT_SOURCES.len() - index) as f32 * 0.092,
        |citation| citation.3,
    );
    1. - beat(age, start + 0.025, 0.34)
}

#[component]
#[rustfmt::skip]
fn citation_flights(
    ui: &mut Ui<'_>,
    source_row: plico_tree::NodeId,
    answer: plico_tree::NodeId,
    highlights: &[TextHighlight],
    age: f32,
    reduced: bool,
) {
    let origin = ui.rect_of(source_row).map(|rect| rect.origin());
    for (index, ((_, token, tint, departure), highlight)) in
        CITATIONS.iter().zip(highlights).enumerate()
    {
        let t = if reduced { 1. } else { beat(age, *departure, 0.35) };
        let at_departure = age.min(*departure);
        let left = 6.
            + (0..index).map(|i| source_presence(i, at_departure)).filter(|kept| *kept > 0.005)
                .map(|kept| 14. * kept + 2.).sum::<f32>();
        let from = [left + 7., 11.];
        let target = origin.zip(
            ui.text_range_rects(answer, highlight.range.clone()).first().copied(),
        ).map(|(origin, rect)| {
            [
                (rect.x0 - origin.x) as f32 + 12.,
                (rect.center().y - origin.y) as f32,
            ]
        });
        if target.is_none() && reduced {
            // The first layout establishes the byte-range geometry.
            if origin.is_none() {
                ui.request_animation_frame();
            }
            continue;
        }
        let to = target.unwrap_or(from);
        let x = from[0] + (to[0] - from[0]) * t;
        let y = from[1] + (to[1] - from[1]) * t - 11. * 4. * t * (1. - t);
        let size = 14. - 3. * t;
        let opacity = if t >= 1. {
            REVEAL.opacity(CHAT[..highlight.range.start].split_whitespace().count(), age)
        } else {
            1.
        };
        let fill = ui.theme().blend(Color::Panel, Color::Literal(*tint), 0.48);
        column().key(index).absolute(0., 0.).size(14., 14.).translate(x - 7., y - 7.).scale(size / 14.).radius(7.)
            .align(Align::Center).justify(Justify::Center).background(fill).opacity(opacity).show(ui, |ui| {
                text(*token).font_size(7.).weight(650).color(Color::Muted).semantic_hidden().show(ui);
            });
    }
}

fn answer_ink(age: f32, theme: Theme) -> (Vec<TextSpan>, Vec<TextHighlight>) {
    let mut emphasis = Vec::with_capacity(CITATIONS.len());
    let mut highlights = Vec::with_capacity(CITATIONS.len());
    for (citation, _, tint, departure) in CITATIONS {
        let start = CHAT.find(citation).expect("citation in reply");
        let index = CHAT[..start].split_whitespace().count();
        let opacity = REVEAL.opacity(index, age) * beat(age, departure + 0.25, 0.25);
        let range = start..start + citation.len();
        highlights.push(TextHighlight {
            range: range.clone(),
            color: theme.with_alpha(
                theme.blend(Color::Surface, Color::Literal(tint), 0.15),
                opacity,
            ),
            radius: 5.,
        });
        emphasis.push(TextSpan {
            range,
            weight: REVEAL.weight,
            italic: false,
            font_size_percent: Some(79),
            strikethrough: false,
            color: Some(theme.with_alpha(Color::Muted, beat(age, departure + 0.25, 0.25))),
        });
    }
    let mut spans = REVEAL.spans(CHAT, &emphasis, Color::Foreground, age, theme);
    for (index, span) in spans
        .iter_mut()
        .enumerate()
        .filter(|(_, span)| span.font_size_percent.is_none())
    {
        let opacity = REVEAL.opacity(index, age);
        let tint = Color::Literal(WAVE[index % WAVE.len()]);
        let ink = theme.blend(Color::Foreground, tint, (1. - opacity).sqrt());
        span.color = Some(theme.with_alpha(ink, opacity));
    }
    (spans, highlights)
}
