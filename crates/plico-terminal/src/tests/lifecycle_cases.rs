use super::*;

#[test]
fn resizing_updates_rio_grid() {
    let mut widget = TerminalWidget::headless(80, 24);
    widget.resize(DEFAULT_CELL_WIDTH * 40.0, DEFAULT_LINE_HEIGHT * 10.0, 1.0);
    let terminal = widget.terminal.lock();
    assert_eq!((terminal.columns(), terminal.screen_lines()), (40, 10));
}

#[test]
fn lazy_terminal_configures_process_before_launch() {
    let mut widget = TerminalWidget::lazy_default_shell();
    assert!(!widget.launch_started);
    assert!(widget.pty_send.is_none());

    assert!(widget.configure_launch(
        Some("ssh".into()),
        vec!["-t".into(), "example.com".into()],
        Some("/tmp/project".into()),
    ));

    assert_eq!(
        widget.launch,
        Some(LaunchConfig {
            command: "ssh".into(),
            args: vec!["-t".into(), "example.com".into()],
            cwd: Some("/tmp/project".into()),
            login_shell: false,
        })
    );
    assert!(!widget.launch_started);
    assert!(widget.spawn_error.is_none());
}

#[test]
fn pty_spawn_injects_terminal_capabilities_without_mutating_parent_environment() {
    let launch = LaunchConfig::default_shell();
    let (command, args) = pty_spawn_parts(&launch);

    #[cfg(not(windows))]
    {
        assert_eq!(command, "/usr/bin/env");
        assert!(args.iter().any(|arg| arg == "TERM=xterm-256color"));
        assert!(args.iter().any(|arg| arg == "COLORTERM=truecolor"));
        assert!(args.iter().any(|arg| arg == "TERM_PROGRAM=plico"));
        assert!(
            args.iter()
                .any(|arg| arg == concat!("TERM_PROGRAM_VERSION=", env!("CARGO_PKG_VERSION")))
        );
        assert!(args.iter().any(|arg| arg == &launch.command));
        #[cfg(target_os = "macos")]
        assert_eq!(args.last().map(String::as_str), Some("-l"));
    }
    #[cfg(windows)]
    {
        assert_eq!(command, quote_windows_command_arg(&launch.command));
        assert_eq!(
            args,
            launch
                .args
                .iter()
                .map(|arg| quote_windows_command_arg(arg))
                .collect::<Vec<_>>()
        );
    }
}

#[test]
fn windows_command_line_quoting_preserves_argument_boundaries() {
    assert_eq!(quote_windows_command_arg("plain"), "plain");
    assert_eq!(quote_windows_command_arg(""), r#""""#);
    assert_eq!(
        quote_windows_command_arg(r"C:\Program Files\tool.exe"),
        r#""C:\Program Files\tool.exe""#
    );
    assert_eq!(
        quote_windows_command_arg(r#"say "hello""#),
        r#""say \"hello\"""#
    );
    assert_eq!(
        quote_windows_command_arg("trailing slash \\"),
        "\"trailing slash \\\\\""
    );
}

#[cfg(unix)]
#[track_caller]
fn assert_reaped(pid: libc::pid_t) {
    let mut status = 0;
    assert_eq!(
        unsafe { libc::waitpid(pid, &mut status, libc::WNOHANG) },
        -1
    );
    assert_eq!(
        std::io::Error::last_os_error().raw_os_error(),
        Some(libc::ECHILD)
    );
}

#[cfg(unix)]
#[test]
fn child_reaper_waits_for_and_collects_exited_processes() {
    let child = std::process::Command::new("/bin/sh")
        .args(["-c", "exit 0"])
        .spawn()
        .unwrap();
    let pid = child.id() as libc::pid_t;
    // Dropping std::process::Child does not wait; ownership is handed to
    // the same reaper used after Rio drops a terminal PTY.
    drop(child);

    spawn_child_reaper(pid).unwrap().join().unwrap().unwrap();
    assert_reaped(pid);
}

#[cfg(unix)]
#[test]
fn child_reaper_escalates_for_terminal_jobs_that_ignore_hangup() {
    use std::{io::BufRead, os::unix::process::CommandExt};

    let mut command = std::process::Command::new("/bin/sh");
    command
        .args(["-c", "trap '' HUP; echo ready; exec sleep 30"])
        .stdout(std::process::Stdio::piped());
    unsafe {
        command.pre_exec(|| {
            if libc::setsid() == -1 {
                Err(std::io::Error::last_os_error())
            } else {
                Ok(())
            }
        });
    }
    let mut child = command.spawn().unwrap();
    let pid = child.id() as libc::pid_t;
    let mut ready = String::new();
    std::io::BufReader::new(child.stdout.take().unwrap())
        .read_line(&mut ready)
        .unwrap();
    assert_eq!(ready, "ready\n");
    drop(child);

    let started = Instant::now();
    spawn_child_reaper(pid).unwrap().join().unwrap().unwrap();
    assert!(started.elapsed() >= Duration::from_millis(400));
    assert!(started.elapsed() < Duration::from_secs(3));
    assert_reaped(pid);
}

#[cfg(unix)]
#[test]
fn unmount_shuts_down_and_reaps_the_terminal_process() {
    let mut widget =
        TerminalWidget::spawn("/bin/sh", vec!["-c".into(), "exec sleep 30".into()], None);
    let pid = widget.child_pid.expect("spawned terminal child");
    assert!(!widget.configure_launch(None, Vec::new(), None));
    assert_eq!(widget.child_pid, Some(pid));

    widget.set_keep_alive_on_unmount(true);
    widget.unmount();
    assert_eq!(widget.child_pid, Some(pid));
    assert!(widget.pty_send.is_some());
    widget.set_keep_alive_on_unmount(false);
    widget.unmount();

    assert!(widget.pty_send.is_none());
    assert!(widget.child_pid.is_none());
    let deadline = Instant::now() + Duration::from_secs(3);
    loop {
        let result = unsafe { libc::kill(pid, 0) };
        if result == -1 && std::io::Error::last_os_error().raw_os_error() == Some(libc::ESRCH) {
            break;
        }
        assert!(
            Instant::now() < deadline,
            "terminal child {pid} was not reaped"
        );
        std::thread::sleep(Duration::from_millis(10));
    }
}

#[test]
fn clearing_unlaunched_process_options_restores_launch_defaults() {
    let mut widget = TerminalWidget::lazy_default_shell();
    assert!(widget.configure_launch(
        Some("ssh".into()),
        vec!["example.com".into()],
        Some("/tmp/project".into()),
    ));
    assert!(widget.configure_launch(None, Vec::new(), None));

    assert_eq!(widget.launch, Some(LaunchConfig::default_shell()));
    assert!(!widget.launch_started);
    assert!(widget.spawn_error.is_none());
}

#[test]
fn failed_terminal_spawn_can_be_reconfigured_without_retrying_each_frame() {
    let mut widget = TerminalWidget::lazy_default_shell();
    assert!(widget.configure_launch(
        Some("/plico/definitely/missing-terminal-command".into()),
        Vec::new(),
        None,
    ));
    widget.ensure_launched();

    assert!(widget.launch_started);
    assert!(widget.spawn_error.is_some());
    widget.ensure_launched();
    assert!(widget.launch_started, "a failed launch remains attempted");

    assert!(widget.configure_launch(Some("/bin/sh".into()), Vec::new(), None));
    assert!(!widget.launch_started);
    assert!(widget.spawn_error.is_none());
    assert_eq!(widget.launch.as_ref().unwrap().command, "/bin/sh");
}

#[test]
fn missing_working_directory_reports_the_path_before_spawning_env() {
    let missing =
        std::env::temp_dir().join(format!("plico-terminal-missing-cwd-{}", std::process::id()));
    let mut widget = TerminalWidget::lazy_default_shell();
    assert!(widget.configure_launch(None, Vec::new(), Some(missing.display().to_string())));
    widget.ensure_launched();

    let error = widget.spawn_error.as_deref().expect("spawn error");
    assert!(error.contains("terminal working directory"), "{error}");
    assert!(error.contains(&missing.display().to_string()), "{error}");
    assert!(!error.contains("/usr/bin/env"), "{error}");
}

#[test]
fn terminal_reports_physical_text_area_and_cell_dimensions() {
    let mut widget = TerminalWidget::headless(40, 10);
    widget.resize(340.0, 180.0, 2.0);

    // 340 logical pixels still fit 40 columns, but the pixel width must
    // update independently from the grid and be reported in device pixels.
    assert_eq!((widget.size.columns, widget.size.rows), (40, 10));
    widget.feed(b"\x1b[14t\x1b[16t");
    assert!(widget.poll_async());

    assert_eq!(widget.take_input(), b"\x1b[4;360;680t\x1b[6;36;17t");
}

#[test]
fn terminal_size_saturates_pty_fields_without_losing_rio_dimensions() {
    let size = TerminalSize::from_viewport(
        40_000.0,
        20_000.0,
        DEFAULT_CELL_WIDTH,
        DEFAULT_LINE_HEIGHT,
        4.0,
    );

    assert_eq!((size.pixel_width, size.pixel_height), (160_000, 80_000));
    assert_eq!(
        (size.winsize().width, size.winsize().height),
        (u16::MAX, u16::MAX)
    );
}

#[test]
fn parser_damage_wakes_the_host_once_and_is_drained() {
    let mut widget = TerminalWidget::headless(20, 4);
    let wakes = Arc::new(std::sync::atomic::AtomicUsize::new(0));
    let wake_count = wakes.clone();
    widget.set_wake_callback(Arc::new(move || {
        wake_count.fetch_add(1, Ordering::Relaxed);
    }));

    widget.feed(b"output");
    assert_eq!(wakes.load(Ordering::Relaxed), 1);
    assert!(widget.poll_async());
    assert!(!widget.poll_async());
}

#[test]
fn paint_consumes_damage_and_reuses_visible_row_storage() {
    let mut widget = terminal_with(b"first");
    assert!(widget.terminal.lock().peek_damage_event().is_some());
    let mut tcx = TextContext::new();

    widget.paint_grid(20, 4, &mut tcx);

    assert!(widget.terminal.lock().peek_damage_event().is_none());
    let outer_capacity = widget.visible_rows.capacity();
    let buffers = |widget: &TerminalWidget| {
        widget
            .visible_rows
            .iter()
            .map(|row| row.inner.as_ptr())
            .collect::<Vec<_>>()
    };
    let row_buffers = buffers(&widget);

    widget.feed(b" second");
    widget.paint_grid(20, 4, &mut tcx);

    assert_eq!(widget.visible_rows.capacity(), outer_capacity);
    assert_eq!(buffers(&widget), row_buffers);
    assert!(widget.visible_line(0).starts_with("first second"));
    assert!(widget.terminal.lock().peek_damage_event().is_none());
}

#[test]
fn kitty_graphic_updates_flow_from_vt_parser_into_renderer_cache() {
    let mut widget = terminal_with(b"\x1b_Ga=T,f=32,s=1,v=1,i=42,p=9;/wAA/w==\x1b\\");

    assert!(widget.poll_async());
    assert!(widget.graphics.contains(rio_graphics::kitty_image_key(42)));
    let terminal = widget.terminal.lock();
    assert!(terminal.graphics.kitty_placements.contains_key(&(42, 9)));
}

fn title_change(title: Option<&str>, subtitle: Option<&str>) -> TerminalEvent {
    TerminalEvent::TitleChange {
        title: title.map(str::to_owned),
        subtitle: subtitle.map(str::to_owned),
    }
}

#[track_caller]
fn assert_window_command(widget: &mut TerminalWidget, expected: WindowCommand) {
    assert_eq!(
        widget.take_effect().map(|request| request.payload),
        Some(EffectPayload::window(expected))
    );
}

#[test]
fn osc_titles_are_node_scoped_while_clipboard_store_remains_a_host_action() {
    let mut widget = terminal_with(b"\x1b]0;project shell\x07\x1b]52;c;aGVsbG8=\x07");

    assert!(widget.poll_async());
    assert_eq!(
        widget.take_effect().map(|request| request.payload),
        Some(EffectPayload::ClipboardWrite {
            text: "hello".into()
        })
    );
    assert_eq!(widget.take_effect(), None);
    let title = widget.take_event().expect("title node event");
    assert_eq!(title, title_change(Some("project shell"), None));

    let mut synced = TerminalWidget::headless(20, 4);
    synced.set_sync_window_title(true);
    synced.feed(b"\x1b]0;synced shell\x07");
    synced.poll_async();
    assert_window_command(&mut synced, WindowCommand::SetTitle("synced shell".into()));
    synced.set_sync_window_title(false);
    assert!(!synced.sync_window_title);
    assert_window_command(&mut synced, WindowCommand::RestoreTitle);
    synced.set_sync_window_title(true);
    synced.unmount();
    assert_window_command(&mut synced, WindowCommand::RestoreTitle);
}

#[cfg(unix)]
#[test]
fn pty_output_routes_osc_titles_through_the_widget_listener() {
    let mut widget = TerminalWidget::spawn(
        "/bin/sh",
        vec![
            "-c".into(),
            "printf '\\033]0;pty-title\\007'; sleep 1".into(),
        ],
        None,
    );
    let deadline = Instant::now() + Duration::from_secs(2);
    let event = loop {
        widget.poll_async();
        if let Some(event) = widget.take_event() {
            break event;
        }
        assert!(
            Instant::now() < deadline,
            "PTY output did not produce a terminal title event"
        );
        std::thread::sleep(Duration::from_millis(5));
    };
    assert_eq!(event, title_change(Some("pty-title"), None));
}

#[test]
fn terminal_subtitle_and_title_reset_remain_scoped_to_the_widget_node() {
    let mut widget = TerminalWidget::headless(20, 4);
    widget.listener.send_event(
        RioEvent::TitleWithSubtitle("editor".into(), "README.md".into()),
        WindowId::from(0),
    );
    widget
        .listener
        .send_event(RioEvent::ResetTitle, WindowId::from(0));

    widget.poll_async();
    assert_eq!(widget.take_effect(), None);
    let titled = widget.take_event().expect("title event");
    assert_eq!(titled, title_change(Some("editor"), Some("README.md")));
    let reset = widget.take_event().expect("reset event");
    assert_eq!(reset, title_change(None, None));
}

#[test]
fn osc_current_directory_is_scoped_and_deduplicated() {
    let mut widget = terminal_with(b"\x1b]7;file://localhost/tmp/project%20dir\x07");
    widget.poll_async();

    let cwd = widget.take_event().expect("cwd event");
    assert_eq!(
        cwd,
        TerminalEvent::CurrentDirectoryChange {
            path: "/tmp/project dir".into()
        }
    );

    widget.feed(b"\x1b]7;file://localhost/tmp/project%20dir\x07");
    widget.poll_async();
    assert_eq!(widget.take_event(), None);

    widget.feed(b"\x1b]7;file://localhost/tmp/next\x07");
    widget.poll_async();
    let next = widget.take_event().expect("changed cwd event");
    assert_eq!(
        next,
        TerminalEvent::CurrentDirectoryChange {
            path: "/tmp/next".into()
        }
    );
}

#[test]
fn terminal_lifecycle_reports_are_exposed_as_node_events() {
    let mut widget = TerminalWidget::headless(20, 4);
    for event in [
        RioEvent::ProgressReport(rio_vt::event::ProgressReport {
            state: ProgressState::Set,
            progress: Some(42),
        }),
        RioEvent::DesktopNotification {
            title: "Build \"done\"".into(),
            body: "All tests passed".into(),
        },
        RioEvent::CloseTerminal(0),
        RioEvent::Exit,
        RioEvent::Quit,
    ] {
        widget.listener.send_event(event, WindowId::from(0));
    }

    widget.poll_async();
    let progress = widget.take_event().expect("progress event");
    assert_eq!(
        progress,
        TerminalEvent::Progress {
            state: TerminalProgressState::Set,
            progress: Some(42)
        }
    );
    let notification = widget.take_event().expect("notification event");
    assert_eq!(
        notification,
        TerminalEvent::Notification {
            title: "Build \"done\"".into(),
            body: "All tests passed".into()
        }
    );
    assert_eq!(widget.take_event(), Some(TerminalEvent::Exit));
    assert_eq!(widget.take_event(), None);
    assert!(widget.exit_reported);
    assert!(widget.next_cursor_blink.is_none());
}

#[test]
fn exited_terminal_is_read_only_but_remains_selectable_and_copyable() {
    let mut widget = terminal_with(b"abcdef\x1b[?1000h\x1b[?1006h\x1b[?1004h");
    widget.report_exit_once();
    let cell = f64::from(DEFAULT_CELL_WIDTH);

    // Stale application mouse mode must not prevent local selection once
    // there is no process left to receive mouse reports.
    widget.handle_event(&pointer(PointerPhase::Down, cell * 0.25, 1.0, 1));
    widget.handle_event(&pointer(PointerPhase::Move, cell * 5.75, 1.0, 1));
    widget.handle_event(&pointer(PointerPhase::Up, cell * 5.75, 1.0, 0));
    assert_eq!(widget.selected_text().as_deref(), Some("abcdef"));
    assert!(widget.take_input().is_empty());

    let modifiers = clipboard_modifiers();
    let shortcut = |name: &str| letter_key(name, name, modifiers);
    assert_eq!(
        widget.handle_event(&shortcut("c")).clipboard_request(),
        Some(&ClipboardRequest::Write("abcdef".into()))
    );
    assert_eq!(
        widget.handle_event(&shortcut("v")).clipboard_request(),
        None
    );

    widget.handle_event(&UiEvent::TextInput("x".into()));
    widget.handle_event(&UiEvent::Paste("paste".into()));
    widget.handle_event(&key("Enter", Modifiers::empty()));
    widget.focus_changed(true);

    assert_eq!(widget.selected_text().as_deref(), Some("abcdef"));
    assert!(widget.take_input().is_empty());
    assert!(widget.next_cursor_blink.is_none());
}

#[test]
fn osc_clipboard_read_requires_opt_in_and_formats_the_reply() {
    let mut denied = TerminalWidget::headless(20, 4);
    denied.feed(b"\x1b]52;c;?\x07");
    assert!(denied.poll_async());
    assert_eq!(denied.take_effect(), None);
    assert_eq!(denied.take_input(), b"\x1b]52;c;\x07");

    let mut allowed = TerminalWidget::headless(20, 4);
    allowed.set_allow_clipboard_read(true);
    allowed.feed(b"\x1b]52;c;?\x07");
    assert!(allowed.poll_async());
    let request = allowed.take_effect().expect("clipboard read request");
    assert_eq!(request.payload, EffectPayload::ClipboardRead);
    allowed.complete_effect(request.reply(EffectResult::ClipboardText(Some("hello".into()))));
    assert_eq!(allowed.take_input(), b"\x1b]52;c;aGVsbG8=\x07");

    allowed.set_allow_clipboard_read(false);
    assert!(!allowed.allow_clipboard_read);
}

#[test]
fn color_queries_use_the_rendered_palette() {
    let mut widget = TerminalWidget::headless(20, 4);
    widget.feed(
        b"\x1b]4;1;#010203\x07\x1b]4;1;?\x07\x1b]4;2;?\x07\
          \x1b]10;?\x07\x1b]11;?\x07\x1b]12;?\x07",
    );

    assert!(widget.poll_async());
    assert_eq!(
        widget.take_input(),
        b"\x1b]4;1;rgb:0101/0202/0303\x07\
          \x1b]4;2;rgb:2222/c5c5/5e5e\x07\
          \x1b]10;rgb:e2e2/e8e8/f0f0\x07\
          \x1b]11;rgb:0f0f/1717/2a2a\x07\
          \x1b]12;rgb:e2e2/e8e8/f0f0\x07"
    );
    let colors = widget.terminal.lock().colors;
    assert_eq!(
        terminal_indexed_color(1, &colors),
        Color::from_rgb8(1, 2, 3)
    );
}

#[test]
fn host_theme_defaults_are_opt_in_and_osc_overrides_them() {
    let mut widget = TerminalWidget::headless(20, 4);
    let paint = Paint {
        text_color: Color::from_rgb8(0x11, 0x22, 0x33),
        background: Some(Color::from_rgb8(0x44, 0x55, 0x66)),
        ..Paint::default()
    };

    widget.style_changed(&WidgetStyle::from(&paint));
    assert_eq!(
        widget.theme_foreground,
        color::terminal_named_color(NamedColor::Foreground, true)
    );
    widget.set_inherit_theme(true);
    widget.style_changed(&WidgetStyle::from(&paint));
    assert_eq!(
        widget.theme_foreground,
        TerminalColor::rgb(0x11, 0x22, 0x33)
    );
    assert_eq!(
        widget.theme_background,
        TerminalColor::rgb(0x44, 0x55, 0x66)
    );

    widget.set_inherit_theme(false);
    assert_eq!(
        widget.theme_foreground,
        color::terminal_named_color(NamedColor::Foreground, true)
    );
    assert_eq!(
        widget.theme_background,
        color::terminal_named_color(NamedColor::Background, false)
    );
    widget.set_inherit_theme(true);
    widget.style_changed(&WidgetStyle::from(&paint));

    widget.feed(b"\x1b]10;#010203\x07\x1b]10;?\x07\x1b]11;?\x07");
    assert!(widget.poll_async());
    assert_eq!(
        widget.take_input(),
        b"\x1b]10;rgb:0101/0202/0303\x07\x1b]11;rgb:4444/5555/6666\x07"
    );
    let colors = widget.terminal.lock().colors;
    assert_eq!(
        terminal_ansi_color(
            AnsiColor::Named(NamedColor::Foreground),
            true,
            &colors,
            widget.theme_foreground,
            widget.theme_background,
        ),
        Color::from_rgb8(1, 2, 3)
    );
    widget.set_inherit_theme(false);
    assert!(!widget.inherit_theme);
    assert_eq!(
        widget.theme_foreground,
        color::terminal_named_color(NamedColor::Foreground, true)
    );
}

#[test]
fn cursor_blink_mode_and_bell_reach_the_frontend() {
    let mut widget = TerminalWidget::headless(20, 4);
    widget.focus_changed(true);
    assert!(
        widget.next_cursor_blink.is_none(),
        "default cursor is steady"
    );

    widget.feed(b"\x1b[1 q");
    assert!(widget.poll_async());
    assert!(widget.terminal.lock().blinking_cursor);
    assert!(widget.next_cursor_blink.is_some());

    widget.feed(b"\x1b[2 q\x07");
    assert!(widget.poll_async());
    assert!(!widget.terminal.lock().blinking_cursor);
    assert!(widget.next_cursor_blink.is_none());
    assert_window_command(&mut widget, WindowCommand::RequestAttention);
    assert_eq!(widget.take_event(), Some(TerminalEvent::Bell));
}

#[test]
fn cursor_blink_override_can_keep_live_terminals_stable() {
    let mut widget = TerminalWidget::headless(20, 4);
    widget.focus_changed(true);
    widget.feed(b"\x1b[1 q");
    assert!(widget.poll_async());
    assert!(widget.next_cursor_blink.is_some());

    widget.set_cursor_blink(Some(false));
    assert!(widget.cursor_on);
    assert!(widget.next_cursor_blink.is_none());

    widget.set_cursor_blink(None);
    assert!(widget.next_cursor_blink.is_some());
}

#[test]
fn cursor_blink_frames_retain_terminal_background_and_text() {
    use plico_renderer::PaintCommand as RenderCommand;

    let mut widget = terminal_with(b"steady text\x1b[1 q");
    widget.focus_changed(true);
    let mut tcx = TextContext::new();
    let visible = widget.paint_grid(20, 4, &mut tcx);
    widget.cursor_on = false;
    let hidden = widget.paint_grid(20, 4, &mut tcx);
    let stable_commands = |scene: &Scene| {
        scene
            .commands
            .iter()
            .filter(|command| {
                matches!(
                    command,
                    RenderCommand::Fill { .. } | RenderCommand::GlyphRun { .. }
                )
            })
            .count()
    };

    assert!(stable_commands(&visible) > 1);
    assert_eq!(stable_commands(&visible), stable_commands(&hidden) + 1);
}

#[test]
fn cursor_visual_stays_hollow_when_terminal_is_unfocused() {
    let cursor = |focus, on, shape| cursor_visual(focus, on, shape, 10., 20., 8., 18.);
    let cell = Rect::new(10.5, 20.5, 17.5, 37.5);
    assert_eq!(
        cursor(false, false, CursorShape::Beam),
        Some(CursorVisual::Hollow(cell))
    );
    assert_eq!(cursor(true, false, CursorShape::Block), None);
    assert_eq!(
        cursor(true, true, CursorShape::Beam),
        Some(CursorVisual::Filled(Rect::new(10.0, 20.0, 12.0, 38.0)))
    );
    assert_eq!(cursor(false, true, CursorShape::Hidden), None);
}

fn blinking_terminal() -> (plico::VirtualClock, TerminalWidget) {
    let clock = plico::VirtualClock::default();
    let mut widget = TerminalWidget::headless(20, 4);
    widget.set_clock(Arc::new(clock.clone()));
    widget.focus_changed(true);
    widget.feed(b"\x1b[1 q");
    assert!(widget.poll_async());
    (clock, widget)
}

#[test]
fn cursor_blink_ticks_on_the_injected_clock() {
    let (clock, mut widget) = blinking_terminal();
    assert!(
        widget.next_cursor_blink.is_some(),
        "blinking arms a deadline"
    );

    // Time frozen at `start`: the 500 ms blink deadline has not passed.
    widget.update_cursor_blink();
    assert!(widget.cursor_on, "no blink while virtual time is frozen");

    // Advance the clock past the deadline; the blink flips on the very
    // first poll after it, independent of real elapsed time.
    clock.advance(Duration::from_millis(500)).unwrap();
    widget.update_cursor_blink();
    assert!(
        !widget.cursor_on,
        "blink flips exactly at the virtual deadline"
    );
}

#[test]
fn cursor_blink_catches_up_without_replaying_ticks_or_shifting_phase() {
    let (clock, mut widget) = blinking_terminal();
    let start = widget.clock.now_instant();
    // Two missed boundaries preserve the on phase. Repeating the poll at
    // frozen time must not toggle or shift it. An odd skip flips only once.
    for (elapsed, visible, next) in [
        (1250, true, 1500),
        (0, true, 1500),
        (250, false, 2000),
        (1750, true, 3500),
    ] {
        if elapsed > 0 {
            clock.advance(Duration::from_millis(elapsed)).unwrap();
        }
        widget.update_cursor_blink();
        assert_eq!(widget.cursor_on, visible, "after {elapsed} ms");
        assert_eq!(
            widget.next_cursor_blink,
            Some(start + Duration::from_millis(next))
        );
    }
    widget.focus_changed(false);
    clock.advance(Duration::from_secs(60)).unwrap();
    widget.update_cursor_blink();
    assert!(widget.next_cursor_blink.is_none());
}

#[test]
fn reserved_split_chord_never_sends_eof_but_control_d_still_does() {
    let mut term = TerminalWidget::default();
    const SPLIT: &[plico::Shortcut] = &[plico::Shortcut::new("d", Modifiers::CONTROL).shift()];
    term.set_app_shortcuts(SPLIT);
    let split = letter_key("D", "d", Modifiers::CONTROL | Modifiers::SHIFT);
    std::assert_matches!(
        term.dispatch_native_event(&split),
        TerminalInputResult::Ignored
    );
    assert!(term.take_input().is_empty());
    term.dispatch_native_event(&letter_key("d", "d", Modifiers::CONTROL));
    assert_eq!(term.take_input(), [4]);
}
