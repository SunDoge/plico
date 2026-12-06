use plico::{
    Color, UiContext, component,
    widgets::{column, row},
};
use plico_renderer::{FrameSource, Scene, TextContext};
use plico_runtime::{HostView, Source};

struct SiblingLayout {
    rows: u64,
    resized: bool,
    resize_width: bool,
    stride: u64,
    painted: bool,
    depth: usize,
}

impl HostView for SiblingLayout {
    #[component]
    fn show(&mut self, cx: &mut UiContext<'_>) {
        self.show_at_depth(cx, self.depth);
    }
}

impl SiblingLayout {
    #[component]
    fn show_at_depth(&self, cx: &mut UiContext<'_>, depth: usize) {
        if depth > 0 {
            column(cx).width(400.).height(8192.).children(|cx| {
                self.show_at_depth(cx, depth - 1);
            });
            return;
        }
        row(cx).width(400.).height(8192.).children(|cx| {
            for group in 0..2_u64 {
                column(cx)
                    .key(group)
                    .width(192.)
                    .height(8192.)
                    .children(|cx| {
                        for item in 0..self.rows {
                            let changed =
                                self.resized && item > 0 && (item - 1).is_multiple_of(self.stride);
                            let (width, height) = match (self.resize_width, changed) {
                                (true, true) => (41., 12.),
                                (false, true) => (40., 13.),
                                _ if item == 0 => (80., 12.),
                                _ => (40., 12.),
                            };
                            let item = column(cx).key(item).width(width).height(height).shrink(0.);
                            if self.painted {
                                item.background(Color::Accent).end();
                            } else {
                                item.end();
                            }
                        }
                    });
            }
        });
    }
}

#[test]
fn simultaneous_sibling_resizes_match_a_fresh_layout() {
    let mut source = Source::new(SiblingLayout {
        rows: 32,
        resized: false,
        resize_width: false,
        stride: 4,
        painted: false,
        depth: 0,
    });
    let mut reference = Source::new(SiblingLayout {
        rows: 32,
        resized: true,
        resize_width: false,
        stride: 4,
        painted: false,
        depth: 0,
    });
    let mut text = TextContext::new();
    source.build_frame(&mut text, 400, 8192);
    reference.build_frame(&mut text, 400, 8192);
    let before = source.placed_nodes().last().unwrap().rect;
    source.update(|view| view.resized = true);
    source.build_frame(&mut text, 400, 8192);
    let actual = source.placed_nodes();
    let expected = reference.placed_nodes();
    assert_ne!(
        actual.last().unwrap().rect,
        before,
        "a leaf with unchanged height moves"
    );
    assert_eq!(actual.len(), expected.len());
    for (actual, expected) in actual.iter().zip(expected) {
        assert_eq!(actual.rect, expected.rect);
    }
    let stats = source.frame_diagnostics().backend;
    assert_eq!(stats.layout_runs, 1);
    assert!(stats.layout_cache_checks <= actual.len() * 2);
}

#[test]
fn dense_sibling_resizes_project_once_and_replace_cached_draws() {
    let fixture = |resized| SiblingLayout {
        rows: 256,
        resized,
        resize_width: true,
        stride: 2,
        painted: true,
        depth: 12,
    };
    let mut source = Source::new(fixture(false));
    let mut reference = Source::new(fixture(true));
    let mut text = TextContext::new();
    let mut scene = Scene::new();
    let mut expected = Scene::new();
    source
        .render_frame(&mut scene, &mut text, (400, 8192), 1.)
        .unwrap();
    let before = scene.flattened().commands;

    source.update(|view| view.resized = true);
    source
        .render_frame(&mut scene, &mut text, (400, 8192), 1.)
        .unwrap();
    reference
        .render_frame(&mut expected, &mut text, (400, 8192), 1.)
        .unwrap();
    let actual = scene.flattened().commands;
    assert_ne!(actual, before);
    assert_eq!(actual, expected.flattened().commands);
    let stats = source.frame_diagnostics().backend;
    assert_eq!(stats.layout_runs, 1);
    assert_eq!(stats.flatten_patches, 0);
    assert_eq!(stats.flatten_visits, source.placed_nodes().len());
}

#[test]
fn a_newly_visible_parent_covers_its_changed_child_once() {
    struct Expanding(bool);

    impl HostView for Expanding {
        #[component]
        fn show(&mut self, cx: &mut UiContext<'_>) {
            column(cx).width(100.).height(100.).children(|cx| {
                column(cx)
                    .width(if self.0 { 40. } else { 0. })
                    .height(20.)
                    .shrink(0.)
                    .children(|cx| {
                        column(cx)
                            .width(if self.0 { 18. } else { 12. })
                            .height(12.)
                            .background(Color::Accent)
                            .end();
                    });
                column(cx).width(100.).height(20.).end();
            });
        }
    }

    let mut source = Source::new(Expanding(false));
    let mut reference = Source::new(Expanding(true));
    let mut scene = Scene::new();
    let mut expected = Scene::new();
    let mut text = TextContext::new();
    source
        .render_frame(&mut scene, &mut text, (100, 100), 1.)
        .unwrap();
    let before = source.placed_nodes().len();
    source.update(|view| view.0 = true);
    source
        .render_frame(&mut scene, &mut text, (100, 100), 1.)
        .unwrap();
    reference
        .render_frame(&mut expected, &mut text, (100, 100), 1.)
        .unwrap();
    assert_eq!(source.placed_nodes().len(), before + 1);
    let bounds = |source: &Source<Expanding>| {
        source
            .placed_nodes()
            .iter()
            .map(|node| node.rect)
            .collect::<Vec<_>>()
    };
    assert_eq!(bounds(&source), bounds(&reference));
    assert_eq!(scene.flattened().commands, expected.flattened().commands);
    assert_eq!(source.frame_diagnostics().backend.flatten_patches, 1);
}

#[test]
#[ignore = "manual retained layout benchmark"]
fn profile_sibling_layout_invalidation() {
    use std::time::Instant;

    for (label, resize_width, stride, depth) in [
        ("height", false, 4, 0),
        ("width 1/16", true, 16, 0),
        ("width 1/8", true, 8, 0),
        ("width 1/4", true, 4, 0),
        ("width 1/2", true, 2, 0),
        ("width all", true, 1, 0),
        ("nested width 1/4", true, 4, 16),
        ("nested width 1/2", true, 2, 16),
        ("nested width all", true, 1, 16),
    ] {
        let mut source = Source::new(SiblingLayout {
            rows: 512,
            resized: false,
            resize_width,
            stride,
            painted: false,
            depth,
        });
        let mut text = TextContext::new();
        source.build_frame(&mut text, 400, 8192);
        let mut samples = Vec::new();
        let mut layout_samples = Vec::new();
        for i in 0..140 {
            source.update(|view| view.resized = i % 2 == 0);
            let start = Instant::now();
            source.build_frame(&mut text, 400, 8192);
            let stats = source.frame_diagnostics().backend;
            assert_eq!(stats.layout_runs, 1);
            if i >= 20 {
                samples.push(start.elapsed());
                layout_samples.push(stats.layout_micros);
            }
        }
        samples.sort_unstable();
        layout_samples.sort_unstable();
        let stats = source.frame_diagnostics().backend;
        eprintln!(
            "{label}: p50={:.3?} layout={}µs checks={} patches={}",
            samples[60], layout_samples[60], stats.layout_cache_checks, stats.flatten_patches,
        );
    }
}
