use plico::{
    UiContext, component,
    widgets::{column, row},
};
use plico_renderer::{FrameSource, TextContext};
use plico_runtime::{HostView, Source};

struct SiblingLayout {
    rows: u64,
    resized: bool,
    resize_width: bool,
}

impl HostView for SiblingLayout {
    #[component]
    fn show(&mut self, cx: &mut UiContext<'_>) {
        row(cx).width(400.).height(8192.).children(|cx| {
            for group in 0..2_u64 {
                column(cx)
                    .key(group)
                    .width(192.)
                    .height(8192.)
                    .children(|cx| {
                        for item in 0..self.rows {
                            let changed = self.resized && item % 4 == 1;
                            let (width, height) = match (self.resize_width, changed) {
                                (true, true) => (41., 12.),
                                (false, true) => (40., 13.),
                                _ if item == 0 => (80., 12.),
                                _ => (40., 12.),
                            };
                            column(cx)
                                .key(item)
                                .width(width)
                                .height(height)
                                .shrink(0.)
                                .end();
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
    });
    let mut reference = Source::new(SiblingLayout {
        rows: 32,
        resized: true,
        resize_width: false,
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
#[ignore = "manual retained layout benchmark"]
fn profile_sibling_layout_invalidation() {
    use std::time::Instant;

    for (label, resize_width) in [("height", false), ("width", true)] {
        let mut source = Source::new(SiblingLayout {
            rows: 512,
            resized: false,
            resize_width,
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
            "{label}: 1024 siblings, 256 dirty leaves: p50={:.3?} layout={}µs checks={} patches={}",
            samples[60], layout_samples[60], stats.layout_cache_checks, stats.flatten_patches,
        );
    }
}
