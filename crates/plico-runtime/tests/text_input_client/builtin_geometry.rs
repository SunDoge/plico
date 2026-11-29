use super::*;

struct Field(TextBuffer);
impl HostView for Field {
    fn show(&mut self, cx: &mut UiContext<'_>) {
        column(cx).padding(12).translate(17., 5.).children(|cx| {
            text_input(cx, "Field", &self.0)
                .width(130.)
                .height(85.)
                .autofocus(true)
                .password_visible(true)
                .placeholder("Placeholder");
        });
    }
}

fn center_left([x, y, _, bottom]: [f64; 4]) -> Point {
    Point {
        x: x + 0.1,
        y: (y + bottom) * 0.5,
    }
}

#[test]
fn composed_geometry_round_trips_display_offsets_on_a_scrolled_multiline_field() {
    let prefix = "Line\n".repeat(80);
    let units = prefix.encode_utf16().count();
    let buffer = TextBuffer::multiline();
    buffer.set(format!("{prefix}A").into());
    let mut source = Source::new(Field(buffer));
    let mut text = TextContext::new();
    source.build_frame(&mut text, 320, 200);
    source.handle_event(UiEvent::Ime(ImeEvent::Preedit {
        text: "😀x".into(),
        cursor: Some((4, 4)),
    }));
    source.build_frame(&mut text, 320, 200);
    assert_eq!(
        source.ime_state().unwrap().marked_range_utf16,
        Some(units + 1..units + 4)
    );
    assert!(source.ime_query_bounds(0..1).is_none());
    let first = source.ime_query_bounds(units + 2..units + 4).unwrap();
    assert_eq!(first.actual_range, Some(units + 1..units + 3));
    assert!(first.value[2] > first.value[0]);
    for offset in [units, units + 1, units + 3, units + 4] {
        let caret = source.ime_query_bounds(offset..offset).unwrap();
        assert_eq!(caret.actual_range, Some(offset..offset));
        assert_eq!(
            source.ime_character_index_for_point(center_left(caret.value)),
            Some(offset)
        );
    }
}

#[test]
fn placeholder_and_revealed_password_do_not_publish_display_text_offsets() {
    let mut text = TextContext::new();
    let buffer = TextBuffer::new();
    let mut source = Source::new(Field(buffer.clone()));
    source.build_frame(&mut text, 320, 200);
    let caret = source.ime_query_bounds(9..50).unwrap();
    assert_eq!(caret.actual_range, Some(0..0));
    let mut point = center_left(caret.value);
    point.x += 24.;
    assert_eq!(source.ime_character_index_for_point(point), Some(0));
    buffer.set_secret(true);
    buffer.set("visible secret".to_owned().into());
    source.build_frame(&mut text, 320, 200);
    assert_eq!(source.ime_character_index_for_point(point), None);
    assert_eq!(source.ime_query_bounds(0..1), None);
}

#[test]
fn soft_wrapped_carets_use_their_visual_line_for_point_queries() {
    let buffer = TextBuffer::multiline();
    buffer.set("x ".repeat(24).into());
    let mut source = Source::new(Field(buffer));
    source.build_frame(&mut TextContext::new(), 320, 200);
    let first = source.ime_query_bounds(0..0).unwrap().value;
    let (offset, next_line) = (1..48)
        .find_map(|i| {
            let rect = source.ime_query_bounds(i..i)?.value;
            (rect[1] >= first[3] - 1.).then_some((i, rect))
        })
        .expect("text must wrap within the field");
    assert_eq!(
        source.ime_character_index_for_point(center_left(next_line)),
        Some(offset)
    );
}
