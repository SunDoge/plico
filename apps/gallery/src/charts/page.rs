//! Gallery chart cards share the same implementations as the individual previews.

use plico_tree::prelude::*;

use super::retained::{self, Sales};

pub struct ChartPage {
    sales: Sales,
    sample: Option<usize>,
    stacking: usize,
    platform: Option<usize>,
    log: bool,
    sym_region: usize,
}

impl Default for ChartPage {
    fn default() -> Self {
        Self {
            sales: Sales::default(),
            sample: None,
            stacking: 0,
            platform: None,
            log: true,
            sym_region: 0,
        }
    }
}

impl ChartPage {
    #[rustfmt::skip]
    pub fn show(&mut self, ui: &mut Ui<'_>) {
        scroll().width_full().height(0.).min_height(0.).grow(1.).show(ui, |ui| {
            column().width_full().padding_right(22.).gap(16.).show(ui, |ui| {
                text("Charts").font_size(24.).weight(650).show(ui);
                row().width_full().gap(16.).wrap(true).align(Align::Start).show(ui, |ui| {
                    card(ui, "Sales", |ui| retained::sales(ui, &mut self.sales));
                    card(ui, "Live data", |ui| retained::live(ui, &mut self.sample));
                    card(ui, "Visits by source", |ui| {
                        retained::visits(ui, &mut self.stacking)
                    });
                    card(ui, "Weight and fuel use", retained::scatter);
                    card(ui, "Users by platform", |ui| {
                        retained::donut(ui, &mut self.platform)
                    });
                    card(ui, "Latency across orders of magnitude", |ui| {
                        retained::latency(ui, &mut self.log)
                    });
                    card(ui, "Signed changes around zero", |ui| {
                        retained::signed(ui, &mut self.sym_region)
                    });
                });
            });
        });
    }
}

#[rustfmt::skip]
fn card(ui: &mut Ui<'_>, label: &str, body: impl FnOnce(&mut Ui<'_>)) {
    column().key(label).flex_basis(320.).grow(1.).min_width(0.).padding(18.).gap(12.).radius(10.)
        .background(Color::Surface).border(1., Color::Border).show(ui, |ui| {
            text(label).font_size(15.).weight(650).show(ui);
            body(ui);
        });
}
