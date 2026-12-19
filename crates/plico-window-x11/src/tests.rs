use super::*;
use plico_renderer::{
    DropAcceptance, DropAction, DropData, DropFormat, EventResponse, ImeEvent, ImeState,
    NativeDragEvent as Drag, NativeDragOutcome as Outcome, NativeDragRequest, transfer::Data,
};
use plico_window::Driver;
use std::process::Command;

fn key(i: u32) -> Key {
    Key::from_parts(i, 1).unwrap()
}
#[derive(Default)]
struct Probe {
    editor: Option<u64>,
    events: Vec<UiEvent>,
}
impl FrameSource for Probe {
    fn base_color(&self) -> peniko::Color {
        peniko::Color::WHITE
    }
    fn ime_state(&self) -> Option<ImeState> {
        Some(ImeState {
            client_id: self.editor?,
            cursor_area: [2., 3., 3., 23.],
            surrounding_text: String::new(),
            surrounding_cursor: 0,
            surrounding_anchor: 0,
            selection_utf16: 0..0,
            selection_reversed: false,
            marked_range_utf16: None,
            purpose: Default::default(),
            multiline: false,
            completion: false,
            spellcheck: false,
        })
    }
    fn handle_event(&mut self, event: UiEvent) -> EventResponse {
        let mut r = EventResponse::default();
        match &event {
            UiEvent::NativeDrag(Drag::Hover(_) | Drag::RequestDrop(_)) => {
                r.native_drop = Some(DropAcceptance {
                    formats: vec![DropFormat::Text],
                    actions: vec![DropAction::Copy],
                })
            }
            UiEvent::NativeDrag(Drag::Drop { .. }) => r.handled = true,
            _ => {}
        }
        self.events.push(event);
        r
    }
}
fn pump(d: &mut X11Loop, p: &mut Probe, done: impl Fn(&UiEvent) -> bool) {
    let limit = Instant::now() + Duration::from_secs(4);
    loop {
        d.dispatch(Some(Duration::from_millis(20))).unwrap();
        for k in d.windows.keys().copied().collect::<Vec<_>>() {
            d.tick(k, &mut (p as &mut dyn FrameSource)).unwrap();
        }
        if p.events.iter().any(&done) {
            return;
        }
        assert!(Instant::now() < limit, "events: {:?}", p.events);
    }
}
#[test]
#[ignore = "requires an isolated X11 display and Vulkan"]
fn native_x11_dialog_and_drag() {
    let mut d = X11Loop::connect().unwrap();
    let options = WindowOptions::new().initial_inner_size(150, 120);
    d.open(key(1), options.clone()).unwrap();
    d.open_modal(key(2), key(1), options).unwrap();
    let owner = d.windows[&key(1)].surface.id.get();
    let child = d.windows[&key(2)].surface.id.get();
    let parent = d.dialog_parent(key(2)).unwrap();
    assert_eq!(parent.xid(), Some(child));
    let property = d
        .conn
        .get_property(
            false,
            child,
            AtomEnum::WM_TRANSIENT_FOR,
            AtomEnum::WINDOW,
            0,
            1,
        )
        .unwrap()
        .reply()
        .unwrap();
    assert_eq!(property.value32().unwrap().next(), Some(owner));
    let mut probe = Probe::default();
    assert!(d.position(key(2), [300, 50]));
    let status = Command::new("xdotool")
        .args(["mousemove", "320", "80"])
        .status()
        .unwrap();
    assert!(status.success());
    d.windows.get_mut(&key(1)).unwrap().buttons = 1;
    d.windows.get_mut(&key(1)).unwrap().pointer = [320, 80];
    d.start_drag(
        key(1),
        NativeDragRequest {
            touch: false,
            id: 147,
            data: Data::text("Plico 你好"),
            actions: Arc::from([DropAction::Copy]),
            image: None,
            preview: None,
        },
    );
    pump(&mut d, &mut probe, |event| {
        matches!(event, UiEvent::NativeDrag(Drag::Hover(_)))
    });
    d.conn.flush().unwrap();
    d.dispatch(Some(Duration::from_millis(250))).unwrap();
    assert!(
        Command::new("xdotool")
            .args(["click", "1"])
            .status()
            .unwrap()
            .success()
    );
    pump(&mut d, &mut probe, |event| {
        matches!(
            event,
            UiEvent::NativeDrag(Drag::Finished {
                id: 147,
                outcome: Outcome::Dropped(Some(DropAction::Copy))
            })
        )
    });
    assert!(probe.events.iter().any(|e|matches!(e,UiEvent::NativeDrag(Drag::Drop{drop:Some(drop),..}) if drop.data==vec![DropData::Text("Plico 你好".into())])));
    d.remove(key(2));
    assert!(parent.is_closed());
}
#[test]
#[ignore = "requires isolated X11, fcitx5 with Pinyin, xdotool and Vulkan"]
fn xim_pinyin_commits_to_active_editor() {
    let mut d = X11Loop::connect().unwrap();
    assert!(d.ime.is_some());
    let mut probe = Probe {
        editor: Some(1),
        ..Default::default()
    };
    d.open(key(1), WindowOptions::new().initial_inner_size(150, 120))
        .unwrap();
    let id = d.windows[&key(1)].surface.id.get();
    d.conn
        .set_input_focus(InputFocus::PARENT, id, 0u32)
        .unwrap()
        .check()
        .unwrap();
    pump(&mut d, &mut probe, |e| {
        matches!(e, UiEvent::Ime(ImeEvent::Enabled))
    });
    assert!(
        Command::new("fcitx5-remote")
            .args(["-s", "pinyin"])
            .status()
            .unwrap()
            .success()
    );
    assert!(
        Command::new("xdotool")
            .args(["key", "n", "i", "h", "a", "o", "space"])
            .status()
            .unwrap()
            .success()
    );
    pump(
        &mut d,
        &mut probe,
        |e| matches!(e,UiEvent::Ime(ImeEvent::Commit(text)) if text.contains("你好")),
    );
    assert!(
        probe
            .events
            .iter()
            .any(|e| matches!(e,UiEvent::Ime(ImeEvent::Preedit{text,..}) if !text.is_empty()))
    );
}

#[test]
#[ignore = "requires an isolated X11 display without a window manager"]
fn visibility_tracks_unmap_and_full_occlusion() {
    let mut driver = X11Loop::connect().unwrap();
    let options = WindowOptions::new().initial_inner_size(160, 120);
    driver.open(key(1), options.clone()).unwrap();
    driver.open(key(2), options).unwrap();
    let top = driver.windows[&key(2)].surface.id.get();
    let mut check = |covered: bool| {
        // Round trip before draining so the test never sleeps for visibility.
        driver.conn.get_input_focus().unwrap().reply().unwrap();
        driver.dispatch(Some(Duration::ZERO)).unwrap();
        assert_eq!(driver.windows[&key(1)].metrics.occluded, covered);
        assert_eq!(driver.windows[&key(2)].metrics.occluded, !covered);
        if covered {
            driver.conn.unmap_window(top).unwrap().check().unwrap();
        } else {
            driver.conn.map_window(top).unwrap().check().unwrap();
        }
    };
    check(true);
    check(false);
    check(true);
}
