//! Press Ctrl/Cmd+Shift+K to toggle the window, Ctrl/Cmd+Shift+L to log its state.
//! On Wayland install plico-hotkeys.desktop first (see docs/global-hotkeys.md).
#[cfg(desktop_target)]
fn main() -> Result<(), Box<dyn std::error::Error>> {
    use peniko::Color;
    use plico_renderer::{FrameSource, WindowOptions};
    use plico_shell::{
        ExtensionContext,
        hotkeys::{GlobalHotkeyBinding, GlobalHotkeyExtension, HotkeyEvent},
        initial_window_resource_key, run_windows,
    };
    struct Background;
    impl FrameSource for Background {
        fn base_color(&self) -> Color {
            Color::from_rgb8(32, 36, 44)
        }
    }
    let window = initial_window_resource_key(0);
    enum Action {
        Toggle,
        LogState,
    }
    let mut hidden = false;
    let extension = GlobalHotkeyExtension::new(
        vec![
            GlobalHotkeyBinding {
                id: "toggle-window".into(),
                accelerator: "CmdOrCtrl+Shift+K".into(),
                description: "Show or hide the Plico hotkey demo".into(),
                action: Action::Toggle,
            },
            GlobalHotkeyBinding {
                id: "log-state".into(),
                accelerator: "CmdOrCtrl+Shift+L".into(),
                description: "Log the Plico window state".into(),
                action: Action::LogState,
            },
        ],
        move |event: &HotkeyEvent, action: &Action, context: &mut ExtensionContext<'_>| match event
        {
            HotkeyEvent::Pressed { .. } if matches!(action, Action::LogState) => {
                println!("window state: hidden={hidden}");
            }
            HotkeyEvent::Pressed {
                activation_token, ..
            } => {
                let changed = if hidden {
                    context.show_window_with_token(window, activation_token.as_deref())
                } else {
                    context.hide_window(window)
                };
                if changed {
                    hidden = !hidden;
                }
                println!("global activation: hidden={hidden}");
            }
            HotkeyEvent::Failed { message, .. } => eprintln!("global hotkey failed: {message}"),
            HotkeyEvent::Registered { trigger, .. } => println!("registered: {trigger}"),
            _ => {}
        },
    );
    println!(
        "Press Ctrl/Cmd+Shift+K to toggle this window or Ctrl/Cmd+Shift+L to log its state. Close it to exit."
    );
    run_windows(
        vec![(
            Box::new(Background),
            WindowOptions::new()
                .app_id("plico-hotkeys")
                .title("Plico global hotkey — Ctrl/Cmd+Shift+K")
                .initial_inner_size(560, 240),
        )],
        plico_shell::EventLoopOptions::default().with_extension(extension),
    )?;
    Ok(())
}
#[cfg(not(desktop_target))]
fn main() {
    eprintln!("System global shortcuts are unavailable on this target");
}
