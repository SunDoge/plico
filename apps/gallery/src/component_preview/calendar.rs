//! Browse a calendar in one of the bundled widget locales.
//! @family Controls
use plico::prelude::*;
use plico_i18n::{Catalog, widgets};
use std::sync::OnceLock;

#[component]
pub(super) fn preview(cx: &mut UiContext) {
    static CATALOGS: [OnceLock<Catalog>; 4] = [const { OnceLock::new() }; 4];
    let locales = [
        ("en-US", widgets::EN),
        ("zh-CN", widgets::ZH_CN),
        ("ja-JP", widgets::JA),
        ("zh-TW", widgets::ZH_HANT),
    ];
    let locale = cx.state(|| 0);
    let mut index = locale.get();
    segmented_control(
        cx,
        &mut index,
        &["English", "简体中文", "日本語", "繁體中文"],
    )
    .label("Calendar language")
    .changed();
    locale.set(index);
    let catalog = CATALOGS[index].get_or_init(|| {
        let (tag, resource) = locales[index];
        Catalog::new(tag, [resource]).expect("validated widget catalog")
    });
    let month = cx.state(|| {
        let date = plico::CalendarDate::new(2026, 11, 1).expect("valid date");
        plico::CalendarState::new(date)
    });
    let mut value = month.get();
    cx.localized(catalog, |cx| {
        let week_start = cx.localizer().week_start();
        calendar(cx, &mut value, week_start);
    });
    month.set(value);
}
