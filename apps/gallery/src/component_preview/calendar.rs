//! Browse a calendar in one of the bundled widget locales.
//! @family Controls
use plico::WeekStart;
use plico_i18n::{Catalog, HourCycle, Region, widgets};
use plico_tree::prelude::*;
use std::sync::OnceLock;

#[rustfmt::skip]
pub(super) fn preview(ui: &mut Ui<'_>) {
    static CATALOGS: [[OnceLock<Catalog>; 2]; 4] = [const { [const { OnceLock::new() }; 2] }; 4];
    let locales = [
        ("en-US", widgets::EN),
        ("zh-CN", widgets::ZH_CN),
        ("ja-JP", widgets::JA),
        ("zh-TW", widgets::ZH_HANT),
    ];
    ui.local(
        || {
            let date = plico::CalendarDate::new(2026, 11, 1).expect("valid date");
            (0, false, plico::CalendarState::new(date))
        },
        |(index, british, month), ui| {
            column().gap(8.).show(ui, |ui| {
                segmented(index, &["English", "简体中文", "日本語", "繁體中文"]).aria_label("Calendar language").show(ui);
                checkbox("Use British regional settings", &mut *british).show(ui);
                let catalog = CATALOGS[*index][usize::from(*british)].get_or_init(|| {
                    let (tag, resource) = locales[*index];
                    if *british {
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
                    }.expect("validated widget catalog")
                });
                calendar(month).locale(catalog).show(ui);
            });
        },
    );
}
