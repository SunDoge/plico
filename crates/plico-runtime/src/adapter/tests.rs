use super::Adapter;
use plico::widgets::{svg_source, text as ui_text};
use plico::{Engine, Kind, UiContext};
use plico_renderer::{TextContext, layout::PlacedNode};
use std::sync::Arc;

mod hover_regions;
mod modal_roots;
mod scroll_targets;
mod tab_order;

fn layout(
    adapter: &mut Adapter,
    engine: &mut Engine,
    text: &mut TextContext,
    width: u32,
    height: u32,
) -> Vec<PlacedNode> {
    adapter.update_retained(
        engine,
        text,
        width as f32,
        height as f32,
        &[],
        plico::Changes::STRUCTURE,
    );
    adapter.presented()
}

#[test]
fn semantic_action_reuses_presented_tree_then_publishes_new_focus() {
    use crate::{HostView, Source};
    use plico_renderer::{FrameSource, SemanticAction, SemanticRole};

    struct Form(bool);
    impl HostView for Form {
        fn show(&mut self, cx: &mut UiContext<'_>) {
            if self.0 {
                plico::widgets::button(cx).text("Save");
            }
        }
    }
    let mut source = Source::new(Form(true));
    let mut text = TextContext::new();
    source.set_semantics_enabled(true);
    source.try_build_frame(&mut text, 300, 200).unwrap();
    let before = source.semantic_snapshot().unwrap();
    let target = before
        .node_by_role(SemanticRole::Button, "Save", None)
        .unwrap()
        .id;
    let reuses = source.adapter.semantic.borrow().snapshot_reuses;
    assert!(source.handle_semantic_action(SemanticAction::Focus { target }));
    assert_eq!(source.adapter.semantic.borrow().snapshot_reuses, reuses + 1);
    assert_eq!(source.semantic_snapshot().unwrap().focus, Some(target));
    assert_ne!(before.focus, Some(target));

    source.update(|view| view.0 = false);
    source.try_build_frame(&mut text, 300, 200).unwrap();
    assert!(!source.handle_semantic_action(SemanticAction::Click { target }));
}

#[test]
fn retained_nodes_survive_reorder_and_are_recreated_after_remount() {
    let mut engine = Engine::default();
    let mut adapter = Adapter::default();
    let mut text = TextContext::new();
    let draw = |ui: &mut UiContext<'_>, ids: &[u64]| {
        for id in ids {
            ui_text(ui, "item").key(*id);
        }
    };

    engine.frame_declarations(|ui| draw(ui, &[1, 2])).unwrap();
    layout(&mut adapter, &mut engine, &mut text, 640, 780);
    let one = engine.find(engine.root(), 1u64).unwrap();
    let two = engine.find(engine.root(), 2u64).unwrap();
    let first = adapter.backend_id(one);
    let second = adapter.backend_id(two);

    engine.frame_declarations(|ui| draw(ui, &[2, 1])).unwrap();
    layout(&mut adapter, &mut engine, &mut text, 640, 780);
    assert_eq!(adapter.backend_id(one), first);
    assert_eq!(adapter.backend_id(two), second);
    assert_eq!(adapter.stats.created, 0);
    assert_eq!(adapter.stats.child_writes, 1);

    engine.frame_declarations(|ui| draw(ui, &[2])).unwrap();
    layout(&mut adapter, &mut engine, &mut text, 640, 780);
    assert_eq!(adapter.stats.removed, 1);
    assert!(adapter.backend_id(one).is_none());

    engine.frame_declarations(|ui| draw(ui, &[2, 1])).unwrap();
    layout(&mut adapter, &mut engine, &mut text, 640, 780);
    let new_one = engine.find(engine.root(), 1u64).unwrap();
    assert_ne!(new_one, one);
    assert_ne!(adapter.backend_id(new_one), first);
    assert_eq!(adapter.backend_id(two), second);
}

#[test]
fn full_layout_reconciles_removals_after_skipped_projection_frames() {
    let mut engine = Engine::default();
    let mut adapter = Adapter::default();
    let mut text = TextContext::new();
    engine
        .frame(|ui| {
            ui_text(ui, "Keep").key("keep");
            ui_text(ui, "Remove").key("remove");
        })
        .unwrap();
    layout(&mut adapter, &mut engine, &mut text, 300, 200);
    let removed = engine.find(engine.root(), "remove").unwrap();
    assert!(adapter.backend_id(removed).is_some());

    for _ in 0..2 {
        engine
            .frame(|ui| {
                ui_text(ui, "Keep").key("keep");
            })
            .unwrap();
    }
    layout(&mut adapter, &mut engine, &mut text, 300, 200);
    assert!(adapter.backend_id(removed).is_none());
    assert_eq!(adapter.stats.removed, 1);
}

#[test]
fn asset_cache_pruning_is_linear_and_keeps_recently_unmounted_sources() {
    const SOURCE: &str =
        r#"<svg viewBox="0 0 16 16"><path fill="currentColor" d="M0 0h16v16H0z"/></svg>"#;
    let mut engine = Engine::default();
    let mut adapter = Adapter::default();
    let mut text = TextContext::new();
    engine
        .frame(|ui| {
            svg_source(ui, SOURCE.to_owned());
        })
        .unwrap();
    layout(&mut adapter, &mut engine, &mut text, 300, 200);

    for color in 0..128 {
        super::cached_svg(
            &mut adapter.svg_cache,
            &mut adapter.stats,
            1,
            SOURCE,
            &plico::Style {
                foreground: plico::Color::Literal(color),
                ..Default::default()
            },
            engine.theme(),
        );
    }
    adapter.resource_generation = 32;
    adapter.stats = Default::default();
    adapter.prune_asset_caches();
    let variants = adapter.svg_cache[SOURCE].entries.len();
    assert_eq!(variants, 1, "only the live currentColor variant remains");
    assert_eq!(adapter.stats.resource_prune_visits, adapter.nodes.len());
    assert!(adapter.stats.resource_evictions >= 127);

    engine.frame(|_| {}).unwrap();
    layout(&mut adapter, &mut engine, &mut text, 300, 200);
    assert_eq!(
        adapter.svg_cache[SOURCE].entries.len(),
        1,
        "a just-unmounted asset stays warm"
    );
    adapter.resource_generation = adapter.resource_generation.wrapping_add(31);
    adapter.prune_asset_caches();
    assert!(adapter.svg_cache.is_empty());
}

#[test]
fn layout_cache_walk_reuses_one_iterative_stack() {
    let mut engine = Engine::default();
    let mut adapter = Adapter::default();
    let mut text = TextContext::new();
    engine
        .frame(|ui| {
            for id in 0_u64..64 {
                ui_text(ui, "row").key(id);
            }
        })
        .unwrap();
    layout(&mut adapter, &mut engine, &mut text, 800, 600);
    for retained in adapter.nodes.values_mut() {
        retained.layout = None;
    }
    adapter.layout_cache_scratch = Vec::with_capacity(128);
    let storage = adapter.layout_cache_scratch.as_ptr();
    let root = adapter.nodes[&engine.root()].id;
    adapter.cache_layout_subtree(root);
    assert!(adapter.nodes.values().all(|node| node.layout.is_some()));
    assert_eq!(adapter.layout_cache_scratch.as_ptr(), storage);

    for retained in adapter.nodes.values_mut() {
        retained.layout = None;
    }
    adapter.cache_layout_subtree(root);
    assert!(adapter.nodes.values().all(|node| node.layout.is_some()));
    assert_eq!(adapter.layout_cache_scratch.as_ptr(), storage);
}

#[test]
fn svg_cache_shares_only_color_independent_variants() {
    const INHERITED: &str =
        r#"<svg viewBox="0 0 16 16"><path fill="currentColor" d="M0 0h16v16H0z"/></svg>"#;
    const FIXED: &str = r#"<svg viewBox="0 0 16 16"><path fill="red" d="M0 0h16v16H0z"/></svg>"#;
    let mut cache = super::SvgCache::new();
    let mut stats = super::BackendStats::default();
    let mut lookup = |source, foreground, icon_mask| {
        let mut style = plico::Style {
            foreground: plico::Color::Literal(foreground),
            ..Default::default()
        };
        style.image_placement.icon_mask = icon_mask;
        super::cached_svg(
            &mut cache,
            &mut stats,
            1,
            source,
            &style,
            Default::default(),
        )
        .unwrap()
    };
    let mask = lookup(INHERITED, 0xff0000, true);
    assert!(Arc::ptr_eq(&mask, &lookup(INHERITED, 0x0000ff, true)));
    let red = lookup(INHERITED, 0xff0000, false);
    let blue = lookup(INHERITED, 0x0000ff, false);
    assert!(!Arc::ptr_eq(&red, &blue));
    assert!(!Arc::ptr_eq(&red, &mask));
    assert!(Arc::ptr_eq(&red, &lookup(INHERITED, 0xff0000, false)));
    let fixed = lookup(FIXED, 0xff0000, false);
    assert!(Arc::ptr_eq(&fixed, &lookup(FIXED, 0x0000ff, false)));
    assert!(Arc::ptr_eq(&fixed, &lookup(FIXED, 0x0000ff, true)));
    assert_eq!(stats.svg_parses, 4);
}

#[test]
#[ignore = "manual CPU profile"]
fn profile_svg_source_cache_hits() {
    use std::{hint::black_box, time::Instant};

    let mut cache = super::SvgCache::new();
    let mut stats = super::BackendStats::default();
    let style = plico::Style::default();
    let theme = plico::Theme::default();
    let long_body = r#"<path fill="red" d="M0 0h16v16H0z"/>"#.repeat(128);
    for (name, body) in [("icon", ""), ("illustration", long_body.as_str())] {
        let source = format!(
            r#"<svg viewBox="0 0 16 16">{body}<path fill="currentColor" d="M0 0h16v16H0z"/></svg>"#
        );
        let mut lookup = || {
            let source = black_box(source.as_str());
            super::cached_svg(&mut cache, &mut stats, 1, source, &style, theme)
        };
        assert!(lookup().is_some());
        let mut samples = [0.0; 21];
        const LOOKUPS: u32 = 32_768;
        for sample in &mut samples {
            let start = Instant::now();
            for _ in 0..LOOKUPS {
                black_box(lookup());
            }
            *sample = start.elapsed().as_nanos() as f64 / f64::from(LOOKUPS);
        }
        samples.sort_by(f64::total_cmp);
        eprintln!("{name},{} bytes,{:.1} ns/lookup", source.len(), samples[10]);
    }
    assert_eq!(stats.svg_parses, 2);
}

#[test]
#[ignore = "manual CPU profile"]
fn profile_linear_asset_cache_liveness() {
    fn median(values: &mut [f64]) -> f64 {
        values.sort_by(f64::total_cmp);
        values[values.len() / 2]
    }

    let mut engine = Engine::default();
    let mut adapter = Adapter::default();
    let mut text = TextContext::new();
    engine
        .frame(|ui| {
            for id in 0_u64..4_000 {
                ui_text(ui, "row").key(id);
            }
        })
        .unwrap();
    layout(&mut adapter, &mut engine, &mut text, 800, 600);
    let stale: Vec<Arc<str>> = (0..256)
        .map(|id| Arc::from(format!("<svg data-id='{id}'/>")))
        .collect();
    for source in &stale {
        super::cached_svg(
            &mut adapter.svg_cache,
            &mut adapter.stats,
            1,
            source,
            &plico::Style::default(),
            engine.theme(),
        );
    }
    adapter.resource_generation = 1;
    let mut nested = Vec::new();
    let mut linear = Vec::new();
    const ITERATIONS: usize = 10;
    for sample in 0..10 {
        let started = std::time::Instant::now();
        for _ in 0..ITERATIONS {
            if sample % 2 == 0 {
                for source in &stale {
                    std::hint::black_box(
                        adapter
                            .nodes
                            .values()
                            .any(|node| node.paint_key.kind == Kind::Svg && node.text == *source),
                    );
                }
            } else {
                adapter.prune_asset_caches();
                std::hint::black_box(&adapter.svg_cache);
            }
        }
        let elapsed = started.elapsed().as_secs_f64() * 1e6 / ITERATIONS as f64;
        if sample % 2 == 0 {
            nested.push(elapsed);
        } else {
            linear.push(elapsed);
        }
    }
    eprintln!(
        "4001 nodes / 256 stale assets us/pass: nested={:.2} linear={:.2}",
        median(&mut nested),
        median(&mut linear),
    );
}

#[test]
fn fine_grained_style_primitives_flow_into_placed_layout_and_paint() {
    use crate::testing::Tester;
    use plico::prelude::*;
    use plico_renderer::style::{CornerRadii, PaintFlags};

    struct View;
    impl crate::HostView for View {
        fn show(&mut self, ui: &mut UiContext<'_>) {
            column(ui)
                .width(240.)
                .height(80.)
                .radius_left(10.)
                .border_top(2., Color::Accent)
                .border_bottom(2., Color::Danger)
                .border_alpha(0.5)
                .background_gradient(180., Color::Panel, Color::Surface)
                .children(|ui| {
                    text(ui, "522 · 719")
                        .mono()
                        .line_height(1.5)
                        .letter_spacing(0.75);
                });
        }
    }

    let tester = Tester::new(View, 320, 200).unwrap();
    let placed = tester.placed_nodes();
    let card = placed
        .iter()
        .find(|n| n.paint.box_decoration.is_some())
        .expect("gradient card should be placed");
    assert_eq!(card.border_widths, [2., 0., 2., 0.]);
    assert_eq!(
        card.paint.border_radii,
        CornerRadii {
            top_left: 10.,
            top_right: 0.,
            bottom_right: 0.,
            bottom_left: 10.,
        }
    );
    assert!(card.paint.border.is_some());
    let theme = Theme::default();
    assert_eq!(
        card.paint
            .box_decoration
            .as_ref()
            .unwrap()
            .border_edge_colors,
        Some([
            Some(super::resolve(Color::Accent, theme).multiply_alpha(0.5)),
            None,
            Some(super::resolve(Color::Danger, theme).multiply_alpha(0.5)),
            None,
        ])
    );

    let code = placed
        .iter()
        .find(|n| n.paint.text.as_deref() == Some("522 · 719"))
        .expect("text node should be placed");
    assert_eq!(code.paint.line_height, Some((1.5, true)));
    assert_eq!(code.paint.letter_spacing, 0.75);
    assert!(code.paint.flags.contains(PaintFlags::TABULAR_NUMS));
}
