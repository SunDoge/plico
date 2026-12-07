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
    year: i32,
    month: u8,
    day: u8,
    selected_day: Option<u8>,
    hour: u8,
    minute: u8,
    color: u32,
}

impl Default for InputsApp {
    fn default() -> Self {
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
            year: 2026,
            month: 12,
            day: 7,
            selected_day: Some(7),
            hour: 9,
            minute: 30,
            color: 0x3b82f6,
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
            date_input(ui, "Date", &mut self.year, &mut self.month, &mut self.day);
            time_input(ui, "Time", &mut self.hour, &mut self.minute);
            calendar(ui, &mut self.year, &mut self.month, &mut self.selected_day);
            color_picker(ui, &mut self.color);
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
    t.click("15");
    assert_eq!(t.view().selected_day, Some(15));
    t.click("Next month");
    assert_eq!((t.view().year, t.view().month), (2027, 1));

    // Color picker preset
    t.click("#22C55E");
    assert_eq!(t.view().color, 0x22c55e);
}
