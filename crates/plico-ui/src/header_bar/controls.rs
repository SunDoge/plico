use super::*;
use plico::drawing::{BezPath, Drawing};

impl Action {
    pub(super) fn command(self) -> WindowCommand {
        match self {
            Self::Minimize => WindowCommand::Minimize,
            Self::Maximize => WindowCommand::ToggleMaximized,
            Self::Close => WindowCommand::Close,
        }
    }
}

impl HeaderBar<'_> {
    #[component]
    pub(super) fn control(self, ui: &mut Ui, action: Action, offset: f32, leading: bool) -> bool {
        let windows = matches!(self.layout, Layout::Windows);
        let u = self.unit;
        let label = self.labels[action as usize];
        let maximized = ui.window_maximized();
        let mut clicked = false;
        let slot = column()
            .key(action)
            .width(if windows { 46. * u } else { 32. * u })
            .height_full()
            .align(Align::Center);
        let slot = if leading {
            slot.absolute(offset * u, 0.)
        } else {
            slot.absolute_right(offset * u, 0.)
        };
        slot.justify(Justify::Center).show(ui, |ui| {
            let theme = *ui.theme();
            let high_contrast = ui.display_preferences().high_contrast;
            let close = windows && action == Action::Close;
            let hover = if close {
                Color::Literal(0xc42b1c)
            } else {
                theme.with_alpha(Color::Foreground, 0.1)
            };
            let pressed = if close {
                Color::Literal(0xa92216)
            } else {
                theme.with_alpha(Color::Foreground, 0.18)
            };
            let button = button_base(label)
                .keep_focus()
                .cursor(CursorStyle::Default)
                .track_hover()
                .track_press()
                .width_full()
                .padding(0.)
                .border(0., Color::Border)
                .radius(0.)
                .center();
            // Windows caption hit targets and hover fills span the entire header.
            let button = if windows {
                button.height_full()
            } else {
                button.height(32. * u)
            };
            clicked = button
                .show_children(ui, |ui| {
                    let hovered = ui.current_hovered();
                    let down = ui.current_pressed();
                    let ink = if close && (hovered || down) {
                        Color::Literal(0xffffff)
                    } else if self.active || hovered || high_contrast {
                        Color::Foreground
                    } else {
                        Color::Muted
                    };
                    let fill = if down {
                        pressed
                    } else if hovered {
                        hover
                    } else if windows {
                        theme.with_alpha(Color::Foreground, 0.)
                    } else {
                        theme.with_alpha(Color::Foreground, 0.07)
                    };
                    let face = if windows {
                        column().size_full()
                    } else {
                        column().size(24. * u, 24. * u).radius(12. * u)
                    };
                    face.background(fill).center().show(ui, |ui| {
                        canvas((action, maximized, ink, windows), paint_symbol)
                            .size(12. * u, 12. * u)
                            .show(ui);
                    });
                })
                .response
                .clicked();
        });
        clicked
    }
}

fn paint_symbol(
    &(action, maximized, ink, windows): &(Action, bool, Color, bool),
    frame: CanvasFrame,
    drawing: &mut Drawing,
) -> bool {
    let scale = f64::from(frame.size.width) / 12.;
    let pt = |x: f64, y: f64| (x * scale, y * scale);
    let mut path = BezPath::new();
    let (lo, hi) = if windows { (1., 11.) } else { (2., 10.) };
    match action {
        Action::Minimize => {
            path.move_to(pt(lo, 6.));
            path.line_to(pt(hi, 6.));
        }
        Action::Close => {
            path.move_to(pt(lo, lo));
            path.line_to(pt(hi, hi));
            path.move_to(pt(hi, lo));
            path.line_to(pt(lo, hi));
        }
        Action::Maximize => {
            let offset = if maximized { 2. } else { 0. };
            path.move_to(pt(lo, lo + offset));
            path.line_to(pt(hi - offset, lo + offset));
            path.line_to(pt(hi - offset, hi));
            path.line_to(pt(lo, hi));
            path.close_path();
            if maximized {
                path.move_to(pt(lo + offset, lo + offset));
                path.line_to(pt(lo + offset, lo));
                path.line_to(pt(hi, lo));
                path.line_to(pt(hi, hi - offset));
                path.line_to(pt(hi - offset, hi - offset));
            }
        }
    }
    drawing.stroke(path, ink, scale * if windows { 1. } else { 1.4 });
    false
}
