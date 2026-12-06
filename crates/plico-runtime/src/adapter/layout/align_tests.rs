use super::*;
use crate::{HostView, Source};
use plico::prelude::*;
use plico_renderer::FrameSource;

struct Switches(usize);

impl HostView for Switches {
    #[component]
    #[rustfmt::skip]
    fn show(&mut self, cx: &mut UiContext) {
        column(cx).width(240).height(200).scroll_y(true) + |cx| {
            for key in 0..self.0 {
                cx.keyed(key, |cx| {
                    switch(cx, "Show details", &mut false).width(160.).height(30.).shrink(0.);
                });
            }
        };
    }
}

#[test]
#[ignore = "manual CPU benchmark for aligning controls after a local scroll projection"]
fn profile_local_scroll_control_alignment() {
    use std::{hint::black_box, time::Instant};

    let mut source = Source::new(Switches(2_048));
    let mut text = TextContext::new();
    source.build_frame(&mut text, 260, 220);
    let adapter = &mut source.adapter;
    let index = adapter.control_align_indices[0];
    let node = &adapter.placed[index];
    let centered = node.content_origin;
    let layout = adapter.tree.layout(node.node_id).unwrap();
    let raw = [
        centered[0],
        node.rect[1] + layout.border.top + layout.padding.top,
    ];
    let patch = index..index + 1;
    let mut times = [Vec::with_capacity(160), Vec::with_capacity(160)];
    for step in 0..180 {
        for path in [step % 2, 1 - step % 2] {
            adapter.placed[index].content_origin = raw;
            let start = Instant::now();
            if path == 0 {
                let epoch = text.cache_generation();
                for slot in 0..adapter.control_align_indices.len() {
                    let index = adapter.control_align_indices[slot];
                    if !patch.contains(&index) || !adapter.align_projected_control(index, epoch) {
                        adapter.align_control_text(index, &mut text);
                    }
                }
            } else {
                adapter.align_controls(
                    &mut text,
                    &source.engine,
                    Some(std::slice::from_ref(&patch)),
                );
            }
            let elapsed = start.elapsed();
            assert_eq!(black_box(adapter.placed[index].content_origin), centered);
            if step >= 20 {
                times[path].push(elapsed);
            }
        }
    }
    for (label, samples) in ["all controls", "local"].into_iter().zip(&mut times) {
        samples.sort_unstable();
        eprintln!("{label}: p50 {:?} p95 {:?}", samples[80], samples[152]);
    }
}
