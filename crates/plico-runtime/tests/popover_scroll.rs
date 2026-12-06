use plico::prelude::*;
use plico_renderer::{PaintCommand, Point, Scene, SemanticRole, TextContext};
use plico_runtime::{HostView, Source};

struct View {
    popup: PopoverState,
    scroll: ScrollState,
    rows: usize,
    moving_anchor: bool,
    anchor_top: f32,
    overflow: bool,
}

impl View {
    fn new(rows: usize, moving_anchor: bool) -> Self {
        let mut popup = PopoverState::default();
        popup.open();
        Self {
            popup,
            scroll: ScrollState::default(),
            rows,
            moving_anchor,
            anchor_top: 55.,
            overflow: false,
        }
    }
}

impl HostView for View {
    #[component]
    fn show(&mut self, cx: &mut UiContext) {
        let anchor = cx.popover_anchor("menu");
        if !self.moving_anchor {
            column(cx)
                .popover_anchor(anchor)
                .absolute(190., 55.)
                .width(62.)
                .height(20.)
                .end();
        }
        column(cx)
            .width(150.)
            .height(140.)
            .scroll_y(true)
            .track_scroll(&self.scroll)
            .children(|cx| {
                if self.moving_anchor {
                    column(cx).height(self.anchor_top).shrink(0.).end();
                    column(cx)
                        .popover_anchor(anchor)
                        .width(62.)
                        .height(20.)
                        .shrink(0.)
                        .end();
                }
                for row in 0..self.rows {
                    column(cx).key(row).width(100.).height(22.).shrink(0.).end();
                }
            });
        popover_base(cx, anchor, &mut self.popup)
            .title("Popup")
            .panel_style(Style {
                width: Some(90.),
                height: Some(48.),
                ..Default::default()
            })
            .children(|cx| {
                text(cx, "Content");
                if self.overflow {
                    column(cx).absolute(360., 0.).width(12.).height(12.).end();
                }
            });
    }
}

fn bounds(source: &Source<View>) -> [f32; 4] {
    source
        .semantics()
        .node_by_role(SemanticRole::Dialog, "Popup", None)
        .unwrap()
        .bounds
}

fn text_transforms(scene: &Scene) -> Vec<[f64; 6]> {
    scene
        .flattened()
        .commands
        .iter()
        .filter_map(|command| match command {
            PaintCommand::Paragraph { transform, .. }
            | PaintCommand::MovingParagraph { transform, .. }
            | PaintCommand::GlyphRun { transform, .. } => Some(transform.as_coeffs()),
            _ => None,
        })
        .collect()
}

#[test]
fn scroll_reuses_popup_size_and_matches_a_fresh_layout() {
    for (moving_anchor, flips) in [(false, false), (true, false), (true, true)] {
        let height = if flips { 160 } else { 190 };
        let sources = &mut std::array::from_fn::<_, 2, _>(|_| {
            let mut view = View::new(12, moving_anchor);
            if flips {
                view.anchor_top = 110.;
            }
            Source::new(view)
        });
        let mut contexts = [TextContext::new(), TextContext::new()];
        let mut scenes = [Scene::new(), Scene::new()];
        for index in 0..2 {
            sources[index]
                .render_frame(&mut scenes[index], &mut contexts[index], (340, height), 1.)
                .unwrap();
        }
        let initial = bounds(&sources[0]);
        for (step, offset) in [16., 33., 0.].into_iter().enumerate() {
            for index in 0..2 {
                sources[index].update(|view| view.scroll.scroll_to(0., offset));
                let width = if index == 0 {
                    340
                } else {
                    341 + (step % 2) as u32
                };
                sources[index]
                    .render_frame(
                        &mut scenes[index],
                        &mut contexts[index],
                        (width, height),
                        1.,
                    )
                    .unwrap();
            }
            let after = bounds(&sources[0]);
            assert_eq!(after, bounds(&sources[1]));
            let transforms = text_transforms(&scenes[0]);
            assert!(!transforms.is_empty());
            assert_eq!(transforms, text_transforms(&scenes[1]));
            let [left, top, right, bottom] = after;
            for y in [(top + bottom) * 0.5, top - 1.] {
                let point = Point {
                    x: f64::from(left + right) * 0.5,
                    y: f64::from(y),
                };
                assert_eq!(sources[0].hit_test(point), sources[1].hit_test(point));
            }
            if moving_anchor {
                let stats = sources[0].frame_diagnostics().backend;
                assert!(stats.flatten_visits <= sources[0].placed_nodes().len() + 8);
                assert_eq!(stats.portal_layout_runs, 1);
                assert_eq!(stats.layout_runs, 1);
            }
            assert_eq!(sources[1].frame_diagnostics().backend.portal_layout_runs, 0);
            if flips {
                if offset == 33. {
                    assert!(after[1] > initial[1], "the panel should switch sides");
                } else if offset == 0. {
                    assert_eq!(after, initial);
                }
            } else if moving_anchor {
                assert_eq!(
                    after,
                    [
                        initial[0],
                        initial[1] - offset,
                        initial[2],
                        initial[3] - offset
                    ]
                );
            } else {
                assert_eq!(after, initial);
                assert_eq!(sources[0].frame_diagnostics().backend.layout_runs, 0);
            }
        }
    }
}

#[test]
fn scrolling_popup_with_overflow_uses_full_layout() {
    let mut view = View::new(16, true);
    view.overflow = true;
    let mut source = Source::new(view);
    let mut scene = Scene::new();
    let mut text = TextContext::new();
    source
        .render_frame(&mut scene, &mut text, (340, 190), 1.)
        .unwrap();
    let [left, top, right, bottom] = bounds(&source);

    source.update(|view| view.scroll.scroll_to(0., 16.));
    source
        .render_frame(&mut scene, &mut text, (340, 190), 1.)
        .unwrap();

    assert_eq!(bounds(&source), [left, top - 16., right, bottom - 16.]);
    let stats = source.frame_diagnostics().backend;
    assert_eq!(stats.layout_runs, 1);
    assert_eq!(stats.portal_layout_runs, 0);
}

#[test]
#[ignore = "release benchmark"]
fn profile_open_popup_during_unrelated_scroll() {
    profile_popup_scroll(false);
}

#[test]
#[ignore = "release benchmark"]
fn profile_open_popup_with_scrolling_anchor() {
    profile_popup_scroll(true);
}

fn profile_popup_scroll(moving_anchor: bool) {
    use std::{hint::black_box, time::Instant};

    for rows in [128, 2048] {
        let mut source = Source::new(View::new(rows, moving_anchor));
        let mut scene = Scene::new();
        let mut text = TextContext::new();
        source
            .render_frame(&mut scene, &mut text, (340, 190), 1.)
            .unwrap();
        let original = bounds(&source);
        let mut samples = Vec::with_capacity(80);
        let mut layouts = 0;
        let mut portal_layouts = 0;
        let mut placed = 0;
        for round in 0..92 {
            let offset = if round % 2 == 0 { 33. } else { 21. };
            source.update(|view| view.scroll.scroll_to(0., offset));
            let start = Instant::now();
            source
                .render_frame(&mut scene, &mut text, (340, 190), 1.)
                .unwrap();
            let elapsed = start.elapsed();
            let mut expected = original;
            if moving_anchor {
                expected[1] -= offset;
                expected[3] -= offset;
            }
            assert_eq!(bounds(&source), expected);
            if round >= 12 {
                samples.push(black_box(elapsed));
                let stats = source.frame_diagnostics().backend;
                layouts += stats.layout_runs;
                portal_layouts += stats.portal_layout_runs;
                placed += stats.flatten_visits;
            }
        }
        samples.sort_unstable();
        eprintln!(
            "{rows} rows with one popup, {layouts} layout calls ({portal_layouts} portal only), {placed} placed nodes: p50 {:?}, p95 {:?}",
            samples[40], samples[76]
        );
    }
}
