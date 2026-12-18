use plico::{KeyEvent, KeyLocation, KeyPhase, Modifiers, Shortcut};
use plico_app_host::{TreeServiceApp, TreeServiceView};
use plico_renderer::testing::{Command, dispatch};
use plico_renderer::{ImeEvent, UiEvent};
use plico_tree::{Size, TreeTester, prelude::*};

#[derive(Default)]
struct Demo {
    count: u32,
    input: String,
}

impl TreeView for Demo {
    fn show(&mut self, ui: &mut Ui<'_>) {
        text_input("Query", &mut self.input).show(ui);
    }

    fn on_unhandled_key(&mut self, event: &KeyEvent, _: std::time::Duration) -> bool {
        if Shortcut::primary("k").matches(event) || Shortcut::primary("c").matches(event) {
            self.count += 1;
            true
        } else {
            false
        }
    }
}

fn key(name: &str) -> UiEvent {
    UiEvent::Key(KeyEvent {
        phase: KeyPhase::Down,
        key: name.into(),
        key_without_modifiers: name.into(),
        code: String::new(),
        text: None,
        text_with_all_modifiers: None,
        location: KeyLocation::Standard,
        modifiers: if cfg!(target_os = "macos") {
            Modifiers::META
        } else {
            Modifiers::CONTROL
        },
        repeat: false,
        synthetic: false,
    })
}

#[test]
fn tree_view_receives_combinations_but_text_editing_and_ime_keep_priority() {
    let mut driver = TreeTester::with_viewport(Demo::default(), Size::new(400., 300.));
    let send = |driver: &mut TreeTester<Demo>, event| {
        driver.source.dispatch(&mut driver.text, event).handled
    };
    assert!(send(&mut driver, key("k")));
    assert_eq!(driver.view().count, 1);
    dispatch(
        &mut driver.source,
        &mut driver.text,
        &Command::Focus {
            role: "textbox".into(),
            label: "Query".into(),
            occurrence: None,
        },
    )
    .unwrap();
    assert!(send(&mut driver, key("k")));
    assert_eq!(driver.view().count, 2);
    send(&mut driver, key("c"));
    assert_eq!(driver.view().count, 2);
    send(
        &mut driver,
        UiEvent::Ime(ImeEvent::Preedit {
            text: "あ".into(),
            cursor: None,
        }),
    );
    send(&mut driver, key("k"));
    assert_eq!(driver.view().count, 2);
}

#[derive(Default)]
struct ServiceDemo;

impl TreeServiceApp for ServiceDemo {
    type Snapshot = u32;
    type Command = u32;

    fn show(&mut self, _: &mut Ui<'_>, _: &mut plico_dev::services::Services<u32, u32>) {}

    fn pointer_constraint(&self) -> plico::PointerConstraint {
        plico::PointerConstraint::Locked
    }

    fn on_relative_motion(
        &mut self,
        motion: plico::RelativeMotion,
        services: &mut plico_dev::services::Services<u32, u32>,
    ) -> bool {
        services.send(motion.unaccelerated.0 as u32);
        motion.unaccelerated.0 > 0.
    }

    fn on_key_event(
        &mut self,
        event: &KeyEvent,
        services: &mut plico_dev::services::Services<u32, u32>,
    ) -> bool {
        if Shortcut::primary("k").matches(event) {
            services.send(*services.snapshot() + 1);
            true
        } else {
            false
        }
    }
}

#[derive(Default)]
struct Host {
    commands: Vec<u32>,
}

impl plico_dev::services::HostService for Host {
    type Snapshot = u32;
    type Command = u32;

    fn snapshot(&self) -> u32 {
        41
    }

    fn send(&mut self, command: u32) {
        self.commands.push(command);
    }
}

#[test]
fn static_services_and_full_testing_commands_use_the_same_hook() {
    let view = TreeServiceView::new(ServiceDemo, Host::default());
    let mut driver = TreeTester::with_viewport(view, Size::new(400., 300.));
    let UiEvent::Key(event) = key("k") else {
        unreachable!()
    };
    let command = Command::KeyEvent { event };
    let wire = serde_json::to_string(&command).unwrap();
    dispatch(
        &mut driver.source,
        &mut driver.text,
        &serde_json::from_str(&wire).unwrap(),
    )
    .unwrap();
    assert_eq!(driver.view().services.commands, [42]);
}

#[test]
fn locked_motion_forwards_only_handled_service_commands() {
    use plico_renderer::FrameSource;
    let mut driver = TreeTester::new(TreeServiceView::new(ServiceDemo, Host::default()));
    assert_eq!(
        driver.source.pointer_constraint(),
        plico::PointerConstraint::Locked
    );
    for dx in [0., 4.] {
        let event = UiEvent::RelativeMotion(plico::RelativeMotion {
            delta: (dx * 2., 0.),
            unaccelerated: (dx, 0.),
            timestamp_us: 123,
        });
        assert_eq!(
            driver.source.dispatch(&mut driver.text, event).handled,
            dx > 0.
        );
    }
    assert_eq!(driver.view().services.commands, [4]);
}

struct ConstructedApp {
    label: &'static str,
}

impl TreeView for ConstructedApp {
    fn show(&mut self, ui: &mut Ui<'_>) {
        text(self.label).show(ui);
    }
}

struct ConstructedServiceApp {
    label: &'static str,
}

struct ConstructedSnapshot(&'static str);
struct ConstructedCommand;
struct ConstructedHost;

impl plico_dev::services::HostService for ConstructedHost {
    type Snapshot = ConstructedSnapshot;
    type Command = ConstructedCommand;

    fn snapshot(&self) -> Self::Snapshot {
        ConstructedSnapshot("local snapshot")
    }

    fn send(&mut self, _: Self::Command) {}
}

impl TreeServiceApp for ConstructedServiceApp {
    type Snapshot = ConstructedSnapshot;
    type Command = ConstructedCommand;

    fn show(
        &mut self,
        ui: &mut Ui<'_>,
        services: &mut plico_dev::services::Services<ConstructedSnapshot, ConstructedCommand>,
    ) {
        text(self.label).show(ui);
        text(services.snapshot().0).show(ui);
    }
}

#[test]
fn statically_constructed_apps_do_not_require_default_or_serialization() {
    let plain = TreeTester::new(ConstructedApp { label: "plain" });
    assert!(plain.has_text("plain"));

    let services = TreeTester::new(TreeServiceView::new(
        ConstructedServiceApp { label: "services" },
        ConstructedHost,
    ));
    assert!(services.has_text("services"));
    assert!(services.has_text("local snapshot"));
}
