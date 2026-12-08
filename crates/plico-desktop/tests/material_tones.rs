#![cfg(feature = "wgpu")]
//! Material tone, contrast and reflection regressions.
use plico_renderer::FrameSource;
use plico_tree::{TreeSource, prelude::*};

#[test]
#[ignore = "requires a working wgpu adapter"]
fn regular_and_clear_glass_follow_mygo_tones_and_preserve_small_control_clarity() {
    use plico_renderer::{Scene, TextContext};
    struct ToneProbe {
        dark: bool,
        size: f32,
        background: u32,
        glass: LiquidGlass,
    }
    impl TreeView for ToneProbe {
        fn theme(&self) -> plico::Theme {
            if self.dark {
                plico::Theme::dark()
            } else {
                plico::Theme::light()
            }
        }
        fn show(&mut self, ui: &mut Ui<'_>) {
            column()
                .width(self.size)
                .height(self.size)
                .background(Color::Literal(self.background))
                .show(ui, |ui| {
                    column()
                        .size_full()
                        .radius(16.)
                        .material(self.glass)
                        .show(ui, |_| {});
                });
        }
    }
    let mut renderer = pollster::block_on(plico_wgpu::Renderer::new()).unwrap();
    let mut render = |dark, size, background, mut glass: LiquidGlass| {
        glass.rim = 0.;
        let mut source = TreeSource::with_clock(
            ToneProbe {
                dark,
                size,
                background,
                glass,
            },
            plico::VirtualClock::default(),
        );
        let mut text = TextContext::new();
        let mut scene = Scene::new();
        source
            .render_frame(&mut scene, &mut text, (size as u32, size as u32), 1.)
            .unwrap();
        renderer
            .render_scene(&scene, [size as u32, size as u32], [0.; 4], false)
            .unwrap()
    };
    for (dark, background, glass, expected) in [
        (false, 0x000000, LiquidGlass::regular(), 138u8),
        (false, 0xffffff, LiquidGlass::regular(), 255),
        (true, 0x000000, LiquidGlass::regular(), 38),
        (true, 0xffffff, LiquidGlass::regular(), 130),
        (false, 0x000000, LiquidGlass::clear(), 32),
        (true, 0x000000, LiquidGlass::clear(), 32),
    ] {
        let pixels = render(dark, 80., background, glass);
        let center = (40 * 80 + 40) * 4;
        assert!(
            pixels[center].abs_diff(expected) <= 1,
            "dark={dark}, background={background:x}: {} != {expected}",
            pixels[center]
        );
        assert_eq!(pixels[center + 3], 255);
    }
    for dark in [false, true] {
        let regular = LiquidGlass::regular();
        let clearer = LiquidGlass {
            clarity: 1.,
            ..regular
        };
        assert_eq!(
            render(dark, 80., 0x345678, regular),
            render(dark, 80., 0x345678, clearer),
            "clarity must not flatten small controls"
        );
        let opaque = render(dark, 240., 0x000000, regular);
        let clear = render(dark, 240., 0x000000, clearer);
        let center = (120 * 240 + 120) * 4;
        assert!(
            clear[center] < opaque[center],
            "large pane must become clearer"
        );
        assert!(clear[center].abs_diff(if dark { 26 } else { 51 }) <= 1);
    }
}

#[test]
#[ignore = "requires a working wgpu adapter"]
fn primary_glass_buttons_keep_default_theme_label_contrast() {
    use plico_renderer::{Scene, TextContext};
    struct Primary(plico::Theme);
    impl TreeView for Primary {
        fn theme(&self) -> plico::Theme {
            self.0
        }
        fn show(&mut self, ui: &mut Ui<'_>) {
            column()
                .width(120.)
                .height(40.)
                .background(Color::Panel)
                .show(ui, |ui| {
                    button("")
                        .aria_label("Primary")
                        .primary()
                        .width(120.)
                        .height(40.)
                        .radius(20.)
                        .material(LiquidGlass::regular())
                        .show(ui);
                });
        }
    }
    let luminance = |rgb: [u8; 3]| {
        let linear = |v: u8| {
            let v = f64::from(v) / 255.;
            if v <= 0.04045 {
                v / 12.92
            } else {
                ((v + 0.055) / 1.055).powf(2.4)
            }
        };
        linear(rgb[0]) * 0.2126 + linear(rgb[1]) * 0.7152 + linear(rgb[2]) * 0.0722
    };
    let mut renderer = pollster::block_on(plico_wgpu::Renderer::new()).unwrap();
    for preset in [
        plico::Theme::default(),
        plico::Theme::light(),
        plico::Theme::dark(),
    ] {
        let mut source = TreeSource::with_clock(Primary(preset), plico::VirtualClock::default());
        let mut text = TextContext::new();
        let mut scene = Scene::new();
        source
            .render_frame(&mut scene, &mut text, (120, 40), 1.)
            .unwrap();
        // The first frame installs the view's theme in the engine.
        let label = source.tree.theme().on_accent;
        assert_eq!(label, preset.on_accent);
        let pixels = renderer
            .render_scene(&scene, [120, 40], [0.; 4], false)
            .unwrap();
        let foreground = luminance([(label >> 16) as u8, (label >> 8) as u8, label as u8]);
        // Test the text's usable interior, including the reflection band;
        // antialiased capsule borders do not belong to the label background.
        for y in 10..30 {
            for x in 20..100 {
                let i = (y * 120 + x) * 4;
                let background = luminance([pixels[i], pixels[i + 1], pixels[i + 2]]);
                let ratio =
                    (background.max(foreground) + 0.05) / (background.min(foreground) + 0.05);
                assert!(
                    ratio >= 4.5,
                    "primary label contrast {ratio} at ({x},{y}), foreground #{label:06x}, background {:?}",
                    &pixels[i..i + 3]
                );
            }
        }
    }
}

#[test]
#[ignore = "requires a working wgpu adapter"]
fn glass_reflection_tracks_colors_outside_the_pane() {
    use plico_renderer::{Scene, TextContext};

    struct Reflection(u32);
    impl TreeView for Reflection {
        fn show(&mut self, ui: &mut Ui<'_>) {
            column()
                .width(140.)
                .height(80.)
                .background(Color::Literal(0x101014))
                .show(ui, |ui| {
                    column()
                        .absolute(0., 0.)
                        .width(140.)
                        .height(20.)
                        .background(Color::Literal(self.0))
                        .show(ui, |_| {});
                    column()
                        .absolute(0., 60.)
                        .width(140.)
                        .height(20.)
                        .background(Color::Literal(0x438aff))
                        .show(ui, |_| {});
                    grid()
                        .absolute(10., 20.)
                        .width(120.)
                        .height(40.)
                        .radius(20.)
                        .material(LiquidGlass::reflection())
                        .show(ui, |_| {});
                });
        }
    }

    let mut renderer = pollster::block_on(plico_wgpu::Renderer::new()).unwrap();
    let mut source = TreeSource::with_clock(Reflection(0), plico::VirtualClock::default());
    let mut scene = Scene::new();
    let mut text = TextContext::new();
    let size = [900, 700];
    let mut render = |color| {
        source.update(|view| view.0 = color);
        source
            .render_frame(&mut scene, &mut text, (size[0], size[1]), 1.)
            .unwrap();
        renderer.render_scene(&scene, size, [0.; 4], true).unwrap()
    };
    let red = render(0xff5544);
    let green = render(0x44ff55);
    assert!(renderer.scene_damage_coverage(size) < 0.5);
    assert_eq!(
        green,
        renderer.render_scene(&scene, size, [0.; 4], false).unwrap()
    );
    let pixel = |pixels: &[u8], y: usize| {
        <[u8; 4]>::try_from(&pixels[(size[0] as usize * y + 70) * 4..][..4]).unwrap()
    };
    let a = pixel(&red, 21);
    let b = pixel(&green, 21);
    assert!(a[0] > a[1] && b[1] > b[0], "top reflection {a:?} / {b:?}");
    let bottom = pixel(&red, 58);
    assert!(bottom[2] > bottom[0], "bottom reflection {bottom:?}");
    assert_eq!(bottom, pixel(&green, 58));
    assert!(
        pixel(&red, 40)[0] < a[0],
        "inner glow must fade toward center"
    );
}
