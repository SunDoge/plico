//! A draft review whose text carries over into the suggested layout.

use std::time::Duration;

use plico::TextSpan;
use plico_tree::{
    prelude::*,
    widgets::{TextHighlight, interaction::interaction_card},
};

use super::{action, beat, caption, heading, primary};

mod flight;

const DRAFT: &str = concat!(
    "October was honestly our strongest month so far,\n",
    "by quite a wide margin. Revenue grew 18% to $142k\n",
    "MRR, mostly thanks to the new annual plans we\n",
    "launched in early September. Churn stayed under\n",
    "1% for a third month. We also signed Kobe Freight,\n",
    "our very first logistics customer, and the team is\n",
    "now 14 people.",
);
const SHORTENED: &str = "October was our strongest month. Revenue grew 18% to $142k MRR, mostly from the new annual plans. We signed our first logistics customer, and the team is now 14 people.";
const ACCEPTED: &str = "October set a new revenue record. Revenue grew 18% to $142k MRR, mostly from the new annual plans. We signed our first logistics customer, and the team is now 14 people.";
const ANNOTATIONS: [&str; 3] = [
    "we launched in early September",
    "Churn stayed under 1% for a third month.",
    "Kobe Freight",
];
const DRAFT_FACTS: [&str; 3] = [
    "we\nlaunched in early September",
    "Churn stayed under\n1% for a third month.",
    "Kobe Freight",
];
const PAPER: Color = Color::Literal(0xf2f1ed);
const GOLD: Color = Color::Literal(0xb89852);
const BODY_WIDTH: f32 = 323.;
const BODY_FONT: f32 = 13.;
const BODY_LINE: f32 = 20.4;

#[derive(Clone, Copy)]
struct ReviewPose {
    accent: f32,
    peel: f32,
    reflow: f32,
    cards: [f32; 3],
    controls: f32,
}

impl ReviewPose {
    fn sample(time: f32, accent: f32) -> Self {
        let cards = std::array::from_fn(|index| {
            let offset = index as f32 * 0.057;
            Easing::EaseInOut.sample(f64::from((time - 0.835 - offset) / 0.44)) as f32
        });
        Self {
            accent,
            peel: beat(time, 0.82, 0.26),
            reflow: beat(time, 1.41, 0.37),
            cards,
            controls: beat(time, 1.60, 0.18),
        }
    }

    fn draft_ink(self) -> f32 {
        (1. - 0.83 * self.peel) * (1. - beat(self.reflow, 0., 0.9))
    }

    fn suggestion_ink(self) -> f32 {
        beat(self.reflow, 0.54, 0.46)
    }
}

#[derive(Default)]
pub(super) struct Writing {
    review: bool,
    accepted: bool,
}

impl Writing {
    #[component]
    #[rustfmt::skip]
    pub(super) fn show(&mut self, ui: &mut Ui<'_>, phase: Option<f32>) {
        let reviewing = phase.map_or(self.review, |time| time >= 0.84);
        let reduced = ui.display_preferences().reduce_motion;
        let pose = if let Some(time) = phase {
            let effective = if reduced && reviewing { 1.90 } else { time };
            ReviewPose::sample(effective, beat(effective, 0.27, 0.45))
        } else {
            let motion = ui.animate_to(f32::from(reviewing),
                Animation::tween(Duration::from_millis(380), Easing::EaseInOut));
            ReviewPose::sample(0.78 + 1.10 * motion, motion)
        };
        let show_revision = pose.reflow >= 0.995 && !self.accepted;
        interaction_card(500.).height(320.).padding(23.).gap(5.).radius(16.).show(ui, |ui| {
            row().width_full().align(Align::Center).show(ui, |ui| {
                column().grow(1.).gap(3.).show(ui, |ui| {
                    heading("October update").font_size(17.).weight(600).show(ui);
                    caption("Draft · To investors").font_size(11.).show(ui);
                });
                caption("Draft saved").font_size(11.).show(ui);
            });
            row().width_full().height(24.).align(Align::Center).show(ui, |ui| {
                if action(if reviewing { "✧  Suggestion" } else { "✧  Shortening" })
                    .aria_label(if reviewing { "Hide suggestions" } else { "Review suggestions" }).height(24.)
                    .font_size(11.).padding_x(4.).text_color(Color::Muted).show(ui).clicked()
                {
                    self.review = !self.review;
                    ui.request_rebuild();
                }
            });

            column().width_full().grow(1.).position(Position::Relative).margin_top(8.).show(ui, |ui| {
                if self.accepted {
                    column().width(BODY_WIDTH).max_width(Length::Percent(71.)).show(ui, |ui| {
                        paragraph(ACCEPTED).show(ui);
                    });
                } else {
                    let (spans, highlights) = draft_marks(*ui.theme(), pose);
                    let (_, draft) = column().absolute(0., 0.).width(BODY_WIDTH).max_width(Length::Percent(71.))
                        .show_id(ui, |ui| {
                        let draft = paragraph(DRAFT).spans(&spans).highlights(&highlights)
                            .opacity(pose.draft_ink()).selectable(!reviewing);
                        if show_revision { draft.semantic_hidden().show_id(ui) } else { draft.show_id(ui) }
                    });
                    let (_, revision) = column().absolute(0., 0.).width(BODY_WIDTH)
                        .max_width(Length::Percent(71.)).show_id(ui, |ui| {
                        let revision = paragraph(SHORTENED).opacity(pose.suggestion_ink())
                            .selectable(show_revision);
                        if show_revision {
                            revision.show_id(ui)
                        } else {
                            revision.semantic_hidden().show_id(ui)
                        }
                    });
                    component_view(|ui| {
                        flight::review_layers(ui, draft.inner, revision.inner, pose);
                    }).show(ui);
                }
            });

            row().width_full().height(29.).align(Align::Center).gap(7.).show(ui, |ui| {
                caption(if reviewing && !self.accepted {
                    "56 → 30 words"
                } else if self.accepted { "31 words" } else { "56 words" }).font_size(11.).grow(1.).show(ui);
                let can_act = reviewing && show_revision;
                if pose.controls > 0.005 && !self.accepted {
                    if action("Discard").height(27.).font_size(11.).disabled(!can_act).opacity(pose.controls)
                        .show(ui).clicked()
                    {
                        self.review = false;
                        ui.request_rebuild();
                    }
                    if primary("Accept").height(27.).font_size(11.).disabled(!can_act).opacity(pose.controls)
                        .show(ui).clicked()
                    {
                        self.accepted = true;
                        self.review = false;
                        ui.request_rebuild();
                    }
                }
            });
        });
    }
}

fn paragraph(value: &str) -> plico_tree::widgets::Text<'_> {
    text(value).font_size(BODY_FONT).line_height(BODY_LINE)
}

fn draft_marks(theme: Theme, pose: ReviewPose) -> (Vec<TextSpan>, Vec<TextHighlight>) {
    let mut spans = Vec::with_capacity(6);
    let mut highlights = Vec::with_capacity(ANNOTATIONS.len());
    for phrase in ["honestly", "so far,\nby quite a wide margin.", "also"] {
        let start = DRAFT.find(phrase).expect("phrase in draft");
        spans.push(mark(
            start..start + phrase.len(),
            theme.blend(
                Color::Foreground,
                Color::Muted,
                (pose.accent * 0.8).max(pose.peel),
            ),
        ));
    }
    for (index, phrase) in DRAFT_FACTS.into_iter().enumerate() {
        let start = DRAFT.find(phrase).expect("annotation in draft");
        let range = start..start + phrase.len();
        let color = theme.blend(Color::Foreground, GOLD, 0.36 * pose.accent);
        spans.push(mark(
            range.clone(),
            theme.with_alpha(color, 1. - pose.cards[index]),
        ));
        highlights.push(TextHighlight {
            range,
            color: theme.with_alpha(GOLD, 0.12 * pose.accent * (1. - pose.cards[index])),
            radius: 3.,
        });
    }
    spans.sort_unstable_by_key(|span| span.range.start);
    (spans, highlights)
}

fn mark(range: std::ops::Range<usize>, color: Color) -> TextSpan {
    TextSpan {
        range,
        weight: 400,
        italic: false,
        strikethrough: false,
        font_size_percent: None,
        color: Some(color),
    }
}
