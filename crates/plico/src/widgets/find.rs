//! A find bar following MyGO ui/feedback.go at
//! 74c3f26d8725e839a611e7ce0ef38388a906db20 (third_party/mygo-LICENSE).
use super::search_box;
use crate::{InputNavigation, WidgetRole, prelude::*};

/// Outcome of navigating the current search results.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct FindResponse {
    changed: bool,
}

impl FindResponse {
    pub const fn changed(self) -> bool {
        self.changed
    }
}

/// Search within content, with a stable match status and wrapped traversal.
/// Opening selects the existing query. Enter and Shift+Enter navigate in the
/// editor. The window shortcut is Cmd+G on macOS and F3 on other desktops.
/// Escape in the editor and Done close the bar.
pub fn find_bar(
    cx: &mut UiContext,
    open: &mut bool,
    query: &mut String,
    matches: usize,
    current: &mut usize,
) -> FindResponse {
    if !*open {
        return FindResponse::default();
    }
    let m = cx.theme().metrics;
    let label = cx.tr("find-title", "Find");
    *current = (*current).min(matches.saturating_sub(1));
    let mut changed = false;
    let mut closed = false;
    column(cx)
        .width_percent(100.)
        .shrink(0.)
        .background(Color::Surface)
        .children(|cx| {
            row(cx)
                .padding_x(m.space(3))
                .padding_y(f32::from(m.spacing) * 1.5)
                .gap(m.space(2))
                .align(Align::Center)
                .aria_label(&label)
                .semantic_role(WidgetRole::Toolbar)
                .children(|cx| {
                    let response = column(cx)
                        .grow(1.)
                        .max_width(m.space(90))
                        .children(|cx| {
                            let opening = cx.state(|| true);
                            let focus = opening.get();
                            opening.commit(false);
                            search_box(cx, &label, query)
                                .request_focus(focus)
                                .placeholder(&label)
                                .for_find()
                                .response()
                        })
                        .inner;
                    match response.navigation() {
                        Some(InputNavigation::Previous) => {
                            changed |= show_match(current, matches, true)
                        }
                        Some(InputNavigation::Next) => {
                            changed |= show_match(current, matches, false)
                        }
                        Some(InputNavigation::Cancel) => closed = true,
                        _ if response.submitted() => changed |= show_match(current, matches, false),
                        _ => {}
                    }
                    let status = if query.is_empty() {
                        String::new()
                    } else if matches == 0 {
                        cx.tr("find-no-matches", "No matches").into_owned()
                    } else {
                        cx.localizer().find_matches(*current + 1, matches)
                    };
                    text(cx, status)
                        .font_size(m.font_size)
                        .min_width(m.space(18))
                        .color(Color::Muted)
                        .semantic_role(WidgetRole::Status);

                    for (previous, label) in [
                        (true, cx.tr("find-previous", "Previous match")),
                        (false, cx.tr("find-next", "Next match")),
                    ] {
                        cx.keyed(u64::from(previous), |cx| {
                            let response = button(cx)
                                .aria_label(label.as_ref())
                                .disabled(matches == 0)
                                .padding_x(m.space(2))
                                .padding_y(f32::from(m.spacing) * 1.5)
                                .children(|cx| {
                                    navigation_mark(cx, f32::from(m.space(3)), previous);
                                })
                                .response;
                            if response.clicked() {
                                changed |= show_match(current, matches, previous);
                            }
                        });
                    }
                    let done = cx.tr("find-done", "Done");
                    closed |= button(cx).text(done).clicked();
                });
            column(cx).height(1.).background(Color::Border).end();
        });
    if closed {
        *open = false;
        cx.request_rebuild();
    }
    FindResponse { changed }
}

fn show_match(current: &mut usize, matches: usize, previous: bool) -> bool {
    if matches == 0 {
        return false;
    }
    *current = if previous {
        if *current == 0 {
            matches - 1
        } else {
            *current - 1
        }
    } else {
        (*current + 1) % matches
    };
    true
}

/// MyGO feedback.go draws a shallow up/down chevron in a three-unit square.
fn navigation_mark(cx: &mut UiContext, size: f32, previous: bool) {
    column(cx)
        .width(size)
        .height(size)
        .shrink(0.)
        .semantic_hidden(true)
        .children(|cx| {
            let mid = f64::from(size) / 2.;
            let dx = mid / 2.;
            let dy = if previous { -dx / 2. } else { dx / 2. };
            let mut path = crate::drawing::BezPath::new();
            path.move_to((mid - dx, mid - dy));
            path.line_to((mid, mid + dy));
            path.line_to((mid + dx, mid - dy));
            let mut drawing = crate::drawing::Drawing::default();
            drawing.stroke(path, Color::Foreground, 1.5);
            cx.draw(drawing);
        });
}
