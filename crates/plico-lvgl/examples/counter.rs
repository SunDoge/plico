//! Minimal native-widget proof, not a second gallery.
use plico_lvgl::{Driver, Snapshot, TreeAdapter};
use plico_tree::{
    NodeId, Tree,
    prelude::*,
    widgets::{ButtonWidget, TextWidget},
};
use snafu::{OptionExt, ResultExt, Snafu};
use std::path::PathBuf;

#[derive(usage_rs::Cli)]
#[usage(about = "Plico immediate API on native LVGL widgets")]
struct Options {
    #[usage(long)]
    headless: bool,
    #[usage(long)]
    out: Option<PathBuf>,
}
#[derive(Debug, Snafu)]
enum Error {
    #[snafu(display("declaration contains duplicate keys"))]
    DuplicateKeys,
    #[snafu(display("backend failed: {source}"))]
    Backend { source: plico_lvgl::Error },
    #[snafu(display("LVGL snapshot allocation failed"))]
    Snapshot,
    #[snafu(display("snapshot write failed: {source}"))]
    Io { source: std::io::Error },
}
struct Counter {
    count: u32,
    extra: bool,
    disabled: bool,
    rows: Vec<u64>,
}
impl Counter {
    #[component]
    #[rustfmt::skip]
    fn show(&mut self, ui: &mut Ui<'_>) {
        column().padding(24.).gap(14.).width_full().show(ui, |ui| {
            text("Plico / LVGL").font_size(24.).show(ui);
            fmt!("Count: {}", self.count).show(ui);
            row().gap(12.).show(ui, |ui| {
                if button("Increment").disabled(self.disabled).primary().show(ui).clicked() {
                    self.count += 1;
                }
                if button("Toggle extra").show(ui).clicked() {
                    self.extra = !self.extra;
                }
            });
            if self.extra && button("Extra action").show(ui).clicked() {
                self.count += 10;
            }
            row().gap(12.).show(ui, |ui| {
                for id in &self.rows {
                    fmt!("Item {id}").key(*id).show(ui);
                }
            });
        });
    }
}

fn find_button(tree: &Tree, label: &str) -> NodeId {
    tree.find_widget::<ButtonWidget>(|widget| widget.label == label)
        .expect("declared button")
}

fn find_text(tree: &Tree, label: &str) -> NodeId {
    tree.find_widget::<TextWidget>(|widget| widget.content == label)
        .expect("declared text")
}

fn frame(tree: &mut Tree, app: &mut Counter, adapter: &mut TreeAdapter) -> Result<(), Error> {
    let before = (app.count, app.extra);
    if tree.declare(|ui| app.show(ui)).duplicate_keys != 0 {
        return Err(Error::DuplicateKeys);
    }
    if (app.count, app.extra) != before && tree.declare(|ui| app.show(ui)).duplicate_keys != 0 {
        return Err(Error::DuplicateKeys);
    }
    adapter.sync(tree).context(BackendSnafu)
}

fn main() -> Result<(), Error> {
    let options = Options::parse();
    // Upstream permits one LVGL initialization per process; all calls stay on
    // this thread. LVGL lays out and paints the retained native widgets.
    let driver = if options.headless {
        Driver::init(480, 360)
    } else {
        Driver::sdl(480, 360).context(IoSnafu)?
    };
    let mut tree = Tree::new();
    let mut app = Counter {
        count: 0,
        extra: false,
        disabled: false,
        rows: vec![1, 2],
    };
    let mut adapter = TreeAdapter::new(&driver).context(BackendSnafu)?;
    frame(&mut tree, &mut app, &mut adapter)?;
    if options.headless {
        let increment = find_button(&tree, "Increment");
        let original = adapter.object_id(increment);
        // Actual LVGL events run the registered callback, which queues
        // only a NodeId. App state changes in the next ordinary declaration.
        for _ in 0..3 {
            assert!(adapter.send_click(increment));
            assert_eq!(adapter.dispatch(&mut tree), 1);
            frame(&mut tree, &mut app, &mut adapter)?;
            assert_eq!(adapter.object_id(increment), original);
            assert_eq!(adapter.stats().created, 0);
            // Content updates reuse the native topology.
            assert_eq!(adapter.stats().reused, 0);
            assert_eq!(adapter.stats().removed, 0);
        }
        assert_eq!(app.count, 3);
        adapter.sync(&tree).context(BackendSnafu)?;
        assert_eq!(adapter.stats().style_updates, 0);
        assert_eq!(adapter.stats().text_updates, 0);
        assert_eq!(adapter.stats().created, 0);
        assert_eq!(adapter.stats().removed, 0);
        assert_eq!(adapter.stats().reused, 0);

        let item = find_text(&tree, "Item 1");
        let item_object = adapter.object_id(item);
        app.extra = true;
        app.rows.reverse();
        frame(&mut tree, &mut app, &mut adapter)?;
        assert_eq!(adapter.object_id(item), item_object);
        let second = find_text(&tree, "Item 2");
        assert!(adapter.bounds(item).unwrap()[0] > adapter.bounds(second).unwrap()[0]);
        let old_extra = find_button(&tree, "Extra action");
        adapter.send_click(old_extra);
        app.extra = false;
        frame(&mut tree, &mut app, &mut adapter)?;
        assert!(adapter.object_id(old_extra).is_none());
        app.extra = true;
        frame(&mut tree, &mut app, &mut adapter)?;
        assert_ne!(find_button(&tree, "Extra action"), old_extra);
        assert_eq!(adapter.dispatch(&mut tree), 0); // stale click cannot hit a remount

        app.disabled = true;
        frame(&mut tree, &mut app, &mut adapter)?;
        adapter.send_click(increment);
        assert_eq!(adapter.dispatch(&mut tree), 0);
        app.disabled = false;
        frame(&mut tree, &mut app, &mut adapter)?;
        let before = adapter.object_id(increment);
        // An unsupported control must fail before creating an inert substitute.
        let mut unsupported = Tree::new();
        unsupported.declare(|ui| {
            checkbox("Unsupported checkbox", &mut false).show(ui);
        });
        let mut probe = TreeAdapter::new(&driver).context(BackendSnafu)?;
        assert!(matches!(
            probe.sync(&unsupported),
            Err(plico_lvgl::Error::UnsupportedTreeWidget { .. })
        ));
        assert_eq!(probe.stats().created, 0);
        assert!(probe.bounds(unsupported.root()).is_none());
        assert_eq!(adapter.object_id(increment), before);
        println!(
            "PASS: native click round-trip, object reuse, no-op sync, keyed reorder, conditional unmount, stale events and disabled input"
        );
    } else {
        loop {
            let delay = driver.timer_handler();
            if driver.close_requested() {
                break;
            }
            if adapter.dispatch(&mut tree) > 0 {
                frame(&mut tree, &mut app, &mut adapter)?;
            }
            std::thread::sleep(std::time::Duration::from_millis(u64::from(
                delay.clamp(1, 16),
            )));
        }
        println!("window closed: count={}", app.count);
    }
    if let Some(path) = options.out {
        let snapshot = Snapshot::take().context(SnapshotSnafu)?;
        snapshot.write_png(&path).context(IoSnafu)?;
        println!("snapshot: {}", path.display());
    }
    Ok(())
}
