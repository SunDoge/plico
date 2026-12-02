#![cfg(feature = "embedded-data")]
use plico::{
    CalendarDate, CalendarState, DecimalValidation, Engine, Localizer, ModalState, WeekStart,
    widgets::*,
};
use plico_i18n::{Catalog, Error, FluentArgs, widgets};
use std::sync::Arc;

fn date() -> CalendarDate {
    CalendarDate::new(2026, 11, 3).unwrap()
}
fn en() -> Catalog {
    Catalog::new("en-US", [widgets::EN]).unwrap()
}
fn zh() -> Catalog {
    Catalog::new("zh-CN", [widgets::ZH_CN]).unwrap()
}

#[test]
fn fluent_variables_plural_rules_fallback_and_diagnostics() {
    let fallback = Arc::new(Catalog::new("en-US", ["hello = Hello, { $name }!\nitems = { $count ->\n [one] One item\n *[other] { $count } items\n}\nonly-english = Fallback\nbroken = { $missing }"]).unwrap());
    let translated = Catalog::new(
        "zh-CN",
        ["hello = 你好，{ $name }！\nitems = { $count } 项"],
    )
    .unwrap()
    .with_fallback(fallback.clone());
    let mut args = FluentArgs::new();
    args.set("name", "Plico");
    args.set("count", 1);
    assert!(
        translated
            .format("hello", Some(&args))
            .unwrap()
            .contains("Plico")
    );
    assert_eq!(fallback.format("items", Some(&args)).unwrap(), "One item");
    args.set("count", 2);
    assert!(fallback.format("items", Some(&args)).unwrap().contains("2"));
    assert!(
        translated
            .format("items", Some(&args))
            .unwrap()
            .contains("项")
    );
    assert_eq!(translated.format("only-english", None).unwrap(), "Fallback");
    assert!(matches!(
        translated.format("unknown", None),
        Err(Error::Missing { .. })
    ));
    assert!(matches!(
        translated.format("broken", None),
        Err(Error::Format { .. })
    ));
    assert_eq!(translated.text("broken", "Safe label"), "Safe label");
    assert_eq!(translated.take_errors().len(), 1);
    assert!(translated.take_errors().is_empty());
    assert!(Catalog::new("en", ["not a valid FTL resource"]).is_err());
    assert!(Catalog::new("en", ["a = one", "a = two"]).is_err());
    assert!(Catalog::new("not@a@locale", [""]).is_err());
}

#[test]
fn decimal_validation_localizes_precision_and_preserves_exact_bounds() {
    use DecimalValidation::{AtLeast, AtMost, DecimalPlaces, InvalidNumber, WholeNumber};
    let en = en();
    let zh = zh();
    let remove_isolates = |message: &str| message.replace(['\u{2068}', '\u{2069}'], "");
    assert_eq!(zh.decimal_validation(InvalidNumber), "请输入数字");
    assert_eq!(zh.decimal_validation(WholeNumber), "请输入整数");
    assert_eq!(
        en.decimal_validation(DecimalPlaces(1)),
        "Use at most 1 decimal place"
    );
    assert_eq!(
        remove_isolates(&en.decimal_validation(DecimalPlaces(2))),
        "Use at most 2 decimal places"
    );
    assert_eq!(
        remove_isolates(&zh.decimal_validation(DecimalPlaces(2))),
        "最多保留 2 位小数"
    );
    let bound = "99999999999999999999.00";
    assert_eq!(
        remove_isolates(&zh.decimal_validation(AtLeast(bound))),
        format!("请输入不小于 {bound} 的值")
    );
    assert_eq!(
        remove_isolates(&zh.decimal_validation(AtMost(bound))),
        format!("请输入不大于 {bound} 的值")
    );
    let empty = Catalog::new("zh-CN", []).unwrap();
    assert_eq!(
        empty.decimal_validation(AtMost(bound)),
        format!("Enter {bound} or less")
    );
}

#[test]
fn changing_catalog_relocalizes_an_existing_decimal_validation() {
    let mut engine = Engine::default();
    let mut value = "1.234".to_owned();
    let en = en();
    let zh = zh();
    let mut draw = |engine: &mut Engine, catalog: &Catalog| {
        engine
            .frame_declarations(|cx| {
                cx.localized(catalog, |cx| {
                    decimal_input(cx, "Amount", &mut value, "0", "", "0.01");
                })
            })
            .unwrap();
    };
    draw(&mut engine, &en);
    let editor = engine
        .node_changes()
        .iter()
        .map(|change| change.entity)
        .find(|&entity| engine.standalone_validation_error(entity).is_some())
        .unwrap();
    assert!(
        engine
            .standalone_validation_error(editor)
            .unwrap()
            .starts_with("Use at most ")
    );
    draw(&mut engine, &zh);
    assert!(
        engine
            .standalone_validation_error(editor)
            .unwrap()
            .starts_with("最多保留 ")
    );
    assert_eq!(value, "1.234");
}
#[test]
fn trimmed_icu_data_formats_dates_weekdays_and_exact_integers() {
    let en = en();
    let zh = zh();
    assert_eq!(en.number(1_234_567), "1,234,567");
    assert!(matches!(
        zh.text("dialog-close", "Close dialog"),
        std::borrow::Cow::Borrowed(_)
    ));
    assert_eq!(
        Catalog::new("en-US-u-nu-latn", [widgets::EN])
            .unwrap()
            .number(1234),
        "1,234"
    );
    assert_eq!(
        en.number(9_007_199_254_740_993_i64),
        "9,007,199,254,740,993"
    );
    assert_eq!(en.month_year(date()), "November 2026");
    assert!(zh.month_year(date()).contains("2026年11月"));
    assert_eq!(en.weekday(0), "Sun");
    assert_eq!(zh.weekday(0), "周日");
    assert!(zh.date(date()).contains("2026"));
    assert!(en.date(date()).contains("Nov"));
    assert!(Catalog::with_data("en", [""], b"not an ICU blob").is_err());
    assert!(include_bytes!("../data/icu4x.postcard").len() < 50_000);
}
#[test]
fn switching_catalog_updates_existing_nodes_without_changing_widget_identity() {
    let en = en();
    let zh = zh();
    let mut engine = Engine::default();
    engine.set_text_edit_menu_slot("editor".into());
    let mut calendar = CalendarState::new(date());
    let draw = |engine: &mut Engine, localizer: &dyn Localizer, state: &mut CalendarState| {
        engine
            .frame_declarations(|cx| {
                cx.localized(localizer, |cx| {
                    let label = cx.tr("dialog-close", "Close dialog");
                    button(cx).text(label).key("action");
                    calendar_with(cx, state, WeekStart::Monday, Some(date()));
                    column(cx).key("editor").end();
                })
            })
            .unwrap();
    };
    draw(&mut engine, &en, &mut calendar);
    let id = engine.find(engine.root(), "action").unwrap();
    let editor = engine.find(engine.root(), "editor").unwrap();
    assert_eq!(engine.text_edit_menu_labels(editor).unwrap().cut, "Cut");
    let before = engine.node(id).unwrap().text.to_owned();
    draw(&mut engine, &zh, &mut calendar);
    assert_eq!(engine.find(engine.root(), "action"), Some(id));
    assert_ne!(engine.node(id).unwrap().text, before);
    assert_eq!(engine.find(engine.root(), "editor"), Some(editor));
    let menu = engine.text_edit_menu_labels(editor).unwrap();
    assert_eq!(
        [
            &menu.undo,
            &menu.cut,
            &menu.copy,
            &menu.paste,
            &menu.delete,
            &menu.select_all
        ],
        ["撤销", "剪切", "复制", "粘贴", "删除", "全选"],
    );
    assert!(format!("{:?}", engine.snapshot()).contains("关闭对话框"));
    assert_eq!(calendar.month(), date().first_of_month());
}
#[test]
fn nested_scopes_portals_and_unwinding_do_not_leak_locale() {
    let en = en();
    let zh = zh();
    let mut engine = Engine::default();
    let mut open = ModalState::default();
    open.open();
    engine
        .frame_declarations(|cx| {
            assert_eq!(cx.localizer().locale(), "en");
            cx.localized(&zh, |cx| {
                column(cx).children(|cx| {
                    assert_eq!(cx.localizer().locale(), "zh-CN");
                    cx.keyed("scope", |cx| assert_eq!(cx.localizer().locale(), "zh-CN"));
                    modal(cx, &mut open).title("Dialog").children(|cx| {
                        assert_eq!(cx.localizer().locale(), "zh-CN");
                        cx.localized(&en, |cx| assert_eq!(cx.localizer().locale(), "en-US"));
                        assert_eq!(cx.localizer().locale(), "zh-CN");
                    });
                });
            });
            let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                cx.localized(&zh, |_| panic!("scope exit"))
            }));
            assert!(result.is_err());
            assert_eq!(cx.localizer().locale(), "en");
        })
        .unwrap();
    assert!(format!("{:?}", engine.snapshot()).contains("关闭对话框"));
}

#[test]
fn clock_format_uses_the_regional_hour_cycle_and_local_day_period_order() {
    let us = en();
    let english = us.time_input_format();
    let period = english.day_periods.unwrap();
    assert_eq!(english.separator, ":");
    assert!(!period.first);
    assert_eq!((period.am.as_ref(), period.pm.as_ref()), ("AM", "PM"));
    assert_eq!(us.time_input_number(4, 2), "04");

    assert!(zh().time_input_format().day_periods.is_none());
    let zh_12 = Catalog::new("zh-CN-u-hc-h12", [widgets::ZH_CN]).unwrap();
    let chinese = zh_12.time_input_format();
    let period = chinese.day_periods.unwrap();
    assert!(period.first);
    assert_eq!(chinese.separator, ":");
    assert_eq!((period.am.as_ref(), period.pm.as_ref()), ("上午", "下午"));
    assert_eq!(zh_12.text("time-minutes", "minutes"), "分钟");

    let us_24 = Catalog::new("en-US-u-hc-h23", [widgets::EN]).unwrap();
    assert!(us_24.time_input_format().day_periods.is_none());
}

#[test]
fn regional_numeric_dates_and_week_start_follow_the_locale() {
    let day = CalendarDate::new(2026, 1, 5).unwrap();
    let en = en();
    let zh = zh();
    assert_eq!(en.short_date(day), "1/5/2026");
    assert_eq!(zh.short_date(day), "2026/1/5");
    assert_eq!(en.full_date(day), "January 5, 2026");
    assert_eq!(en.week_start(), WeekStart::Sunday);
    let uk = Catalog::new("en-GB", [widgets::EN]).unwrap();
    assert_eq!(uk.short_date(day), "05/01/2026");
    assert_eq!(uk.week_start(), WeekStart::Monday);
    assert_eq!(zh.week_start(), WeekStart::Monday);
    let override_start = Catalog::new("en-US-u-fw-sat", [widgets::EN]).unwrap();
    assert_eq!(override_start.week_start(), WeekStart::Saturday);
}

#[test]
fn find_status_and_search_controls_follow_the_active_widget_catalog() {
    let mut engine = Engine::default();
    let mut open = true;
    let mut query = String::from("needle");
    let mut current = 2;
    let en = en();
    let zh = zh();
    for (catalog, status, action, clear) in [
        (&en, "3 of 12", "Previous match", "Clear search"),
        (&zh, "第 3 项，共 12 项", "上一个匹配项", "清空搜索"),
    ] {
        engine
            .frame_declarations(|cx| {
                cx.localized(catalog, |cx| {
                    find_bar(cx, &mut open, &mut query, 12, &mut current);
                    search_field(cx, "Filter", "Filter", &mut query);
                })
            })
            .unwrap();
        fn contains(
            nodes: &[plico::ViewNode],
            role: Option<plico::WidgetRole>,
            text: &str,
        ) -> bool {
            nodes.iter().any(|node| {
                (node.text == text && role.is_none_or(|r| node.style.role == Some(r)))
                    || contains(&node.children, role, text)
            })
        }
        let tree = engine.snapshot();
        let label = catalog.find_matches(3, 12);
        assert_eq!(label.replace(['\u{2068}', '\u{2069}'], ""), status);
        assert!(contains(&tree, Some(plico::WidgetRole::Status), &label));
        assert!(contains(&tree, None, action) && contains(&tree, None, clear));
        assert!(catalog.take_errors().is_empty());
    }
}

#[test]
fn removal_buttons_format_the_entire_action_with_the_token_name() {
    let trailing = Catalog::new("en", ["remove-token-label = { $token } — remove"]).unwrap();
    let mut engine = Engine::default();
    let mut recipients = vec!["Ada".to_string()];
    for (catalog, expected) in [
        (en(), "Remove Ada"),
        (zh(), "移除Ada"),
        (trailing, "Ada — remove"),
    ] {
        engine
            .frame_declarations(|cx| {
                cx.localized(&catalog, |cx| {
                    token_field(cx, "Recipients", &mut recipients, &[]).response();
                    tag(cx, "Ada");
                })
            })
            .unwrap();
        fn count(nodes: &[plico::ViewNode], expected: &str) -> usize {
            nodes
                .iter()
                .map(|n| {
                    usize::from(
                        n.kind == plico::Kind::ButtonBase
                            && n.text.replace(['\u{2068}', '\u{2069}'], "") == expected,
                    ) + count(&n.children, expected)
                })
                .sum()
        }
        assert_eq!(count(&engine.snapshot(), expected), 2);
        assert!(catalog.take_errors().is_empty());
    }
}

#[test]
fn color_value_names_both_axes_in_catalog_order() {
    for (catalog, expected) in [
        (en(), "40% saturation, 75% brightness"),
        (zh(), "饱和度 40%，亮度 75%"),
    ] {
        assert_eq!(
            catalog
                .color_value(40, 75)
                .replace(['\u{2068}', '\u{2069}'], ""),
            expected
        );
        assert!(catalog.take_errors().is_empty());
    }
}

#[test]
fn bundled_widget_catalogs_format_every_english_message() {
    let mut args = FluentArgs::new();
    for key in [
        "min",
        "max",
        "n",
        "total",
        "current",
        "saturation",
        "brightness",
    ] {
        args.set(key, 2);
    }
    args.set("token", "Ada");
    for (locale, resource) in [
        ("en", widgets::EN),
        ("ja", widgets::JA),
        ("zh-CN", widgets::ZH_CN),
        ("zh-TW", widgets::ZH_HANT),
    ] {
        let catalog = Catalog::new(locale, [resource]).unwrap();
        for id in widgets::EN
            .lines()
            .filter_map(|line| line.split_once(" = ").map(|(id, _)| id))
        {
            let result = catalog.format(id, Some(&args));
            assert!(result.is_ok(), "{locale}/{id}: {result:?}");
        }
    }
}
