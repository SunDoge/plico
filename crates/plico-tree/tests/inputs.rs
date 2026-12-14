use plico_renderer::FrameSource;
use plico_tree::{Size, TreeTester, prelude::*};

struct InputsApp {
    query: String,
    find_query: String,
    last_find: Option<FindAction>,
    count: f64,
    ratio: f64,
    title: String,
    editing: bool,
    tokens: Vec<String>,
    draft: String,
    day: plico::CalendarDate,
    month: plico::CalendarState,
    time: plico::TimeOfDay,
    color: Color,
}

impl Default for InputsApp {
    fn default() -> Self {
        let day = plico::CalendarDate::new(2026, 12, 7).unwrap();
        Self {
            query: "hello".into(),
            find_query: "plico".into(),
            last_find: None,
            count: 5.,
            ratio: 0.5,
            title: "Project".into(),
            editing: false,
            tokens: vec!["rust".into()],
            draft: String::new(),
            day,
            month: plico::CalendarState::new(day).with_selected(day),
            time: plico::TimeOfDay::new(9, 30).unwrap(),
            color: Color::Literal(0x3b82f6),
        }
    }
}

impl TreeView for InputsApp {
    #[rustfmt::skip]
    fn show(&mut self, ui: &mut Ui<'_>) {
        scroll().size_full().padding(16.).gap(12.).show(ui, |ui| {
            search_field("Search", &mut self.query).placeholder("Search…").show(ui);
            if let Some(act) = find_bar(&mut self.find_query, 0, 3).show(ui) {
                self.last_find = Some(act);
            }
            number_input("Count", &mut self.count, 0. ..=10., 1.).show(ui);
            number_input("Ratio", &mut self.ratio, 0. ..=1., 0.25).show(ui);
            self.editing = editable_text(&mut self.title).placeholder("Title").show(ui).editing;
            token_field("Tags", &mut self.tokens, &[]).query(&mut self.draft).show(ui);
            date_input("Date", &mut self.day).show(ui);
            time_input("Time", &mut self.time).show(ui);
            calendar(&mut self.month).show(ui);
            color_picker(&mut self.color).show(ui);
        });
    }
}

#[test]
fn all_input_family_controls_work() {
    let mut t = TreeTester::with_viewport(InputsApp::default(), Size::new(800., 1200.));

    // Clear search
    t.click("Clear search");
    assert!(t.view().query.is_empty());

    // Find bar next
    t.click("Next match");
    assert_eq!(t.view().last_find, Some(FindAction::Next));

    // Number & decimal steppers
    t.click("Increase Count");
    assert_eq!(t.view().count, 6.);
    t.click("Increase Ratio");
    assert!((t.view().ratio - 0.75).abs() < 1e-6);

    // Editable text
    t.click(&t.view().title.clone());
    t.press_key("Enter");
    assert!(t.view().editing);
    t.press_key("Enter");
    assert!(!t.view().editing);

    // Token field: add and remove
    t.focus_input("Tags");
    t.type_text("gui");
    t.press_key("Enter");
    assert_eq!(t.view().tokens, vec!["rust", "gui"]);
    t.click("Remove rust");
    assert_eq!(t.view().tokens, vec!["gui"]);

    // Calendar: select day 15 & advance month
    t.click("2026-12-15");
    assert_eq!(t.view().month.selected().unwrap().day(), 15);
    t.click("Next month");
    assert_eq!(
        t.view().month.month(),
        plico::CalendarDate::new(2027, 1, 1).unwrap()
    );

    // Color picker preset
    t.click("Green");
    assert_eq!(t.view().color, Color::Literal(0x22c55e));
}

#[test]
fn transparent_text_input_keeps_focus_and_ime_without_painting() {
    #[derive(Default)]
    struct Input {
        value: String,
    }

    impl TreeView for Input {
        fn show(&mut self, ui: &mut Ui<'_>) {
            text_input("Code", &mut self.value)
                .placeholder("Six digits")
                .validation_error("Invalid code")
                .opacity(0.)
                .show(ui);
        }
    }

    let mut tester = TreeTester::with_viewport(Input::default(), Size::new(240., 60.));
    tester.focus_input("Code");
    assert!(matches!(
        tester.scene.flattened().commands.as_slice(),
        [plico_renderer::PaintCommand::Fill { .. }]
    ));
    tester.type_text("204");
    assert_eq!(tester.view().value, "204");
    assert!(tester.source.ime_state().is_some());
    let commands = tester.scene.flattened().commands;
    assert!(
        matches!(
            commands.as_slice(),
            [plico_renderer::PaintCommand::Fill { .. }]
        ),
        "expected only the viewport background, got {commands:?}"
    );
}

#[test]
fn range_picker_commits_sorted_endpoints_and_discards_partial_selection() {
    struct App(Option<DateRange>);
    impl TreeView for App {
        #[component]
        fn show(&mut self, ui: &mut Ui<'_>) {
            date_range_input(
                "Dates",
                &mut self.0,
                plico::CalendarDate::new(2026, 1, 1).unwrap(),
            )
            .show(ui);
        }
    }
    let mut t = TreeTester::with_viewport(App(None), Size::new(850., 540.));
    t.click_button("Dates");
    t.press_key("ArrowRight");
    t.press_key("Enter");
    assert_eq!(t.view().0, None);
    t.press_key("ArrowLeft");
    t.press_key("Enter");
    let range = t.view().0.unwrap();
    assert_eq!(range.start().day(), 1);
    assert_eq!(range.end().day(), 2);
    assert!(range.contains(range.end()));
    t.click_button("Dates");
    t.press_key("ArrowRight");
    t.press_key("Enter");
    t.press_key("Escape");
    assert_eq!(t.view().0, Some(range));
}

#[test]
fn shortcut_capture_consumes_reserved_keys_and_releases_on_tab() {
    use plico::{KeyEvent, KeyPhase, Modifiers, Shortcut};
    use plico_renderer::UiEvent;
    #[derive(Default)]
    struct App(Option<Shortcut>, bool);
    impl TreeView for App {
        #[component]
        fn show(&mut self, ui: &mut Ui<'_>) {
            column().show(ui, |ui| {
                self.1 = shortcut_recorder("Bind", &mut self.0).show(ui).recording;
                button("Next").show(ui);
            });
        }
    }
    let mut t = TreeTester::new(App::default());
    t.click_button("Bind");
    assert!(t.view().1);
    t.press_key("k");
    assert!(t.view().1);
    let event = KeyEvent::logical(KeyPhase::Down, "f", Modifiers::CONTROL);
    t.source.dispatch(&mut t.text, UiEvent::Key(event.clone()));
    t.frame();
    let s = t.view().0.unwrap();
    assert!(s.matches(&event));
    assert_eq!(s.accelerator().parse::<Shortcut>().unwrap(), s);
    assert!("Ctrl+Ctrl+K".parse::<Shortcut>().is_err());
    t.click_button("Bind");
    t.press_key("Escape");
    assert_eq!(t.view().0, Some(s));
    assert!(!t.view().1);
    t.click_button("Bind");
    t.press_key("Delete");
    assert_eq!(t.view().0, None);
    t.click_button("Bind");
    t.press_key("Tab");
    assert!(!t.view().1);
}
