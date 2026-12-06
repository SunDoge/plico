use super::*;
use crate::{Engine, Entity, InputEdit, InputNavigation};
use num_bigint::BigInt;

fn named(engine: &Engine, entity: Entity, label: &str) -> Option<Entity> {
    let node = engine.node(entity)?;
    if node.text == label {
        Some(entity)
    } else {
        node.children
            .iter()
            .find_map(|child| named(engine, *child, label))
    }
}

fn frame(engine: &mut Engine, value: &mut String) -> bool {
    let mut changed = false;
    engine
        .frame_declarations(|cx| {
            changed = decimal_input(cx, "Amount", value, "0", "", "0.01");
        })
        .unwrap();
    changed
}

#[test]
fn decimal_groups_and_precision_match_mygo() {
    for (text, expected) in [
        ("-123,456.0700", "-123456.07"),
        (" +.5 ", "0.50"),
        ("-0.000", "0.00"),
        (
            "9999999999999999999999999999999.99",
            "9999999999999999999999999999999.99",
        ),
    ] {
        assert_eq!(
            format_decimal(&parse_decimal(text, 2).unwrap(), 2),
            expected
        );
    }
    assert_eq!(parse_decimal("1,50", 2), Err(Fault::Invalid));
    assert_eq!(parse_decimal("1.005", 2), Err(Fault::Precision));
    assert_eq!(parse_decimal(".0", 0), Ok(BigInt::from(0)));
}

#[test]
fn external_value_replaces_invalid_draft_and_equivalent_spelling_is_not_a_change() {
    let mut engine = Engine::default();
    let mut value = "1234.50".to_owned();
    frame(&mut engine, &mut value);
    let input = named(&engine, engine.root(), "Amount").unwrap();
    let buffer = engine.input(input).unwrap().0.clone();
    engine.set_focused(Some(input));
    frame(&mut engine, &mut value);
    buffer.set("1,234.500".to_owned().into());
    assert!(!frame(&mut engine, &mut value));
    assert_eq!(value, "1234.50");
    buffer.set("-2".to_owned().into());
    assert!(!frame(&mut engine, &mut value));
    frame(&mut engine, &mut value);
    assert_eq!(
        engine.standalone_validation_error(input),
        Some("Enter 0.00 or more")
    );
    value = "55.50".into();
    assert!(!frame(&mut engine, &mut value));
    assert_eq!(buffer.text().as_deref(), Some("55.50"));
    assert!(engine.standalone_validation_error(input).is_none());
}

#[test]
fn invalid_text_survives_blur_and_buttons_step_exactly() {
    let mut engine = Engine::default();
    let mut value = "9007199254740992.01".to_owned();
    assert!(!frame(&mut engine, &mut value));
    let input = named(&engine, engine.root(), "Amount").unwrap();
    let buffer = engine.input(input).unwrap().0.clone();
    engine.set_focused(Some(input));
    frame(&mut engine, &mut value);
    buffer.set("1.005".to_owned().into());
    assert!(!frame(&mut engine, &mut value));
    engine.set_focused(None);
    assert!(!frame(&mut engine, &mut value));
    assert_eq!(buffer.text().as_deref(), Some("1.005"));
    assert_eq!(
        engine.standalone_validation_error(input),
        Some("Use at most 2 decimal places")
    );
    assert_eq!(value, "9007199254740992.01");

    let increase = named(&engine, engine.root(), "Increase Amount").unwrap();
    engine.queue_click(increase);
    assert!(frame(&mut engine, &mut value));
    assert_eq!(value, "9007199254740992.02");
    assert_eq!(buffer.text().as_deref(), Some("9007199254740992.02"));

    engine.set_focused(Some(input));
    frame(&mut engine, &mut value);
    buffer.set("1,234.5".to_owned().into());
    assert!(frame(&mut engine, &mut value));
    assert_eq!(value, "1234.50");
    assert_eq!(buffer.text().as_deref(), Some("1,234.5"));
    buffer.edit(InputEdit::Navigate(InputNavigation::Previous));
    assert!(frame(&mut engine, &mut value));
    assert_eq!(value, "1234.51");
}

#[test]
fn semantic_value_for_an_empty_amount_follows_the_configured_range() {
    for (min, max, expected) in [
        ("", "", 0.),
        ("-4", "3", 0.),
        ("1.25", "", 1.25),
        ("", "-2.50", -2.5),
    ] {
        let limits = Limits::parse(min, max, "0.01");
        assert_eq!(limits.semantic_range(None).value, Some(expected));
        // A parseable value outside the range is still announced as typed.
        assert_eq!(
            limits.semantic_range(Some(&BigInt::from(700))).value,
            Some(7.)
        );
    }
}
