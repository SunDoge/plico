use plico_renderer::{FrameSource, ImeEvent, SemanticAction, SemanticRole, UiEvent};
use plico_tree::{TreeTester, prelude::*};

struct Demo(String);

impl TreeView for Demo {
    fn show(&mut self, ui: &mut Ui<'_>) {
        column().align(Align::Start).show(ui, |ui| {
            text_input("Message", &mut self.0).show(ui);
        });
    }
}

#[test]
fn semantic_selection_and_ime_commit_share_the_retained_document() {
    let mut tester = TreeTester::new(Demo("a😀b".into()));
    tester.focus_input("Message");
    let snapshot = tester.semantics();
    let id = snapshot
        .node_by_role(SemanticRole::TextInput, "Message", None)
        .unwrap()
        .id;
    let revision = snapshot.input_text[&id].revision;
    let select = SemanticAction::SetTextSelection {
        target: id,
        revision,
        selection: [1, 2],
    };
    assert!(tester.source.handle_semantic_action(select.clone()));
    tester.frame();
    assert_eq!(tester.semantics().input_text[&id].selection, [1, 2]);
    let ime = tester.source.ime_state().unwrap();
    assert_eq!(ime.selection_utf16, 1..3);
    assert_eq!(tester.source.selected_text().as_deref(), Some("😀"));
    assert!(ime.cursor_area[3] > ime.cursor_area[1]);

    tester.source.dispatch(
        &mut tester.text,
        UiEvent::Ime(ImeEvent::Preedit {
            text: "かな".into(),
            cursor: Some((0, 3)),
        }),
    );
    tester.frame();
    let ime = tester.source.ime_state().unwrap();
    assert_eq!(ime.marked_range_utf16, Some(1..3));
    assert_eq!(tester.view().0, "a😀b");
    tester.source.dispatch(
        &mut tester.text,
        UiEvent::Ime(ImeEvent::Commit("漢".into())),
    );
    tester.frame();
    assert_eq!(tester.view().0, "a漢b");
    assert_eq!(tester.source.ime_state().unwrap().marked_range_utf16, None);
    assert!(!tester.source.handle_semantic_action(select));

    assert!(
        tester
            .source
            .handle_semantic_action(SemanticAction::ReplaceText {
                target: id,
                range: plico::TextReplacement::All,
                text: "New message".into(),
            })
    );
    tester.frame();
    assert_eq!(tester.view().0, "New message");
}

#[test]
fn idle_time_between_rename_presses_is_measured_without_intermediate_redraws() {
    use plico_renderer::{Point, PointerButton, PointerEvent, PointerPhase, TextContext};
    use plico_tree::TreeSource;
    use std::time::Duration;

    struct Filename(String);
    impl TreeView for Filename {
        fn show(&mut self, ui: &mut Ui<'_>) {
            column().align(Align::Start).show(ui, |ui| {
                editable_text(&mut self.0).show(ui);
            });
        }
    }

    let clock = plico::VirtualClock::default();
    let mut source = TreeSource::with_clock(Filename("Notes.md".into()), clock.clone());
    source.set_semantics_enabled(true);
    let mut text = TextContext::new();
    source.build_frame(&mut text, 480, 300);
    let bounds = source
        .semantics()
        .node_by_role(SemanticRole::Label, "Notes.md", None)
        .unwrap()
        .bounds;
    let position = Point {
        x: f64::from((bounds[0] + bounds[2]) * 0.5),
        y: f64::from((bounds[1] + bounds[3]) * 0.5),
    };
    let click = |source: &mut TreeSource<Filename>| {
        for phase in [PointerPhase::Down, PointerPhase::Up] {
            source.handle_event(UiEvent::Pointer(PointerEvent {
                phase,
                position,
                button: Some(PointerButton::Primary),
                buttons: u32::from(phase == PointerPhase::Down),
                modifiers: Default::default(),
                properties: Default::default(),
            }));
        }
    };
    click(&mut source);
    clock.advance(Duration::from_secs(1)).unwrap();
    click(&mut source);
    assert!(
        source
            .semantics()
            .node_by_role(SemanticRole::TextInput, "Edit text", None)
            .is_none()
    );
    clock.advance(Duration::from_millis(100)).unwrap();
    click(&mut source);
    assert!(
        source
            .semantics()
            .node_by_role(SemanticRole::TextInput, "Edit text", None)
            .is_some()
    );
}
