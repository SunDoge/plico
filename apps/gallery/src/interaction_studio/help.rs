//! FAQ with a single answer height shared between the rehearsed transitions.

use std::time::Duration;

use plico::TextSpan;
use plico_tree::{
    prelude::*,
    widgets::{DisclosurePose, interaction::interaction_card},
};

use super::caption;

const QUESTIONS: [&str; 5] = [
    "Is there a free trial?",
    "Can I change plans later?",
    "How do seats work?",
    "Do you offer refunds?",
    "What happens if I cancel?",
];
const ANSWERS: [(&str, &str, &str); 5] = [
    (
        "Yes, 14 days of Pro. No card needed. When it ends, pick a plan or stay on Free, and nothing you made is deleted.",
        "Yes, 14 days of Pro.",
        "",
    ),
    (
        "Anytime. Upgrades apply right away, prorated to the day. Downgrades start at your next renewal. Compare plans",
        "Anytime.",
        "Compare plans",
    ),
    ("Each person in a workspace uses one seat.", "", ""),
    (
        "In full, within 30 days. After that, unused months of a yearly plan go back to your card in 5 to 10 business days.",
        "In full, within 30 days.",
        "",
    ),
    (
        "Your files stay yours. The workspace turns read-only for 90 days, and you can export it all as PDF, PNG or JSON.",
        "Your files stay yours.",
        "export it all",
    ),
];

const PANEL_EXTENT: f32 = 78.;

struct HelpPose {
    open: [bool; 5],
    extents: [f32; 5],
    opacity: [f32; 5],
}

#[component]
#[rustfmt::skip]
pub(super) fn show(ui: &mut Ui<'_>, open: &mut [bool; 5], phase: Option<f32>) {
    let recorded = phase.map(|p| {
        ui.timeline(
            TimelineOptions {
                duration: Some(Duration::from_millis(2100)),
                seek: Some(Duration::from_secs_f32(p.max(0.))),
                ..Default::default()
            },
            |_, timeline| sample(timeline),
        )
    });
    let mut shown = recorded.as_ref().map_or(*open, |pose| pose.open);
    let padding = 2. * f32::from(ui.theme().metrics.spacing);
    interaction_card(414.).min_height(420.).padding(18.).gap(16.).show(ui, |ui| {
        column().padding_x(7.).show(ui, |ui| {
            text("Plans & billing").font_size(17.).weight(650).show(ui);
            caption("Help Center · Updated Nov 2").show(ui);
        });
        accordion().plain_rows(53.).show(ui, |ui| {
            for (index, question) in QUESTIONS.into_iter().enumerate() {
                ui.keyed(index, |ui| {
                    let mut item = accordion_item(question, &mut shown[index]).label_size(16.);
                    if let Some(pose) = &recorded {
                        item = item.at_pose(DisclosurePose {
                            extent: pose.extents[index],
                            opacity: pose.opacity[index],
                        });
                    }
                    item.show(ui, |ui| {
                        column().width_full().max_width(323.).min_height(PANEL_EXTENT - padding).show(ui, |ui| {
                            component_view(|ui| answer(ui, ANSWERS[index])).show(ui);
                        });
                    });
                });
            }
        });
    });
    if recorded.is_none() {
        if let Some(index) = shown.iter().zip(open.iter()).position(|(&now, &before)| now && !before) {
            shown = std::array::from_fn(|i| i == index);
            ui.request_rebuild();
        }
        *open = shown;
    }
}

fn sample(timeline: &mut plico::TimelinePass<'_>) -> HelpPose {
    let elapsed = timeline.time().as_millis();
    let starts = [0, 1000, 1650];
    let stage = starts
        .partition_point(|&at| u128::from(at) <= elapsed)
        .saturating_sub(1);
    let rows = [0, 1, 3, 4];
    let previous = rows[stage];
    let next = rows[stage + 1];
    let progress = timeline.tween_at(
        Tween::new(0., 1., Duration::from_millis(354))
            .easing(Easing::cubic_bezier(0.19, 0.065, 0.13, 1.)),
        at_time(Duration::from_millis(starts[stage])),
    );
    let mut extents = [0.; 5];
    extents[previous] = 1. - progress;
    extents[next] = progress;
    let mut opacity = [0.; 5];
    opacity[previous] = (1. - progress).powi(3);
    let enter = ((progress - 0.25) / 0.75).clamp(0., 1.);
    opacity[next] = enter * enter * (3. - 2. * enter);
    HelpPose {
        open: std::array::from_fn(|i| i == next),
        extents,
        opacity,
    }
}

#[component]
fn answer(ui: &mut Ui<'_>, (value, lead, hint): (&str, &str, &str)) {
    let hint = value
        .find(hint)
        .map_or(0..0, |start| start..start + hint.len());
    let span = |range, weight, color| TextSpan {
        range,
        weight,
        color: Some(color),
        italic: false,
        strikethrough: false,
        font_size_percent: None,
    };
    text(value)
        .font_size(15.)
        .color(Color::Muted)
        .spans(&[
            span(0..lead.len(), 650, Color::Foreground),
            span(hint, 640, Color::Literal(0x4273b4)),
        ])
        .show(ui);
}
