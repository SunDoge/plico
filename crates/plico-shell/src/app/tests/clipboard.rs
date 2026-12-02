use super::*;

#[test]
#[ignore = "writes the system clipboard; run against an isolated display"]
fn native_clipboard_round_trips_named_formats_with_standard_fallbacks() {
    let mut writer = App::new(Box::new(EffectRecordingSource(Arc::default())));
    let mut reader = App::new(Box::new(EffectRecordingSource(Arc::default())));
    let content = crate::ClipboardContent {
        text: Some("hello 日本".into()),
        html: Some("<b>hello 日本</b>".into()),
        formats: [
            ("text/markdown".into(), "**hello 日本**".as_bytes().to_vec()),
            (
                "application/x-plico-rich-text".into(),
                vec![0, 1, 255, 0, 95],
            ),
        ]
        .into(),
        ..Default::default()
    };
    let requested = content.formats.keys().cloned().collect::<Vec<_>>();
    assert_eq!(
        writer.write_clipboard_content(content.clone()),
        crate::EffectResult::Unit
    );
    let result = reader.read_clipboard_content(&requested);
    assert_eq!(result.text, content.text);
    assert!(result.html.unwrap().contains("<b>hello 日本</b>"));
    assert_eq!(result.formats, content.formats);
    assert!(reader.read_clipboard_content(&[]).formats.is_empty());

    reader
        .clipboard_mut()
        .unwrap()
        .set_text("replaced")
        .unwrap();
    let result = writer.read_clipboard_content(&requested);
    assert_eq!(result.text.as_deref(), Some("replaced"));
    assert!(result.html.is_none());
    assert!(result.formats.is_empty());
}

#[cfg(target_os = "linux")]
#[test]
#[ignore = "uses xclip; run in an isolated Xvfb session with WAYLAND_DISPLAY unset"]
fn x11_clear_only_relinquishes_this_process_selection() {
    use std::{
        io::Write,
        process::{Command, Stdio},
    };
    let external = |value: &str| {
        // xclip detaches and serves the selection in its child.
        let mut child = Command::new("xclip")
            .args(["-selection", "clipboard", "-in", "-silent"])
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .unwrap();
        child
            .stdin
            .take()
            .unwrap()
            .write_all(value.as_bytes())
            .unwrap();
        child
    };
    let mut app = App::new(Box::new(EffectRecordingSource(Arc::default())));
    let own = |app: &mut App, value: &str| app.clipboard_mut().unwrap().set_text(value).unwrap();
    use x11rb::protocol::xproto::ConnectionExt;
    let (observer, _) = x11rb::connect(None).unwrap();
    let atom = observer
        .intern_atom(false, b"CLIPBOARD")
        .unwrap()
        .reply()
        .unwrap()
        .atom;
    let owner = || {
        observer
            .get_selection_owner(atom)
            .unwrap()
            .reply()
            .unwrap()
            .owner
    };
    let wait_for_replacement = |old| {
        // The xclip parent can exit before the X server processes its child's request.
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(3);
        loop {
            let current = owner();
            if current != x11rb::NONE && current != old {
                break;
            }
            assert!(
                std::time::Instant::now() < deadline,
                "external clipboard did not take ownership"
            );
            std::thread::yield_now();
        }
    };
    let initial = owner();
    let mut outside = external("before");
    assert!(outside.wait().unwrap().success());
    wait_for_replacement(initial);
    assert_eq!(app.read_clipboard_text().as_deref(), Some("before"));
    assert_eq!(app.clear_owned_clipboard(), crate::EffectResult::Unit);
    assert_eq!(app.read_clipboard_text().as_deref(), Some("before"));

    own(&mut app, "first");
    own(&mut app, "second");
    assert_eq!(app.clear_owned_clipboard(), crate::EffectResult::Unit);
    assert!(app.read_clipboard_text().is_none());
    assert_eq!(app.clear_owned_clipboard(), crate::EffectResult::Unit);

    let rich = crate::ClipboardContent {
        text: Some("fallback".into()),
        formats: [("text/markdown".into(), b"**rich**".to_vec())].into(),
        ..Default::default()
    };
    assert_eq!(app.write_clipboard_content(rich), crate::EffectResult::Unit);
    assert_eq!(app.read_clipboard_text().as_deref(), Some("fallback"));
    assert_eq!(
        app.write_clipboard_content(Default::default()),
        crate::EffectResult::Unit
    );
    assert!(app.read_clipboard_text().is_none());

    // Irrespective of which request the server processes first, the other
    // client's replacement must survive the concurrent conditional clear.
    for i in 0..12 {
        let value = format!("value-{i}");
        own(&mut app, &value);
        let previous = owner();
        let mut outside = external(&value);
        assert_eq!(app.clear_owned_clipboard(), crate::EffectResult::Unit);
        assert!(outside.wait().unwrap().success());
        wait_for_replacement(previous);
        assert_eq!(app.read_clipboard_text().as_deref(), Some(value.as_str()));
        assert_eq!(app.clear_owned_clipboard(), crate::EffectResult::Unit);
        assert_eq!(app.read_clipboard_text().as_deref(), Some(value.as_str()));
    }
}

#[cfg(target_os = "linux")]
#[test]
#[ignore = "requires an isolated Xvfb started with -extension X-Resource"]
fn x11_clear_requires_verifiable_ownership() {
    let mut app = App::new(Box::new(EffectRecordingSource(Arc::default())));
    app.clipboard_mut().unwrap().set_text("preserved").unwrap();
    assert!(matches!(
        app.clear_owned_clipboard(),
        crate::EffectResult::Error {
            code: crate::EffectErrorCode::Unsupported,
            ..
        }
    ));
    assert_eq!(app.read_clipboard_text().as_deref(), Some("preserved"));
}

#[cfg(target_os = "windows")]
#[test]
#[ignore = "replaces the clipboard; run in an isolated Windows desktop session"]
fn windows_clear_only_relinquishes_this_process_selection() {
    use std::{
        io::{BufRead, BufReader, Write},
        process::{Command, Stdio},
    };
    const TEST: &str =
        "app::tests::clipboard::windows_clear_only_relinquishes_this_process_selection";
    let mut app = App::new(Box::new(EffectRecordingSource(Arc::default())));
    if std::env::var_os("PlicoClipboardTestChild").is_some() {
        let mut line = String::new();
        std::io::stdin().read_line(&mut line).unwrap();
        let result = app.write_clipboard_content(crate::ClipboardContent {
            text: Some("same".into()),
            ..Default::default()
        });
        assert_eq!(result, crate::EffectResult::Unit);
        println!("selection-ready");
        std::io::stdout().flush().unwrap();
        std::io::stdin().read_line(&mut line).unwrap();
        return;
    }
    let rich = crate::ClipboardContent {
        text: Some("word".into()),
        html: Some("<b>word</b>".into()),
        formats: [("text/markdown".into(), b"**word**".to_vec())].into(),
        ..Default::default()
    };
    assert_eq!(
        app.write_clipboard_content(rich.clone()),
        crate::EffectResult::Unit
    );
    let copy = app.read_clipboard_content(&["text/markdown".into()]);
    assert_eq!(copy.text, rich.text);
    assert_eq!(copy.formats, rich.formats);
    assert!(copy.html.as_deref().unwrap().contains("<b>word</b>"));
    assert_eq!(app.clear_owned_clipboard(), crate::EffectResult::Unit);
    assert!(app.available_clipboard_formats().unwrap().is_empty());
    for data in [
        crate::ClipboardContent {
            files: vec![r"C:\Plico test\日本.zip".into()],
            ..Default::default()
        },
        crate::ClipboardContent {
            image: Some(crate::ClipboardImage {
                width: 2,
                height: 1,
                rgba: vec![23, 2, 3, 255, 4, 5, 6, 128],
            }),
            ..Default::default()
        },
    ] {
        assert_eq!(
            app.write_clipboard_content(data.clone()),
            crate::EffectResult::Unit
        );
        let observed = app.read_clipboard_content(&[]);
        assert_eq!(observed.files, data.files);
        assert_eq!(observed.image, data.image);
        assert_eq!(app.clear_owned_clipboard(), crate::EffectResult::Unit);
        assert!(app.available_clipboard_formats().unwrap().is_empty());
    }
    // Older applications, including the prior Plico backend, can publish
    // without an owner HWND. An unknown owner must always be preserved.
    app.clipboard_mut().unwrap().set_text("anonymous").unwrap();
    assert_eq!(app.clear_owned_clipboard(), crate::EffectResult::Unit);
    assert_eq!(app.read_clipboard_text().as_deref(), Some("anonymous"));

    for _ in 0..8 {
        let mut child = Command::new(std::env::current_exe().unwrap())
            .args([
                "--exact",
                TEST,
                "--ignored",
                "--nocapture",
                "--test-threads=1",
            ])
            .env("PlicoClipboardTestChild", "1")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        let mut pipe = child.stdin.take().unwrap();
        assert_eq!(
            app.write_clipboard_content(crate::ClipboardContent {
                text: Some("same".into()),
                ..Default::default()
            }),
            crate::EffectResult::Unit
        );
        pipe.write_all(b"go\n").unwrap();
        assert_eq!(app.clear_owned_clipboard(), crate::EffectResult::Unit);
        let mut output = BufReader::new(child.stdout.take().unwrap());
        let mut line = String::new();
        while !line.trim_end().ends_with("selection-ready") {
            line.clear();
            assert_ne!(
                output.read_line(&mut line).unwrap(),
                0,
                "external writer exited before claiming the selection"
            );
        }
        assert_eq!(app.clear_owned_clipboard(), crate::EffectResult::Unit);
        assert_eq!(app.read_clipboard_text().as_deref(), Some("same"));
        drop(pipe);
        assert!(child.wait().unwrap().success());
    }
}
