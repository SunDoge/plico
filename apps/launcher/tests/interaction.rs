use launcher::{Category, Launcher};
use plico_desktop::{EffectPayload, WindowCommand};
use plico_renderer::{
    FrameSource, ImeEvent, KeyEvent, KeyLocation, KeyPhase, Modifiers, SemanticAction,
    SemanticRole, TextContext, UiEvent,
};
use plico_tree::{TreeSource, widgets::ScrollWidget};

fn key(value: &str) -> UiEvent {
    UiEvent::Key(KeyEvent {
        phase: KeyPhase::Down,
        key: value.into(),
        code: value.into(),
        key_without_modifiers: value.into(),
        text: None,
        text_with_all_modifiers: None,
        location: KeyLocation::Standard,
        modifiers: Modifiers::empty(),
        repeat: false,
        synthetic: false,
    })
}

fn frame(s: &mut TreeSource<Launcher>, tcx: &mut TextContext) {
    s.prepare_layout(tcx, 680, 526).unwrap();
}

#[test]
fn programmatic_selection_updates_the_immediate_view() {
    let mut s = TreeSource::new(Launcher::default());
    let mut tcx = TextContext::new();
    frame(&mut s, &mut tcx);
    s.update(|view| {
        for index in 1..=3 {
            view.select_result(index);
        }
    });
    frame(&mut s, &mut tcx);
    assert_eq!(s.view().selected_id(), Some("browser"));
    assert_eq!(
        s.semantics()
            .node_by_role(SemanticRole::Button, "Browser", None)
            .unwrap()
            .states
            .selected,
        Some(true)
    );
}

#[test]
fn autofocus_navigation_reveal_and_activation_keep_search_focus() {
    let mut s = TreeSource::new(Launcher::default());
    let mut tcx = TextContext::new();
    frame(&mut s, &mut tcx);
    let focus = s.focused();
    assert!(focus.is_some());
    assert!(s.ime_state().is_some());
    for _ in 0..8 {
        assert!(s.handle_event(key("ArrowDown")).consume_key_text);
        frame(&mut s, &mut tcx);
        assert_eq!(s.focused(), focus);
    }
    assert_eq!(s.view().selected_id(), Some("theme"));
    let scroll_id = s
        .tree
        .find_widget::<ScrollWidget>(ScrollWidget::scrollable)
        .expect("scrollable results viewport");
    let offset_y = s
        .tree
        .find_widget::<ScrollWidget>(|w| w.offset() > 0.)
        .expect("reveal scrolled the viewport down");
    assert_eq!(scroll_id, offset_y);
    let target = s
        .semantics()
        .node_by_role(SemanticRole::Button, "切换明暗主题", None)
        .unwrap()
        .id;
    assert!(s.view().dark());
    s.handle_event(key("Enter"));
    frame(&mut s, &mut tcx);
    assert!(!s.view().dark());
    assert_eq!(s.focused(), focus);
    assert!(s.view().feedback().contains("已切换"));
    // Accessibility/mouse-equivalent click follows the same action path.
    s.handle_semantic_action(SemanticAction::Click { target });
    frame(&mut s, &mut tcx);
    assert!(s.view().dark());
}

#[test]
fn search_empty_recovery_and_escape_close_are_native_actions() {
    let mut s = TreeSource::new(Launcher::default());
    let mut tcx = TextContext::new();
    frame(&mut s, &mut tcx);
    s.handle_event(UiEvent::TextInput("找不到这个应用".into()));
    frame(&mut s, &mut tcx);
    assert_eq!(s.view().result_count(), 0);
    assert_eq!(s.view().selected_id(), None);
    s.handle_event(key("Enter"));
    frame(&mut s, &mut tcx);
    assert!(s.take_effect().is_none());
    s.handle_event(key("Escape"));
    frame(&mut s, &mut tcx);
    assert!(s.view().query_is_empty());
    assert!(s.view().result_count() > 0);
    assert!(s.take_effect().is_none());
    s.handle_event(key("Escape"));
    frame(&mut s, &mut tcx);
    assert_eq!(
        s.take_effect().map(|request| request.payload),
        Some(EffectPayload::window(WindowCommand::Close))
    );
    assert!(s.take_effect().is_none());
}

#[test]
fn ime_owns_arrows_enter_and_first_escape_while_composing() {
    let mut s = TreeSource::new(Launcher::default());
    let mut tcx = TextContext::new();
    frame(&mut s, &mut tcx);
    s.handle_event(UiEvent::Ime(ImeEvent::Preedit {
        text: "zhong".into(),
        cursor: None,
    }));
    assert!(!s.handle_event(key("ArrowDown")).consume_key_text);
    s.handle_event(key("Enter"));
    frame(&mut s, &mut tcx);
    assert_eq!(s.view().selected_id(), Some("code"));
    assert!(s.view().feedback().is_empty());
    s.handle_event(key("Escape"));
    frame(&mut s, &mut tcx);
    assert!(!s.view().query_is_composing());
    assert!(s.take_effect().is_none());
    s.handle_event(UiEvent::Ime(ImeEvent::Commit("终端".into())));
    frame(&mut s, &mut tcx);
    assert_eq!(s.view().selected_id(), Some("terminal"));
}

#[test]
fn filter_change_and_case_insensitive_multi_token_search_reset_selection() {
    let mut s = TreeSource::new(Launcher::default());
    let mut tcx = TextContext::new();
    frame(&mut s, &mut tcx);
    s.handle_event(UiEvent::TextInput("VISUAL code".into()));
    frame(&mut s, &mut tcx);
    assert_eq!(s.view().result_count(), 1);
    assert_eq!(s.view().selected_id(), Some("code"));
    s.update(|view| {
        view.clear_query();
        view.set_category(Category::Commands);
    });
    frame(&mut s, &mut tcx);
    assert_eq!(s.view().result_count(), 3);
    assert_eq!(s.view().selected_id(), Some("theme"));
    s.handle_event(key("PageDown"));
    frame(&mut s, &mut tcx);
    assert_eq!(s.view().selected_id(), Some("close"));
}
