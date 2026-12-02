use plico::{CalendarDate, Localizer};
use plico_i18n::{Catalog, Error, FluentArgs, chain, parent};
use std::sync::Arc;

#[test]
fn cldr_parents_follow_regional_exceptions_variants_and_nonlikely_scripts() {
    for (locale, expected) in [
        ("en-AU", "en-001"),
        ("en-001", "en"),
        ("en-GB", "en-001"),
        ("en-CH", "en-150"),
        ("en-150", "en-001"),
        ("en", ""),
        ("en-US", "en"),
        ("de-CH", "de"),
        ("zh-Hant-MO", "zh-Hant-HK"),
        ("zh-Hant-HK", "zh-Hant"),
        ("zh-Hant", ""),
        ("zh-Hans", "zh"),
        ("zh-Hans-CN", "zh-Hans"),
        ("sr-Latn", ""),
        ("sr-Latn-RS", "sr-Latn"),
        ("sr-Cyrl", "sr"),
        ("ja-Latn", ""),
        ("nb", "no"),
        ("pt-AO", "pt-PT"),
        ("pt-PT", "pt"),
        ("es-MX", "es-419"),
        ("es-419", "es"),
        ("ca-ES-valencia", "ca-ES"),
        ("de-DE-u-co-phonebk", "de"),
        ("en-XA", "en"),
        ("ar-XB", "ar"),
        ("", ""),
        ("C", ""),
        ("jbn-Latn", ""),
        ("jbn-Arab", "jbn"),
    ] {
        assert_eq!(
            parent(locale).as_deref(),
            (!expected.is_empty()).then_some(expected),
            "{locale}"
        );
    }
    for (tag, expected) in [
        ("en-AU", &["en-AU", "en-001", "en"][..]),
        ("zh-Hant-MO", &["zh-Hant-MO", "zh-Hant-HK", "zh-Hant"]),
        ("de", &["de"]),
        ("x", &[]),
        ("en_AU-u-hc-h12.UTF8", &["en-AU", "en-001", "en"]),
    ] {
        assert_eq!(chain(tag), expected);
    }
}

#[test]
fn long_variant_chains_are_bounded() {
    assert_eq!(
        chain("en-US-varia-varib-varic-varid-varie-varif-varig-varih-varii").len(),
        8
    );
}

fn catalog(locale: &str, source: &str) -> Catalog {
    Catalog::with_data(locale, [source], include_bytes!("../data/icu4x.postcard")).unwrap()
}

#[test]
fn messages_use_nearest_loaded_parent_then_explicit_fallback() {
    let date = CalendarDate::new(2026, 11, 3).unwrap();
    let original = catalog("en-GB-u-hc-h12", "");
    let messages = catalog("en-GB-u-hc-h12", "title = Title from leaf")
        .with_fallback(Arc::new(catalog(
            "ja",
            "untranslated = 日本語\nregional = Wrong language",
        )))
        .with_inherited_resources([
            ("en", "regional = Global\nbase = Base"),
            ("en-001", "regional = International\ncaption = { -action }"),
            ("en-001", "-action = Start"),
            ("en_GB", "base = British"),
            ("zh", "unrelated = No"),
        ])
        .unwrap();
    assert_eq!(messages.text("title", "Default"), "Title from leaf");
    assert_eq!(messages.text("regional", "Default"), "International");
    assert_eq!(messages.text("base", "Default"), "British");
    assert_eq!(messages.text("untranslated", "Default"), "日本語");
    assert_eq!(messages.text("unrelated", "Default"), "Default");
    assert_eq!(
        messages
            .text("caption", "Default")
            .replace(['\u{2068}', '\u{2069}'], ""),
        "Start"
    );
    assert_eq!(messages.locale(), original.locale());
    assert_eq!(messages.number(1234567), original.number(1234567));
    assert_eq!(messages.date(date), original.date(date));
    assert_eq!(messages.week_start(), original.week_start());
}

#[test]
fn script_boundary_and_malformed_parent_do_not_silently_change_language() {
    let messages = catalog("zh-Hant-MO", "")
        .with_inherited_resources([
            ("zh", "base = 简体"),
            ("zh-Hant", "base = 繁體\nonly-hant = 正體"),
            ("zh-Hant-HK", "base = 香港\nbroken = { $missing }"),
        ])
        .unwrap();
    assert_eq!(messages.text("base", ""), "香港");
    assert_eq!(messages.text("only-hant", ""), "正體");
    assert!(matches!(
        messages.format("broken", Some(&FluentArgs::new())),
        Err(Error::Format { .. })
    ));
    let no_hant = catalog("zh-Hant-MO", "")
        .with_inherited_resources([("zh", "base = 简体")])
        .unwrap();
    assert!(matches!(
        no_hant.format("base", None),
        Err(Error::Missing { .. })
    ));
    assert!(
        catalog("en-GB", "")
            .with_inherited_resources([("en", "label = A"), ("en", "label = B")])
            .is_err()
    );
}

#[test]
fn broken_nearer_translation_reports_an_error_instead_of_using_a_working_parent() {
    let catalog = catalog("en-GB", "message = { $missing }")
        .with_inherited_resources([("en", "message = Working fallback")])
        .unwrap();
    assert!(matches!(
        catalog.format("message", None),
        Err(Error::Format { .. })
    ));
}
