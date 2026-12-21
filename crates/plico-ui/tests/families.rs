use plico_tree::{TreeTester, prelude::*};

#[derive(Default)]
struct Form {
    dark: bool,
    menu: bool,
    split: bool,
    value: String,
    checked: bool,
    number: f64,
    index: usize,
}

impl TreeView for Form {
    fn theme(&self) -> Theme {
        plico_ui::desktop_theme(self.dark)
    }

    #[component]
    fn show(&mut self, ui: &mut Ui<'_>) {
        column().align(Align::Start).gap(4.).show(ui, |ui| {
            button("Save 保存").primary().show(ui);
            text_input("Name", &mut self.value).show(ui);
            checkbox("Check", &mut self.checked).show(ui);
            switch("Switch", &mut self.checked).show(ui);
            slider("Gain", &mut self.number, 0.0..=10.).show(ui);
            number_input("Count", &mut self.number, 0.0..=10., 1.).show(ui);
            search_field("Search", &mut self.value).show(ui);
            combobox("Country", &mut self.value, &["Canada", "中国"]).show(ui);
            time_input("Time", &mut plico::TimeOfDay::new(9, 30).unwrap()).show(ui);
            date_input("Date", &mut plico::CalendarDate::new(2026, 1, 1).unwrap()).show(ui);
            segmented(&mut self.index, &["Day", "月份"])
                .aria_label("Period")
                .show(ui);
            tabs(&mut self.index, &["First", "Second"])
                .aria_label("Pages")
                .show(ui);
            radio_group(&mut self.index, &["Left", "Right"])
                .horizontal()
                .aria_label("Side")
                .show(ui);
            toggle_button("Pin", &mut self.checked).show(ui);
            split_button("Run", &mut self.split).show(ui, &["Save"]);
            menu("Actions", &mut self.menu).show(ui, &[MenuItem::new(1, "Export")]);
            select(
                "Channel",
                &mut self.index,
                &[
                    SelectOption::new(0, 0, "Stable"),
                    SelectOption::new(1, 1, "Beta"),
                ],
            )
            .show(ui);
        });
    }
}

#[test]
fn regular_controls_share_one_row_pitch() {
    for dark in [false, true] {
        let mut tree = TreeTester::new(Form {
            dark,
            ..Form::default()
        });
        let labels = [
            "Save 保存",
            "Name",
            "Check",
            "Switch",
            "Gain",
            "Count",
            "Search",
            "Country",
            "Time",
            "Date",
            "Period",
            "Pages",
            "Side",
            "Pin",
            "Run",
            "Actions",
            "Channel",
        ];
        let check = |tree: &TreeTester<Form>| {
            for (i, label) in labels.iter().enumerate() {
                let [_, top, _, bottom] =
                    tree.find(label).unwrap_or_else(|| panic!("{label}")).bounds;
                // Editable children live inside the one-point field border.
                let border = if matches!(*label, "Search" | "Country") {
                    1.
                } else {
                    0.
                };
                let y = i as f32 * 28.;
                assert_eq!((top - border, bottom + border), (y, y + 24.), "{label}");
            }
        };
        check(&tree);
        tree.click("Increase Count");
        assert_eq!(tree.view().number, 1.);
        tree.click("月份");
        assert_eq!(tree.view().index, 1);
        tree.click("Pin");
        assert!(tree.view().checked);
        check(&tree);
    }
}

#[test]
fn menu_and_select_keep_keyboard_and_pointer_targets() {
    use plico_renderer::SemanticRole;
    let mut tree = TreeTester::new(Form::default());
    tree.click("Actions");
    let [_, top, _, bottom] = tree.node_bounds(SemanticRole::MenuItem, "Export");
    assert_eq!(bottom - top, 24.);
    tree.press_key("Escape");
    assert!(!tree.view().menu);
    tree.click("Channel");
    let [x, y, r, b] = tree.node_bounds(SemanticRole::Option, "Beta");
    assert_eq!(b - y, 24.);
    tree.click_point((x + r) * 0.5, (y + b) * 0.5);
    assert_eq!(tree.view().index, 1);
}

#[test]
fn table_and_outline_share_the_collection_pitch() {
    struct Collections(bool);
    impl TreeView for Collections {
        fn theme(&self) -> Theme {
            if self.0 {
                plico_ui::compact_theme(false)
            } else {
                plico_ui::desktop_theme(false)
            }
        }
        #[component]
        fn show(&mut self, ui: &mut Ui<'_>) {
            column().width_full().show(ui, |ui| {
                sidebar().height(96.).show(ui, |ui| {
                    sidebar_entry("Home", true).show(ui);
                    sidebar_entry("Inbox", false).show(ui);
                });
                tree(ui, |ui| {
                    tree_item(ui, "Books", false, None, 0, |_| {});
                });
                data_table().rows(
                    ui,
                    &mut TableState::default(),
                    &[TableColumnSpec::new("Title")],
                    2,
                    |index| (index as u64).into(),
                    |i| format!("Book {i}"),
                    |ui, _, _| {
                        text("Title").show(ui);
                    },
                );
            });
        }
    }
    for (compact, height) in [(true, 24.), (false, 32.)] {
        let t = TreeTester::new(Collections(compact));
        for name in ["Home", "Inbox", "Books", "Book 0", "Book 1"] {
            let [_, y, _, b] = t.find(name).unwrap().bounds;
            assert_eq!(b - y, height, "{name}");
        }
    }
}

#[test]
fn desktop_indicators_and_clear_button_preserve_hit_targets() {
    struct Indicators(String);
    impl TreeView for Indicators {
        fn theme(&self) -> Theme {
            plico_ui::desktop_theme(false)
        }
        #[component]
        fn show(&mut self, ui: &mut Ui<'_>) {
            column().align(Align::Start).show(ui, |ui| {
                checkbox("Check", &mut false).indicator_only().show(ui);
                switch("Switch", &mut true).indicator_only().show(ui);
                search_field("Search", &mut self.0).show(ui);
            });
        }
    }
    let mut tree = TreeTester::new(Indicators("密码".into()));
    for (label, w, h) in [
        ("Check", 14., 24.),
        ("Switch", 38., 24.),
        ("Clear search", 20., 20.),
    ] {
        let [x, y, r, b] = tree.find(label).unwrap_or_else(|| panic!("{label}")).bounds;
        assert_eq!((r - x, b - y), (w, h), "{label}");
    }
    tree.click("Clear search");
    assert!(tree.view().0.is_empty());
}

#[test]
fn desktop_context_menu_uses_appkit_only_on_macos() {
    use plico_renderer::{FrameSource, Modifiers, Point, PointerButton, PointerPhase, UiEvent};
    struct Target;
    impl TreeView for Target {
        fn theme(&self) -> Theme {
            plico_ui::desktop_theme(false)
        }
        #[component]
        fn show(&mut self, ui: &mut Ui<'_>) {
            context_menu("Actions").focusable(false).show(
                ui,
                row().size_full(),
                &[MenuItem::new(1, "Open")],
                |ui| {
                    text("Item").show(ui);
                },
            );
        }
    }
    let mut tree = TreeTester::new(Target);
    tree.dispatch_event(UiEvent::mouse(
        PointerPhase::Down,
        Point { x: 5., y: 5. },
        Some(PointerButton::Secondary),
        2,
        Modifiers::empty(),
    ));
    assert_eq!(
        tree.source.take_effect().is_some(),
        cfg!(target_os = "macos")
    );
    assert_eq!(tree.find("Open").is_some(), !cfg!(target_os = "macos"));
}
