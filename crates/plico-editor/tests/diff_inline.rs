use plico::prelude::*;
use plico_editor::{CodeEditor, CodeEditorState, DiffLayout, DiffState, diff_view};
use plico_renderer::{
    FrameSource, ImeEvent, KeyEvent, KeyLocation, KeyPhase, Point, PointerButton, PointerEvent,
    PointerPhase, TextContext, UiEvent,
};
use plico_runtime::{HostView, SurfaceSource};

const SLOT: &str = "editable-diff";

struct View(DiffState);

impl HostView for View {
    #[component]
    fn show(&mut self, cx: &mut UiContext<'_>) {
        diff_view(cx, &mut self.0, 220.);
    }
}

struct HostedDiff {
    source: SurfaceSource<View, CodeEditor>,
    editor: CodeEditorState,
    text: TextContext,
}

impl HostedDiff {
    fn new(old: &str, new: &str, layout: DiffLayout) -> Self {
        Self::with_wrap(old, new, layout, false)
    }

    fn with_wrap(old: &str, new: &str, layout: DiffLayout, wrap: bool) -> Self {
        let editor = CodeEditorState::new(new);
        let mut state = DiffState::from_editor(old, editor.clone());
        state.layout = layout;
        state.wrap = wrap;
        state.line_selection = true;
        let widget = state.inline_editor(SLOT).unwrap();
        let mut host = Self {
            source: SurfaceSource::new(View(state), widget, SLOT),
            editor,
            text: TextContext::new(),
        };
        host.source.set_semantics_enabled(true);
        host.settle();
        host
    }

    fn settle(&mut self) {
        for _ in 0..4 {
            self.source.build_frame(&mut self.text, 660, 360);
        }
        self.source.prepare_for_event(&mut self.text).unwrap();
    }

    fn position(&self, label: &str) -> Point {
        let snapshot = self.source.source.semantics();
        let node = snapshot
            .exposed_nodes()
            .into_iter()
            .find(|node| node.label.as_deref() == Some(label))
            .unwrap_or_else(|| panic!("missing {label}"));
        let [left, top, _, bottom] = node.bounds;
        Point {
            x: f64::from(left) + 1.,
            y: f64::from(top + bottom) * 0.5,
        }
    }

    fn click(&mut self, position: Point) {
        for phase in [PointerPhase::Down, PointerPhase::Up] {
            self.source.handle_event(UiEvent::Pointer(PointerEvent {
                phase,
                position,
                button: Some(PointerButton::Primary),
                buttons: u32::from(phase == PointerPhase::Down),
                modifiers: Modifiers::empty(),
                properties: Default::default(),
            }));
        }
    }

    fn key(&mut self, key: &str, modifiers: Modifiers) {
        self.source.prepare_for_event(&mut self.text).unwrap();
        self.source.handle_event(UiEvent::Key(KeyEvent {
            phase: KeyPhase::Down,
            key: key.into(),
            key_without_modifiers: key.into(),
            code: String::new(),
            text: None,
            text_with_all_modifiers: None,
            location: KeyLocation::Standard,
            modifiers,
            repeat: false,
            synthetic: false,
        }));
        self.settle();
    }
}

#[test]
fn clicking_the_new_text_edits_in_place_and_preserves_undo_for_both_layouts() {
    for layout in [DiffLayout::Split, DiffLayout::Unified] {
        let mut host = HostedDiff::new("same\nold value\n", "same\nnew value\n", layout);
        host.click(host.position("old value"));
        host.source
            .handle_event(UiEvent::TextInput("ignored".into()));
        assert_eq!(host.editor.text(), "same\nnew value\n");

        host.click(host.position("new value"));
        host.source.handle_event(UiEvent::Ime(ImeEvent::Preedit {
            text: "临时".into(),
            cursor: None,
        }));
        host.settle();
        let ime = host.source.ime_state().unwrap();
        assert_eq!(ime.marked_range_utf16, Some(5..7));
        let marked = host.source.ime_query_bounds(5..7).unwrap();
        assert_eq!(marked.actual_range, Some(5..7));
        assert!(marked.value[2] - marked.value[0] > 1.);
        for offset in [5, 6, 7, 9] {
            let [x, y, _, bottom] = host.source.ime_bounds_for_range(offset..offset).unwrap();
            assert_eq!(
                host.source.ime_character_index_for_point(Point {
                    x: x + 0.1,
                    y: (y + bottom) * 0.5
                }),
                Some(offset)
            );
        }
        assert!(
            host.source
                .ime_character_index_for_point(host.position("old value"))
                .is_none()
        );
        assert_eq!(host.editor.text(), "same\nnew value\n");

        host.source
            .handle_event(UiEvent::Ime(ImeEvent::Commit("更新".into())));
        host.settle();
        assert_eq!(host.editor.text(), "same\n更新new value\n");
        assert_eq!(
            host.source.source.view().0.document().new_text(),
            host.editor.text()
        );
        assert!(host.position("更新new value").x > 0.);
        host.key("z", Modifiers::CONTROL);
        assert_eq!(host.editor.text(), "same\nnew value\n");
    }
}

#[test]
fn wrap_navigation_preserves_column_selection_and_visual_home_end() {
    let line = "    abcdef ghijkl mnopqr stuvwx ABCDEF GHIJKL MNOPQR STUVWX 123456";
    let new = format!("{line}\nunique tail\n");
    let mut host = HostedDiff::with_wrap("previous\nunique tail\n", &new, DiffLayout::Split, true);
    let point = host.position("New line 1");
    host.click(Point {
        x: point.x + 50.,
        y: 8.,
    });
    host.key("Home", Modifiers::empty());
    assert_eq!(host.editor.selection(), [4, 4]);
    let first = host.source.ime_state().unwrap().cursor_area;

    host.key("ArrowDown", Modifiers::SHIFT);
    let [anchor, second_row] = host.editor.selection();
    assert_eq!(anchor, 4);
    assert!((4..line.len()).contains(&second_row));
    let second = host.source.ime_state().unwrap().cursor_area;
    assert!((second[0] - first[0]).abs() < 10.);
    assert!(second[1] > first[1] + 10.);

    host.key("Home", Modifiers::empty());
    let [row_start, _] = host.editor.selection();
    assert!((5..second_row).contains(&row_start));
    host.key("Home", Modifiers::empty());
    assert_eq!(host.editor.selection(), [4, 4]);
    host.key("End", Modifiers::empty());
    let [row_end, _] = host.editor.selection();
    assert!((5..row_start).contains(&row_end));
    let first_end = host.source.ime_state().unwrap().cursor_area;
    assert_eq!(first_end[1], first[1]);
    host.key("ArrowDown", Modifiers::empty());
    assert!(host.source.ime_state().unwrap().cursor_area[1] > first_end[1]);
}

#[test]
fn page_motion_reveals_the_caret_within_one_tall_wrapped_line() {
    let line = "abcdefghijk ".repeat(160);
    let new = format!("{line}\nunique tail\n");
    let mut host = HostedDiff::with_wrap("before\nunique tail\n", &new, DiffLayout::Unified, true);
    let point = host.position("New line 1");
    host.click(Point {
        x: point.x + 55.,
        y: 31.,
    });
    host.settle();
    assert!(host.source.ime_state().is_some());
    host.key("Home", Modifiers::empty());
    assert_eq!(host.editor.selection(), [0, 0]);
    host.key("PageDown", Modifiers::empty());
    let [one_page, _] = host.editor.selection();
    assert!((1..line.len()).contains(&one_page));
    host.key("PageDown", Modifiers::empty());
    let [two_pages, _] = host.editor.selection();
    assert!((one_page + 1..line.len()).contains(&two_pages));
    let caret = host.source.ime_state().unwrap().cursor_area;
    assert!(caret[1] >= 0. && caret[3] <= 220.5, "{caret:?}");
    host.key("PageUp", Modifiers::empty());
    assert_eq!(host.editor.selection(), [one_page, one_page]);
}

#[test]
fn unwrapped_caret_moves_the_pane_and_keeps_scrolled_text_clickable() {
    let line = format!("{} final", "abcdefghijkl ".repeat(20));
    let new = format!("{line}\nunique tail\n");
    for layout in [DiffLayout::Split, DiffLayout::Unified] {
        let mut host = HostedDiff::new("old value\nunique tail\n", &new, layout);
        let old = host.position("old value");
        host.click(host.position(&line));
        host.key("End", Modifiers::empty());
        let [offset, _] = host.source.widget.scroll_offset();
        assert!(offset > 600., "{offset}");
        assert_eq!(host.editor.selection(), [line.len(), line.len()]);
        let caret = host.source.ime_state().unwrap().cursor_area;
        let (left, right) = if layout == DiffLayout::Split {
            (330., 660.)
        } else {
            (45., 660.)
        };
        assert!(caret[0] > left && caret[2] < right, "{caret:?}");
        if layout == DiffLayout::Split {
            assert_eq!(host.position("old value"), old);
        } else {
            assert!(host.position("old value").x < old.x);
        }

        host.click(Point {
            x: caret[0] - 1.,
            y: (caret[1] + caret[3]) * 0.5,
        });
        assert_eq!(host.editor.selection(), [line.len(), line.len()]);
        host.key("Home", Modifiers::empty());
        assert_eq!(host.editor.selection(), [0, 0]);
        assert_eq!(host.source.widget.scroll_offset()[0], 0.);
    }
}

#[test]
fn pasting_a_long_unwrapped_line_reveals_the_new_caret_without_an_extra_input() {
    let mut host = HostedDiff::new("old", "after", DiffLayout::Split);
    host.click(host.position("after"));
    host.key("End", Modifiers::empty());
    let addition = "追加文本".repeat(35);
    host.source.handle_event(UiEvent::Paste(addition.clone()));
    host.settle();
    assert_eq!(host.editor.text(), format!("after{addition}"));
    assert!(host.source.widget.scroll_offset()[0] > 0.);
    let caret = host.source.ime_state().unwrap().cursor_area;
    assert!(caret[0] > 330. && caret[2] < 660., "{caret:?}");
    host.key("z", Modifiers::CONTROL);
    assert_eq!(host.editor.text(), "after");
    assert_eq!(host.source.widget.scroll_offset()[0], 0.);
}

#[test]
fn typing_into_an_empty_new_document_uses_the_same_buffer() {
    let mut host = HostedDiff::new("removed\n", "", DiffLayout::Unified);
    let mut point = host.position("New line 1");
    point.x += 55.;
    host.click(point);
    host.source.handle_event(UiEvent::TextInput("first".into()));
    host.settle();
    assert_eq!(host.editor.text(), "first");
    host.key("Enter", Modifiers::empty());
    host.source
        .handle_event(UiEvent::TextInput("second".into()));
    host.settle();
    assert_eq!(host.editor.text(), "first\nsecond");
    assert!(host.position("second").x > 0.);
}

#[test]
fn moving_the_caret_into_folded_context_reveals_the_target_line() {
    let old: String = (0..40).map(|i| format!("line {i}\n")).collect();
    let new = old.replacen("line 2\n", "changed\n", 1);
    let mut host = HostedDiff::new(&old, &new, DiffLayout::Unified);
    host.click(host.position("changed"));
    for _ in 0..4 {
        host.key("ArrowDown", Modifiers::empty());
    }
    let offset = new.find("line 6\n").unwrap();
    assert_eq!(host.editor.selection(), [offset, offset]);
    assert!(host.position("line 6").x > 0.);
}

#[test]
fn projected_geometry_maps_the_suffix_after_a_multiline_composition_replacement() {
    let mut host = HostedDiff::new("top\nremoved\n", "top\nabc\ndef\nlast", DiffLayout::Split);
    host.click(host.position("abc"));
    assert!(host.editor.select(5, 10)); // b, c, newline, d, e
    host.source.handle_event(UiEvent::Ime(ImeEvent::Preedit {
        text: "😀".into(),
        cursor: Some((4, 4)),
    }));
    host.settle();
    assert_eq!(
        host.source.ime_text_for_range(4..9).as_deref(),
        Some("a😀f\n")
    );
    for offset in [5, 8, 9, 10] {
        let [x, y, _, bottom] = host.source.ime_bounds_for_range(offset..offset).unwrap();
        assert_eq!(
            host.source.ime_character_index_for_point(Point {
                x: x + 0.1,
                y: (y + bottom) * 0.5
            }),
            Some(offset)
        );
    }
}
