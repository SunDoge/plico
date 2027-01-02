//! Like MyGO's ui/titlebar.go, reserve control space independently of content
//! zoom. The caller owns business actions; the native host owns window movement.
mod controls;

use plico::WindowCommand;
use plico_tree::prelude::*;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
enum Action {
    Minimize,
    Maximize,
    Close,
}

#[derive(Clone, Copy, Debug)]
pub struct HeaderBar<'a> {
    layout: Layout,
    unit: f32,
    active: bool,
    labels: [&'a str; 3],
}

#[derive(Clone, Copy, Debug)]
enum Layout {
    AppKit,
    Windows,
    Linux(Buttons),
    None,
}

#[derive(Clone, Copy, Debug, Default)]
struct Buttons {
    order: [Option<Action>; 3],
    left: usize,
}

impl Buttons {
    fn parse(layout: &str) -> Option<Self> {
        let (left, right) = layout.split_once(':')?;
        let mut buttons = Self::default();
        let mut count = 0;
        for (index, side) in [left, right].into_iter().enumerate() {
            for item in side.split(',') {
                let action = match item.trim() {
                    "close" => Action::Close,
                    "minimize" => Action::Minimize,
                    "maximize" => Action::Maximize,
                    "icon" | "menu" | "appmenu" | "spacer" | "" => continue,
                    _ => return None,
                };
                if !buttons.order.contains(&Some(action)) {
                    buttons.order[count] = Some(action);
                    count += 1;
                }
            }
            if index == 0 {
                buttons.left = count;
            }
        }
        Some(buttons)
    }
}

#[cfg(target_os = "linux")]
fn desktop_buttons() -> Buttons {
    use std::{env, fs, path::PathBuf, sync::LazyLock};
    static BUTTONS: LazyLock<Buttons> = LazyLock::new(|| {
        let config = env::var_os("XDG_CONFIG_HOME")
            .filter(|p| !p.is_empty())
            .map(PathBuf::from)
            .or_else(|| env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")));
        if let Some(config) = config {
            for file in ["gtk-4.0/settings.ini", "gtk-3.0/settings.ini"] {
                if let Ok(settings) = fs::read_to_string(config.join(file)) {
                    for line in settings.lines() {
                        if let Some((key, value)) = line.split_once('=')
                            && key.trim() == "gtk-decoration-layout"
                            && let Some(layout) = Buttons::parse(value.trim().trim_matches('"'))
                        {
                            return layout;
                        }
                    }
                }
            }
        }
        let desktop = env::var("XDG_CURRENT_DESKTOP").unwrap_or_default();
        let layout = if desktop.eq_ignore_ascii_case("gnome") {
            ":close"
        } else {
            ":minimize,maximize,close"
        };
        Buttons::parse(layout).unwrap()
    });
    *BUTTONS
}

/// Use with WindowOptions::custom_header_bar(true). Mount in a full-width
/// container at the top of the window. The child slot excludes window buttons.
pub fn header_bar() -> HeaderBar<'static> {
    let layout = if cfg!(target_os = "macos") {
        Layout::AppKit
    } else if cfg!(target_os = "windows") {
        Layout::Windows
    } else {
        #[cfg(target_os = "linux")]
        {
            Layout::Linux(desktop_buttons())
        }
        #[cfg(not(target_os = "linux"))]
        {
            Layout::None
        }
    };
    HeaderBar {
        layout,
        unit: 1.,
        active: true,
        labels: [
            "Minimize window",
            "Maximize or restore window",
            "Close window",
        ],
    }
}

impl<'a> HeaderBar<'a> {
    /// Override control layout, for example when previewing a different desktop.
    pub fn linux_layout(mut self, layout: &str) -> Self {
        if let Some(buttons) = Buttons::parse(layout) {
            self.layout = Layout::Linux(buttons);
        }
        self
    }

    /// Application zoom only. Monitor scaling is applied by the renderer.
    pub fn zoom(mut self, zoom: f32) -> Self {
        if zoom.is_finite() && zoom > 0. {
            self.unit = zoom.recip();
        }
        self
    }

    pub fn active(mut self, active: bool) -> Self {
        self.active = active;
        self
    }

    pub fn labels<'b>(self, minimize: &'b str, maximize: &'b str, close: &'b str) -> HeaderBar<'b> {
        HeaderBar {
            labels: [minimize, maximize, close],
            ..self
        }
    }

    /// Space reserved at the leading and trailing edges in UI coordinates.
    pub fn control_insets(self, ui: &Ui) -> [f32; 2] {
        if ui.window_fullscreen() {
            [0., 0.]
        } else {
            self.insets()
        }
    }

    fn insets(self) -> [f32; 2] {
        let [left, right] = match self.layout {
            Layout::AppKit => [78., 0.],
            Layout::Windows => [0., 138.],
            Layout::Linux(buttons) => {
                let width = |n| if n == 0 { 0. } else { n as f32 * 32. + 8. };
                [
                    width(buttons.left),
                    width(buttons.order.iter().flatten().count() - buttons.left),
                ]
            }
            Layout::None => [0., 0.],
        };
        [left * self.unit, right * self.unit]
    }

    /// Keep the toolbar in full screen, but release both control insets.
    #[component]
    #[rustfmt::skip]
    pub fn show(mut self, ui: &mut Ui, content: impl FnOnce(&mut Ui)) -> Option<WindowCommand> {
        if ui.window_fullscreen() {
            self.layout = Layout::None;
        }
        let [left, right] = self.insets();
        let mut command = None;
        let (id, _) = row().width_full().shrink(0.).position(Position::Relative).min_height(36. * self.unit)
            .align(Align::Stretch).padding_left(left).padding_right(right).show_id(ui, |ui| {
            column().flex_width().min_width(0.).show(ui, content);
            match self.layout {
                Layout::Windows => {
                    for (index, action) in [Action::Close, Action::Maximize, Action::Minimize].into_iter()
                        .enumerate()
                    {
                        if self.control(ui, action, index as f32 * 46., false) {
                            command = Some(action.command());
                        }
                    }
                }
                Layout::Linux(buttons) => {
                    let count = buttons.order.iter().flatten().count();
                    for (index, action) in buttons.order.into_iter().flatten().enumerate() {
                        let leading = index < buttons.left;
                        let pos = if leading { index } else { count - 1 - index };
                        if self.control(ui, action, 6. + pos as f32 * 32., leading) {
                            command = Some(action.command());
                        }
                    }
                }
                Layout::AppKit | Layout::None => {}
            }
        });
        if matches!(self.layout, Layout::AppKit) && ui.titlebar_overlay() {
            // Layout is in application units. AppKit already accounts for Retina scale.
            ui.local(
                || (std::rc::Rc::new(std::cell::Cell::new(0_u32)), 0),
                |(measured, sent), ui| {
                    let height = measured.get();
                    if height != *sent {
                        *sent = height;
                        command = Some(WindowCommand::SetTitlebarHeight(height));
                    }
                    let measured = measured.clone();
                    ui.observe_layout(move |rect| {
                        let Some(bounds) = rect(id) else { return false };
                        let points = (bounds.height() / f64::from(self.unit)).round() as u32;
                        points > 0 && measured.replace(points) != points
                    });
                },
            );
        }
        command
    }
}

/// A draggable title or empty spacer. Keep interactive tools as siblings.
/// Forward the returned request to the host once per pointer press.
#[component]
#[rustfmt::skip]
pub fn window_drag_region(
    ui: &mut Ui,
    label: &str,
    content: impl FnOnce(&mut Ui),
) -> Option<WindowCommand> {
    let mut command = None;
    ui.local_value(false, |held, ui| {
        button_base(label).keep_focus().track_press().cursor(CursorStyle::Default).flex_width().min_width(32.)
            .height_full().border(0., Color::Border).justify(Justify::Start).align(Align::Center).padding(0.)
            .show_children(ui, |ui| {
            let pressed = ui.current_pressed();
            if pressed && !*held {
                command = Some(WindowCommand::StartDragging);
            }
            *held = pressed;
            content(ui);
        });
    });
    command
}

#[cfg(test)]
mod tests;
