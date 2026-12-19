use super::chrome::{IconStyle, icon_button, tool};
use super::*;
use crate::icons::*;
use plico::{Modifiers, Shortcut};
use plico_desktop::{EffectPayload, EffectRequest, WindowCommand};
use std::cell::Cell;

const CONTROLS_WIDTH: f32 = 3. * 16. + 32.;
const TAB_HEIGHT: f32 = 46.;
const GREEN: Color = Color::Literal(0x83d558);
const CLEAR: Color = Color::Rgba(0);
pub(super) const KEYS: &[Shortcut] = &[
    Shortcut::primary("t").shift(),
    Shortcut::primary("d").shift(),
    Shortcut::primary("e").shift(),
    Shortcut::primary("z").shift(),
    Shortcut::primary("p").shift(),
    Shortcut::primary("k").shift(),
    Shortcut::primary("w").shift(),
    Shortcut::primary("b").shift(),
    Shortcut::primary("n").shift(),
    Shortcut::new("F11", Modifiers::empty()),
    Shortcut::primary("f").shift(),
];

#[component]
fn controls(ui: &mut Ui, window: &Cell<Option<WindowCommand>>) {
    for (label, color, cmd) in [
        ("Close window", 0xff5f57, WindowCommand::Close),
        ("Minimize", 0xfebc2e, WindowCommand::Minimize),
        ("Maximize", 0x28c840, WindowCommand::ToggleMaximized),
    ] {
        if button_base(label)
            .key(label)
            .size(16., 24.)
            .min_width(16.)
            .shrink(0.)
            .padding(0.)
            .align(Align::Center)
            .justify(Justify::Center)
            .background(CLEAR)
            .show_children(ui, |ui| {
                box_()
                    .size(14., 14.)
                    .radius(7.)
                    .background(Color::Literal(color))
                    .show(ui);
            })
            .response
            .clicked()
        {
            window.set(Some(cmd));
        }
    }
}

struct Screen<'a> {
    glass: bool,
    multi: bool,
    resizing: bool,
    pane_ground: Color,
    panes: &'a HashMap<Id, Pane>,
    active: Id,
    focus: bool,
    zoom: bool,
    action: Cell<Option<Action>>,
    window: Cell<Option<WindowCommand>>,
}
impl Screen<'_> {
    fn act(&self, action: Action) {
        self.action.set(Some(action));
    }

    #[component]
    fn layout(&self, ui: &mut Ui, layout: &Layout) {
        match layout {
            Layout::Leaf(id) => self.pane(ui, *id),
            Layout::Split { down, ratio, a, b } => {
                let min = if *down { 90. } else { 140. };
                let mut position = ratio.get();
                let split = split_pane(&mut position)
                    .moving(self.resizing)
                    .fill()
                    .gap(8.)
                    .percent()
                    .reset(50.)
                    .limits(SplitLimits {
                        first_min: min,
                        second_min: min,
                        ..Default::default()
                    });
                let split = if *down { split.vertical() } else { split };
                split.show(ui, |ui| self.layout(ui, a), |ui| self.layout(ui, b));
                ratio.set(position);
            }
        }
    }

    #[component]
    fn pane(&self, ui: &mut Ui, id: Id) {
        let pane = &self.panes[&id];
        let active = id == self.active;
        let border = if active {
            Color::Border
        } else {
            Color::Control
        };
        column()
            .key(id)
            .size_full()
            .radius(8.)
            .clip(true)
            .border(1., border)
            .track_hover()
            .animate_style(chrome::wash())
            .background(self.pane_ground)
            .padding_x(8.)
            .padding_bottom(6.)
            .show(ui, |ui| {
                let hovered = ui.hover_within();
                if self.glass && !active {
                    chrome::pane_edge(ui);
                }
                row()
                    .width_full()
                    .height(32.)
                    .shrink(0.)
                    .align(Align::Center)
                    .gap(5.)
                    .show(ui, |ui| {
                        svg(&TERMINAL)
                            .size(14., 14.)
                            .color(Color::Foreground)
                            .show(ui);
                        let header = button_base("Focus pane")
                            .height(28.)
                            .min_width(0.)
                            .grow(1.)
                            .padding(0.)
                            .track_press()
                            .background(CLEAR)
                            .align(Align::Center)
                            .justify(Justify::Start)
                            .show_children(ui, |ui| {
                                text(&pane.title)
                                    .font_size(13.)
                                    .weight(550)
                                    .ellipsis(true)
                                    .show(ui);
                            })
                            .response;
                        if header.clicked() {
                            self.act(Action::SelectPane(id));
                        }
                        if header.pressed() {
                            self.window.set(Some(WindowCommand::StartDragging));
                        }
                        if let Some(status) = &pane.status {
                            text(status)
                                .font_size(11.)
                                .color(Color::Accent)
                                .ellipsis(true)
                                .show(ui);
                        }
                        if active || hovered {
                            if icon_button(ui, &COLUMNS_2, "Split right", IconStyle::Pane(true)) {
                                self.act(Action::Split(id, false));
                            }
                            if icon_button(ui, &ROWS_2, "Split down", IconStyle::Pane(true)) {
                                self.act(Action::Split(id, true));
                            }
                            if icon_button(
                                ui,
                                if self.zoom { &MINIMIZE_2 } else { &MAXIMIZE_2 },
                                "Zoom pane",
                                IconStyle::Pane(self.multi),
                            ) {
                                self.act(Action::Zoom(id));
                            }
                            if icon_button(ui, &X, "Close pane", IconStyle::Pane(self.multi)) {
                                self.act(Action::Close(id));
                            }
                        }
                    });
                let resp = hosted(&pane.terminal)
                    .key(id)
                    .aria_label(format!("Terminal {id}"))
                    .width_full()
                    .height(0.)
                    .grow(1.)
                    .min_height(0.)
                    .clip(true)
                    .freeze_size(self.resizing)
                    .revision(pane.rev)
                    .rebuild_on_focus(true)
                    .request_focus(self.focus && active)
                    .show(ui);
                if resp.focused() && !active && !self.focus && self.action.get().is_none() {
                    self.act(Action::Focus(id));
                }
            });
    }

    // One set of window buttons stays under the pointer throughout a reversal.
    #[component]
    fn window_controls(&self, ui: &mut Ui, slide: f32) {
        row()
            .absolute(8., 0.)
            .height(46. - 6. * slide)
            .align(Align::Center)
            .gap(6. - 4. * slide)
            .show(ui, |ui| {
                controls(ui, &self.window);
                if icon_button(
                    ui,
                    &PANEL_LEFT,
                    "Toggle sidebar",
                    IconStyle::Toolbar(self.glass),
                ) {
                    self.act(Action::Sidebar);
                }
            });
    }

    #[component]
    fn toolbar(&self, ui: &mut Ui) {
        row()
            .width_full()
            .height(40.)
            .shrink(0.)
            .align(Align::Center)
            .padding_left(CONTROLS_WIDTH + 4. * 2.)
            .gap(2.)
            .show(ui, |ui| {
                let drag = button_base("Drag window")
                    .grow(1.)
                    .min_width(0.)
                    .height(34.)
                    .background(CLEAR)
                    .track_press()
                    .show(ui);
                if drag.pressed() {
                    self.window.set(Some(WindowCommand::StartDragging));
                }
                if icon_button(ui, &EYE, "Activity", IconStyle::Toolbar(self.glass)) {
                    self.act(Action::Dialog(Dialog::Activity));
                }
                if icon_button(
                    ui,
                    &COMMAND,
                    "Command palette",
                    IconStyle::Toolbar(self.glass),
                ) {
                    self.act(Action::Dialog(Dialog::Commands));
                }
                if icon_button(ui, &PLUS, "New tab", IconStyle::Toolbar(self.glass)) {
                    self.act(Action::New(false));
                }
            });
    }

    #[component]
    fn tab(&self, ui: &mut Ui, tab: &Tab, selected: bool) {
        let pane = &self.panes[&tab.active];
        let title = tab.name.as_ref().unwrap_or(&pane.title);
        let line = row()
            .track_hover()
            .width_full()
            .height(34.)
            .radius(17.)
            .padding_x(6.)
            .align(Align::Center);
        line.show(ui, |ui| {
            let hovered = ui.hover_within();
            chrome::tab_face(ui, selected, hovered);
            if button_base(title.as_str())
                .min_width(0.)
                .grow(1.)
                .height(32.)
                .radius(16.)
                .padding_x(5.)
                .gap(10.)
                .background(CLEAR)
                .justify(Justify::Start)
                .align(Align::Center)
                .show_children(ui, |ui| {
                    row()
                        .size(19., 19.)
                        .radius(5.)
                        .border(1., Color::Border)
                        .shrink(0.)
                        .background(Color::Panel)
                        .align(Align::Center)
                        .justify(Justify::Center)
                        .show(ui, |ui| {
                            svg(&TERMINAL).size(13., 13.).color(GREEN).show(ui);
                        });
                    text(title)
                        .font_size(13.)
                        .weight(if selected { 600 } else { 450 })
                        .ellipsis(true)
                        .show(ui);
                })
                .response
                .clicked()
            {
                self.act(Action::Select(tab.id));
            }
            if selected || hovered {
                if tool(ui, &X, "Close tab") {
                    self.act(Action::CloseTab(tab.id));
                }
            } else if let Some(status) = &pane.status {
                let color = if pane.ended {
                    Color::Muted
                } else if status == "Bell" {
                    Color::Literal(0xffaf08)
                } else {
                    GREEN
                };
                box_().size(7., 7.).radius(4.).background(color).show(ui);
            }
        });
    }

    #[component]
    fn tabs(&self, ui: &mut Ui, tabs: &[Tab], current: usize, sidebar: bool) {
        if sidebar {
            scroll().width_full().height(0.).grow(1.).show(ui, |ui| {
                column().width_full().gap(2.).show(ui, |ui| {
                    for (index, tab) in tabs.iter().enumerate() {
                        column().key(tab.id).width_full().shrink(0.).show(ui, |ui| {
                            if index == 0 || tab.group != tabs[index - 1].group {
                                row()
                                    .width_full()
                                    .height(if index == 0 { 31. } else { 44. })
                                    .padding_left(9.)
                                    .align(Align::End)
                                    .padding_bottom(6.)
                                    .show(ui, |ui| {
                                        text(&tab.session)
                                            .font_size(12.)
                                            .color(Color::Muted)
                                            .ellipsis(true)
                                            .show(ui);
                                    });
                            }
                            self.tab(ui, tab, index == current);
                        });
                    }
                });
            });
        } else {
            scroll()
                .axis(ScrollAxis::Horizontal)
                .height(36.)
                .grow(1.)
                .width(0.)
                .show(ui, |ui| {
                    row().gap(4.).show(ui, |ui| {
                        for (index, tab) in tabs.iter().enumerate() {
                            column()
                                .key(tab.id)
                                .width(168.)
                                .show(ui, |ui| self.tab(ui, tab, index == current));
                        }
                    });
                });
        }
    }

    #[component]
    fn sidebar(&self, ui: &mut Ui, tabs: &[Tab], current: usize, offset: f32) {
        column()
            .size_full()
            .padding_x(8.)
            .padding_bottom(6.)
            .show(ui, |ui| {
                row()
                    .width_full()
                    .height(40.)
                    .shrink(0.)
                    .translate(offset, 0.)
                    .show(ui, |ui| self.toolbar(ui));
                self.tabs(ui, tabs, current, true);
                row()
                    .width_full()
                    .justify(Justify::SpaceBetween)
                    .show(ui, |ui| {
                        if tool(ui, &SETTINGS, "Settings") {
                            self.act(Action::Dialog(Dialog::Settings));
                        }
                        if tool(ui, &SQUARE_PLUS, "New session") {
                            self.act(Action::New(true));
                        }
                    });
            });
    }
    #[component]
    fn tab_strip(&self, ui: &mut Ui, tabs: &[Tab], current: usize, slide: f32) {
        column()
            .width_full()
            .absolute(0., 0.)
            .height(TAB_HEIGHT * (1. - slide))
            .shrink(0.)
            .clip(true)
            .show(ui, |ui| {
                row()
                    .width_full()
                    .height(TAB_HEIGHT)
                    .shrink(0.)
                    .translate(0., -TAB_HEIGHT * slide)
                    .align(Align::Center)
                    .padding_x(8.)
                    .padding_left(8. + CONTROLS_WIDTH + 4. * 6.)
                    .gap(6.)
                    .show(ui, |ui| {
                        self.tabs(ui, tabs, current, false);
                        if icon_button(
                            ui,
                            &COMMAND,
                            "Command palette",
                            IconStyle::Toolbar(self.glass),
                        ) {
                            self.act(Action::Dialog(Dialog::Commands));
                        }
                        if icon_button(ui, &PLUS, "New tab", IconStyle::Toolbar(self.glass)) {
                            self.act(Action::New(false));
                        }
                        if tool(ui, &SETTINGS, "Settings") {
                            self.act(Action::Dialog(Dialog::Settings));
                        }
                    });
            });
    }

    #[component]
    fn content(&self, ui: &mut Ui, id: Id, layout: &Layout) {
        column().key(id).size_full().padding(8.).show(ui, |ui| {
            if self.zoom {
                self.pane(ui, self.active);
            } else {
                self.layout(ui, layout);
            }
        });
    }
}

impl Workspace {
    pub(super) fn commands(&self) -> [(&'static str, Action); 11] {
        let id = self.tabs[self.current].active;
        [
            ("New tab", Action::New(false)),
            ("Split right", Action::Split(id, false)),
            ("Split down", Action::Split(id, true)),
            ("Zoom pane", Action::Zoom(id)),
            ("Command palette", Action::Dialog(Dialog::Commands)),
            ("Switch tab", Action::Dialog(Dialog::Activity)),
            ("Close pane", Action::Close(id)),
            ("Toggle sidebar", Action::Sidebar),
            ("New session", Action::New(true)),
            ("Toggle theme", Action::Light),
            ("Find in terminal", Action::Find),
        ]
    }
}

impl TreeView for Workspace {
    fn theme(&self) -> Theme {
        if self.light {
            Theme {
                surface: 0xeff0f2,
                panel: 0xffffff,
                selection: 0xd9dbdf,
                ..Theme::light()
            }
        } else {
            Theme {
                surface: 0x202123,
                panel: 0x181a1c,
                foreground: 0xe1eaf1,
                muted: 0x9ca3a9,
                border: 0x434547,
                control: 0x303235,
                selection: 0x3a3c3e,
                accent: 0x3094ff,
                ..Theme::dark()
            }
        }
    }
    fn set_wake_callback(&mut self, wake: WakeCallback) {
        for pane in self.panes.values() {
            pane.terminal.borrow_mut().install_native_wake(wake.clone());
        }
        self.wake = Some(wake);
    }
    fn poll_updates(&mut self) -> bool {
        let mut changed = false;
        for p in self.panes.values_mut() {
            changed |= p.poll();
        }
        changed
    }
    fn take_effect(&mut self) -> Option<EffectRequest> {
        self.effects.pop()
    }
    #[component]
    fn show(&mut self, ui: &mut Ui) {
        if self.dialog.is_none()
            && let Some(key) = ui.scoped_shortcuts(KEYS)
            && let Some(i) = KEYS.iter().position(|k| *k == key)
        {
            self.apply(self.commands()[i].1);
            ui.request_rebuild();
        }
        let current = self.current;
        // One wash across the entire window, then one per pane. Repeating
        // the ground inside the split would effectively hide the compositor.
        let glass = self.glass.enabled && !ui.display_preferences().reduce_transparency;
        let ground = if glass {
            ui.theme()
                .with_alpha(Color::Surface, self.glass.window_opacity as f32 / 100.)
        } else {
            Color::Surface
        };
        let pane_ground = if glass {
            ui.theme()
                .with_alpha(Color::Panel, self.glass.terminal_opacity as f32 / 100.)
        } else {
            Color::Panel
        };
        let mut screen = Screen {
            glass,
            resizing: false,
            multi: matches!(self.tabs[current].layout, Layout::Split { .. }),
            pane_ground,
            panes: &self.panes,
            active: self.tabs[current].active,
            focus: std::mem::take(&mut self.focus),
            zoom: self.tabs[current].zoom,
            action: Cell::new(None),
            window: Cell::new(None),
        };
        column().size_full().background(ground).show(ui, |ui| {
            let slide = ui.animate_to(
                f32::from(self.sidebar),
                plico::Animation::tween(
                    std::time::Duration::from_millis(220),
                    plico::Easing::cubic_bezier(0.4, 0., 0.2, 1.),
                ),
            );
            // Keep the same split and hosted terminal identities at both ends.
            // The strip and the pane edges follow one reversible animation.
            let width = self.width.min((ui.viewport_width() - 300.).max(180.));
            let mut ratio = width * slide;
            screen.resizing = slide > 0. && slide < 1.;
            split_pane(&mut ratio)
                .moving(slide < 1.)
                .fill()
                .gap(0.)
                .reset(260.)
                .limits(SplitLimits {
                    first_min: if slide < 1. { 0. } else { 180. },
                    first_max: 420.,
                    second_min: 300.,
                    ..Default::default()
                })
                .show(
                    ui,
                    |ui| {
                        if slide > 0. {
                            column()
                                .width(width)
                                .height_full()
                                .shrink(0.)
                                .translate((slide - 1.) * width, 0.)
                                .show(ui, |ui| {
                                    screen.sidebar(ui, &self.tabs, current, (1. - slide) * width)
                                });
                        }
                    },
                    |ui| {
                        if slide < 1. {
                            screen.tab_strip(ui, &self.tabs, current, slide);
                        }
                        let tab = &self.tabs[current];
                        let top = TAB_HEIGHT * (1. - slide);
                        column()
                            .width_full()
                            .height((ui.viewport_size()[1] - top).max(0.))
                            .translate(0., top)
                            .show(ui, |ui| {
                                screen.content(ui, tab.id, &tab.layout);
                            });
                    },
                );
            screen.window_controls(ui, slide);
            if slide == 1. {
                self.width = ratio;
            }
        });
        if let Some(cmd) = screen.window.take() {
            self.effects.push(EffectPayload::window(cmd));
        }
        let action = screen.action.take();
        let overlay_action = self.overlay(ui);
        self.find_panel(ui);
        if let Some(action) = overlay_action.or(action) {
            self.apply(action);
            ui.request_rebuild();
        }
    }
}
