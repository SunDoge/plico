use plico_tree::testing::TestView;
use std::{sync::Arc, time::Duration};

use kurbo::{Point, Rect, Shape};
use plico::SvgAsset;
use plico_renderer::{
    FrameSource, PaintCommand, TextContext,
    style::TextAlign,
    text::{layout_text_styled, layout_text_styled_overflow},
};
use plico_tree::{Size, TreeTester, prelude::*};

static ICON: SvgAsset = SvgAsset::new(
    r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24"><path d="M2 2h20v20H2Z" fill="#6597ff"/></svg>"##,
);
const LONG: &str = "A longer notification label that must wrap inside its content box";
const SHORT: &str = "保存更改 Agjp";
const ACTION: &str = "Action label";

struct Controls {
    compact: bool,
    font: f32,
    checked: bool,
    tall: bool,
    long: bool,
}

impl TreeView for Controls {
    fn theme(&self) -> Theme {
        let mut theme = Theme::light();
        if self.compact {
            theme.metrics = Metrics::compact();
        }
        theme
    }

    fn show(&mut self, ui: &mut Ui<'_>) {
        column().align(Align::Start).gap(8.).show(ui, |ui| {
            if self.tall {
                button("Action")
                    .size(220., 80.)
                    .font_size(self.font)
                    .show(ui);
                let label = if self.long { LONG } else { SHORT };
                checkbox(label, &mut self.checked)
                    .width(220.)
                    .height(120.)
                    .font_size(self.font)
                    .show(ui);
            } else {
                switch("Notifications", &mut self.checked)
                    .font_size(self.font)
                    .show(ui);
                checkbox("Save automatically", &mut self.checked)
                    .font_size(self.font)
                    .show(ui);
                switch(LONG, &mut self.checked)
                    .font_size(self.font)
                    .width(200.)
                    .show(ui);
                button_base("Icon action")
                    .primary()
                    .align(Align::Center)
                    .gap(6.)
                    .show_children(ui, |ui| {
                        svg(&ICON).size(18., 18.).show(ui);
                        text(ACTION).font_size(self.font).show(ui);
                    });
            }
        });
    }
}

fn bounds<V: TreeView>(ui: &TreeTester<V>, name: &str) -> Rect {
    let [x0, y0, x1, y1] = ui.find(name).unwrap().bounds.map(f64::from);
    Rect::new(x0, y0, x1, y1)
}

fn label_layout(
    text: &mut TextContext,
    label: &str,
    font: f32,
    weight: f32,
    width: Option<f32>,
) -> Arc<parley::Layout<[u8; 4]>> {
    layout_text_styled(
        text,
        Arc::from(label),
        font,
        weight,
        false,
        None,
        TextAlign::Start,
        [0, 0, 0, 255],
        Arc::from([]),
        None,
        width,
    )
}

fn baselines(commands: &[PaintCommand], row: Rect) -> Vec<f64> {
    let mut ys = Vec::new();
    for command in commands {
        if let PaintCommand::GlyphRun {
            transform, glyphs, ..
        } = command
            && let Some(glyph) = glyphs.first()
        {
            let point = *transform * Point::new(f64::from(glyph.x), f64::from(glyph.y));
            if row.contains(point) {
                ys.push(point.y);
            }
        }
    }
    ys.sort_by(f64::total_cmp);
    ys.dedup_by(|a, b| (*a - *b).abs() < 0.01);
    ys
}

fn marker(commands: &[PaintCommand], row: Rect, size: [f64; 2]) -> Rect {
    commands
        .iter()
        .find_map(|command| {
            let PaintCommand::Fill {
                shape, transform, ..
            } = command
            else {
                return None;
            };
            let rect = transform.transform_rect_bbox(shape.bounding_box());
            (row.contains(rect.center())
                && (rect.x0 - row.x0).abs() < 1.
                && (rect.width() - size[0]).abs() < 1.
                && (rect.height() - size[1]).abs() < 1.)
                .then_some(rect)
        })
        .expect("control indicator fill")
}

fn svg_rect(commands: &[PaintCommand]) -> Rect {
    commands
        .iter()
        .find_map(|command| {
            let PaintCommand::Svg {
                document,
                transform,
            } = command
            else {
                return None;
            };
            let size = document.0.size();
            Some(transform.transform_rect_bbox(Rect::new(
                0.,
                0.,
                f64::from(size.width()),
                f64::from(size.height()),
            )))
        })
        .expect("painted SVG")
}

fn close(actual: f64, expected: f64) {
    assert!(
        (actual - expected).abs() < 1.,
        "expected {expected}, got {actual}"
    );
}

fn check_toggle(ui: &mut TreeTester<Controls>, label: &str, is_switch: bool, wraps: bool) {
    let row = bounds(ui, label);
    let unit = f64::from(ui.source.tree.theme().metrics.space(1));
    let size = if is_switch {
        [9. * unit, 5. * unit]
    } else {
        [4. * unit, 4. * unit]
    };
    let width = (row.width() - size[0] - 2. * unit).max(0.) as f32;
    let font = ui.view().font;
    let layout = label_layout(&mut ui.text, label, font, 400., Some(width));
    assert_eq!(layout.len() > 1, wraps);
    assert!(f64::from(layout.height()) <= row.height() + 1.);
    let scene = ui.scene.flattened();
    if layout.width() > width + 1. {
        assert!(
            scene.commands.iter().any(|command| {
                matches!(command, PaintCommand::PushClip { clip, transform }
                if transform.transform_rect_bbox(clip.bounding_box())
                    == Rect::new(row.x0 + size[0] + 2. * unit, row.y0, row.x1, row.y1))
            }),
            "the label must clip an unbreakable word to its content width"
        );
    }
    let ys = baselines(&scene.commands, row);
    assert_eq!(ys.len(), layout.len(), "{label} within {row:?}");
    let first = *layout.lines().next().unwrap().metrics();
    let origin = ys[0] - f64::from(first.baseline);
    close(origin + f64::from(layout.height()) / 2., row.center().y);
    close(
        marker(&scene.commands, row, size).center().y,
        origin + f64::from(first.line_height) / 2.,
    );
    for (y, line) in ys.into_iter().zip(layout.lines()) {
        close(y, origin + f64::from(line.metrics().baseline));
    }
}

fn check_controls(ui: &mut TreeTester<Controls>) {
    check_toggle(ui, "Notifications", true, false);
    check_toggle(ui, "Save automatically", false, false);
    check_toggle(ui, LONG, true, true);
    let scene = ui.scene.flattened();
    let label = ui.text_bounds(ACTION).unwrap();
    let font = ui.view().font;
    let layout = label_layout(&mut ui.text, ACTION, font, 400., None);
    let metrics = *layout.lines().next().unwrap().metrics();
    let ys = baselines(&scene.commands, label.inflate(0.5, 0.5));
    assert_eq!(ys.len(), 1);
    close(
        svg_rect(&scene.commands).center().y,
        ys[0] - f64::from(metrics.baseline) + f64::from(layout.height()) / 2.,
    );
}

#[test]
fn indicators_and_svg_labels_align_across_density_font_sizes_and_wrapping() {
    for compact in [false, true] {
        for font in [12., 16., 24., 32.] {
            let view = Controls {
                compact,
                font,
                checked: false,
                tall: false,
                long: false,
            };
            let mut ui = TreeTester::with_viewport(view, Size::new(480., 1000.));
            check_controls(&mut ui);
            ui.resize(320, 1200);
            check_controls(&mut ui);
        }
    }
}

#[test]
fn toggle_feedback_samples_the_display_clock_and_reverses_from_the_visible_state() {
    #[derive(Default)]
    struct Pair(bool);
    impl TreeView for Pair {
        fn show(&mut self, ui: &mut Ui<'_>) {
            column().show(ui, |ui| {
                switch("Switch", &mut self.0).indicator_only().show(ui);
                checkbox("Check", &mut self.0).indicator_only().show(ui);
            });
        }
    }

    let lead = Duration::from_millis(4);
    let mut reference = TreeTester::new(Pair::default());
    let rest = reference.scene.flattened();
    reference.source.update(|pair| pair.0 = true);
    reference.frame();
    reference.advance(lead);
    let moving = reference.scene.flattened();
    assert_ne!(moving.commands, rest.commands);
    // The moving disc must stay analytic without snapping to integer pixels.
    let knob = moving
        .commands
        .iter()
        .find_map(|command| {
            let PaintCommand::Fill { shape, .. } = command else {
                return None;
            };
            let rounded = shape.as_rounded_rect()?;
            (!shape.snaps_to_pixels() && rounded.width() == rounded.height()).then_some(rounded)
        })
        .expect("fractional switch knob");
    assert_eq!(knob.radii().top_left, knob.width() / 2.);
    assert_ne!(knob.rect().x0.fract(), 0.);

    let mut ui = TreeTester::new(Pair::default());
    ui.source.set_presentation_lead(lead);
    ui.source.update(|pair| pair.0 = true);
    ui.frame();
    assert_eq!(ui.scene.flattened().commands, moving.commands);
    ui.source.set_presentation_lead(Duration::ZERO);
    ui.source.update(|pair| pair.0 = false);
    ui.frame();
    assert_eq!(ui.scene.flattened().commands, moving.commands);
    ui.advance(Duration::from_millis(144));
    assert_eq!(ui.scene.flattened().commands, rest.commands);
    assert!(!ui.frame_pending());

    reference.advance(Duration::from_millis(140));
    ui.source.set_presentation_lead(lead);
    ui.source
        .tree
        .set_display_preferences(plico::DisplayPreferences {
            reduce_motion: true,
            ..Default::default()
        });
    ui.source.update(|pair| pair.0 = true);
    ui.frame();
    assert_eq!(
        ui.scene.flattened().commands,
        reference.scene.flattened().commands
    );
    assert!(!ui.frame_pending());
}

#[test]
fn paint_only_toggle_animation_keeps_alignment_without_layout() {
    let view = Controls {
        compact: true,
        font: 24.,
        checked: false,
        tall: false,
        long: false,
    };
    let mut ui = TreeTester::with_viewport(view, Size::new(480., 1000.));
    ui.source.update(|view| view.checked = true);
    ui.frame();
    for _ in 0..2 {
        ui.advance(Duration::from_millis(70));
        assert_eq!(ui.source.tree.last_layout_runs(), 0);
        check_controls(&mut ui);
    }
    assert!(!ui.frame_pending());
}

#[test]
fn paint_and_measure_use_the_content_width_of_padded_text() {
    let view = TestView(|ui| {
        column().align(Align::Start).show(ui, |ui| {
            column()
                .width(180.)
                .padding(20.)
                .group("Padded label")
                .show(ui, |ui| {
                    text(LONG).wrap(true).show(ui);
                });
        });
    });
    let mut ui = TreeTester::with_viewport(view, Size::new(300., 500.));
    let content = bounds(&ui, "Padded label").inset(-20.);
    let label = ui.text_bounds(LONG).unwrap();
    assert_eq!(label, content);
    let scene = ui.scene.flattened();
    let ys = baselines(&scene.commands, content);
    let font = f32::from(ui.source.tree.theme().metrics.font_size);
    let layout = label_layout(&mut ui.text, LONG, font, 400., Some(140.));
    assert!(layout.len() > 1);
    assert!(f64::from(layout.width()) <= content.width() + 1.);
    assert!(f64::from(layout.height()) <= content.height() + 1.);
    assert_eq!(ys.len(), layout.len());
    for (y, line) in ys.into_iter().zip(layout.lines()) {
        close(y, content.y0 + f64::from(line.metrics().baseline));
    }
}

#[test]
fn tall_controls_center_the_text_block_without_paint_frame_drift() {
    let view = Controls {
        compact: false,
        font: 16.,
        checked: false,
        tall: true,
        long: false,
    };
    let mut ui = TreeTester::with_viewport(view, Size::new(400., 500.));
    for long in [false, true] {
        ui.source.update(|view| view.long = long);
        ui.frame();
        ui.source.update(|view| view.checked = !view.checked);
        ui.frame();
        for _ in 0..6 {
            check_toggle(&mut ui, if long { LONG } else { SHORT }, false, long);
            let button = bounds(&ui, "Action");
            let scene = ui.scene.flattened();
            let ys = baselines(&scene.commands, button);
            let layout = label_layout(&mut ui.text, "Action", 16., 500., None);
            let first = *layout.lines().next().unwrap().metrics();
            assert_eq!(ys.len(), 1);
            close(
                ys[0] - f64::from(first.baseline) + f64::from(layout.height()) / 2.,
                button.center().y,
            );
            let start = scene
                .commands
                .iter()
                .find_map(|command| match command {
                    PaintCommand::GlyphRun {
                        transform, glyphs, ..
                    } => glyphs.first().and_then(|glyph| {
                        let origin =
                            *transform * Point::new(f64::from(glyph.x), f64::from(glyph.y));
                        button.contains(origin).then_some(origin.x)
                    }),
                    _ => None,
                })
                .unwrap();
            close(start + f64::from(layout.width()) / 2., button.center().x);
            ui.advance(Duration::from_millis(35));
        }
    }
}

#[test]
fn constrained_button_keeps_icon_size_one_line_and_accessible_name() {
    const LABEL: &str = "保存更改 — a long action label";
    let view = TestView(|ui| {
        column().align(Align::Start).show(ui, |ui| {
            button(LABEL)
                .icon(&ICON)
                .icon_size(16.)
                .font_size(16.)
                .size(140., 40.)
                .show(ui);
        });
    });

    let mut ui = TreeTester::with_viewport(view, Size::new(200., 120.));
    let button = bounds(&ui, LABEL);
    let scene = ui.scene.flattened();
    let svg = svg_rect(&scene.commands);
    assert_eq!(svg.width(), 16.);
    let ys = baselines(&scene.commands, button);
    assert_eq!(ys.len(), 1);
    let available = 140. - 24. - 16. - 6.;
    let layout = layout_text_styled_overflow(
        &mut ui.text,
        Arc::from(LABEL),
        16.,
        500.,
        false,
        0.,
        None,
        TextAlign::Start,
        [0, 0, 0, 255],
        Arc::from([]),
        None,
        Some(available),
        true,
    );
    assert!(layout.width() <= available + 1.);
    let first = *layout.lines().next().unwrap().metrics();
    close(
        svg.center().y,
        ys[0] - f64::from(first.baseline) + f64::from(layout.height()) / 2.,
    );
    assert_eq!(ui.find(LABEL).unwrap().label.as_deref(), Some(LABEL));
    assert!(scene.commands.iter().all(|command| {
        let PaintCommand::GlyphRun {
            glyphs, transform, ..
        } = command
        else {
            return true;
        };
        glyphs.iter().all(|glyph| {
            let origin = *transform * Point::new(f64::from(glyph.x), f64::from(glyph.y));
            origin.x >= svg.x1 && origin.x <= button.x1
        })
    }));
}

#[test]
fn retained_button_binds_replaces_and_removes_its_icon() {
    const SMALL: SvgAsset = SvgAsset::new(
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="8" height="8"><circle cx="4" cy="4" r="3"/></svg>"#,
    );
    let mut tree = plico_tree::Tree::new();
    let mut context = TextContext::new();
    let size = Size::new(200., 80.);
    for (frame, (asset, expected)) in [
        (None, None),
        (Some(&ICON), Some(24.)),
        (Some(&SMALL), Some(8.)),
        (None, None),
        (Some(&ICON), Some(24.)),
    ]
    .into_iter()
    .enumerate()
    {
        tree.declare(|ui| {
            let action = button("Save").key("save");
            let action = if let Some(asset) = asset {
                action.icon(asset)
            } else {
                action
            };
            action.show(ui);
        });
        if frame > 0 {
            assert_eq!(tree.last_created_nodes(), 0);
        }
        tree.layout(&mut context, size);
        let mut scene = plico_renderer::Scene::new();
        tree.paint(&mut scene, &mut context, size);
        let scene = scene.flattened();
        let icons = scene.commands.iter().filter_map(|cmd| match cmd {
            PaintCommand::Svg { document, .. } => Some(document.0.size().width()),
            _ => None,
        });
        assert!(icons.eq(expected), "frame {frame}");
    }
}

#[test]
fn buttons_share_parsed_icons_and_refresh_paint_only_tints() {
    const SYMBOL: SvgAsset = SvgAsset::new(
        r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 8 8"><circle cx="4" cy="4" r="3" fill="currentColor"/></svg>"#,
    );
    let mut tree = plico_tree::Tree::new();
    let mut context = TextContext::new();
    let size = Size::new(400., 120.);
    tree.set_theme(Theme::light());
    tree.declare(|ui| {
        row().show(ui, |ui| {
            for id in 0..2 {
                button("Icon").key(id).icon(&SYMBOL).show(ui);
            }
        });
    });
    tree.layout(&mut context, size);
    let mut icons = |tree: &mut plico_tree::Tree| {
        let mut scene = plico_renderer::Scene::new();
        tree.paint(&mut scene, &mut context, size);
        let scene = scene.flattened();
        let mut docs = scene.commands.iter().filter_map(|cmd| match cmd {
            PaintCommand::Svg { document, .. } => Some(document.0.clone()),
            _ => None,
        });
        let first = docs.next().unwrap();
        assert!(Arc::ptr_eq(&first, &docs.next().unwrap()));
        first
    };
    let light = icons(&mut tree);
    tree.set_theme(Theme::dark());
    let dark = icons(&mut tree);
    assert!(!Arc::ptr_eq(&light, &dark));
    tree.set_theme(Theme::light());
    assert!(Arc::ptr_eq(&light, &icons(&mut tree)));
}
