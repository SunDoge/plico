use plico::Direction::{Ltr, Rtl};
use plico_i18n::{direction, normalize};

#[test]
fn normalize_bcp47_posix_and_legacy_aliases() {
    for (tag, canonical) in [
        ("en-us", "en-US"),
        ("zh_CN.UTF-8", "zh-CN"),
        ("zh_TW", "zh-TW"),
        ("sr_RS@latin", "sr-Latn-RS"),
        ("sr_RS@euro", "sr-RS"),
        ("sr@Latin", "sr-Latn-RS"),
        ("de_DE.utf8@euro", "de-DE"),
        ("iw", "he"),
        ("in", "id"),
        ("nb", "nb"),
        ("zh-Hant-HK", "zh-Hant-HK"),
        ("es-419", "es-419"),
        (" en ", "en"),
        ("sr_RS-u-nu-latn.UTF-8@latin", "sr-Latn-RS-u-nu-latn"),
    ] {
        assert_eq!(normalize(tag).as_deref(), Some(canonical), "{tag}");
    }
    for tag in ["", "C", "POSIX", "C.UTF-8", "und", "x", "not@a@locale"] {
        assert_eq!(normalize(tag), None, "{tag}");
    }
}

#[test]
fn explicit_scripts_override_likely_scripts_and_regions() {
    for tag in [
        "ar",
        "ar-EG",
        "he",
        "iw",
        "fa",
        "ur",
        "ps",
        "yi",
        "dv",
        "ug",
        "ckb",
        "az-Arab",
        "ar-XB",
        "pa-Arab",
        "nqo",
        "jbn",
        "uz_AF.utf8",
        "en_US@hebrew",
        "fa-Aran",
        "und-AF",
    ] {
        assert_eq!(direction(tag), Rtl, "{tag}");
    }
    for tag in [
        "en",
        "zh",
        "ja",
        "az",
        "ku",
        "en-XA",
        "",
        "C",
        "he-Latn",
        "ar_EG@latin",
    ] {
        assert_eq!(direction(tag), Ltr, "{tag}");
    }
}

#[test]
fn custom_formatting_data_accepts_posix_and_preserves_preferences() {
    use plico_i18n::{Catalog, Error};
    let blob = include_bytes!("../data/icu4x.postcard");
    let catalog = Catalog::with_data("  en_US-u-nu-latn.UTF-8  ", ["hello = Hello"], blob).unwrap();
    assert_eq!(catalog.locale(), "en-US-u-nu-latn");
    assert_eq!(catalog.direction(), Ltr);
    assert_eq!(catalog.format("hello", None).unwrap(), "Hello");
    assert!(matches!(
        Catalog::with_data("C.UTF-8", [""], blob),
        Err(Error::Locale { .. })
    ));
}

#[path = "locale/plurals.rs"]
mod plurals;
