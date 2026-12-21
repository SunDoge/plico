use super::*;
use plico_renderer::WakeCallback;
use std::{
    sync::{Arc, Mutex, mpsc},
    time::Instant,
};
use zbus::zvariant::OwnedValue;

enum Event {
    Opened { sender: String, window: String },
    Closed,
}

type Wake = Arc<Mutex<Option<WakeCallback>>>;

#[derive(Clone)]
struct Report {
    events: mpsc::Sender<Event>,
    wake: Wake,
}

impl Report {
    fn send(&self, event: Event) {
        self.events.send(event).unwrap();
        if let Some(wake) = self.wake.lock().unwrap().as_ref() {
            wake();
        }
    }
}

struct Portal(Report);

#[zbus::interface(name = "org.freedesktop.portal.Inhibit")]
impl Portal {
    async fn inhibit(
        &self,
        window: &str,
        flags: u32,
        options: HashMap<String, OwnedValue>,
        #[zbus(header)] header: zbus::message::Header<'_>,
        #[zbus(object_server)] object_server: &zbus::ObjectServer,
    ) -> OwnedObjectPath {
        assert_eq!(flags, FLAG_IDLE);
        assert_eq!(<&str>::try_from(&options["handle_token"]).unwrap(), TOKEN);
        let sender = header.sender().unwrap().as_str().to_owned();
        let request_path = request_path(&sender);
        if window != "wayland:pending" {
            object_server
                .at(request_path.as_str(), Request(self.0.clone()))
                .await
                .unwrap();
        }
        self.0.send(Event::Opened {
            sender,
            window: window.into(),
        });
        match window {
            "" | "wayland:visible" => OwnedObjectPath::try_from(request_path).unwrap(),
            "wayland:pending" => std::future::pending().await,
            _ => panic!("unexpected parent window {window}"),
        }
    }
}

struct Request(Report);

#[zbus::interface(name = "org.freedesktop.portal.Request")]
impl Request {
    fn close(&self) {
        self.0.send(Event::Closed);
    }
}

fn mock_portal() -> (zbus::blocking::Connection, mpsc::Receiver<Event>, Wake) {
    let (send, receive) = mpsc::channel();
    let wake = Wake::default();
    let server = zbus::blocking::connection::Builder::session()
        .unwrap()
        .name(PORTAL)
        .unwrap()
        .serve_at(
            PATH,
            Portal(Report {
                events: send,
                wake: wake.clone(),
            }),
        )
        .unwrap()
        .build()
        .unwrap();
    (server, receive, wake)
}

#[test]
#[ignore = "requires an isolated D-Bus session; run with dbus-run-session"]
fn portal_idle_request_closes_without_response_and_cancels_pending_calls() {
    let (server, events, _) = mock_portal();
    let bus = zbus::blocking::fdo::DBusProxy::new(&server).unwrap();
    let wait = || events.recv_timeout(Duration::from_secs(2)).unwrap();
    let open = |parent_handle: &str| {
        let parent = DialogParent::pending();
        parent.resolve(Some(parent_handle.into()));
        let mut inhibit = PortalInhibit::new(parent.clone());
        inhibit.sync(true);
        assert!(inhibit.stop.is_none());
        inhibit.presented();
        inhibit.sync(true);
        let Event::Opened { sender, window } = wait() else {
            panic!("expected a new inhibition request");
        };
        assert_eq!(window, format!("wayland:{parent_handle}"));
        (parent, inhibit, sender)
    };
    let wait_for_disconnect = |sender: &str| {
        let deadline = Instant::now() + Duration::from_secs(2);
        let name = zbus::names::BusName::try_from(sender).unwrap();
        while bus.name_has_owner(name.clone()).unwrap() {
            assert!(
                Instant::now() < deadline,
                "portal sender {sender} still exists"
            );
            std::thread::sleep(Duration::from_millis(5));
        }
    };

    let (_, mut visible, sender) = open("visible");
    visible.sync(true);
    assert!(events.try_recv().is_err());
    visible.sync(false);
    assert!(matches!(wait(), Event::Closed));
    wait_for_disconnect(&sender);

    let (parent, _pending, sender) = open("pending");
    parent.close();
    wait_for_disconnect(&sender);
}

#[test]
#[ignore = "requires the Weston and D-Bus fixture from scripts/wayland-weston-smoke.sh idle"]
fn weston_window_uses_the_idle_portal_across_pause_hide_and_restore() {
    use crate::{EventLoopOptions, ExtensionContext, ShellExtension, initial_window_resource_key};
    use plico_renderer::{FrameSource, WindowOptions};
    use std::{cell::Cell, rc::Rc};

    struct Playback(Rc<Cell<bool>>);
    impl FrameSource for Playback {
        fn base_color(&self) -> peniko::Color {
            peniko::Color::BLACK
        }
        fn inhibit_display_idle(&self) -> bool {
            self.0.get()
        }
    }

    struct Lifecycle {
        playback: Rc<Cell<bool>>,
        phase: Rc<Cell<usize>>,
        events: mpsc::Receiver<Event>,
        wake: Wake,
    }
    impl ShellExtension for Lifecycle {
        fn initialize(&mut self, wake: WakeCallback) -> Result<(), String> {
            self.wake.lock().unwrap().replace(wake);
            Ok(())
        }

        fn poll(&mut self, context: &mut ExtensionContext<'_>) {
            let key = initial_window_resource_key(0);
            let Ok(event) = self.events.try_recv() else {
                return;
            };
            let phase = self.phase.get();
            match (phase, event) {
                (0 | 2 | 4, Event::Opened { window, .. }) => {
                    assert!(window.is_empty());
                    assert!(
                        context
                            .window_metrics(key)
                            .is_some_and(|m| m.physical_width > 0)
                    );
                    assert_eq!(
                        context.window_lifecycle(key).unwrap().surface_generation(),
                        if phase == 4 { 2 } else { 1 }
                    );
                    if phase == 2 {
                        assert!(context.hide_window(key));
                    } else {
                        self.playback.set(false);
                    }
                }
                (1, Event::Closed) => self.playback.set(true),
                (3, Event::Closed) => {
                    assert!(context.window_handle(key).is_none());
                    assert!(context.show_window(key));
                }
                (5, Event::Closed) => context.exit(),
                _ => panic!("unexpected portal call in phase {phase}"),
            }
            self.phase.set(phase + 1);
        }
    }

    let (_server, events, wake) = mock_portal();
    let playback = Rc::new(Cell::new(true));
    let phase = Rc::new(Cell::new(0));
    let services = crate::DesktopServices::new().display_idle();
    let outcome = services.run_windows(
        vec![(
            Box::new(Playback(playback.clone())),
            WindowOptions::new()
                .title("Idle Portal Probe")
                .decorations(false),
        )],
        EventLoopOptions {
            extensions: vec![Box::new(Lifecycle {
                playback,
                phase: phase.clone(),
                events,
                wake,
            })],
            ..Default::default()
        },
    );
    outcome.unwrap();
    assert_eq!(phase.get(), 6);
}
