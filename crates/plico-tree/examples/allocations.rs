//! Allocation counts for retained declarations, independent of layout and paint.
use plico_tree::{Tree, TreeFrameStats, prelude::*, widgets::TextWidget};
use std::cell::Cell;

#[path = "../../../tests/support/counted_allocator.rs"]
mod counted_allocator;

#[global_allocator]
static ALLOCATOR: counted_allocator::Counted<true, true> = counted_allocator::Counted;

const COUNT: usize = 10_000;

fn declare(tree: &mut Tree, view: impl FnOnce(&mut Ui<'_>)) -> (TreeFrameStats, usize, usize) {
    counted_allocator::measure_thread(|| tree.declare(view))
}

fn rows(ui: &mut Ui<'_>, color: Color, edit: bool) {
    for index in 0..COUNT {
        column().key(index).width(120.).show(ui, |ui| {
            let label = if edit && index % 1000 == 0 {
                "edited"
            } else {
                "stable"
            };
            text(label).color(color).show(ui);
        });
    }
}

fn assert_reused(sample: &(TreeFrameStats, usize, usize)) {
    let (stats, calls, bytes) = sample;
    assert_eq!(
        (
            *calls,
            *bytes,
            stats.created,
            stats.removed,
            stats.duplicate_keys
        ),
        (0, 0, 0, 0, 0)
    );
}

fn matching_texts(tree: &Tree, matches: impl Fn(&str) -> bool) -> usize {
    let count = Cell::new(0);
    tree.find_widget::<TextWidget>(|text| {
        count.set(count.get() + usize::from(matches(&text.content)));
        false
    });
    count.get()
}

fn buffered(ui: &mut Ui<'_>, revision: usize) {
    for index in 0..COUNT {
        text_fmt(format_args!("Value: {:05}", index + revision))
            .key(index)
            .show(ui);
    }
}

fn derived_hits() {
    let source = Versioned::new((0..COUNT).collect::<Vec<_>>());
    let mut tree = Tree::new();
    let builds = Cell::new(0);
    let view = |ui: &mut Ui<'_>| {
        let order = ui.derived(source.revision(), || {
            builds.set(builds.get() + 1);
            source.get().iter().rev().copied().collect::<Vec<_>>()
        });
        std::hint::black_box(order);
    };
    tree.declare(view);
    let hit = declare(&mut tree, view);
    assert_eq!(builds.get(), 1);
    assert_reused(&hit);
    println!("derived hit: {hit:?}");
}

fn main() {
    derived_hits();
    let mut tree = Tree::new();
    let dark = Color::Literal(0x222222);
    let bright = Color::Literal(0x333333);
    let cold = declare(&mut tree, |ui| rows(ui, dark, false));
    assert_eq!(cold.0.created, 2 * COUNT);
    let second = declare(&mut tree, |ui| rows(ui, dark, false));
    let unchanged = declare(&mut tree, |ui| rows(ui, dark, false));
    let color = declare(&mut tree, |ui| rows(ui, bright, false));
    let edited = declare(&mut tree, |ui| rows(ui, bright, true));
    for sample in [&second, &unchanged, &color, &edited] {
        assert_reused(sample);
    }
    assert_eq!(matching_texts(&tree, |label| label == "edited"), 10);
    println!(
        "cold: {cold:?}
second: {second:?}
unchanged: {unchanged:?}
color: {color:?}
text edit: {edited:?}"
    );

    let labels: Vec<_> = (0..COUNT).map(|i| format!("Value: {i}")).collect();
    let mut strings = Tree::new();
    let formatted = |ui: &mut Ui<'_>| {
        for i in 0..COUNT {
            text(format!("Value: {i}")).key(i).show(ui);
        }
    };
    strings.declare(formatted);
    let format_each_frame = declare(&mut strings, formatted);
    assert!(format_each_frame.1 >= COUNT);
    assert_eq!(
        (format_each_frame.0.created, format_each_frame.0.removed),
        (0, 0)
    );
    let borrowed = declare(&mut strings, |ui| {
        for (i, label) in labels.iter().enumerate() {
            text(label.as_str()).key(i).show(ui);
        }
    });
    assert_reused(&borrowed);
    println!(
        "unchanged format!: {format_each_frame:?}
unchanged borrowed labels: {borrowed:?}"
    );

    let mut scratch = Tree::new();
    scratch.declare(|ui| buffered(ui, 0));
    let buffered_unchanged = declare(&mut scratch, |ui| buffered(ui, 0));
    let buffered_changed = declare(&mut scratch, |ui| buffered(ui, 20_000));
    assert_reused(&buffered_unchanged);
    assert_reused(&buffered_changed);
    assert_eq!(
        matching_texts(&scratch, |label| label.starts_with("Value: 2")),
        COUNT
    );
    println!(
        "unchanged buffer: {buffered_unchanged:?}
changed buffer (same capacity): {buffered_changed:?}"
    );
}

// Use the same workload as the standalone probe. The thread-local counter
// excludes libtest's own allocations while the sample is active.
#[test]
fn retained_declarations_reuse_allocations() {
    main();
}
