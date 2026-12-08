//! Interactive Grid and Flexbox examples for the retained Gallery.

use plico::{Localizer, Track};
use plico_tree::prelude::*;

use crate::{i18n, icons};

#[derive(Default)]
pub struct LayoutPage {
    expanded: bool,
}

impl LayoutPage {
    #[rustfmt::skip]
    #[component]
    pub fn show(&mut self, ui: &mut Ui<'_>, language: i18n::Language) {
        let locale = i18n::catalog(language);
        row().gap(12.).align(Align::Center).wrap(true).show(ui, |ui| {
            text(locale.text("layout-playground", "Layout playground")).font_size(28.).weight(750).grow(1.)
                .show(ui);
            if button(locale.text("animate-layout", "Animate layout")).primary().show(ui).clicked() {
                self.expanded = !self.expanded;
                ui.request_rebuild();
            }
        });
        text(locale.text("tracks-constraints-and-alignment-with-real-layout",
            "Tracks, constraints and alignment — with real layout.")).font_size(13.).color(Color::Muted).show(ui);
        scroll().width_full().height(0.).min_height(0.).grow(1.).show(ui, |ui| {
            column().width_full().padding_right(24.).gap(16.).show(ui, |ui| {
                grid_card(ui, locale, self.expanded);
                flex_card(ui, locale, self.expanded);
                panel(
                    Some(&locale.text("one-typographic-baseline", "One typographic baseline")),
                    None,
                    |ui| {
                        row().gap(14.).align(Align::Baseline).show(ui, |ui| {
                            text("Small").font_size(12.).color(Color::Muted).show(ui);
                            text("Baseline").font_size(30.).weight(700).show(ui);
                            text("aligned").font_size(18.).color(Color::Accent).show(ui);
                        });
                    },
                ).show(ui);
            });
        });
    }
}

#[component]
#[rustfmt::skip]
fn grid_card(ui: &mut Ui<'_>, l: &dyn Localizer, expanded: bool) {
    let nav = if expanded { 170. } else { 110. };
    panel(None, None, |ui: &mut Ui<'_>| {
        title(ui, &l.text("a-workspace-in-three-areas", "A workspace in three areas"), "CSS Grid");
        grid().width_full().height(238.).column_gap(10.).row_gap(8.).grid_columns([Track::Px(nav), fr(1.)])
            .grid_rows([Track::Px(36.), fr(1.), Track::Px(28.)]).show(ui, |ui| {
                row().grid_cell_span(1, 1, 2, 1).padding_x(12.).gap(8.).radius(8.).background(Color::Selection)
                    .align(Align::Center).show(ui, |ui| {
                        icon(&icons::LAYOUT_GRID).size(15., 15.).show(ui);
                        text(l.text("project-atlas", "Project atlas")).font_size(13.).weight(650).show(ui);
                        spacer().show(ui);
                        text("header / spans both columns").font_size(11.).color(Color::Muted).show(ui);
                    });
                column().grid_cell(1, 2).padding(12.).gap(10.).radius(8.).background(Color::Control).show(ui, |ui| {
                    text(l.text("library", "LIBRARY")).font_size(10.).weight(700).color(Color::Muted).show(ui);
                    text(l.text("overview", "Overview")).font_size(12.).color(Color::Accent).show(ui);
                    text(l.text("collections", "Collections")).font_size(12.).show(ui);
                    text_fmt(format_args!("{nav:.0} px")).font_size(11.).color(Color::Muted).show(ui);
                });
                column().grid_cell(2, 2).padding_x(16.).padding_y(12.).gap(10.).radius(8.).background(Color::Surface)
                    .show(ui, |ui| {
                        text(l.text("the-remaining-space", "The remaining space")).font_size(17.).weight(650).show(ui);
                        text(l.text(
                            "one-fractional-track-absorbs-changes-in-the-sidebar-and-window-width",
                            "One fractional track absorbs changes in the sidebar and window width.",
                        )).font_size(12.).color(Color::Muted).show(ui);
                        spacer().show(ui);
                        grid().grid_columns([fr(1.), fr(2.), fr(1.)]).column_gap(6.).height(32.).show(ui, |ui| {
                            for (index, label) in ["1fr", "2fr", "1fr"].into_iter().enumerate()
                            {
                                column().key(index).radius(5.).padding(6.).background(Color::Selection)
                                    .show(ui, |ui| {
                                        text(label).font_size(11.).color(Color::Accent).show(ui);
                                    });
                            }
                        });
                    });
                row().grid_cell_span(1, 3, 2, 1).padding_x(10.).justify(Justify::SpaceBetween).align(Align::Center)
                    .radius(6.).background(Color::Control).show(ui, |ui| {
                        text(l.text("ready", "Ready")).font_size(11.).color(Color::Muted).show(ui);
                        text("grid spans · independent row / column gaps").font_size(10.).color(Color::Muted).show(ui);
                    });
            });
    }).show(ui);
}

#[component]
#[rustfmt::skip]
fn flex_card(ui: &mut Ui<'_>, l: &dyn Localizer, expanded: bool) {
    panel(None, None, |ui: &mut Ui<'_>| {
        title(ui, &l.text("a-flexible-toolbar", "A flexible toolbar"), "Flexbox");
        let basis = ui.animate_to(if expanded { 180. } else { 100. }, Animation::SMOOTH);
        row().width_full().height(84.).padding_x(16.).padding_y(10.).gap(10.).align(Align::Start).radius(9.)
            .background(Color::Control).show(ui, |ui| {
                column().flex_basis(basis).height(40.).padding(10.).radius(7.).background(Color::Selection)
                    .show(ui, |ui| {
                        text("flex-basis").font_size(12.).color(Color::Accent).show(ui);
                    });
                spacer().show(ui);
                column().flex_basis(90.).height(32.).align_self(Align::End).padding(8.).radius(7.)
                    .background(Color::Selection).show(ui, |ui| {
                        text("auto margin").font_size(11.).color(Color::Accent).show(ui);
                    });
            });
        text(l.text(
            "the-leading-item-animates-its-basis-the-trailing-item-stays-at-the-far-edge",
            "The leading item animates its basis; the trailing item stays at the far edge.",
        )).font_size(12.).color(Color::Muted).show(ui);
    }).show(ui);
}

fn title(ui: &mut Ui<'_>, label: &str, badge_text: &str) {
    row()
        .width_full()
        .gap(12.)
        .justify(Justify::SpaceBetween)
        .show(ui, |ui| {
            text(label).font_size(16.).weight(650).show(ui);
            badge(badge_text, Tone::Neutral).show(ui);
        });
}
