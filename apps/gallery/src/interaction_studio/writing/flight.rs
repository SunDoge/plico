//! Pair retained word ranges and sample their poses against the real two layouts.
//! Geometry comes from the shaped text, as in MyGO's shared-element matching.

use std::{ops::Range, sync::OnceLock};

use plico_tree::{NodeId, prelude::*};

use super::{
    ANNOTATIONS, BODY_FONT, BODY_LINE, DRAFT, DRAFT_FACTS, GOLD, PAPER, ReviewPose, SHORTENED, beat,
};

type Match = (Range<usize>, Range<usize>);

static MATCHES: OnceLock<Vec<Match>> = OnceLock::new();

fn words(text: &str) -> impl Iterator<Item = (Range<usize>, &str)> {
    let mut offset = 0;
    text.split_whitespace().map(move |word| {
        let start = offset + text[offset..].find(word).expect("remaining word");
        offset = start + word.len();
        (start..offset, word.trim_end_matches(['.', ',', ';']))
    })
}

fn matches() -> Vec<Match> {
    let original: Vec<_> = words(DRAFT).collect();
    let mut consumed = 0;
    words(SHORTENED)
        .filter_map(|(to, word)| {
            let position = original[consumed..]
                .iter()
                .position(|(_, old)| *old == word)?;
            consumed += position + 1;
            Some((original[consumed - 1].0.clone(), to))
        })
        .collect()
}

#[component]
#[rustfmt::skip]
pub(super) fn review_layers(ui: &mut Ui<'_>, draft: NodeId, revision: NodeId, pose: ReviewPose) {
    let panel = pose.cards[0];
    if panel > 0.005 {
        let ids = component_view(|ui| annotation_cards(ui, pose)).show(ui);
        if let Some(origin) = ui.rect_of(draft).map(|rect| rect.origin()) {
            for (index, (phrase, target)) in ANNOTATIONS.into_iter().zip(ids).enumerate() {
                let t = pose.cards[index];
                if !(0.005..0.985).contains(&t) {
                    continue;
                }
                let snippet = DRAFT_FACTS[index];
                let start = DRAFT.find(snippet).expect("annotation in draft");
                for (word, ((from, _), (to, _))) in words(snippet).zip(words(phrase)).enumerate() {
                    let from = ui.text_range_rects(draft, start + from.start..start + from.end);
                    let to_rect = ui.text_range_rects(target, to.clone());
                    let (Some(first), Some(last)) = (from.first(), to_rect.first()) else {
                        continue;
                    };
                    let ink = beat(t, 0., 0.18) * (1. - beat(t, 0.84, 0.16));
                    let rest = last.origin() - origin;
                    let offset = (first.origin() - last.origin()) * f64::from(1. - t);
                    column().key(("annotation", index, word)).absolute(rest.x as f32, rest.y as f32)
                        .translate(offset.x as f32, offset.y as f32).opacity(ink).show(ui, |ui| {
                            text(&phrase[to]).font_size(10.5).line_height(14.).wrap(false).semantic_hidden().show(ui);
                        });
                }
            }
        }
    }
    if (0.005..0.995).contains(&pose.reflow) {
        component_view(|ui| move_words(ui, draft, revision, pose)).show(ui);
    }
}

#[component]
#[rustfmt::skip]
fn annotation_cards(ui: &mut Ui<'_>, pose: ReviewPose) -> [NodeId; 3] {
    column().absolute(Length::Percent(71.5), 0.).width(Length::Percent(28.5)).gap(5.).show(ui, |ui| {
        let shown = pose.cards.iter().filter(|value| **value > 0.54).count().max(1);
        fmt!("Facts removed   {shown}").font_size(11.).color(Color::Muted).opacity(beat(pose.cards[0], 0.2, 0.4))
            .show(ui);
        std::array::from_fn(|index| {
            let t = pose.cards[index];
            row().key(index).width_full().padding(7.).gap(5.).radius(8.).background(PAPER)
                .opacity(beat(t, 0.31, 0.58)).show(ui, |ui| {
                    text("●").font_size(7.).color(GOLD).opacity(beat(t, 0.72, 0.25)).semantic_hidden().show(ui);
                    text(ANNOTATIONS[index]).font_size(10.5).line_height(14.).opacity(beat(t, 0.83, 0.17))
                        .show_id(ui)
                }).inner
        })
    }).inner
}

#[component]
#[rustfmt::skip]
fn move_words(ui: &mut Ui<'_>, draft: NodeId, revision: NodeId, pose: ReviewPose) {
    let Some(origin) = ui.rect_of(draft).map(|rect| rect.origin()) else {
        return;
    };
    for (index, (from, to)) in MATCHES.get_or_init(matches).iter().enumerate() {
        let from_rect = ui.text_range_rects(draft, from.clone());
        let to_rect = ui.text_range_rects(revision, to.clone());
        let (Some(first), Some(last)) = (from_rect.first(), to_rect.first()) else {
            continue;
        };
        let delay = (index % 9) as f32 * 0.017;
        let t = beat(pose.reflow, delay, 0.82);
        let rest = last.origin() - origin;
        let offset = (first.origin() - last.origin()) * f64::from(1. - t);
        let ink = beat(pose.reflow, 0.0, 0.24) * (1. - pose.suggestion_ink());
        column().key(index).absolute(rest.x as f32, rest.y as f32).translate(offset.x as f32, offset.y as f32)
            .opacity(ink).show(ui, |ui| {
                text(&SHORTENED[to.clone()]).font_size(BODY_FONT).line_height(BODY_LINE).wrap(false).semantic_hidden()
                    .show(ui);
            });
    }
}
