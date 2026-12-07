//! Search, filter choices, complete a city name, and edit tags with the keyboard.
//! @name Search and choose
//! @tall

// MyGO examples/gallery/main.go, controls / Search and choose (2b2ff53d, MIT).
use plico_tree::prelude::*;

#[rustfmt::skip]
pub(super) fn preview(ui: &mut Ui<'_>) {
    const FONTS: &[&str] = &[
        "Avenir",
        "Courier",
        "Futura",
        "Georgia",
        "Gill Sans",
        "Helvetica",
        "Menlo",
        "Optima",
        "Palatino",
        "Times",
    ];
    const CITIES: &[&str] = &[
        "Amsterdam",
        "Berlin",
        "Lisbon",
        "London",
        "Madrid",
        "Paris",
        "Prague",
        "Rome",
        "Vienna",
    ];
    const TAGS: &[&str] = &[
        "design",
        "go",
        "native",
        "performance",
        "release",
        "typescript",
    ];
    ui.local(
        || (String::new(), "Helvetica".to_owned(), String::new(), vec!["go".to_owned(), "native".to_owned()]),
        |(query, font, city, tags), ui| {
            column().width_full().max_width(660.).gap(12.).show(ui, |ui| {
                row().width_full().gap(10.).wrap(true).show(ui, |ui| {
                    search_field("Search", query).width(220.).show(ui);
                    combobox("Font", font, FONTS).width(200.).show(ui);
                    autocomplete("City", city, CITIES).width(200.).placeholder("City").show(ui);
                });
                token_field("Tags", tags, TAGS).show(ui);
                text("Type to filter; Up and Down move, Enter chooses. In the tags, Enter or a comma adds a tag, and Backspace takes out the last.")
                    .color(Color::Muted).show(ui);
            });
        },
    );
}
