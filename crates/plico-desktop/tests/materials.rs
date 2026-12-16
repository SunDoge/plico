#![cfg(feature = "wgpu")]
//! Material regressions against a deliberately detailed synthetic backdrop.
use plico::{BackdropBlur, Elevation, ScrollEdgeSide};
use plico_desktop::capture;
use plico_renderer::FrameSource;
use plico_tree::{TreeSource, TreeView, prelude::*};

#[derive(Default)]
struct Probe {
    material: LiquidGlass,
    monochrome: bool,
}
impl TreeView for Probe {
    fn show(&mut self, ui: &mut Ui<'_>) {
        column()
            .position(plico::Position::Relative)
            .size_full()
            .show(ui, |ui| {
                for y in 0..12 {
                    for x in 0..16 {
                        ui.keyed((y * 16 + x) as u64, |ui| {
                            column()
                                .absolute((x * 20) as f32, (y * 20) as f32)
                                .width(20.)
                                .height(20.)
                                .background(Color::Literal(if (x + y) % 2 == 0 {
                                    if self.monochrome { 0x303030 } else { 0x334d6c }
                                } else {
                                    if self.monochrome { 0xeeeeee } else { 0xf2c99d }
                                }))
                                .show(ui, |_| {});
                        });
                    }
                }
                column()
                    .absolute(40., 40.)
                    .width(240.)
                    .height(160.)
                    .radius(18.)
                    .corner_smoothing(1.)
                    .elevation(Elevation::PANEL)
                    .material(self.material)
                    .show(ui, |_| {});
            });
    }
}
#[test]
#[ignore = "requires system fonts and a working wgpu adapter"]
fn curved_edges_refract_detailed_background_while_center_and_shadow_contract_remain_stable() {
    let render = |refraction| {
        let mut source = TreeSource::new(Probe {
            material: LiquidGlass {
                refraction,
                ..Default::default()
            },
            monochrome: false,
        });
        let options = plico_desktop::CaptureOptions::new(320, 240);
        let mut scene = plico_renderer::Scene::new();
        source
            .render_frame(
                &mut scene,
                &mut plico_renderer::TextContext::new(),
                (320, 240),
                1.,
            )
            .unwrap();
        let shadows = scene
            .flattened()
            .commands
            .iter()
            .filter(|command| matches!(command, plico_renderer::PaintCommand::BoxShadow { .. }))
            .count();
        assert_eq!(shadows, 2);
        capture(&mut source, options).unwrap()
    };
    let flat = render(0.);
    let curved = render(1.6);
    let pixel = |frame: &plico_desktop::CapturedFrame, x: usize, y: usize| {
        frame.rgba()[(y * 320 + x) * 4..(y * 320 + x) * 4 + 4].to_vec()
    };
    let changed = (48..76)
        .flat_map(|x| (88..152).map(move |y| (x, y)))
        .filter(|&(x, y)| pixel(&flat, x, y) != pixel(&curved, x, y))
        .count();
    assert!(
        changed > 500,
        "flat-edge refraction is missing: {changed} changed pixels"
    );
    for y in 108..132 {
        for x in 140..180 {
            assert_eq!(
                pixel(&flat, x, y),
                pixel(&curved, x, y),
                "lens changed the flat center"
            );
        }
    }
    assert_eq!(
        curved,
        render(1.6),
        "idle glass must not shimmer between captures"
    );
}

#[test]
#[ignore = "requires system fonts and a working wgpu adapter"]
fn optical_lens_magnifies_the_center_and_separates_colors_at_the_bevel() {
    let render = |refraction| {
        let mut source = TreeSource::new(Probe {
            material: LiquidGlass {
                refraction,
                ..LiquidGlass::lens()
            },
            monochrome: true,
        });
        capture(&mut source, plico_desktop::CaptureOptions::new(320, 240)).unwrap()
    };
    let flat = render(0.);
    let lens = render(1.);
    let at = |x: usize, y: usize| (320 * y + x) * 4;
    // A displaced interior checker boundary stays neutral, while the bevel splits RGB.
    let mut interior_changes = 0;
    let mut colored_bevel = 0;
    for y in 65..175 {
        for x in 40..280 {
            let i: usize = at(x, y);
            let rgb = &lens.rgba()[i..i + 3];
            if (68..252).contains(&x) {
                assert!(rgb[0].abs_diff(rgb[2]) <= 2);
                interior_changes += usize::from(rgb[0].abs_diff(flat.rgba()[i]) > 30);
            } else {
                colored_bevel += usize::from(rgb[0].abs_diff(rgb[2]) > 12);
            }
        }
    }
    assert!(
        interior_changes > 200,
        "magnified pixels: {interior_changes}"
    );
    assert!(colored_bevel > 10, "dispersive pixels: {colored_bevel}");
}

#[derive(Default)]
struct EdgeProbe {
    side: Option<ScrollEdgeSide>,
}
impl TreeView for EdgeProbe {
    fn show(&mut self, ui: &mut Ui<'_>) {
        column()
            .position(Position::Relative)
            .size_full()
            .show(ui, |ui| {
                for y in 0..12 {
                    for x in 0..16 {
                        ui.keyed((y * 16 + x) as u64, |ui| {
                            column()
                                .absolute((x * 20) as f32, (y * 20) as f32)
                                .width(20.)
                                .height(20.)
                                .background(Color::Literal(if (x + y) % 2 == 0 {
                                    0x202020
                                } else {
                                    0xf0f0f0
                                }))
                                .show(ui, |_| {});
                        });
                    }
                }
                let options = BackdropBlur {
                    radius: if self.side.is_some() { 8. } else { 0. },
                    ..Default::default()
                };
                if let Some(side) = self.side {
                    scroll_edge(side, options)
                        .absolute(0., 0.)
                        .size_full()
                        .show(ui)
                        .unwrap();
                } else {
                    backdrop_blur(options)
                        .absolute(0., 0.)
                        .size_full()
                        .show(ui)
                        .unwrap();
                }
            });
    }
}
#[test]
#[ignore = "requires system fonts and a working wgpu adapter"]
fn typed_scroll_edges_blur_the_selected_side_and_preserve_the_opposite_side() {
    let render = |side| {
        let mut source = TreeSource::new(EdgeProbe { side });
        capture(&mut source, plico_desktop::CaptureOptions::new(320, 240)).unwrap()
    };
    let base = render(None);
    let red =
        |image: &plico_desktop::CapturedFrame, x: usize, y: usize| image.rgba()[(y * 320 + x) * 4];
    for (side, strong, weak) in [
        (ScrollEdgeSide::Top, (19, 0), (19, 239)),
        (ScrollEdgeSide::Bottom, (19, 239), (19, 0)),
        (ScrollEdgeSide::Left, (0, 19), (319, 19)),
        (ScrollEdgeSide::Right, (319, 19), (0, 19)),
    ] {
        let actual = render(Some(side));
        assert!(
            red(&actual, strong.0, strong.1).abs_diff(red(&base, strong.0, strong.1)) > 20,
            "{side:?} did not blur"
        );
        assert!(
            red(&actual, weak.0, weak.1).abs_diff(red(&base, weak.0, weak.1)) <= 1,
            "{side:?} changed its far edge"
        );
    }
}

#[derive(Default)]
struct ContourProbe {
    shader: Option<plico::ShaderAsset>,
    radius: f32,
    smoothing: f32,
}
impl TreeView for ContourProbe {
    fn show(&mut self, ui: &mut Ui<'_>) {
        column()
            .size_full()
            .position(Position::Relative)
            .background(Color::Literal(0))
            .show(ui, |ui| {
                if let Some(asset) = self.shader {
                    shader(&asset)
                        .absolute(16., 16.)
                        .width(96.)
                        .height(64.)
                        .values(&[
                            self.radius,
                            0.,
                            0.,
                            0.,
                            0.,
                            0.,
                            0.,
                            0.,
                            0.,
                            0.,
                            0.,
                            0.,
                            self.smoothing,
                        ])
                        .show(ui)
                        .unwrap();
                } else {
                    column()
                        .absolute(16., 16.)
                        .width(96.)
                        .height(64.)
                        .radius(self.radius)
                        .corner_smoothing(self.smoothing)
                        .background(Color::Literal(0xffffff))
                        .show(ui, |_| {});
                }
            });
    }
}
#[test]
#[ignore = "requires system fonts and a working wgpu adapter"]
fn glass_contour_matches_shared_mygo_geometry_including_cramped_corners() {
    let original = plico::materials::liquid_glass_shader()
        .source()
        .replace("fn plico_effect(", "fn material_effect(");
    let program = format!(
        "{original}\n{}",
        r#"
fn plico_effect(uv:vec2<f32>)->vec4<f32> {
    let size=plico.resolution_time_scale.xy/plico.resolution_time_scale.w;
    let radius=min(plico.values[0].x,min(size.x,size.y)*0.5);
    let field=glass_contour_field((uv-vec2<f32>(0.5))*size,size,radius,plico.values[3].x);
    let coverage=select(0.0,1.0,field<=0.0);
    return vec4<f32>(vec3<f32>(coverage),1.0);
}"#
    );
    let asset = plico::ShaderAsset::new(Box::leak(program.into_boxed_str())).read_backdrop();
    let render = |shader, radius, smoothing, scale| {
        let mut source = TreeSource::new(ContourProbe {
            shader,
            radius,
            smoothing,
        });
        capture(
            &mut source,
            plico_desktop::CaptureOptions {
                scale,
                ..plico_desktop::CaptureOptions::new(128, 96)
            },
        )
        .unwrap()
    };
    for (radius, smoothing, scale) in [
        (18., 1., 1.),
        (28., 1., 2.),
        (40., 1., 1.),
        (28., 0.5, 1.),
        (18., 0., 1.),
    ] {
        let expected = render(None, radius, smoothing, scale);
        let actual = render(Some(asset), radius, smoothing, scale);
        let mut wrong = 0;
        for (reference, field) in expected
            .rgba()
            .as_chunks::<4>()
            .0
            .iter()
            .zip(actual.rgba().as_chunks::<4>().0)
        {
            if (reference[0] >= 250 && field[0] < 128) || (reference[0] <= 5 && field[0] >= 128) {
                wrong += 1;
            }
        }
        assert!(
            wrong <= 8,
            "radius={radius}, smoothing={smoothing}, scale={scale}: {wrong} interior/exterior disagreements"
        );
    }
}

#[test]
#[ignore = "requires a working wgpu adapter"]
fn window_glass_preserves_compositor_alpha_and_opaque_scene_content() {
    struct WindowPane(LiquidGlass);
    impl TreeView for WindowPane {
        fn show(&mut self, ui: &mut Ui<'_>) {
            column().size_full().show(ui, |ui| {
                box_()
                    .absolute(120., 0.)
                    .size(120., 112.)
                    .background(Color::Literal(0x396aad))
                    .show(ui);
                column()
                    .absolute(8., 8.)
                    .size(224., 96.)
                    .radius(16.)
                    .material(self.0)
                    .show(ui, |_| {});
            });
        }
    }
    let render = |material| {
        let mut source = TreeSource::new(WindowPane(material)).with_transparent_background();
        capture(&mut source, plico_desktop::CaptureOptions::new(240, 112)).unwrap()
    };
    let glass = LiquidGlass::window();
    let frame = render(glass);
    let alpha = |x: usize, y: usize| frame.rgba()[(y * 240 + x) * 4 + 3];
    assert_eq!(alpha(0, 0), 0);
    assert!(alpha(56, 56).abs_diff((glass.frost * 255.).round() as u8) <= 2);
    assert!(alpha(56, 8) > alpha(56, 56));
    assert_eq!(alpha(180, 56), 255);
    for material in [
        LiquidGlass::regular(),
        glass.follow_preferences(plico::DisplayPreferences {
            reduce_transparency: true,
            ..Default::default()
        }),
    ] {
        assert_eq!(render(material).rgba()[(56 * 240 + 56) * 4 + 3], 255);
    }
}
