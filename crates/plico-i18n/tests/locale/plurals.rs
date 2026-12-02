#[test]
fn plural_rules_match_mygo_icu_reference() {
    use plico_i18n::{Decimal, PluralCategory::*, PluralRuleType, plural_rules};
    // MyGO 2b2ff53d i18n/testdata/plurals_icu.json (MIT). The reference
    // encodes one category per decimal without passing through binary floats.
    let data: serde_json::Value =
        serde_json::from_str(include_str!("../data/plurals_icu.json")).unwrap();
    let numbers: Vec<Decimal> = data["numbers"]
        .as_array()
        .unwrap()
        .iter()
        .map(|n| n.as_str().unwrap().parse().unwrap())
        .collect();
    for (key, kind) in [
        ("cardinal", PluralRuleType::Cardinal),
        ("ordinal", PluralRuleType::Ordinal),
    ] {
        for (tag, cases) in data[key].as_object().unwrap() {
            let rules = plural_rules(tag, kind);
            let cases = cases.as_str().unwrap();
            assert_eq!(cases.len(), numbers.len());
            for (code, number) in cases.bytes().zip(&numbers) {
                let expected = match code {
                    b'z' => Zero,
                    b'o' => One,
                    b't' => Two,
                    b'f' => Few,
                    b'm' => Many,
                    b'x' => Other,
                    _ => panic!("invalid ICU fixture"),
                };
                assert_eq!(rules.category_for(number), expected, "{tag} {key} {number}");
            }
        }
    }
    assert_eq!(
        plural_rules("pt_PT.UTF-8", PluralRuleType::Cardinal).category_for(0),
        Other
    );
    assert_eq!(
        plural_rules("xx", PluralRuleType::Ordinal)
            .categories()
            .collect::<Vec<_>>(),
        [Other]
    );
}

#[test]
fn plural_operands_keep_decimal_precision_and_compact_exponents() {
    use plico_i18n::{PluralCategory::*, PluralRuleType::Cardinal, plural_operands, plural_rules};
    for (tag, number, expected) in [
        ("en", "1", One),
        ("en", "-1.0000000000000000000000000", Other),
        ("fr", " +1.2c6 ", Many),
        ("fr", "1.2E6", Many),
        ("fr", "1c3", Other),
        ("pl", "1000000000000000000021", Many),
        ("ru", "1000000000000000000021", One),
        ("lv", ".1", One),
        ("lv", "0.00000000000000000000001", One),
    ] {
        assert_eq!(
            plural_rules(tag, Cardinal).category_for(plural_operands(number).unwrap()),
            expected,
            "{tag} {number}"
        );
    }
    for input in [
        "", "-", ".", "1.", "1.2.3", "nan", "1c-2", "1e101", "1c", "1,0",
    ] {
        assert!(plural_operands(input).is_err(), "{input}");
    }
}
