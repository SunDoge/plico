use super::*;
use plico_renderer::Point;

#[test]
fn rich_ranges_respect_wrap_affinity_and_report_the_represented_text() {
    let doc = Document::new(Text::new("alpha beta gamma delta\nnext paragraph"));
    doc.set_selection(0, 0);
    let mut h = harness(doc.clone(), [105., 200.]);
    h.paint();
    let editor = h.widget();
    let first = editor.ime_query_bounds(0..0).unwrap();
    let wrap = (1..22)
        .find(|&i| editor.ime_bounds_for_range(i..i).unwrap()[1] > first.value[1])
        .unwrap();
    let line = editor.ime_query_bounds(0..wrap).unwrap();
    assert_eq!(line.actual_range, Some(0..wrap));
    assert!(line.value[2] - line.value[0] > 1.);
    assert_eq!(
        editor.ime_query_bounds(std::ops::Range {
            start: wrap,
            end: 0
        }),
        Some(line)
    );
    assert_eq!(editor.ime_query_bounds(0..wrap + 1), Some(first.clone()));
    assert_eq!(editor.ime_query_bounds(0..27), Some(first));
    let second = editor.ime_query_bounds(wrap..wrap + 1).unwrap();
    assert_eq!(second.actual_range, Some(wrap..wrap + 1));
    let [x, y, _, bottom] = second.value;
    assert_eq!(
        editor.ime_character_index_for_point(Point {
            x: f64::from(x + 0.1),
            y: f64::from((y + bottom) * 0.5)
        }),
        Some(wrap)
    );
    doc.insert_text("updated ");
    assert!(h.widget().ime_bounds_for_range(0..1).is_none());
}

#[test]
fn rich_geometry_uses_virtual_utf16_offsets_during_composition() {
    let doc = Document::new(Text::new("a旧b"));
    doc.set_selection(1, 2);
    let mut h = harness(doc.clone(), [300., 90.]);
    h.paint();
    h.event(&UiEvent::Ime(ImeEvent::Preedit {
        text: "😀字".into(),
        cursor: Some((4, 4)),
    }));
    h.paint();
    let editor = h.widget();
    let composed = editor.ime_query_bounds(2..4).unwrap();
    assert_eq!(composed.actual_range, Some(1..4));
    for offset in [0, 1, 3, 4, 5] {
        let [x, y, _, bottom] = editor.ime_bounds_for_range(offset..offset).unwrap();
        assert_eq!(
            editor.ime_character_index_for_point(Point {
                x: f64::from(x + 0.1),
                y: f64::from((y + bottom) * 0.5)
            }),
            Some(offset)
        );
    }
    assert_eq!(doc.text().to_string(), "a旧b");
}

#[test]
fn rich_geometry_excludes_offscreen_paragraphs_and_tracks_scroll() {
    let doc = Document::new(Text::new("line😀\n".repeat(150)));
    doc.set_selection(0, 0);
    let mut h = harness(doc.clone(), [190., 96.]);
    h.paint();
    assert!(h.widget().ime_bounds_for_range(0..4).is_some());
    let tail = 149 * 7;
    assert!(h.widget().ime_bounds_for_range(tail..tail + 4).is_none());
    doc.set_selection(149 * 6, 149 * 6);
    h.paint();
    assert!(h.widget().ime_bounds_for_range(0..4).is_none());
    let [x, top, _, bottom] = h.widget().ime_bounds_for_range(tail..tail + 4).unwrap();
    assert_eq!(
        h.widget().ime_character_index_for_point(Point {
            x: f64::from(x + 0.1),
            y: f64::from((top + bottom) * 0.5)
        }),
        Some(tail)
    );
}

#[test]
fn native_range_queries_floor_surrogate_offsets_near_the_end_of_a_long_paragraph() {
    let prefix = "abc 日本語 🙂 ".repeat(1_001);
    let unit = prefix.encode_utf16().count();
    let rune = prefix.chars().count();
    let doc = Document::new(Text::new(format!("{prefix}😀tail")));
    doc.set_selection(rune, rune);
    let mut h = harness(doc, [500., 160.]);
    h.paint();
    let editor = h.widget();
    let text = editor.ime_query_text(unit + 1..unit + 2).unwrap();
    assert_eq!(text.value, "😀");
    assert_eq!(text.actual_range, Some(unit..unit + 2));
    let before_emoji = editor.ime_query_bounds(unit..unit).unwrap();
    assert_eq!(
        editor.ime_query_bounds(unit + 1..unit + 1),
        Some(before_emoji.clone())
    );
    let [x, top, _, bottom] = before_emoji.value;
    assert_eq!(
        editor.ime_character_index_for_point(Point {
            x: f64::from(x + 0.1),
            y: f64::from((top + bottom) * 0.5),
        }),
        Some(unit)
    );
}
