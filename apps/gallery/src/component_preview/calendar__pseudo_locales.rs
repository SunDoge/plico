//! Inspect translated control labels and mirrored calendar navigation with pseudo-locales.
//! @family Controls
use plico::prelude::*;
use plico_i18n::{Catalog, PSEUDO_ACCENTS, PSEUDO_BIDI, widgets};
use std::sync::OnceLock;

#[component]
#[rustfmt::skip]
pub(super) fn preview(cx: &mut UiContext) {
    static CATALOGS: [OnceLock<Catalog>; 2] = [const { OnceLock::new() }; 2];
    let locale = cx.state(|| 0);
    let mut index = locale.get();
    segmented_control(cx, &mut index, &["Accents", "Bidirectional"]).label("Pseudo-locale").changed();
    locale.set(index);
    let catalog = CATALOGS[index].get_or_init(|| {
        Catalog::new([PSEUDO_ACCENTS, PSEUDO_BIDI][index], [widgets::EN]).expect("validated English widget catalog")
    });
    let state = cx.state(|| {
        plico::CalendarState::new(plico::CalendarDate::new(2026, 11, 1).expect("valid date"))
    });
    let mut month = state.get();
    cx.localized(catalog, |cx| {
        column(cx).direction(catalog.direction()) + |cx| {
            calendar(cx, &mut month, cx.localizer().week_start());
        };
    });
    state.set(month);
}
