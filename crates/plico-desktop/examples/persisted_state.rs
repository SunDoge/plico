//! Keep durable values in application state and serialize them at host boundaries.
use plico_tree::{TreeTester, prelude::*};
use serde::{Deserialize, Serialize};

#[derive(Default, Serialize, Deserialize)]
struct Preferences {
    visits: u32,
}

struct App {
    preferences: Preferences,
    show_page: bool,
}

impl App {
    fn visit(&mut self) {
        self.preferences.visits += 1;
        self.show_page = true;
    }
}

impl TreeView for App {
    fn show(&mut self, ui: &mut Ui<'_>) {
        if self.show_page {
            text_fmt(format_args!("Visits: {}", self.preferences.visits)).show(ui);
        }
    }
}

fn main() -> Result<(), serde_json::Error> {
    let mut window = TreeTester::new(App {
        preferences: Preferences::default(),
        show_page: false,
    });
    window.source.update(App::visit);
    window.frame();
    assert!(window.has_text("Visits: 1"));

    window.source.update(|app| app.show_page = false);
    window.frame();
    assert!(!window.has_text("Visits: 1"));

    window.source.update(App::visit);
    window.frame();
    assert!(window.has_text("Visits: 2"));
    let bytes = serde_json::to_vec(&window.view().preferences)?;

    let restored = TreeTester::new(App {
        preferences: serde_json::from_slice(&bytes)?,
        show_page: true,
    });
    assert!(restored.has_text("Visits: 2"));
    println!("The visit counter survives page unmount and a new Tree session.");
    Ok(())
}
