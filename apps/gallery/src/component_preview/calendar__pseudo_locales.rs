//! Inspect translated control labels and mirrored calendar navigation with pseudo-locales.
//! @family Controls
use plico_i18n::{Catalog, PSEUDO_ACCENTS, PSEUDO_BIDI, widgets};
use plico_tree::prelude::*;
use std::sync::OnceLock;

#[rustfmt::skip]
pub(super) fn preview(ui: &mut Ui<'_>) {
    static CATALOGS: [OnceLock<Catalog>; 2] = [const { OnceLock::new() }; 2];
    ui.local(
        || {
            let first = plico::CalendarDate::new(2026, 11, 1).expect("valid date");
            (0, plico::CalendarState::new(first))
        },
        |(index, month), ui| {
            column().gap(8.).show(ui, |ui| {
                segmented(index, &["Accents", "Bidirectional"]).aria_label("Pseudo-locale").show(ui);
                let catalog = CATALOGS[*index].get_or_init(|| {
                    Catalog::new([PSEUDO_ACCENTS, PSEUDO_BIDI][*index], [widgets::EN])
                        .expect("validated English widget catalog")
                });
                ui.provide(catalog.direction(), |ui| {
                    calendar(month).locale(catalog).show(ui);
                });
            });
        },
    );
}
