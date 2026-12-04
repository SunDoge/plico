//! The MyGO search field: a magnifier, the editable text and a clear button
//! that reports a change.
#[path = "support/find_named.rs"]
mod find_named;
use find_named::find;
use plico::prelude::*;
use plico::{Engine, Kind};

fn frame(engine: &mut Engine, view: impl FnOnce(&mut UiContext<'_>)) {
    engine.frame_declarations(view).unwrap();
}

#[test]
fn search_field_clears_the_text_and_reports_the_change() {
    let mut value = String::from("invoice");
    let mut engine = Engine::default();
    let mut response = SearchResponse::default();
    frame(&mut engine, |cx| {
        response = search_field(cx, "Search mail", "Search", &mut value);
    });
    assert!(!response.changed());
    assert!(!response.submitted());
    assert_eq!(value, "invoice");
    let clear = find(&engine, "Clear search").expect("a filled field shows the clear button");
    let editor = find(&engine, "Search mail").unwrap();
    engine.queue_click(clear);
    frame(&mut engine, |cx| {
        response = search_field(cx, "Search mail", "Search", &mut value);
    });
    assert!(value.is_empty(), "the clear button empties the field");
    assert!(response.changed(), "clearing is reported like typing");
    let buffer = engine.input(editor).unwrap().0;
    assert!(
        buffer.is_empty(),
        "the editor clears in the click declaration"
    );
    let revision = buffer.revision();
    frame(&mut engine, |cx| {
        response = search_field(cx, "Search mail", "Search", &mut value);
    });
    assert!(!response.changed());
    assert_eq!(engine.input(editor).unwrap().0.revision(), revision);
}

#[test]
fn search_field_hides_the_clear_button_when_empty() {
    let mut value = String::new();
    let mut engine = Engine::default();
    frame(&mut engine, |cx| {
        search_field(cx, "Search pages", "Search pages", &mut value);
    });
    assert!(find(&engine, "Clear search").is_none());
    let input = find(&engine, "Search pages").expect("the label names the input");
    assert_eq!(engine.node(input).unwrap().kind, Kind::TextInput);
}
