//! Run with scripts/{wayland,x11}-windows-smoke.sh or on an interactive Windows desktop.
#![cfg(all(any(target_os = "linux", target_os = "windows"), feature = "wgpu"))]

use plico_renderer::{
    EventResponse, FrameSource, KeyPhase, UiEvent, WakeCallback, WindowCommand, WindowOptions,
    platform::WindowCreateRequest,
};
use plico_shell::{
    EffectCompletion, EffectPayload, EffectQueue, EffectRequest, EffectResult, EventLoopOptions,
    ExtensionContext, ShellExtension, WindowResourceKey, initial_window_resource_key as key,
};
use std::{
    cell::{Cell, RefCell},
    rc::Rc,
};

#[derive(Default, Clone)]
struct Probe {
    queue: Rc<RefCell<EffectQueue>>,
    created: Rc<RefCell<Vec<WindowResourceKey>>>,
    done: Rc<Cell<u8>>,
    selected: Rc<Cell<bool>>,
    dismissed: Rc<Cell<bool>>,
}
impl Probe {
    fn create(&self) {
        self.queue
            .borrow_mut()
            .push(EffectPayload::WindowCreate(WindowCreateRequest {
                options: WindowOptions::new().title("dynamic"),
            }));
    }
    fn close(&self, id: WindowResourceKey) {
        self.queue.borrow_mut().push(EffectPayload::WindowControl {
            window_id: Some(id),
            command: WindowCommand::Close,
        });
    }
    fn secondary_command(&self, command: WindowCommand) {
        self.queue.borrow_mut().push(EffectPayload::WindowControl {
            window_id: Some(key(1)),
            command,
        });
    }
    fn open_menu(&self) {
        self.open_menu_at(
            vec![plico_shell::ContextMenuItem::Item {
                id: "ok".into(),
                label: "Confirm".into(),
                enabled: true,
                checked: false,
            }],
            None,
        );
    }

    fn open_menu_at(
        &self,
        items: Vec<plico_shell::ContextMenuItem>,
        position: Option<plico_shell::MenuPosition>,
    ) {
        self.queue.borrow_mut().push(EffectPayload::ContextMenuShow(
            plico_shell::ContextMenuRequest {
                window_id: key(0),
                position,
                right_to_left: false,
                keyboard_focus: None,
                items,
            },
        ));
    }
}
impl FrameSource for Probe {
    fn base_color(&self) -> peniko::Color {
        peniko::Color::from_rgb8(12, 24, 36)
    }
    fn take_effect(&mut self) -> Option<EffectRequest> {
        self.queue.borrow_mut().pop()
    }
    fn handle_event(&mut self, event: UiEvent) -> EventResponse {
        if let UiEvent::Key(key) = event
            && key.phase == KeyPhase::Down
            && key.key == "F8"
        {
            self.open_menu();
            return EventResponse::handled();
        }
        EventResponse::IGNORED
    }
    fn complete_effect(&mut self, c: EffectCompletion) {
        match c.result {
            EffectResult::Window(id) => self.created.borrow_mut().push(id),
            EffectResult::ContextMenuSelection(Some(id)) => {
                assert_eq!(id, "ok");
                self.selected.set(true);
            }
            EffectResult::ContextMenuSelection(None) => self.dismissed.set(true),
            EffectResult::Unit => {}
            other => panic!("unexpected effect {other:?}"),
        }
    }
}

fn use_fakeland_input() -> bool {
    std::env::var_os("FAKELAND_SOCKET").is_some() && std::env::var_os("WAYLAND_DISPLAY").is_some()
}

fn fakeland(args: &[&str]) {
    assert!(
        std::process::Command::new("fakeland")
            .arg("ctl")
            .args(args)
            .status()
            .unwrap()
            .success()
    );
}
struct Driver {
    probe: Probe,
    phase: u8,
    retries: u8,
    wake: Option<WakeCallback>,
}

#[test]
#[ignore = "requires isolated Fakeland and AT-SPI"]
#[cfg(target_os = "linux")]
fn accessibility_window_title_probe() {
    use plico_renderer::{EventResponse, KeyPhase, UiEvent};

    struct Source {
        effects: EffectQueue,
        reopen: Rc<Cell<bool>>,
    }
    impl FrameSource for Source {
        fn base_color(&self) -> peniko::Color {
            peniko::Color::BLACK
        }
        fn handle_event(&mut self, event: UiEvent) -> EventResponse {
            if let UiEvent::Key(key) = event
                && key.phase == KeyPhase::Down
                && !key.repeat
            {
                match key.key.as_str() {
                    "F2" => self
                        .effects
                        .push(EffectPayload::window(WindowCommand::SetTitle(
                            "Updated accessible title".into(),
                        ))),
                    "F3" => self
                        .effects
                        .push(EffectPayload::window(WindowCommand::RestoreTitle)),
                    "F4" => {
                        self.reopen.set(true);
                        return EventResponse {
                            request_redraw: true,
                            ..EventResponse::handled()
                        };
                    }
                    _ => return EventResponse::default(),
                };
                return EventResponse::handled();
            }
            EventResponse::default()
        }
        fn take_effect(&mut self) -> Option<EffectRequest> {
            self.effects.pop()
        }
    }
    struct Reopen(Rc<Cell<bool>>);
    impl ShellExtension for Reopen {
        fn initialize(&mut self, _: WakeCallback) -> Result<(), String> {
            Ok(())
        }

        fn poll(&mut self, cx: &mut ExtensionContext<'_>) {
            if self.0.replace(false) {
                assert!(cx.hide_window(key(0)));
                assert!(cx.show_window(key(0)));
                assert_eq!(cx.window_lifecycle(key(0)).unwrap().surface_generation(), 2);
            }
        }
    }
    let reopen = Rc::new(Cell::new(false));
    let services = plico_shell::DesktopServices::interactive().context_menus();
    let outcome = services.run_windows(
        vec![(
            Box::new(Source {
                effects: EffectQueue::default(),
                reopen: reopen.clone(),
            }),
            WindowOptions::new()
                .title("Initial accessible title")
                .activate_on_show(false),
        )],
        EventLoopOptions {
            extensions: vec![Box::new(Reopen(reopen))],
            ..Default::default()
        },
    );
    outcome.unwrap();
}
impl Driver {
    fn set_decorations(&self, enabled: bool) {
        self.probe
            .queue
            .borrow_mut()
            .push(EffectPayload::WindowControl {
                window_id: Some(key(0)),
                command: WindowCommand::SetDecorations(enabled),
            });
    }
}
impl ShellExtension for Driver {
    fn requires_semantics(&self) -> bool {
        true
    }
    fn initialize(&mut self, wake: WakeCallback) -> Result<(), String> {
        self.wake = Some(wake);
        Ok(())
    }
    fn shutdown(&mut self, _: &mut ExtensionContext<'_>) {
        self.probe.done.set(self.phase);
    }
    fn poll(&mut self, c: &mut ExtensionContext<'_>) {
        let ready = |c: &ExtensionContext<'_>, k| {
            c.window_metrics(k)
                .is_some_and(|m| m.window_key == k && m.physical_width > 0)
        };
        let ids = self.probe.created.borrow();
        match self.phase {
            0 if ready(c, key(0)) && ready(c, key(1)) => {
                assert_ne!(c.window_handle(key(0)), c.window_handle(key(1)));
                if std::env::var_os("WAYLAND_DISPLAY").is_some() {
                    let mut queue = self.probe.queue.borrow_mut();
                    for command in [
                        WindowCommand::ToggleMaximized,
                        WindowCommand::ToggleMaximized,
                        WindowCommand::ToggleFullscreen,
                        WindowCommand::ToggleFullscreen,
                    ] {
                        queue.push(EffectPayload::WindowControl {
                            window_id: Some(key(0)),
                            command,
                        });
                    }
                }
                let path = tempfile::tempdir().unwrap();
                c.render_screenshot(key(1), &path.path().join("secondary.png"))
                    .unwrap();
                assert!(c.hide_window(key(1)));
                assert!(c.window_handle(key(1)).is_none());
                self.probe
                    .secondary_command(WindowCommand::SetTitle("renamed while hidden".into()));
                self.probe.create();
            }
            1 if ids.len() == 1 && ready(c, ids[0]) => {
                assert!(c.show_window_with_token(key(1), Some("plico-test-restore")));
                assert_eq!(c.window_lifecycle(key(1)).unwrap().surface_generation(), 2);
                self.probe.close(ids[0]);
            }
            2 if c.window_handle(ids[0]).is_none() && ready(c, key(1)) => {
                self.probe.secondary_command(WindowCommand::RestoreTitle);
                self.probe.create();
            }
            3 if ids.len() == 2 && ready(c, ids[1]) => {
                assert_ne!(ids[0], ids[1]);
                self.probe.close(ids[0]);
                assert!(c.hide_window(key(1)));
                assert!(c.show_window(key(1)));
                assert_eq!(c.window_lifecycle(key(1)).unwrap().surface_generation(), 3);
                assert!(c.resize_window(key(0), 456, 321));
            }
            4 if c.window_metrics(key(0)).unwrap().logical_width == 456 => {
                let metrics = c.window_metrics(key(0)).unwrap();
                assert!(!metrics.maximized && !metrics.fullscreen);
                assert!(ready(c, ids[1]));
                if use_fakeland_input() {
                    fakeland(&["window", "focus", "--window", "title:^primary$"]);
                    fakeland(&["key", "F8"]);
                } else {
                    self.probe.open_menu();
                }
            }
            5 if ready(c, key(3)) => {
                let snapshot = c.semantic_snapshot(key(3)).unwrap();
                assert!(
                    snapshot
                        .nodes
                        .iter()
                        .any(|n| n.label.as_deref() == Some("Confirm"))
                );
                if use_fakeland_input() {
                    fakeland(&["key", "Down"]);
                    fakeland(&["key", "Return"]);
                } else {
                    for k in ["ArrowDown", "Enter"] {
                        assert!(c.dispatch_event(
                            key(3),
                            UiEvent::Key(plico_renderer::KeyEvent::logical(
                                KeyPhase::Down,
                                k,
                                Default::default()
                            ))
                        ));
                    }
                }
            }
            6 if self.probe.selected.get() => {
                assert!(c.window_handle(key(3)).is_none());
                self.set_decorations(false);
            }
            7 | 8 => {
                // Poll a completed frame: configure and frame callbacks can
                // arrive on separate dispatches, particularly on Wayland.
                let dir = tempfile::tempdir().unwrap();
                let path = dir.path().join("corner.png");
                c.render_screenshot(key(0), &path).unwrap();
                let pixels = image::open(path).unwrap().into_rgba8();
                let alpha = pixels.get_pixel(0, 0).0[3];
                assert_eq!(pixels.get_pixel(50, 50).0[3], 255);
                #[cfg(target_os = "linux")]
                let pending = (self.phase == 7 && alpha != 0) || (self.phase == 8 && alpha != 255);
                // DWM clips the composed window, not the backing texture.
                #[cfg(target_os = "windows")]
                let pending = {
                    use windows_sys::Win32::UI::WindowsAndMessaging::*;
                    let raw_window_handle::RawWindowHandle::Win32(raw) =
                        c.window_handle(key(0)).unwrap()
                    else {
                        unreachable!()
                    };
                    // SAFETY: the extension owns a live borrow of the desktop.
                    let style = unsafe { GetWindowLongW(raw.hwnd.get() as _, GWL_STYLE) } as u32;
                    (style & WS_CAPTION == WS_CAPTION) != (self.phase == 8)
                };
                if pending {
                    self.retries += 1;
                    assert!(
                        self.retries < 32,
                        "corner alpha {alpha} stalled at phase {}",
                        self.phase
                    );
                    self.wake.as_ref().unwrap()();
                    return;
                }
                if self.phase == 7 {
                    self.set_decorations(true);
                } else {
                    c.exit();
                }
            }
            _ => return,
        }
        self.phase += 1;
        self.wake.as_ref().unwrap()();
    }
}

#[test]
#[ignore = "requires an interactive desktop"]
fn shared_loop_manages_window_generations() {
    let probe = Probe::default();
    let driver = Driver {
        probe: probe.clone(),
        phase: 0,
        retries: 0,
        wake: None,
    };
    let services = plico_shell::DesktopServices::interactive().context_menus();
    let outcome =
        services.run_windows(
            vec![
                (
                    Box::new(probe.clone()),
                    WindowOptions::new()
                        .title("primary")
                        .icon(plico_renderer::WindowIcon::Rgba {
                            size: 1,
                            pixels: vec![0xf0, 0x40, 0x20, 0x80],
                        })
                        .linux_csd(true)
                        .has_shadow(false)
                        .corner_radius(24),
                ),
                (
                    Box::new(Probe::default()),
                    WindowOptions::new().title("secondary").icon(
                        plico_renderer::WindowIcon::Named("utilities-terminal".into()),
                    ),
                ),
            ],
            EventLoopOptions {
                extensions: vec![Box::new(driver)],
                factory: Some(Rc::new(|_, _| Ok(Box::new(Probe::default())))),
            },
        );
    outcome.unwrap();
    assert_eq!(probe.done.get(), 9);
}

#[test]
#[ignore = "requires an interactive desktop"]
fn surface_released_windows_accept_self_addressed_controls() {
    struct ReleasedWindowProbe {
        probe: Probe,
        wake: Option<WakeCallback>,
    }
    impl ShellExtension for ReleasedWindowProbe {
        fn initialize(&mut self, wake: WakeCallback) -> Result<(), String> {
            self.wake = Some(wake);
            Ok(())
        }
        fn poll(&mut self, cx: &mut ExtensionContext<'_>) {
            let phase = self.probe.done.get();
            let Some(metrics) = cx.window_metrics(key(0)) else {
                return;
            };
            if metrics.physical_width == 0 {
                return;
            }
            let expected_mode = match phase {
                0 => (false, false),
                1 => (false, true),
                2 => (true, false),
                _ => return,
            };
            assert_eq!((metrics.maximized, metrics.fullscreen), expected_mode);
            assert_eq!(
                cx.window_lifecycle(key(0)).unwrap().surface_generation(),
                u64::from(phase) + 1
            );
            assert!(cx.hide_window(key(0)));
            assert!(cx.window_handle(key(0)).is_none());
            let commands: &[WindowCommand] = match phase {
                0 => &[
                    WindowCommand::SetMaximized(true),
                    WindowCommand::ToggleMaximized,
                    WindowCommand::ToggleFullscreen,
                    WindowCommand::Show,
                ],
                1 => &[
                    WindowCommand::SetFullscreen(false),
                    WindowCommand::ToggleMaximized,
                    WindowCommand::Show,
                ],
                2 => &[WindowCommand::Close],
                _ => unreachable!(),
            };
            let mut queue = self.probe.queue.borrow_mut();
            for command in commands {
                queue.push(EffectPayload::window(command.clone()));
            }
            self.probe.done.set(phase + 1);
            self.wake.as_ref().unwrap()();
        }
    }
    let probe = Probe::default();
    let services = plico_shell::DesktopServices::interactive().context_menus();
    let outcome = services.run_windows(
        vec![(
            Box::new(probe.clone()),
            WindowOptions::new()
                .title("released window controls")
                .activate_on_show(false),
        )],
        EventLoopOptions {
            extensions: vec![Box::new(ReleasedWindowProbe {
                probe: probe.clone(),
                wake: None,
            })],
            ..Default::default()
        },
    );
    outcome.unwrap();
    assert_eq!(probe.done.get(), 3);
}

#[cfg(target_os = "linux")]
#[test]
#[ignore = "requires isolated Fakeland"]
fn ungrabbed_menu_closes_after_keyboard_focus_leaves() {
    struct FocusSwitch {
        probe: Probe,
        phase: u8,
    }
    fn focus(title: &str) {
        fakeland(&["window", "focus", "--window", title]);
    }
    impl ShellExtension for FocusSwitch {
        fn requires_semantics(&self) -> bool {
            true
        }

        fn initialize(&mut self, _: WakeCallback) -> Result<(), String> {
            assert!(
                std::process::Command::new("fakeland")
                    .args(["ctl", "set-output", "--mode", "1920x720@120"])
                    .status()
                    .unwrap()
                    .success()
            );
            Ok(())
        }

        fn poll(&mut self, context: &mut ExtensionContext<'_>) {
            match self.phase {
                0 if context
                    .window_metrics(key(1))
                    .is_some_and(|m| m.physical_width > 0)
                    && context
                        .window_metrics(key(0))
                        .is_some_and(|m| m.physical_width > 0) =>
                {
                    assert!(
                        std::process::Command::new("fakeland")
                            .args([
                                "ctl",
                                "wait",
                                "window",
                                "title:^other window$",
                                "--timeout",
                                "3s"
                            ])
                            .status()
                            .unwrap()
                            .success()
                    );
                    focus("title:^menu owner$");
                }
                1 if context.window_metrics(key(0)).is_some_and(|m| m.focused) => {
                    let items = (1..=24)
                        .map(|row| plico_shell::ContextMenuItem::Item {
                            id: row.to_string(),
                            label: format!("Command {row}"),
                            enabled: true,
                            checked: false,
                        })
                        .collect();
                    self.probe
                        .open_menu_at(items, Some(plico_shell::MenuPosition { x: i32::MAX, y: 0 }));
                }
                2 if context
                    .window_metrics(key(2))
                    .is_some_and(|m| m.physical_width > 0) =>
                {
                    let height = context.window_metrics(key(2)).unwrap().logical_height;
                    assert!(
                        height < 16 * 32 + 4,
                        "compositor did not constrain the menu: {height}"
                    );
                    let first_visible = |context: &mut ExtensionContext<'_>| {
                        let snapshot = context.semantic_snapshot(key(2)).unwrap();
                        let first = snapshot
                            .nodes
                            .iter()
                            .find(|node| node.label.as_deref() == Some("Command 1"))
                            .unwrap();
                        first.bounds[3] > first.bounds[1]
                    };
                    assert!(first_visible(context));
                    for still_visible in [true, false] {
                        assert!(context.dispatch_event(
                            key(2),
                            plico_renderer::UiEvent::Wheel(plico_renderer::WheelEvent {
                                position: plico_renderer::Point { x: 20., y: 20. },
                                delta_x: 0.,
                                delta_y: plico_renderer::WHEEL_LINE_DELTA / 2.,
                                delta_mode: plico_renderer::WheelDeltaMode::Line,
                                phase: plico_renderer::GesturePhase::Changed,
                                modifiers: Default::default(),
                            })
                        ));
                        assert_eq!(first_visible(context), still_visible);
                    }
                    assert!(context.dispatch_event(
                        key(2),
                        plico_renderer::UiEvent::Key(plico_renderer::KeyEvent::logical(
                            plico_renderer::KeyPhase::Down,
                            "End",
                            Default::default()
                        ))
                    ));
                }
                3 if let Some(snapshot) = context.semantic_snapshot(key(2))
                    && let Some(last) = snapshot
                        .nodes
                        .iter()
                        .find(|node| node.label.as_deref() == Some("Command 24"))
                    && snapshot.focus == Some(last.id) =>
                {
                    assert!(last.bounds[3] > last.bounds[1]);
                    assert!(
                        last.bounds[3]
                            <= context.window_metrics(key(2)).unwrap().logical_height as f32
                    );
                    focus("title:^other window$");
                }
                4 if self.probe.dismissed.get() => {
                    assert!(context.window_handle(key(2)).is_none());
                    context.exit();
                }
                _ => return,
            }
            self.phase += 1;
        }
    }
    let probe = Probe::default();
    let services = plico_shell::DesktopServices::interactive().context_menus();
    let outcome = services.run_windows(
        vec![
            (
                Box::new(probe.clone()),
                WindowOptions::new()
                    .title("menu owner")
                    .activate_on_show(false),
            ),
            (
                Box::new(Probe::default()),
                WindowOptions::new()
                    .title("other window")
                    .activate_on_show(false),
            ),
        ],
        EventLoopOptions {
            extensions: vec![Box::new(FocusSwitch {
                probe: probe.clone(),
                phase: 0,
            })],
            ..Default::default()
        },
    );
    outcome.unwrap();
    assert!(probe.dismissed.get());
}

#[cfg(target_os = "linux")]
#[test]
#[ignore = "requires isolated Fakeland"]
fn floating_overlay_stacks_above_and_passes_pointer_input() {
    check_passthrough_window(true);
}

#[cfg(target_os = "linux")]
#[test]
#[ignore = "requires isolated Fakeland"]
fn ordinary_wayland_window_passes_pointer_input() {
    check_passthrough_window(false);
}

#[cfg(target_os = "linux")]
fn check_passthrough_window(layer: bool) {
    const UNDERLAY: &str = "title:^overlay underlay$";
    const PASSTHROUGH: &str = "title:^passthrough$";

    struct SurfaceProbe {
        color: peniko::Color,
        pressed: Rc<Cell<bool>>,
        probe: Probe,
    }
    impl FrameSource for SurfaceProbe {
        fn base_color(&self) -> peniko::Color {
            self.color
        }
        fn take_effect(&mut self) -> Option<EffectRequest> {
            self.probe.queue.borrow_mut().pop()
        }
        fn handle_event(
            &mut self,
            event: plico_renderer::UiEvent,
        ) -> plico_renderer::EventResponse {
            if let plico_renderer::UiEvent::Pointer(event) = event
                && event.phase == plico_renderer::PointerPhase::Down
            {
                self.pressed.set(true);
            }
            Default::default()
        }
    }

    struct OverlayTest {
        probe: Probe,
        underlay_pressed: Rc<Cell<bool>>,
        overlay_pressed: Rc<Cell<bool>>,
        layer: bool,
        phase: u8,
        wake: Option<WakeCallback>,
    }
    impl OverlayTest {
        fn check_position(x: i32, y: i32, above: bool, click: bool) {
            let directory = tempfile::tempdir().unwrap();
            let capture = directory.path().join("overlay.png");
            let region = format!("{x},{y},4,4");
            let commands = [
                vec!["ctl", "wait", "settled"],
                vec![
                    "ctl",
                    "shot",
                    "--output",
                    "1",
                    "--region",
                    &region,
                    capture.to_str().unwrap(),
                ],
            ];
            for args in commands {
                assert!(
                    std::process::Command::new("fakeland")
                        .args(args)
                        .status()
                        .unwrap()
                        .success()
                );
            }
            let image = image::open(capture).unwrap().to_rgba8();
            let [red, green, blue, _] = image.get_pixel(1, 1).0;
            let visible = if above {
                red > 200 && green < 60 && blue < 60
            } else {
                red < 60 && green < 60 && blue > 200
            };
            assert!(visible, "layer order at ({x}, {y}): {red}, {green}, {blue}");
            if click {
                assert!(
                    std::process::Command::new("fakeland")
                        .args([
                            "ctl",
                            "click",
                            "--output",
                            "1",
                            &x.to_string(),
                            &y.to_string()
                        ])
                        .status()
                        .unwrap()
                        .success()
                );
            }
        }
    }
    impl ShellExtension for OverlayTest {
        fn initialize(&mut self, wake: WakeCallback) -> Result<(), String> {
            self.wake = Some(wake);
            Ok(())
        }

        fn poll(&mut self, context: &mut ExtensionContext<'_>) {
            let Some(metrics) = context.window_metrics(key(1)) else {
                return;
            };
            if metrics.physical_width == 0
                || !context
                    .window_metrics(key(0))
                    .is_some_and(|m| m.physical_width > 0)
            {
                return;
            }
            if !self.layer {
                match self.phase {
                    0 => {
                        // A configured window may still be waiting to submit its first buffer.
                        if ![UNDERLAY, PASSTHROUGH].into_iter().all(|window| {
                            std::process::Command::new("fakeland")
                                .args(["ctl", "wait", "window", "--timeout", "50ms", window])
                                .stdout(std::process::Stdio::null())
                                .stderr(std::process::Stdio::null())
                                .status()
                                .unwrap()
                                .success()
                        }) {
                            self.wake.as_ref().unwrap()();
                            return;
                        }
                        fakeland(&["window", "float", "440,220,560,380", "--window", UNDERLAY]);
                        fakeland(&["window", "float", "470,250,140,92", "--window", PASSTHROUGH]);
                        fakeland(&["window", "focus", "--window", PASSTHROUGH]);
                        Self::check_position(500, 275, true, true);
                        self.phase += 1;
                        self.wake.as_ref().unwrap()();
                    }
                    _ if self.underlay_pressed.get() => {
                        assert!(!self.overlay_pressed.get());
                        context.exit();
                    }
                    _ => {}
                }
                return;
            }
            assert!(!metrics.focused);
            match self.phase {
                0 => {
                    assert_eq!((metrics.logical_width, metrics.logical_height), (100, 80));
                    assert!(context.resize_window(key(1), 140, 92));
                }
                1 if (metrics.logical_width, metrics.logical_height) == (140, 92) => {
                    assert!(context.hide_window(key(1)));
                    assert!(context.show_window(key(1)));
                    assert_eq!(
                        context
                            .window_lifecycle(key(1))
                            .unwrap()
                            .surface_generation(),
                        2
                    );
                }
                2 => {
                    assert_eq!((metrics.logical_width, metrics.logical_height), (140, 92));
                    Self::check_position(500, 275, true, true);
                }
                3 if self.underlay_pressed.get() => {
                    assert!(!self.overlay_pressed.get());
                    self.probe.secondary_command(WindowCommand::SetWindowLevel(
                        plico_renderer::platform::WindowLevel::AlwaysOnBottom,
                    ));
                }
                4 => {
                    Self::check_position(500, 275, false, false);
                    assert!(context.hide_window(key(1)));
                    assert!(context.show_window(key(1)));
                }
                5 => {
                    Self::check_position(500, 275, false, false);
                    self.probe.secondary_command(WindowCommand::SetWindowLevel(
                        plico_renderer::platform::WindowLevel::AlwaysOnTop,
                    ));
                }
                6 => {
                    Self::check_position(500, 275, true, false);
                    assert!(!context.place_window_top_right(key(0), 24));
                    assert!(context.place_window_top_right(key(1), 24));
                }
                7 => {
                    Self::check_position(970, 55, true, false);
                    context.exit();
                }
                _ => return,
            }
            self.phase += 1;
            self.wake.as_ref().unwrap()();
        }
    }
    let underlay_pressed = Rc::new(Cell::new(false));
    let overlay_pressed = Rc::new(Cell::new(false));
    let probe = Probe::default();
    let options = if layer {
        WindowOptions::floating_overlay()
            .app_id("dev.plico.OverlayProbe")
            .initial_inner_size(100, 80)
            .initial_position(470, 250)
    } else {
        WindowOptions::new()
            .title("passthrough")
            .initial_inner_size(140, 92)
            .activate_on_show(false)
            .decorations(true)
            .input_mode(plico_renderer::WindowInputMode::Passthrough)
    };
    let services = plico_shell::DesktopServices::interactive().context_menus();
    let outcome = services.run_windows(
        vec![
            (
                Box::new(SurfaceProbe {
                    color: peniko::Color::from_rgb8(20, 40, 230),
                    pressed: underlay_pressed.clone(),
                    probe: probe.clone(),
                }),
                WindowOptions::new()
                    .title("overlay underlay")
                    .activate_on_show(false),
            ),
            (
                Box::new(SurfaceProbe {
                    color: peniko::Color::from_rgb8(230, 20, 30),
                    pressed: overlay_pressed.clone(),
                    probe: probe.clone(),
                }),
                options,
            ),
        ],
        EventLoopOptions {
            extensions: vec![Box::new(OverlayTest {
                probe,
                underlay_pressed: underlay_pressed.clone(),
                overlay_pressed,
                layer,
                phase: 0,
                wake: None,
            })],
            ..Default::default()
        },
    );
    outcome.unwrap();
    assert!(underlay_pressed.get());
}
