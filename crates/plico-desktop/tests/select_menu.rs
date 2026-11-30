use plico::prelude::*;
use plico_desktop::{HostView, Source};
use plico_renderer::{
    FrameSource, KeyEvent, KeyLocation, KeyPhase, Modifiers, SemanticAction, SemanticRole,
    TextContext, UiEvent,
};
#[derive(Default)]
struct Demo {
    select_state: PopoverState,
    menu_state: PopoverState,
    value: u8,
    changes: usize,
    actions: usize,
    reverse: bool,
    empty: bool,
}
impl HostView for Demo {
    #[component]
    fn show(&mut self, cx: &mut UiContext) {
        let mut options = vec![
            SelectOption::new(10u64, 0, "Stable"),
            SelectOption::new(20u64, 1, "Beta").disabled(true),
            SelectOption::new(30u64, 2, "Nightly"),
        ];
        if self.reverse {
            options.reverse();
        }
        if self.empty {
            options.clear();
        }
        column(cx)
            .padding(12)
            .gap(12)
            .align(Align::Start)
            .children(|cx| {
                if select(
                    cx,
                    &mut self.select_state,
                    "Release channel",
                    &mut self.value,
                    &options,
                )
                .motion(Motion::None)
                .response()
                .changed()
                {
                    self.changes += 1;
                }
                menu(cx, &mut self.menu_state, "Actions")
                    .motion(Motion::None)
                    .children(|cx| {
                        menu_item(cx, "Unavailable").disabled(true);
                        if menu_item(cx, "Duplicate").clicked() {
                            self.actions += 1;
                        }
                        separator(cx);
                        if menu_item(cx, "Archive").clicked() {
                            self.actions += 10;
                        }
                    });
                button(cx).text("After");
            })
    }
}
fn key(name: &str) -> UiEvent {
    UiEvent::Key(KeyEvent {
        phase: KeyPhase::Down,
        key: name.into(),
        code: name.into(),
        key_without_modifiers: name.into(),
        text: None,
        text_with_all_modifiers: None,
        location: KeyLocation::Standard,
        modifiers: Modifiers::empty(),
        repeat: false,
        synthetic: false,
    })
}
fn id(s: &Source<Demo>, role: SemanticRole, label: &str) -> u64 {
    s.semantics().node_by_role(role, label, None).unwrap().id
}
fn assert_active_option(s: &Source<Demo>, label: &str) {
    let snapshot = s.semantics();
    let trigger = snapshot
        .node_by_role(SemanticRole::ComboBox, "Release channel", None)
        .unwrap();
    let option = snapshot
        .node_by_role(SemanticRole::Option, label, None)
        .unwrap();
    assert_eq!(snapshot.focus, Some(trigger.id));
    assert_eq!(trigger.active_descendant, Some(option.id));
    assert_eq!(option.states.selected, Some(true));
}

fn focus(s: &mut Source<Demo>, role: SemanticRole, label: &str) {
    let target = id(s, role, label);
    assert!(s.handle_semantic_action(SemanticAction::Focus { target }));
}
fn frame(s: &mut Source<Demo>, tcx: &mut TextContext) {
    s.build_frame(tcx, 600, 400);
}
#[test]
fn select_keyboard_skips_disabled_cancels_then_commits_once() {
    let mut s = Source::new(Demo::default());
    let mut tcx = TextContext::new();
    frame(&mut s, &mut tcx);
    let trigger = id(&s, SemanticRole::ComboBox, "Release channel");
    assert_eq!(
        s.semantics()
            .node_by_role(SemanticRole::ComboBox, "Release channel", None)
            .unwrap()
            .value
            .as_deref(),
        Some("Stable")
    );
    focus(&mut s, SemanticRole::ComboBox, "Release channel");
    s.handle_event(key("ArrowDown"));
    frame(&mut s, &mut tcx);
    assert!(s.view().select_state.is_open());
    assert_active_option(&s, "Stable");
    s.handle_event(key("ArrowUp"));
    frame(&mut s, &mut tcx);
    assert_active_option(&s, "Stable");
    s.handle_event(key("ArrowDown"));
    frame(&mut s, &mut tcx);
    assert_active_option(&s, "Nightly");
    s.handle_event(key("ArrowDown"));
    frame(&mut s, &mut tcx);
    assert_active_option(&s, "Nightly");
    let snapshot = s.semantics();
    let nightly = snapshot
        .node_by_role(SemanticRole::Option, "Nightly", None)
        .unwrap();
    assert_eq!(nightly.states.set_position, Some(3));
    assert_eq!(nightly.states.set_size, Some(3));
    assert_eq!(s.view().value, 0);
    s.handle_event(key("Escape"));
    frame(&mut s, &mut tcx);
    assert_eq!(s.view().value, 0);
    assert_eq!(s.view().changes, 0);
    assert_eq!(s.semantics().focus, Some(trigger));
    s.handle_event(key("Enter"));
    frame(&mut s, &mut tcx);
    s.handle_event(key("End"));
    s.handle_event(key("Space"));
    frame(&mut s, &mut tcx);
    assert_eq!(s.view().value, 2);
    assert_eq!(s.view().changes, 1);
    assert!(!s.view().select_state.is_open());
    frame(&mut s, &mut tcx);
    assert_eq!(s.view().changes, 1);
}
#[test]
fn option_keys_preserve_focus_across_reorder_and_first_letter_search() {
    let mut s = Source::new(Demo::default());
    let mut tcx = TextContext::new();
    frame(&mut s, &mut tcx);
    focus(&mut s, SemanticRole::ComboBox, "Release channel");
    s.handle_event(key("Enter"));
    frame(&mut s, &mut tcx);
    s.handle_event(key("n"));
    frame(&mut s, &mut tcx);
    let nightly = id(&s, SemanticRole::Option, "Nightly");
    assert_active_option(&s, "Nightly");
    s.update(|view| view.reverse = true);
    frame(&mut s, &mut tcx);
    assert_eq!(id(&s, SemanticRole::Option, "Nightly"), nightly);
    assert_active_option(&s, "Nightly");
    s.handle_event(key("Enter"));
    frame(&mut s, &mut tcx);
    assert_eq!(s.view().value, 2);
}
#[test]
fn menu_navigates_commands_and_closes_after_activation() {
    let mut s = Source::new(Demo::default());
    let mut tcx = TextContext::new();
    frame(&mut s, &mut tcx);
    focus(&mut s, SemanticRole::Button, "Actions");
    s.handle_event(key("ArrowDown"));
    frame(&mut s, &mut tcx);
    assert!(
        s.semantics()
            .node_by_role(SemanticRole::Menu, "Actions", None)
            .is_some()
    );
    assert_eq!(
        s.semantics().focus,
        Some(id(&s, SemanticRole::MenuItem, "Duplicate"))
    );
    s.handle_event(key("End"));
    s.handle_event(key("Enter"));
    frame(&mut s, &mut tcx);
    assert_eq!(s.view().actions, 10);
    assert!(!s.view().menu_state.is_open());
    assert_eq!(
        s.semantics().focus,
        Some(id(&s, SemanticRole::Button, "Actions"))
    );
}
#[test]
fn empty_options_disable_trigger_and_unknown_value_is_preserved() {
    let mut s = Source::new(Demo {
        value: 99,
        empty: true,
        ..Default::default()
    });
    let mut tcx = TextContext::new();
    frame(&mut s, &mut tcx);
    let target = id(&s, SemanticRole::ComboBox, "Release channel");
    assert!(!s.handle_semantic_action(SemanticAction::Click { target }));
    assert_eq!(s.view().value, 99);
    s.update(|view| view.empty = false);
    frame(&mut s, &mut tcx);
    focus(&mut s, SemanticRole::ComboBox, "Release channel");
    s.handle_event(key("Enter"));
    frame(&mut s, &mut tcx);
    assert_eq!(s.view().value, 99);
    assert_eq!(s.view().changes, 0);
}

#[derive(Default)]
struct SelectSizing {
    popup: PopoverState,
    value: u8,
    width: Option<f32>,
}

const LONG_OPTION: &str = "An option that extends well beyond the trigger's minimum width";

impl HostView for SelectSizing {
    #[component]
    fn show(&mut self, cx: &mut UiContext) {
        let options = [
            SelectOption::new("short", 0, "Short"),
            SelectOption::new("long", 1, LONG_OPTION),
        ];
        column(cx).align(Align::End).padding(16).children(|cx| {
            let select =
                select(cx, &mut self.popup, "Size", &mut self.value, &options).motion(Motion::None);
            if let Some(width) = self.width {
                select.width(width);
            }
        });
    }
}

#[test]
fn intrinsic_select_sizes_trigger_to_value_and_fits_popup_to_options() {
    let mut s = Source::new(SelectSizing::default());
    let mut tcx = TextContext::new();
    s.build_frame(&mut tcx, 580, 400);
    let snapshot = s.semantics();
    let trigger = snapshot
        .node_by_role(SemanticRole::ComboBox, "Size", None)
        .unwrap();
    assert_eq!(trigger.bounds[2] - trigger.bounds[0], 140.);
    assert!(s.handle_semantic_action(SemanticAction::Click { target: trigger.id }));
    s.build_frame(&mut tcx, 580, 400);
    let snapshot = s.semantics();
    let panel = snapshot
        .node_by_role(SemanticRole::ListBox, "Size", None)
        .unwrap();
    let option = snapshot
        .node_by_role(SemanticRole::Option, LONG_OPTION, None)
        .unwrap();
    assert!(panel.bounds[2] - panel.bounds[0] > 140.);
    assert_eq!(panel.bounds[1] - trigger.bounds[3], 4.);
    assert_eq!(option.bounds[0] - panel.bounds[0], 5.);
    assert_eq!(panel.bounds[2] - option.bounds[2], 5.);
    assert!(panel.bounds[2] <= 572.);

    s.build_frame(&mut tcx, 234, 400);
    let snapshot = s.semantics();
    let panel = snapshot
        .node_by_role(SemanticRole::ListBox, "Size", None)
        .unwrap();
    assert!(panel.bounds[0] >= 8. && panel.bounds[2] <= 226.);
    let option = snapshot
        .node_by_role(SemanticRole::Option, LONG_OPTION, None)
        .unwrap();
    assert!(s.handle_semantic_action(SemanticAction::Click { target: option.id }));
    s.build_frame(&mut tcx, 234, 400);
    let snapshot = s.semantics();
    let trigger = snapshot
        .node_by_role(SemanticRole::ComboBox, "Size", None)
        .unwrap();
    assert_eq!(trigger.value.as_deref(), Some(LONG_OPTION));
    assert!(trigger.bounds[0] >= 16. && trigger.bounds[2] <= 218.);
    s.build_frame(&mut tcx, 580, 400);
    let snapshot = s.semantics();
    let trigger = snapshot
        .node_by_role(SemanticRole::ComboBox, "Size", None)
        .unwrap();
    assert_eq!(trigger.value.as_deref(), Some(LONG_OPTION));
    assert!(trigger.bounds[2] - trigger.bounds[0] > 140.);

    s.update(|view| {
        view.width = Some(180.);
        view.popup.open();
    });
    s.build_frame(&mut tcx, 580, 400);
    let snapshot = s.semantics();
    let trigger = snapshot
        .node_by_role(SemanticRole::ComboBox, "Size", None)
        .unwrap();
    let panel = snapshot
        .node_by_role(SemanticRole::ListBox, "Size", None)
        .unwrap();
    assert_eq!(trigger.bounds[2] - trigger.bounds[0], 180.);
    assert_eq!(panel.bounds[2] - panel.bounds[0], 180.);
}

#[derive(Default)]
struct LongList {
    popup: PopoverState,
    value: usize,
}
impl HostView for LongList {
    #[component]
    fn show(&mut self, cx: &mut UiContext) {
        let labels: Vec<_> = (0..120).map(|i| format!("Option {i}")).collect();
        let options: Vec<_> = labels
            .iter()
            .enumerate()
            .map(|(i, label)| SelectOption::new(i, i, label))
            .collect();
        column(cx).padding(12).children(|cx| {
            select(cx, &mut self.popup, "Long list", &mut self.value, &options)
                .motion(Motion::None);
        })
    }
}
#[test]
fn selected_option_and_keyboard_navigation_scroll_into_the_constrained_panel() {
    let mut s = Source::new(LongList {
        value: 110,
        ..Default::default()
    });
    let mut tcx = TextContext::new();
    s.build_frame(&mut tcx, 400, 900);
    let trigger = s
        .semantics()
        .node_by_role(SemanticRole::ComboBox, "Long list", None)
        .unwrap()
        .id;
    s.handle_semantic_action(SemanticAction::Click { target: trigger });
    s.build_frame(&mut tcx, 400, 900);
    let roomy = s.semantics();
    let panel = roomy
        .node_by_role(SemanticRole::ListBox, "Long list", None)
        .unwrap();
    assert!(panel.bounds[3] - panel.bounds[1] > 280.);
    assert!(panel.bounds[3] <= 892.);
    s.build_frame(&mut tcx, 400, 260);
    let snapshot = s.semantics();
    let chosen = snapshot
        .node_by_role(SemanticRole::Option, "Option 110", None)
        .unwrap();
    let panel = snapshot
        .node_by_role(SemanticRole::ListBox, "Long list", None)
        .unwrap();
    let trigger = snapshot
        .node_by_role(SemanticRole::ComboBox, "Long list", None)
        .unwrap();
    assert_eq!(snapshot.focus, Some(trigger.id));
    assert_eq!(trigger.active_descendant, Some(chosen.id));
    assert!(chosen.bounds[1] >= panel.bounds[1] && chosen.bounds[3] <= panel.bounds[3]);
    assert!(panel.bounds[3] <= 252.);
    s.handle_event(key("Home"));
    s.build_frame(&mut tcx, 400, 260);
    let snapshot = s.semantics();
    let first = snapshot
        .node_by_role(SemanticRole::Option, "Option 0", None)
        .unwrap();
    let trigger = snapshot
        .node_by_role(SemanticRole::ComboBox, "Long list", None)
        .unwrap();
    assert_eq!(snapshot.focus, Some(trigger.id));
    assert_eq!(trigger.active_descendant, Some(first.id));
    assert!(first.bounds[1] >= panel.bounds[1]);
    s.handle_event(key("Enter"));
    s.build_frame(&mut tcx, 400, 260);
    assert_eq!(s.view().value, 0);
}
#[test]
fn arrow_up_opens_menu_on_last_enabled_command_and_up_wraps() {
    let mut s = Source::new(Demo::default());
    let mut tcx = TextContext::new();
    frame(&mut s, &mut tcx);
    focus(&mut s, SemanticRole::Button, "Actions");
    s.handle_event(key("ArrowUp"));
    frame(&mut s, &mut tcx);
    assert_eq!(
        s.semantics().focus,
        Some(id(&s, SemanticRole::MenuItem, "Archive"))
    );
    s.handle_event(key("Home"));
    s.handle_event(key("ArrowUp"));
    frame(&mut s, &mut tcx);
    assert_eq!(
        s.semantics().focus,
        Some(id(&s, SemanticRole::MenuItem, "Archive"))
    );
}

#[test]
fn pointer_highlight_can_be_activated_by_keyboard_without_changing_value_on_hover() {
    use plico_renderer::{Point, PointerEvent, PointerPhase};
    let mut s = Source::new(Demo::default());
    let mut tcx = TextContext::new();
    frame(&mut s, &mut tcx);
    focus(&mut s, SemanticRole::ComboBox, "Release channel");
    s.handle_event(key("Enter"));
    frame(&mut s, &mut tcx);
    let bounds = s
        .semantics()
        .node_by_role(SemanticRole::Option, "Nightly", None)
        .unwrap()
        .bounds;
    let pointer = UiEvent::Pointer(PointerEvent {
        phase: PointerPhase::Move,
        position: Point {
            x: (bounds[0] + bounds[2]) as f64 / 2.,
            y: (bounds[1] + bounds[3]) as f64 / 2.,
        },
        button: None,
        buttons: 0,
        modifiers: Modifiers::empty(),
        properties: Default::default(),
    });
    s.handle_event(pointer.clone());
    assert_eq!(s.view().value, 0);
    assert_active_option(&s, "Nightly");
    s.handle_event(key("Home"));
    frame(&mut s, &mut tcx);
    s.handle_event(pointer);
    assert_active_option(&s, "Stable");
    s.handle_event(key("End"));
    s.handle_event(key("Enter"));
    frame(&mut s, &mut tcx);
    assert_eq!(s.view().value, 2);
    assert_eq!(s.view().changes, 1);
}

#[test]
fn tab_closes_select_and_moves_past_the_trigger() {
    let mut s = Source::new(Demo::default());
    let mut tcx = TextContext::new();
    frame(&mut s, &mut tcx);
    focus(&mut s, SemanticRole::ComboBox, "Release channel");
    s.handle_event(key("Enter"));
    frame(&mut s, &mut tcx);
    assert_active_option(&s, "Stable");
    s.handle_event(key("Tab"));
    frame(&mut s, &mut tcx);
    assert!(!s.view().select_state.is_open());
    assert_eq!(
        s.semantics().focus,
        Some(id(&s, SemanticRole::Button, "Actions"))
    );
    assert_eq!(s.view().changes, 0);
}

#[test]
fn popup_keyboard_highlights_use_mygo_accent_with_legible_text() {
    let mut s = Source::new(Demo::default());
    s.set_reduced_motion(true);
    let mut tcx = TextContext::new();
    s.update(|view| view.select_state.open());
    frame(&mut s, &mut tcx);
    focus(&mut s, SemanticRole::Option, "Nightly");
    frame(&mut s, &mut tcx);
    let label = s
        .placed_nodes()
        .iter()
        .find(|node| node.paint.text.as_deref() == Some("Nightly"))
        .unwrap();
    assert_eq!(
        label.paint.text_color.to_rgba8(),
        peniko::Color::from_rgb8(255, 255, 255).to_rgba8()
    );
    assert!(s.placed_nodes().iter().any(|node| {
        node.paint.background.is_some_and(|color| {
            color.to_rgba8() == peniko::Color::from_rgb8(37, 99, 235).to_rgba8()
        })
    }));
    s.update(|view| {
        view.select_state.close();
        view.menu_state.open();
    });
    frame(&mut s, &mut tcx);
    focus(&mut s, SemanticRole::MenuItem, "Duplicate");
    frame(&mut s, &mut tcx);
    let label = s
        .placed_nodes()
        .iter()
        .find(|node| node.paint.text.as_deref() == Some("Duplicate"))
        .unwrap();
    assert_eq!(
        label.paint.text_color.to_rgba8(),
        peniko::Color::from_rgb8(255, 255, 255).to_rgba8()
    );
}

#[test]
fn searchable_list_accepts_filtered_choices_from_the_keyboard_after_ime_commit() {
    #[derive(Default)]
    struct Search {
        popup: PopoverState,
        query: TextBuffer,
        value: usize,
        changes: usize,
    }
    impl HostView for Search {
        fn show(&mut self, cx: &mut UiContext) {
            let options = [
                SelectOption::new(0usize, 0, "Other"),
                SelectOption::new(1usize, 1, "中 Disabled").disabled(true),
                SelectOption::new(2usize, 2, "中 First"),
                SelectOption::new(3usize, 3, "中 Last"),
            ];
            if select(cx, &mut self.popup, "Language", &mut self.value, &options)
                .searchable(&self.query)
                .motion(Motion::None)
                .changed()
            {
                self.changes += 1;
            }
        }
    }

    for (navigation, chosen) in [(None, 2), (Some("ArrowDown"), 2), (Some("ArrowUp"), 3)] {
        let mut s = Source::new(Search::default());
        let mut tcx = TextContext::new();
        s.build_frame(&mut tcx, 440, 360);
        s.update(|view| view.popup.open());
        s.build_frame(&mut tcx, 440, 360);
        let input = s
            .semantics()
            .node_by_role(SemanticRole::TextInput, "Search options", None)
            .unwrap()
            .id;
        assert_eq!(s.semantics().focus, Some(input));
        s.handle_event(UiEvent::Ime(plico_renderer::ImeEvent::Preedit {
            text: "zhong".into(),
            cursor: None,
        }));
        for composing_key in ["ArrowDown", "Enter"] {
            s.handle_event(key(composing_key));
            s.build_frame(&mut tcx, 440, 360);
            assert_eq!(s.semantics().focus, Some(input));
            assert!(s.view().query.is_composing());
            assert!(s.view().popup.is_open());
        }
        s.handle_event(UiEvent::Ime(plico_renderer::ImeEvent::Commit("中".into())));
        s.build_frame(&mut tcx, 440, 360);
        if let Some(key_name) = navigation {
            let response = s.handle_event(key(key_name));
            assert_eq!(response.text_input, Some(false));
        }
        s.handle_event(key("Enter"));
        s.build_frame(&mut tcx, 440, 360);
        assert_eq!(s.view().value, chosen);
        assert_eq!(s.view().changes, 1);
        assert!(!s.view().popup.is_open());
    }
}
