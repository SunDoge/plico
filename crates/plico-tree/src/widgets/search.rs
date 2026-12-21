//! Search and find controls following MyGO ui/combobox.go and ui/feedback.go (MIT).

use std::borrow::Cow;

use kurbo::Circle;
use plico::drawing::{BezPath, Drawing};

use crate::{
    Ui,
    style::{Align, Color, Length},
    widgets::{
        CanvasFrame, InputNavigation, TextInputResponse, button, button_base, canvas,
        field_frame::field_row, icon, row, text, text_input,
    },
};

#[must_use = "call .show(ui) to render"]
pub struct SearchField<'a> {
    label: Cow<'a, str>,
    query: &'a mut String,
    placeholder: Cow<'a, str>,
    width: Length,
    request_focus: bool,
}

pub fn search_field<'a>(label: impl Into<Cow<'a, str>>, query: &'a mut String) -> SearchField<'a> {
    SearchField {
        label: label.into(),
        query,
        placeholder: "Search…".into(),
        width: Length::Percent(100.),
        request_focus: false,
    }
}

impl<'a> SearchField<'a> {
    plico::builder_setters! {
        placeholder(value: impl Into<Cow<'a, str>>) => placeholder = value.into();
        width(width: impl Into<Length>) => width = width.into();
        request_focus(request: bool);
    }

    pub fn show(self, ui: &mut Ui<'_>) -> TextInputResponse {
        let metrics = ui.theme().metrics;
        let field = field_row(metrics);
        let field = if metrics.desktop_chrome {
            field.background(Color::Panel)
        } else {
            field
        };
        field
            .width(self.width)
            .max_width(Length::Percent(100.))
            .padding_x(8.)
            .gap(6.)
            .show(ui, |ui| {
                magnifier(ui);
                let (input, mut response) = text_input(self.label, self.query)
                    .placeholder(self.placeholder)
                    .request_focus(self.request_focus)
                    .width(0.)
                    .grow(1.)
                    .min_width(0.)
                    .padding_zero()
                    .height(metrics.control_interior(1.))
                    .embedded()
                    .search(true)
                    .navigation(true)
                    .show_id(ui);
                if !self.query.is_empty() {
                    let label = ui.tr("search-clear", "Clear search").into_owned();
                    let side = metrics.control_interior(1.).min(20.);
                    let clear = button_base(label)
                        .keep_focus()
                        .size(side, side)
                        .radius(side * 0.5)
                        .align(Align::Center)
                        .justify(crate::Justify::Center);
                    let clear = if metrics.desktop_chrome {
                        clear
                    } else {
                        clear.background(Color::ControlHover)
                    };
                    let clicked = clear
                        .show_children(ui, |ui| {
                            if metrics.desktop_chrome {
                                canvas((), draw_clear).size(14., 14.).show(ui);
                            } else {
                                icon(&plico::icons::X)
                                    .size(12., 12.)
                                    .color(Color::Muted)
                                    .show(ui);
                            }
                        })
                        .clicked();
                    if clicked || response.navigation() == Some(InputNavigation::Cancel) {
                        self.query.clear();
                        response.changed = true;
                        ui.set_focus(input);
                        ui.request_rebuild();
                    }
                }
                response
            })
            .inner
    }
}

/// Action emitted by the find bar. The application owns the matching model.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FindAction {
    Previous,
    Next,
    Close,
}

#[must_use = "call .show(ui) to render"]
pub struct FindBar<'a> {
    query: &'a mut String,
    current: usize,
    total: usize,
    request_focus: bool,
    placeholder: &'a str,
}

pub fn find_bar(query: &mut String, current: usize, total: usize) -> FindBar<'_> {
    FindBar {
        query,
        current,
        total,
        request_focus: false,
        placeholder: "Find in page…",
    }
}

impl<'a> FindBar<'a> {
    plico::builder_setters! {
        request_focus(request: bool);
        placeholder(placeholder: &'a str);
    }

    pub fn show(self, ui: &mut Ui<'_>) -> Option<FindAction> {
        use plico_renderer::SemanticRole;
        let spacing = f32::from(ui.theme().metrics.spacing);
        row()
            .named_semantics(SemanticRole::Toolbar, "Find")
            .width_full()
            .align(Align::Center)
            .padding_y(spacing * 1.5)
            .padding_x(spacing * 3.)
            .gap(spacing * 2.)
            .background(Color::Surface)
            .border(1., Color::Border)
            .show(ui, |ui| {
                magnifier(ui);
                let end = self.query.len();
                let response = text_input("Find", self.query)
                    .find_navigation()
                    .search(true)
                    .navigation(true)
                    .initial_selection(0, end)
                    .autofocus(true)
                    .request_focus(self.request_focus)
                    .placeholder(self.placeholder)
                    .width(0.)
                    .min_width(0.)
                    .grow(1.)
                    .show(ui);
                if response.changed() {
                    ui.request_rebuild();
                }
                let count = if self.query.is_empty() {
                    String::new()
                } else if self.total == 0 {
                    ui.tr("find-no-matches", "No matches").into_owned()
                } else {
                    ui.localizer()
                        .find_matches(self.current.min(self.total - 1) + 1, self.total)
                };
                text(count)
                    .font_size(12.)
                    .color(Color::Muted)
                    .status()
                    .show(ui);
                let previous = button("↑")
                    .aria_label(ui.tr("find-previous", "Previous match").into_owned())
                    .disabled(self.total == 0)
                    .show(ui)
                    .clicked();
                let next = button("↓")
                    .aria_label(ui.tr("find-next", "Next match").into_owned())
                    .disabled(self.total == 0)
                    .show(ui)
                    .clicked();
                let close = button("Done")
                    .aria_label("Close find bar")
                    .show(ui)
                    .clicked();
                let navigation = response.navigation();
                if close || navigation == Some(InputNavigation::Cancel) {
                    Some(FindAction::Close)
                } else if self.total == 0 {
                    None
                } else if previous || navigation == Some(InputNavigation::Previous) {
                    Some(FindAction::Previous)
                } else if next || navigation == Some(InputNavigation::Next) || response.submitted()
                {
                    Some(FindAction::Next)
                } else {
                    None
                }
            })
            .inner
    }
}

fn magnifier(ui: &mut Ui<'_>) {
    canvas((), draw_magnifier)
        .size(16., 16.)
        .shrink(0.)
        .show(ui);
}

// Keep the full button hit area around the smaller desktop glyph.
fn draw_clear(_: &(), _: CanvasFrame, drawing: &mut Drawing) -> bool {
    use plico::drawing::Shape;
    drawing.fill(Circle::new((7., 7.), 6.5).to_path(0.05), Color::Foreground);
    let mut cross = BezPath::new();
    cross.move_to((4.5, 4.5));
    cross.line_to((9.5, 9.5));
    cross.move_to((9.5, 4.5));
    cross.line_to((4.5, 9.5));
    drawing.stroke(cross, Color::Panel, 1.);
    false
}

fn draw_magnifier(_: &(), _: CanvasFrame, drawing: &mut Drawing) -> bool {
    use plico::drawing::Shape;
    let mut shape = Circle::new((6.8, 6.8), 4.2).to_path(0.05);
    let mut handle = BezPath::new();
    handle.move_to((9.8, 9.8));
    handle.line_to((14., 14.));
    shape.extend(handle.elements().iter().copied());
    drawing.stroke(shape, Color::Muted, 1.5);
    false
}
