use std::time::Duration;

use peniko::Brush;
use plico::{Animation, BoxSizing, Easing, Edges, percent};
use plico_renderer::PaintCommand;
use plico_tree::{Length, Size, TreeTester, prelude::*};

struct FlexDemo(fn(&mut Ui<'_>, bool), bool);

impl TreeView for FlexDemo {
    fn show(&mut self, ui: &mut Ui<'_>) {
        column()
            .align(Align::Start)
            .show(ui, |ui| (self.0)(ui, self.1));
    }
}

fn fixture(show: fn(&mut Ui<'_>, bool)) -> TreeTester<FlexDemo> {
    TreeTester::with_viewport(FlexDemo(show, false), Size::new(400., 300.))
}

fn bounds(ui: &TreeTester<FlexDemo>, label: &str) -> [f32; 4] {
    ui.find(label).unwrap().bounds
}

#[test]
fn flex_basis_auto_margin_self_alignment_and_four_edge_padding() {
    let ui = fixture(|ui, _| {
        row()
            .width(400.)
            .height(120.)
            .align(Align::Start)
            .padding_edges(Edges::new(10., 20., 30., 40.))
            .gap(20.)
            .show(ui, |ui| {
                column()
                    .flex_basis(80.)
                    .height(20.)
                    .group("First")
                    .show(ui, |_| {});
                column()
                    .flex_basis(60.)
                    .height(20.)
                    .margin_left(Length::Auto)
                    .align_self(Align::End)
                    .group("Last")
                    .show(ui, |_| {});
            });
    });
    assert_eq!(bounds(&ui, "First"), [40., 10., 120., 30.]);
    assert_eq!(bounds(&ui, "Last"), [320., 70., 380., 90.]);
}

#[test]
fn positioned_children_land_flush_after_a_fractional_start() {
    let mut ui = fixture(|ui, moved| {
        column().size(200., 100.).show(ui, |ui| {
            for (label, x, y) in [("Start", 0., 0.), ("End", 150.5, 74.5)] {
                let (x, y) = if moved { (x, y) } else { (55.25, 20.75) };
                column()
                    .key(label)
                    .absolute(x, y)
                    .size(49.5, 25.5)
                    .group(label)
                    .show(ui, |_| {});
            }
        });
    });
    ui.source.update(|view| view.1 = true);
    ui.frame();
    assert_eq!(bounds(&ui, "Start")[..2], [0., 0.]);
    assert_eq!(bounds(&ui, "End")[2..], [200., 100.]);
}

#[test]
fn right_bottom_insets_and_aspect_ratio() {
    let ui = fixture(|ui, _| {
        column().width(400.).height(200.).show(ui, |ui| {
            column()
                .absolute_bottom_right(10., 20.)
                .width(40.)
                .height(30.)
                .group("Pinned")
                .show(ui, |_| {});
            column()
                .width(percent(50.))
                .aspect_ratio(2.)
                .group("Ratio")
                .show(ui, |_| {});
        });
    });
    assert_eq!(bounds(&ui, "Pinned"), [350., 150., 390., 180.]);
    assert_eq!(bounds(&ui, "Ratio"), [0., 0., 200., 100.]);
}

#[test]
fn reversed_row_preserves_physical_order() {
    let ui = fixture(|ui, _| {
        row().width(200.).reverse(true).gap(10.).show(ui, |ui| {
            column()
                .width(40.)
                .height(30.)
                .group("Right")
                .show(ui, |_| {});
            column()
                .width(40.)
                .height(30.)
                .group("Left")
                .show(ui, |_| {});
        });
    });
    assert!(bounds(&ui, "Right")[0] > bounds(&ui, "Left")[0]);
}

#[test]
fn content_box_width_excludes_padding_and_border() {
    let ui = fixture(|ui, _| {
        column()
            .width(100.)
            .padding(10.)
            .border(2., Color::Border)
            .box_sizing(BoxSizing::ContentBox)
            .group("Content box")
            .show(ui, |ui| {
                column()
                    .width_full()
                    .height(20.)
                    .group("Inner width")
                    .show(ui, |_| {});
            });
    });
    assert_eq!(bounds(&ui, "Content box")[2], 124.);
    assert_eq!(bounds(&ui, "Inner width"), [12., 12., 112., 32.]);
}

#[test]
fn percentage_bounds_and_conditional_removal() {
    let mut ui = fixture(|ui, hidden| {
        row().width(400.).show(ui, |ui| {
            column()
                .width(percent(90.))
                .max_width(percent(60.))
                .height(30.)
                .group("Bounded")
                .show(ui, |_| {});
            if !hidden {
                column()
                    .width(30.)
                    .height(30.)
                    .group("Hidden")
                    .show(ui, |_| {});
            }
        });
    });
    assert_eq!(bounds(&ui, "Bounded")[2], 240.);
    assert!(ui.find("Hidden").is_some());
    ui.source.update(|view| view.1 = true);
    ui.frame();
    assert!(ui.find("Hidden").is_none());
    assert_eq!(bounds(&ui, "Bounded")[2], 240.);
}

#[test]
fn typed_percentage_and_edge_motion_use_virtual_clock() {
    let mut ui = fixture(|ui, expanded| {
        column().width(400.).height(160.).show(ui, |ui| {
            column()
                .width(percent(if expanded { 75. } else { 25. }))
                .height(100.)
                .padding_edges(Edges::all(if expanded { 30. } else { 10. }))
                .animate_style(Animation::tween(Duration::from_millis(240), Easing::Linear))
                .group("Animated")
                .show(ui, |ui| {
                    text("Content").show(ui);
                });
        });
    });
    assert_eq!(bounds(&ui, "Animated")[2], 100.);
    ui.source.update(|view| view.1 = true);
    ui.frame();
    ui.advance(Duration::from_millis(120));
    assert_eq!(bounds(&ui, "Animated")[2], 200.);
    assert_eq!(bounds(&ui, "Content")[0], 20.);
    ui.advance(Duration::from_millis(120));
    assert_eq!(bounds(&ui, "Animated")[2], 300.);
    assert!(!ui.frame_pending());
}

#[test]
fn shaped_text_baselines_align_across_sizes_and_padding() {
    let mut ui = fixture(|ui, _| {
        row()
            .width(400.)
            .height(80.)
            .align(Align::Baseline)
            .gap(12.)
            .show(ui, |ui| {
                column().padding_top(5.).show(ui, |ui| {
                    text("Small")
                        .font_size(12.)
                        .color(Color::Literal(0xff0000))
                        .show(ui);
                });
                text("Large")
                    .font_size(28.)
                    .color(Color::Literal(0x0000ff))
                    .show(ui);
            });
    });
    let scene = ui.scene.flattened();
    let baseline = |channel| {
        scene
            .commands
            .iter()
            .find_map(|command| match command {
                PaintCommand::GlyphRun {
                    brush: Brush::Solid(color),
                    glyphs,
                    transform,
                    ..
                } if color.components[channel] > 0.99 => {
                    let glyph = glyphs.first()?;
                    Some((*transform * kurbo::Point::new(f64::from(glyph.x), f64::from(glyph.y))).y)
                }
                _ => None,
            })
            .unwrap()
    };
    let (small, large) = (baseline(0), baseline(2));
    assert!((small - large).abs() < 1., "{small} vs {large}");
    ui.frame();
    assert_eq!(ui.source.tree.last_layout_runs(), 0);
}

#[test]
fn nested_grid_and_flex_relayout_after_style_edit_and_resize() {
    let mut ui = fixture(|ui, grown| {
        grid()
            .width_full()
            .grid_columns([fr(1.); 2])
            .show(ui, |ui| {
                row().width_full().height(80.).show(ui, |ui| {
                    column()
                        .width(if grown { 60. } else { 20. })
                        .height_full()
                        .show(ui, |ui| {
                            if !grown {
                                column()
                                    .absolute_bottom_right(4., 4.)
                                    .width(8.)
                                    .height(8.)
                                    .group("Absolute child")
                                    .show(ui, |_| {});
                            }
                        });
                    column()
                        .grow(1.)
                        .height(20.)
                        .group("Remaining width")
                        .show(ui, |_| {});
                });
                column().height(10.).group("Second track").show(ui, |_| {});
            });
    });

    assert_eq!(bounds(&ui, "Remaining width"), [20., 0., 200., 20.]);
    assert_eq!(bounds(&ui, "Absolute child"), [8., 68., 16., 76.]);
    ui.source.update(|view| view.1 = true);
    ui.frame();
    assert!(ui.find("Absolute child").is_none());
    assert_eq!(bounds(&ui, "Remaining width"), [60., 0., 200., 20.]);
    ui.resize(500, 300);
    assert_eq!(bounds(&ui, "Remaining width"), [60., 0., 250., 20.]);
    assert_eq!(bounds(&ui, "Second track")[0], 250.);
    ui.frame();
    assert_eq!(ui.source.tree.last_layout_runs(), 0);
}

#[test]
fn hidpi_normal_layout_still_rounds_to_logical_pixels() {
    use plico_renderer::FrameSource;

    let mut ui = fixture(|ui, _| {
        row().height(44.).align(Align::Center).show(ui, |ui| {
            column()
                .width(20.)
                .height(17.)
                .group("Centered")
                .show(ui, |_| {});
        });
    });
    let at_one_x = bounds(&ui, "Centered");
    assert_eq!(at_one_x[1], 14.);
    ui.source
        .render_frame(&mut ui.scene, &mut ui.text, (400, 300), 2.)
        .unwrap();
    assert_eq!(bounds(&ui, "Centered"), at_one_x);
}

#[test]
fn resizing_flexes_matches_fresh_layout_after_width_and_style_changes() {
    const LABEL: &str = "A responsive label with several words that can wrap";
    fn show(ui: &mut Ui<'_>, wide: bool) {
        row().width_full().align(Align::Start).show(ui, |ui| {
            column()
                .width(if wide { percent(72.) } else { percent(42.) })
                .group("Panel")
                .show(ui, |ui| {
                    text(LABEL).font_size(if wide { 18. } else { 14. }).show(ui);
                    box_()
                        .width_full()
                        .height(3.)
                        .background(Color::Accent)
                        .show(ui);
                });
            row().grow(1.).height(24.).group("Rest").show(ui, |_| {});
        });
    }
    let mut ui = fixture(show);
    for (width, wide) in [
        (220, false),
        (720, false),
        (720, true),
        (240, true),
        (400, false),
    ] {
        ui.source.update(|view| view.1 = wide);
        ui.resize(width, 300);
        ui.frame();
        let fresh = TreeTester::with_viewport(FlexDemo(show, wide), Size::new(width as f32, 300.));
        for label in ["Panel", LABEL, "Rest"] {
            assert_eq!(
                bounds(&ui, label),
                bounds(&fresh, label),
                "{width}, {wide}, {label}"
            );
        }
        let actual = ui.scene.flattened();
        let mut expected = fresh.scene.flattened();
        // Separate text contexts allocate distinct blob IDs for the same font.
        for (a, b) in actual.commands.iter().zip(expected.commands.iter_mut()) {
            if let (
                PaintCommand::GlyphRun { font: left, .. },
                PaintCommand::GlyphRun { font: right, .. },
            ) = (a, b)
            {
                assert!(left.data.as_ref() == right.data.as_ref());
                right.data = left.data.clone();
            }
        }
        assert_eq!(actual, expected, "{width}, {wide}");
    }
}

#[test]
fn text_probes_reuse_width_geometry_without_changing_final_baselines() {
    use plico_renderer::TextContext;
    use plico_tree::{BoxConstraints, Widget, WidgetSpec};
    let mut context = TextContext::new();
    let theme = Theme::light();
    let (mut label, _) = text("A label for measurement").font_size(14.).mount();
    let probe =
        |label: &mut plico_tree::widgets::TextWidget, context: &mut TextContext, width, height| {
            label
                .measure_intrinsic(
                    BoxConstraints::loose(Size::new(width, height)),
                    context,
                    &theme,
                )
                .unwrap()
        };
    let widths = [0., f32::INFINITY, 130.];
    let natural = widths.map(|width| probe(&mut label, &mut context, width, 500.));
    let first = context.take_text_stats();
    assert_eq!(first.fallbacks() + first.native, 3);
    for (width, (size, baselines)) in widths.into_iter().zip(natural) {
        let (clamped, b) = probe(&mut label, &mut context, width, 4.);
        assert_eq!(clamped, Size::new(size.width, 4.));
        assert_eq!(b, baselines);
    }
    let reused = context.take_text_stats();
    assert_eq!(reused.fallbacks() + reused.native, 0);
    assert_eq!(label.layout_baselines(), [None; 2]);
    text("A label for measurement")
        .font_size(24.)
        .update(&mut label);
    let larger = probe(&mut label, &mut context, f32::INFINITY, 500.);
    assert!(larger.0.width > natural[1].0.width);
    context.take_text_stats();
    context.clear_caches();
    assert_eq!(probe(&mut label, &mut context, f32::INFINITY, 500.), larger);
    let cleared = context.take_text_stats();
    assert_eq!(cleared.fallbacks() + cleared.native, 1);
}

#[test]
fn fitting_labels_reuse_natural_width_but_keep_width_sensitive_probes() {
    use plico_renderer::TextContext;
    use plico_tree::{BoxConstraints, Widget, WidgetSpec};
    let theme = Theme::light();
    let mut context = TextContext::new();
    let label = "A short label";
    for (spec, reusable) in [
        (text(label), true),
        (text(label).ellipsis(true), false),
        (text(label).text_align(Align::Center), false),
        (text("مرحبا"), false),
    ] {
        let (mut widget, _) = spec.mount();
        let mut measure = |width| {
            let geometry = widget
                .measure_intrinsic(
                    BoxConstraints::loose(Size::new(width, 500.)),
                    &mut context,
                    &theme,
                )
                .unwrap();
            let stats = context.take_text_stats();
            (geometry, stats.fallbacks() + stats.native)
        };
        let (natural, _) = measure(f32::INFINITY);
        for width in [400., 402., 398.] {
            let (actual, calls) = measure(width);
            if reusable {
                assert_eq!(actual, natural);
            }
            assert_eq!(calls == 0, reusable);
        }
        let (_, calls) = measure(natural.0.width / 2.);
        assert_eq!(calls, 1);
    }
}
