use std::sync::{
    Arc,
    atomic::{AtomicUsize, Ordering},
};

use plico_renderer::testing::draw_frame;
use plico_renderer::{FrameSource, Scene, TextContext};
use plico_tree::{RebuildHandle, Size, Tree, TreeTester, prelude::*};

#[derive(Default)]
struct RepeatedLocal {
    duplicate: bool,
    observed: u32,
}

impl TreeView for RepeatedLocal {
    #[component]
    fn show(&mut self, ui: &mut Ui<'_>) {
        for index in 0..=usize::from(self.duplicate) {
            ui.local(
                || 0,
                |state, _| {
                    if index == 0 {
                        self.observed = *state;
                        *state += 1;
                    } else {
                        *state = 999;
                    }
                },
            );
        }
    }
}

#[test]
fn duplicate_local_site_rejects_the_frame_without_overwriting_the_first_slot() {
    let mut source = TreeSource::new(RepeatedLocal::default());
    let mut scene = Scene::new();
    let mut text = TextContext::new();
    draw_frame(&mut source, &mut scene, &mut text, (200, 100), 1.);
    source.update(|view| view.duplicate = true);
    let error = source
        .render_frame(&mut scene, &mut text, (200, 100), 1.)
        .unwrap_err();
    assert!(error.to_string().contains("1 duplicate UI keys"));
    assert!(error.to_string().contains("(ui.local)"));
    assert_eq!(source.view().observed, 1);

    source.update(|view| view.duplicate = false);
    draw_frame(&mut source, &mut scene, &mut text, (200, 100), 1.);
    assert_eq!(source.view().observed, 2);
}

#[test]
fn nested_locals_keep_distinct_state_when_promoting_the_parent_slots() {
    let mut tree = Tree::new();
    for frame in 0..3 {
        let stats = tree.declare(|ui| {
            ui.local(
                || 10,
                |outer, ui| {
                    ui.local(
                        || 20,
                        |inner, _| {
                            assert_eq!(*inner, 20 + frame);
                            *inner += 1;
                        },
                    );
                    assert_eq!(*outer, 10 + frame);
                    *outer += 1;
                },
            );
        });
        assert_eq!(stats.duplicate_keys, 0);
        assert_eq!(stats.created, 0);
    }
}

#[derive(Default)]
struct Pair {
    hide_first: bool,
    clicks: [u32; 2],
}

impl TreeView for Pair {
    #[component]
    fn show(&mut self, ui: &mut Ui<'_>) {
        row().gap(12.).show(ui, |ui| {
            if !self.hide_first {
                ui.local(
                    || 0,
                    |count, ui| {
                        if button("First").key("button").width(90.).show(ui).clicked() {
                            *count += 1;
                        }
                        self.clicks[0] = *count;
                    },
                );
            }
            ui.local(
                || 0,
                |count, ui| {
                    if button("Second")
                        .key("button")
                        .width(110.)
                        .show(ui)
                        .clicked()
                    {
                        *count += 1;
                    }
                    self.clicks[1] = *count;
                },
            );
        });
    }
}

#[test]
fn local_children_are_independent_flex_items_and_keep_identity() {
    let mut test = TreeTester::with_viewport(Pair::default(), Size::new(280., 100.));
    assert_eq!(test.source.tree.last_created_nodes(), 3);
    let first = test.find("First").unwrap();
    let second = test.find("Second").unwrap();
    assert_eq!(first.bounds[2] - first.bounds[0], 90.);
    assert_eq!(second.bounds[0] - first.bounds[2], 12.);
    assert_eq!(second.bounds[2] - second.bounds[0], 110.);

    test.click_button("First");
    test.click_button("Second");
    assert_eq!(test.view().clicks, [1, 1]);
    test.source.update(|view| view.hide_first = true);
    test.frame();
    assert_eq!(test.find("Second").unwrap().id, second.id);
    test.click_button("Second");
    assert_eq!(test.view().clicks, [1, 2]);
}

struct Mount(Arc<AtomicUsize>);

impl Drop for Mount {
    fn drop(&mut self) {
        self.0.fetch_add(1, Ordering::Relaxed);
    }
}

struct MemoView {
    mounted: bool,
    show_local: bool,
    generation: u8,
    initialized: u32,
    drops: Arc<AtomicUsize>,
    handle: Option<RebuildHandle>,
}

impl TreeView for MemoView {
    #[component]
    fn show(&mut self, ui: &mut Ui<'_>) {
        if self.mounted {
            ui.memo(self.generation, |ui| {
                if self.show_local {
                    ui.local_async(
                        |handle| {
                            self.handle = Some(handle);
                            self.initialized += 1;
                            Mount(self.drops.clone())
                        },
                        |_, ui| {
                            text("Mounted").show(ui);
                        },
                    );
                }
            });
        }
    }
}

#[test]
fn memo_hits_preserve_state_but_unmounts_disable_async_wakes() {
    let drops = Arc::new(AtomicUsize::new(0));
    let wakes = Arc::new(AtomicUsize::new(0));
    let mut test = TreeTester::new(MemoView {
        mounted: true,
        show_local: true,
        generation: 0,
        initialized: 0,
        drops: drops.clone(),
        handle: None,
    });
    let original = test.view().handle.clone().unwrap();
    test.source.set_wake_callback(Arc::new({
        let wakes = wakes.clone();
        move || {
            wakes.fetch_add(1, Ordering::Relaxed);
        }
    }));

    test.source.request_rebuild();
    test.frame();
    assert_eq!(test.view().initialized, 1);
    assert_eq!(drops.load(Ordering::Relaxed), 0);
    let before = wakes.load(Ordering::Relaxed);
    original.request();
    assert_eq!(wakes.load(Ordering::Relaxed), before + 1);
    test.frame();

    test.source.update(|view| {
        view.generation += 1;
        view.show_local = false;
    });
    test.frame();
    assert_eq!(drops.load(Ordering::Relaxed), 1);
    let before = wakes.load(Ordering::Relaxed);
    original.request();
    assert_eq!(wakes.load(Ordering::Relaxed), before);

    test.source.update(|view| {
        view.generation += 1;
        view.show_local = true;
    });
    test.frame();
    assert_eq!(test.view().initialized, 2);
    test.source.update(|view| view.mounted = false);
    test.frame();
    assert_eq!(drops.load(Ordering::Relaxed), 2);
}

#[test]
fn derived_invalidates_on_edit_replacement_and_unmount() {
    use std::rc::Rc;
    #[component]
    fn ordered(ui: &mut Ui<'_>, source: &Versioned<Vec<u32>>, reverse: bool) -> Rc<Vec<u32>> {
        ui.derived((source.revision(), reverse), || {
            let mut numbers = source.get().clone();
            numbers.sort_unstable();
            if reverse {
                numbers.reverse();
            }
            numbers
        })
    }

    let mut tree = Tree::new();
    let mut source = Versioned::new(vec![3, 1]);
    let mut frame = |source: &Versioned<Vec<u32>>, reverse| {
        let mut out = None;
        tree.declare(|ui| out = Some(ordered(ui, source, reverse)));
        out.unwrap()
    };
    let first = frame(&source, false);
    assert!(Rc::ptr_eq(&first, &frame(&source, false)));
    assert_eq!(
        source.update(|v| {
            v.push(2);
            v.len()
        }),
        3
    );
    assert_eq!(*frame(&source, false), [1, 2, 3]);
    assert_eq!(*frame(&source, true), [3, 2, 1]);
    let other = Versioned::new(vec![4]);
    let result = frame(&other, true);
    assert_eq!(*result, [4]);
    let weak = Rc::downgrade(&result);
    drop(result);
    assert!(weak.upgrade().is_some());
    tree.declare(|_| {});
    assert!(weak.upgrade().is_none());
}

#[test]
fn derived_sites_keep_identity_across_conditionals_and_keyed_reordering() {
    #[component]
    fn show(ui: &mut Ui<'_>, first: bool, ids: [u32; 2]) {
        if first {
            let value = ui.derived((), || 99);
            assert_eq!(*value, 99);
        }
        let value = ui.derived((), || 42);
        assert_eq!(*value, 42);
        for id in ids {
            ui.keyed(id, |ui| {
                let value = ui.derived((), || id);
                assert_eq!(*value, id);
            });
        }
    }
    let mut tree = Tree::new();
    for first in [true, false, true] {
        let ids = if first { [1, 2] } else { [2, 1] };
        let stats = tree.declare(|ui| show(ui, first, ids));
        assert_eq!(stats.duplicate_keys, 0);
    }
}

#[test]
fn components_borrow_fresh_props_and_keep_local_state_per_site_and_key() {
    #[derive(Clone, Copy)]
    struct CounterProps<'a> {
        label: &'a str,
        step: usize,
    }

    #[derive(Default)]
    struct Counter(usize);

    impl Counter {
        fn show(&mut self, ui: &mut Ui<'_>, props: CounterProps<'_>) -> usize {
            text(props.label).show(ui);
            self.0 += props.step;
            self.0
        }
    }

    fn counter(props: CounterProps<'_>) -> impl Component<Response = usize> + '_ {
        component_view(move |ui| ui.local(Counter::default, |state, ui| state.show(ui, props)))
    }

    #[component]
    fn page(ui: &mut Ui<'_>, frame: usize, owned: &mut Counter) {
        let label = format!("Frame {frame}");
        let props = CounterProps {
            label: &label,
            step: frame,
        };
        let total = frame * (frame + 1) / 2;
        if frame != 2 {
            let transient = counter(props).show(ui);
            assert_eq!(transient, frame);
        }
        let current = counter(props).show(ui);
        assert_eq!(current, total);
        let explicit = owned.show(ui, props);
        assert_eq!(explicit, total);
        for id in if frame == 1 { [1, 2] } else { [2, 3] } {
            ui.keyed(id, |ui| {
                let value = counter(props).show(ui);
                assert_eq!(value, if id == 3 { total - 1 } else { total });
            });
        }
    }
    let mut tree = Tree::new();
    let mut owned = Counter::default();
    for frame in 1..=3 {
        assert_eq!(
            tree.declare(|ui| page(ui, frame, &mut owned))
                .duplicate_keys,
            0
        );
    }
}
