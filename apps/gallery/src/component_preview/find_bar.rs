//! Enter a query and navigate its matches.
//! @family Controls

use plico_tree::prelude::*;

#[rustfmt::skip]
pub(super) fn preview(ui: &mut Ui<'_>) {
    const DOCUMENT: &str = "A build produces logs. Read the build logs to find errors.";
    ui.local(
        || (true, "build".to_owned(), 0usize),
        |(open, query, current), ui| {
            column().width_full().max_width(440.).gap(14.).show(ui, |ui| {
                if *open {
                    let count = if query.is_empty() { 0 } else { DOCUMENT.matches(query.as_str()).count() };
                    let active = (*current).min(count.saturating_sub(1));
                    match find_bar(query, active, count).show(ui) {
                        Some(FindAction::Close) => *open = false,
                        Some(FindAction::Next) if count > 0 => *current = (active + 1) % count,
                        Some(FindAction::Previous) if count > 0 => {
                            *current = (active + count - 1) % count
                        }
                        _ => {}
                    }
                } else if button("Find in document").show(ui).clicked() {
                    *open = true;
                    ui.request_rebuild();
                }
                text(DOCUMENT).color(Color::Muted).show(ui);
            });
        },
    );
}
