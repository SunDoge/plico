//! Search, filter choices, complete a city name, and edit tags with the keyboard.
//! @name Search and choose
//! @tall

// MyGO examples/gallery/main.go, controls / Search and choose (2b2ff53d, MIT).
use plico::prelude::*;

#[component]
#[rustfmt::skip]
pub(super) fn preview(cx: &mut UiContext) {
    let search = cx.state(String::new);
    let font = cx.state(|| "Helvetica".to_owned());
    let city = cx.state(String::new);
    let tags = cx.state(|| vec!["go".to_owned(), "native".to_owned()]);
    let mut query = search.get();
    let mut selected = font.get();
    let mut destination = city.get();
    let mut tokens = tags.get();
    column(cx).width_percent(100.).max_width(px(660.)).gap(12.) + |cx| {
        row(cx).width_percent(100.).gap(10.).wrap(true) + |cx| {
            search_box(cx, "Search", &mut query).width(220.).response();
            let field = SuggestionFieldOptions {
                width: Some(px(200.)),
                ..Default::default()
            };
            combobox_with(
                cx,
                "Font",
                &mut selected,
                &[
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
                ],
                field,
            );
            autocomplete_with(
                cx,
                "City",
                &mut destination,
                &[
                    "Amsterdam",
                    "Berlin",
                    "Lisbon",
                    "London",
                    "Madrid",
                    "Paris",
                    "Prague",
                    "Rome",
                    "Vienna",
                ],
                SuggestionFieldOptions {
                    placeholder: "City",
                    ..field
                },
            );
        };
        token_field(
            cx,
            "Tags",
            &mut tokens,
            &[
                "design",
                "go",
                "native",
                "performance",
                "release",
                "typescript",
            ],
        ).response();
        text(cx, "Type to filter; Up and Down move, Enter chooses. In the tags, Enter or a comma adds a tag, and Backspace takes out the last.")
            .color(Color::Muted);
    };
    search.set(query);
    font.set(selected);
    city.set(destination);
    tags.set(tokens);
}
