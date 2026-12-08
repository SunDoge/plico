use plico_app_host::{TreeServiceApp, TreeServiceView};
use plico_dev::services::{HostService, Services, Wake};
use plico_renderer::{FrameSource, Scene, SemanticAction, SemanticRole, TextContext};
use plico_tree::{TreeSource, TreeTester, prelude::*};
use std::{
    cell::Cell,
    sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
    },
};

#[derive(Default)]
struct Actor {
    pending: Vec<u64>,
    operations: Vec<u64>,
    snapshot: u64,
    revision: u64,
    reads: Cell<usize>,
    wake: Option<Wake>,
    race: bool,
    commands: Vec<u64>,
}
impl HostService for Actor {
    type Snapshot = u64;
    type Command = u64;
    fn snapshot(&self) -> u64 {
        self.reads.set(self.reads.get() + 1);
        self.snapshot
    }
    fn snapshot_revision(&self) -> Option<u64> {
        Some(self.revision)
    }
    fn send(&mut self, command: u64) {
        self.commands.push(command);
    }
    fn set_wake_callback(&mut self, wake: Wake) {
        self.wake = Some(wake);
    }
    fn poll(&mut self) -> bool {
        let changed = !self.pending.is_empty();
        for value in self.pending.drain(..) {
            self.operations.push(value);
            self.snapshot = value;
            self.revision += 1;
        }
        // Simulate a completion arriving after the last read in this drain.
        if std::mem::take(&mut self.race) {
            self.pending.push(101);
            self.wake.as_ref().unwrap()();
        }
        changed
    }
}
#[derive(Default)]
struct App {
    calls: usize,
    observed: u64,
    send: bool,
}
impl TreeServiceApp for App {
    type Snapshot = u64;
    type Command = u64;
    fn show(&mut self, ui: &mut Ui<'_>, services: &mut Services<u64, u64>) {
        self.calls += 1;
        self.observed = *services.snapshot();
        text(format!("Progress {}", self.observed)).show(ui);
        if std::mem::take(&mut self.send) {
            for command in [7, 8, 9] {
                services.send(command);
            }
        }
    }
}
fn install_wake(source: &mut TreeSource<TreeServiceView<App, Actor>>) -> Arc<AtomicUsize> {
    let scheduled = Arc::new(AtomicUsize::new(0));
    let count = scheduled.clone();
    source.set_wake_callback(Arc::new(move || {
        count.fetch_add(1, Ordering::Relaxed);
    }));
    assert!(!source.poll_async());
    assert_eq!(scheduled.load(Ordering::Relaxed), 1);
    scheduled
}

#[test]
fn burst_drains_operations_but_projects_only_final_state() {
    let mut test = TreeTester::new(TreeServiceView::new(App::default(), Actor::default()));
    let wakes = install_wake(&mut test.source);
    let before = test.view().app.calls;
    for value in 1..=100 {
        let actor = &mut test.source.view.services;
        actor.pending.push(value);
        actor.wake.as_ref().unwrap()();
    }
    assert_eq!(wakes.load(Ordering::Relaxed), 2);
    assert!(test.source.poll_async());
    test.frame();
    assert!(test.has_text("Progress 100"));
    assert_eq!(test.view().app.calls, before + 1);
    assert_eq!(
        test.view().services.operations,
        (1..=100).collect::<Vec<_>>()
    );
    assert_eq!(test.view().services.reads.get(), 2);

    test.source.view.services.race = true;
    assert!(!test.source.poll_async());
    assert_eq!(wakes.load(Ordering::Relaxed), 3);
    assert!(test.source.poll_async());
    test.frame();
    assert!(test.has_text("Progress 101"));
}

#[test]
fn async_commands_preserve_order_without_resettling_unchanged_snapshot() {
    let mut test = TreeTester::new(TreeServiceView::new(App::default(), Actor::default()));
    let calls = test.view().app.calls;
    test.source.update(|view| view.app.send = true);
    test.frame();
    assert_eq!(test.view().services.commands, [7, 8, 9]);
    assert_eq!(test.view().app.calls, calls + 1);
    test.frame();
    assert_eq!(test.view().services.commands, [7, 8, 9]);
    assert_eq!(test.view().app.calls, calls + 1);
}

#[test]
fn input_boundaries_preserve_repeated_clicks() {
    #[derive(Default)]
    struct Counter(usize);
    impl TreeView for Counter {
        fn show(&mut self, ui: &mut Ui<'_>) {
            if button("Increment").show(ui).clicked() {
                self.0 += 1;
            }
            text(self.0.to_string()).show(ui);
        }
    }
    let mut test = TreeTester::new(Counter::default());
    let target = test
        .semantics()
        .node_by_role(SemanticRole::Button, "Increment", None)
        .unwrap()
        .id;
    for _ in 0..3 {
        test.source.prepare_for_event(&mut test.text).unwrap();
        assert!(
            test.source
                .handle_semantic_action(SemanticAction::Click { target })
        );
    }
    test.frame();
    assert_eq!(test.view().0, 3);
    assert!(test.has_text("3"));
}

#[test]
fn concurrent_notifications_schedule_one_wake_until_poll() {
    let mut source = TreeSource::new(TreeServiceView::new(App::default(), Actor::default()));
    let scheduled = install_wake(&mut source);
    let wake = source.view().services.wake.clone().unwrap();
    std::thread::scope(|scope| {
        for _ in 0..8 {
            scope.spawn(|| {
                for _ in 0..100 {
                    wake();
                }
            });
        }
    });
    assert_eq!(scheduled.load(Ordering::Relaxed), 2);
    assert!(!source.poll_async());
    wake();
    assert_eq!(scheduled.load(Ordering::Relaxed), 3);
}

#[test]
fn conditional_async_load_settles_and_native_frame_observes_completion() {
    #[derive(Default)]
    struct Loader(usize);

    impl TreeServiceApp for Loader {
        type Snapshot = u64;
        type Command = u64;
        fn show(&mut self, ui: &mut Ui<'_>, services: &mut Services<u64, u64>) {
            self.0 += 1;
            if *services.snapshot() == 0 {
                services.send(42);
            }
            text(format!("Loaded {}", services.snapshot())).show(ui);
        }
    }

    let mut test = TreeTester::new(TreeServiceView::new(Loader::default(), Actor::default()));
    assert!(test.has_text("Loaded 0"));
    assert_eq!(test.view().services.commands, [42]);
    assert_eq!(test.view().app.0, 1);
    test.source.view.services.pending.push(42);
    assert!(test.source.poll_async());
    test.frame();
    assert_eq!(test.view().services.commands, [42]);
    assert!(test.has_text("Loaded 42"));
}

#[test]
fn failed_declarations_discard_commands_from_earlier_passes() {
    #[derive(Default)]
    struct Invalid(usize);

    impl TreeServiceApp for Invalid {
        type Snapshot = u64;
        type Command = u64;
        fn show(&mut self, ui: &mut Ui<'_>, services: &mut Services<u64, u64>) {
            self.0 += 1;
            match self.0 {
                1 => {
                    services.send(7);
                    ui.request_rebuild();
                }
                2 => {
                    services.send(8);
                    text("one").key("duplicate").show(ui);
                    text("two").key("duplicate").show(ui);
                }
                _ => services.send(9),
            }
        }
    }

    let mut source = TreeSource::new(TreeServiceView::new(Invalid::default(), Actor::default()));
    let mut text = TextContext::new();
    let mut scene = Scene::new();
    assert!(
        source
            .render_frame(&mut scene, &mut text, (400, 300), 1.)
            .is_err()
    );
    assert!(source.view().services.commands.is_empty());
    assert!(scene.flattened().commands.is_empty());
    source
        .render_frame(&mut scene, &mut text, (400, 300), 1.)
        .unwrap();
    assert_eq!(source.view().services.commands, [9]);
}
