#![cfg(feature = "embedded-data")]
use plico::{Direction, Localizer};
use plico_i18n::{Catalog, Error, FluentArgs, PSEUDO_ACCENTS, PSEUDO_BIDI, is_pseudo};
use std::sync::Arc;

const SOURCE: &str = "color = Color\nhello = Hi { $person }\nword = one\nref = Read { word }\nfiles = { $count ->\n    [one] One file\n   *[other] { $count } files\n}\nonly = { $person }";

#[test]
fn accents_pad_only_rendered_source_characters_and_preserve_values() {
    let cat = Catalog::new("en-XA-u-nu-latn", [SOURCE]).unwrap();
    assert!(is_pseudo("en_XA.UTF-8"));
    assert!(is_pseudo("ar-XB-u-nu-latn"));
    assert!(!is_pseudo("ar"));
    assert_eq!(cat.locale(), "en-XA-u-nu-latn");
    assert_eq!(cat.direction(), Direction::Ltr);
    assert_eq!(cat.text("color", "fallback"), "[Çöļöŕ one]");
    assert_eq!(cat.format("ref", None).unwrap(), "[Ŕéåð öñé one]");
    let mut args = FluentArgs::new();
    args.set("person", "A long name 李");
    args.set("count", 1);
    assert_eq!(
        cat.format("hello", Some(&args)).unwrap(),
        "[Ĥî A long name 李 one]"
    );
    assert_eq!(cat.format("only", Some(&args)).unwrap(), "[A long name 李]");
    assert_eq!(cat.format("files", Some(&args)).unwrap(), "[Öñé ƒîļé one]");
    args.set("count", 2);
    assert_eq!(cat.format("files", Some(&args)).unwrap(), "[2 ƒîļéš one]");
    assert!(matches!(
        cat.format("hello", None),
        Err(Error::Format { .. })
    ));
    assert_eq!(cat.text("unknown", "Untranslated"), "Untranslated");
}

#[test]
fn bidi_wraps_words_and_arguments_separately_using_the_source_plural_rules() {
    let cat = Catalog::new(PSEUDO_BIDI, [SOURCE]).unwrap();
    assert_eq!(cat.direction(), Direction::Rtl);
    let word = |s: &str| format!("\u{200f}\u{202e}{s}\u{202c}\u{200f}");
    let mut args = FluentArgs::new();
    args.set("person", "ABC 123");
    args.set("count", 2);
    assert_eq!(
        cat.format("hello", Some(&args)).unwrap(),
        format!("{} \u{200f}ABC 123\u{200f}", word("Hi"))
    );
    assert_eq!(
        cat.format("files", Some(&args)).unwrap(),
        format!("\u{200f}2\u{200f} {}", word("files"))
    );
    assert_eq!(
        cat.number(1234),
        Catalog::new("en", []).unwrap().number(1234)
    );
}

#[test]
fn explicit_source_fallback_preserves_its_language_and_ordinary_messages() {
    let source = Arc::new(
        Catalog::new(
            "ja",
            ["cancel = Abbrechen\nfiles = { $count ->\n    [one] Singular\n   *[other] Other\n}"],
        )
        .unwrap(),
    );
    let cat = Catalog::new(PSEUDO_ACCENTS, [])
        .unwrap()
        .with_fallback(source.clone());
    let mut args = FluentArgs::new();
    args.set("count", 1);
    assert_eq!(cat.format("cancel", None).unwrap(), "[Åƀƀŕéçĥéñ one]");
    assert_eq!(cat.format("files", Some(&args)).unwrap(), "[Öţĥéŕ one]");
    assert_eq!(source.format("cancel", None).unwrap(), "Abbrechen");
    let cat = Catalog::new(PSEUDO_BIDI, [])
        .unwrap()
        .with_inherited_resources([("ar", "test = Arabic"), ("en", "test = English")])
        .unwrap();
    assert!(cat.format("test", None).unwrap().contains("English"));
    assert!(
        Catalog::new("en", [])
            .unwrap()
            .with_inherited_resources([(PSEUDO_ACCENTS, SOURCE)])
            .is_err()
    );
}
