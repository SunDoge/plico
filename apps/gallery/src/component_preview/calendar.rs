//! Browse a calendar in one of the bundled widget locales.
//! @family Controls
use plico::WeekStart;
use plico::prelude::*;
use plico_i18n::{Catalog, HourCycle, Region, widgets};
use std::sync::OnceLock;

#[component]
pub(super) fn preview(cx: &mut UiContext) {
    static CATALOGS: [[OnceLock<Catalog>; 2]; 4] = [const { [const { OnceLock::new() }; 2] }; 4];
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
    let regional = cx.state(|| false);
    let mut british = regional.get();
    checkbox(cx, "Use British regional settings", &mut british);
    regional.set(british);
    let catalog = CATALOGS[index][usize::from(british)].get_or_init(|| {
        let (tag, resource) = locales[index];
        if british {
            Catalog::with_region(
                tag,
                [resource],
                Region {
                    locale: "en-GB",
                    preferences: Some((WeekStart::Monday, HourCycle::TwentyFour)),
                },
            )
        } else {
            Catalog::new(tag, [resource])
        }
        .expect("validated widget catalog")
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
