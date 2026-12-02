use super::*;
use plico_renderer::transfer::{Item, PNG, Representation, TEXT};
use std::{
    cell::Cell,
    io::Write,
    process::{Command, Stdio},
    sync::atomic::{AtomicUsize, Ordering},
    time::{Duration, Instant},
};

fn read(target: &str) -> Vec<u8> {
    let result = Command::new("xclip")
        .args(["-selection", "clipboard", "-out", "-target", target])
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    result.stdout
}

fn external() {
    let mut writer = Command::new("xclip")
        .args(["-selection", "clipboard", "-in", "-silent"])
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    writer.stdin.take().unwrap().write_all(b"external").unwrap();
    assert!(writer.wait().unwrap().success());
}

#[test]
#[ignore = "requires isolated Xvfb, GTK3 and xclip"]
fn x11_lazy_clipboard_releases_once_and_allows_reentry() {
    let (writer, mut extension) = X11Clipboard::new();
    assert!(
        writer
            .write(&Data::text("before launch"), || panic!())
            .is_err()
    );
    let (wakeup, wake) = mpsc::channel();
    extension
        .initialize(Arc::new(move || {
            let _ = wakeup.send(());
        }))
        .unwrap();
    let await_release = |count: &Cell<usize>, expected| {
        let deadline = Instant::now() + Duration::from_secs(5);
        while count.get() < expected {
            wake.recv_timeout(deadline.saturating_duration_since(Instant::now()))
                .unwrap();
            writer.drain();
        }
        assert_eq!(count.get(), expected);
    };
    let calls = Arc::new(AtomicUsize::new(0));
    let resource = Arc::new(vec![7_u8; 1_048_576]);
    let weak_resource = Arc::downgrade(&resource);
    let source = Data::new([Item::new([
        Representation::bytes(TEXT, b"fallback".as_slice()).unwrap(),
        Representation::lazy(PNG, {
            let calls = calls.clone();
            move || {
                calls.fetch_add(1, Ordering::Relaxed);
                Ok((*resource).clone())
            }
        })
        .unwrap(),
    ])
    .unwrap()]);
    let invalid = Data::new([Item::new([Representation::bytes(
        "application/x-mygo-drag-session",
        b"private".as_slice(),
    )
    .unwrap()])
    .unwrap()]);
    assert!(matches!(
        writer.write(&invalid, || panic!()),
        Err(WriteError::LocalSession)
    ));
    let main_thread = std::thread::current().id();
    let released = Rc::new(Cell::new(0));
    let counter = || {
        let released = released.clone();
        move || {
            assert_eq!(main_thread, std::thread::current().id());
            released.set(released.get() + 1);
        }
    };
    writer.write(&source, counter()).unwrap();
    assert!(String::from_utf8_lossy(&read("TARGETS")).contains(PNG));
    assert_eq!(read("UTF8_STRING"), b"fallback");
    assert_eq!(calls.load(Ordering::Relaxed), 0);
    assert_eq!(read(PNG), vec![7; 1_048_576]);
    assert_eq!(read(PNG), vec![7; 1_048_576]);
    assert_eq!(calls.load(Ordering::Relaxed), 1);
    let reentrant = writer.clone();
    let (on_loss, next_loss) = (counter(), counter());
    writer
        .write(&source, move || {
            on_loss();
            reentrant
                .write(&Data::text("from callback"), next_loss)
                .unwrap();
        })
        .unwrap();
    await_release(&released, 1);
    assert_eq!(read(PNG).len(), 1_048_576);
    assert_eq!(calls.load(Ordering::Relaxed), 2);
    drop(source);
    external();
    await_release(&released, 2);
    assert!(weak_resource.upgrade().is_none());
    assert_eq!(read("UTF8_STRING"), b"from callback");
    writer.write(&Data::default(), counter()).unwrap();
    await_release(&released, 4);
    writer
        .write(&Data::text("until shutdown"), counter())
        .unwrap();
    drop(extension);
    assert_eq!(released.get(), 5);
    let (observer, _) = x11rb::connect(None).unwrap();
    use x11rb::protocol::xproto::ConnectionExt;
    let atom = observer
        .intern_atom(false, b"CLIPBOARD")
        .unwrap()
        .reply()
        .unwrap()
        .atom;
    assert_eq!(
        observer
            .get_selection_owner(atom)
            .unwrap()
            .reply()
            .unwrap()
            .owner,
        x11rb::NONE
    );
    writer.drain();
    assert_eq!(released.get(), 5);
    assert!(writer.write(&Data::text("stopped"), || panic!()).is_err());
    shutdown_leaves_newer_owner_intact();
}

fn shutdown_leaves_newer_owner_intact() {
    let (first, mut first_host) = X11Clipboard::new();
    let (second, mut second_host) = X11Clipboard::new();
    first_host.initialize(Arc::new(|| {})).unwrap();
    second_host.initialize(Arc::new(|| {})).unwrap();
    let released = Rc::new(Cell::new(0));
    let callback = || {
        let count = released.clone();
        move || count.set(count.get() + 1)
    };
    first.write(&Data::text("first"), callback()).unwrap();
    second.write(&Data::text("second"), callback()).unwrap();
    drop(first_host);
    assert_eq!(released.get(), 1);
    assert_eq!(read("UTF8_STRING"), b"second");
    external();
    let deadline = Instant::now() + Duration::from_secs(5);
    while read("UTF8_STRING") != b"external" {
        assert!(Instant::now() < deadline);
    }
    drop(second_host);
    assert_eq!(released.get(), 2);
    assert_eq!(read("UTF8_STRING"), b"external");
}
