use launcher::{Category, Launcher};
use plico_desktop::{EffectPayload, WindowCommand};
use plico_renderer::testing::key_press;
use plico_tree::{testing::prelude::*, widgets::ScrollWidget};

fn key(value: &str) -> UiEvent {
    key_press(value, Modifiers::empty())
}

fn setup() -> TreeTester<Launcher> {
    TreeTester::with_viewport(Launcher::default(), (680., 526.))
}

#[test]
fn programmatic_selection_updates_the_immediate_view() {
    let mut s = setup();
    s.update(|view| {
        for index in 1..=3 {
            view.select_result(index);
        }
    });
    assert_eq!(s.view().selected_id(), Some("browser"));
    assert_eq!(
        s.node(SemanticRole::Button, "Browser").states.selected,
        Some(true)
    );
}

#[test]
fn autofocus_navigation_reveal_and_activation_keep_search_focus() {
    let mut s = setup();
    let focus = s.source.focused();
    assert!(focus.is_some());
    assert!(s.source.ime_state().is_some());
    for _ in 0..8 {
        assert!(s.send_event(key("ArrowDown")).consume_key_text);
        assert_eq!(s.source.focused(), focus);
    }
    assert_eq!(s.view().selected_id(), Some("theme"));
    let scroll_id = s
        .source
        .tree
        .find_widget::<ScrollWidget>(ScrollWidget::scrollable)
        .expect("scrollable results viewport");
    let offset_y = s
        .source
        .tree
        .find_widget::<ScrollWidget>(|w| w.offset() > 0.)
        .expect("reveal scrolled the viewport down");
    assert_eq!(scroll_id, offset_y);
    let target = s.node_id(SemanticRole::Button, "切换明暗主题");
    assert!(s.view().dark());
    s.send_event(key("Enter"));
    assert!(!s.view().dark());
    assert_eq!(s.source.focused(), focus);
    assert!(s.view().feedback().contains("已切换"));
    // Accessibility/mouse-equivalent click follows the same action path.
    s.perform_action(SemanticAction::Click { target });
    assert!(s.view().dark());
}

#[test]
fn search_empty_recovery_and_escape_close_are_native_actions() {
    let mut s = setup();
    s.send_event(UiEvent::TextInput("找不到这个应用".into()));
    assert_eq!(s.view().result_count(), 0);
    assert_eq!(s.view().selected_id(), None);
    s.send_event(key("Enter"));
    assert!(s.source.take_effect().is_none());
    s.send_event(key("Escape"));
    assert!(s.view().query_is_empty());
    assert!(s.view().result_count() > 0);
    assert!(s.source.take_effect().is_none());
    s.send_event(key("Escape"));
    assert_eq!(
        s.source.take_effect().map(|request| request.payload),
        Some(EffectPayload::window(WindowCommand::Close))
    );
    assert!(s.source.take_effect().is_none());
}

#[test]
fn ime_owns_arrows_enter_and_first_escape_while_composing() {
    let mut s = setup();
    s.handle_event(UiEvent::ime_preedit("zhong", None));
    assert!(!s.handle_event(key("ArrowDown")).consume_key_text);
    s.send_event(key("Enter"));
    assert_eq!(s.view().selected_id(), Some("code"));
    assert!(s.view().feedback().is_empty());
    s.send_event(key("Escape"));
    assert!(!s.view().query_is_composing());
    assert!(s.source.take_effect().is_none());
    s.send_event(UiEvent::ime_commit("终端"));
    assert_eq!(s.view().selected_id(), Some("terminal"));
}

#[test]
fn filter_change_and_case_insensitive_multi_token_search_reset_selection() {
    let mut s = setup();
    s.send_event(UiEvent::TextInput("VISUAL code".into()));
    assert_eq!(s.view().result_count(), 1);
    assert_eq!(s.view().selected_id(), Some("code"));
    s.update(|view| {
        view.clear_query();
        view.set_category(Category::Commands);
    });
    assert_eq!(s.view().result_count(), 3);
    assert_eq!(s.view().selected_id(), Some("theme"));
    s.send_event(key("PageDown"));
    assert_eq!(s.view().selected_id(), Some("close"));
}
