use std::sync::{
    Arc,
    atomic::{AtomicUsize, Ordering},
};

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
    source
        .render_frame(&mut scene, &mut text, (200, 100), 1.)
        .unwrap();
    source.update(|view| view.duplicate = true);
    let error = source
        .render_frame(&mut scene, &mut text, (200, 100), 1.)
        .unwrap_err();
    assert!(error.to_string().contains("1 duplicate UI keys"));
    assert!(error.to_string().contains("(ui.local)"));
    assert_eq!(source.view().observed, 1);

    source.update(|view| view.duplicate = false);
    source
        .render_frame(&mut scene, &mut text, (200, 100), 1.)
        .unwrap();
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
