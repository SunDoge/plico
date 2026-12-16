//! Opt-in real application coverage; no display server is needed.
#![cfg(all(feature = "wgpu", target_os = "linux"))]
mod support;

use gallery::{Page, i18n::Language, retained_gallery::RetainedGallery};
use plico::{Route, VirtualClock};
use plico_renderer::{FrameSource, Scene, TextContext};
use plico_tree::TreeSource;
use plico_wgpu::Renderer;
use std::time::Duration;

#[test]
#[ignore = "requires a working wgpu adapter"]
fn retained_gallery_damage_matches_full_replay() {
    let mut partial = pollster::block_on(Renderer::new()).unwrap();
    let mut full = pollster::block_on(Renderer::new()).unwrap();
    let mut failures = Vec::new();
    for language in [Language::English, Language::Chinese] {
        for &page in Page::ALL {
            // This page performs live network IO and hosts an image surface;
            // the deterministic image-surface fixture below covers its host path.
            if page == Page::Images {
                continue;
            }
            let mut view = RetainedGallery::default();
            view.shell.navigation.language = language;
            view.shell.navigation.go(page);
            let clock = VirtualClock::default();
            let mut source = TreeSource::with_clock(view, clock.clone());
            let mut text = TextContext::new();
            partial.configure_text(&mut text, 1.).unwrap();
            let mut scene = Scene::new();
            for delta in [0, 200, 2000, 15000] {
                clock.advance(Duration::from_millis(delta)).unwrap();
                if let Err(error) = source.render_frame(&mut scene, &mut text, (1120, 820), 1.) {
                    failures.push(format!("{language:?}/{page:?}: {error}"));
                    break;
                }
                if let Some(error) = text.take_native_paragraph_error() {
                    failures.push(format!("{language:?}/{page:?}: {error}"));
                    break;
                }
                let result = partial.render_scene(&scene, [1120, 820], [1.; 4], true);
                match result {
                    Ok(actual) => {
                        let expected = full
                            .render_scene(&scene, [1120, 820], [1.; 4], false)
                            .unwrap();
                        assert_eq!(actual, expected, "{language:?}/{page:?} delta={delta}");
                    }
                    Err(error) => {
                        failures.push(format!("{language:?}/{page:?}: {error}"));
                        break;
                    }
                }
            }
        }
    }
    assert!(
        failures.is_empty(),
        "gallery coverage failures:\n{}",
        failures.join("\n")
    );
}

#[test]
#[ignore = "requires a working wgpu adapter and system fonts"]
fn zoomed_surface_host_measures_and_paints_text_at_the_same_scale() {
    use plico_desktop::ZoomSource;
    use plico_renderer::image_surface::ImageSurface;
    use plico_tree::prelude::*;
    use std::{cell::RefCell, rc::Rc};

    struct ZoomedGallery {
        gallery: RetainedGallery,
        image: Rc<RefCell<ImageSurface>>,
    }

    impl TreeView for ZoomedGallery {
        fn show(&mut self, ui: &mut Ui<'_>) {
            column().size_full().show(ui, |ui| {
                self.gallery.show(ui);
                hosted(&self.image)
                    .absolute(360., 80.)
                    .size(240., 160.)
                    .show(ui);
                row().absolute(360., 50.).width(56.).show(ui, |ui| {
                    text("plico").font_size(20.).weight(650).wrap(true).show(ui);
                });
            });
        }
    }

    let mut source = ZoomSource::new(Box::new(TreeSource::new(ZoomedGallery {
        gallery: RetainedGallery::default(),
        image: Rc::new(RefCell::new(ImageSurface::new(Default::default()))),
    })));
    source.set_semantics_enabled(true);
    let controller = source.controller();
    let mut renderer = pollster::block_on(Renderer::new()).unwrap();
    let mut oracle = pollster::block_on(Renderer::new()).unwrap();
    let mut text = TextContext::new();
    renderer.configure_text(&mut text, 1.).unwrap();
    for zoom in [1., 1.25, 1.5, 2., 1.] {
        assert!(controller.set(zoom));
        let mut scene = Scene::new();
        source
            .render_frame(&mut scene, &mut text, (1120, 820), 1.)
            .unwrap();
        assert!(
            !text.set_native_paragraph_scale(zoom),
            "measurement scale was not synchronized"
        );
        let generation = text.cache_generation();
        let snapshot = source.semantic_snapshot().unwrap();
        let logo = snapshot
            .exposed_nodes()
            .into_iter()
            .find(|node| node.label.as_deref() == Some("plico"))
            .unwrap();
        let [x0, y0, _, y1] = logo.bounds.map(f64::from);
        assert!((x0 / zoom - 360.).abs() < 1., "logo moved at zoom {zoom}");
        assert!((y0 / zoom - 50.).abs() < 1., "logo moved at zoom {zoom}");
        assert!((y1 - y0) / zoom < 36., "logo wrapped at zoom {zoom}");
        let expected = oracle
            .render_scene(&scene, [1120, 820], [1.; 4], false)
            .unwrap();
        let actual = renderer
            .render_scene(&scene, [1120, 820], [1.; 4], true)
            .unwrap();
        assert_eq!(actual, expected);
        source
            .render_frame(&mut scene, &mut text, (1120, 820), 1.)
            .unwrap();
        assert_eq!(
            generation,
            text.cache_generation(),
            "unchanged zoom flushed measurement caches"
        );
    }
}

#[test]
#[ignore = "requires a working wgpu adapter and system fonts"]
fn animated_image_surface_plays_pauses_hides_and_reuses_uploaded_frames() {
    let resource = support::gif::animated_gif([32, 16], [[255, 0, 0, 255], [0, 0, 255, 255]]);
    assert_eq!(resource.frame_count(), 2);
    let mut partial = pollster::block_on(Renderer::new()).unwrap();
    let mut full = pollster::block_on(Renderer::new()).unwrap();
    for scale in [1., 1.25, 2.] {
        let mut view = RetainedGallery::default();
        view.shell.navigation.go(Page::Images);
        let state = view.images().surface.clone();
        let ticket = state.begin_loading();
        assert!(state.complete(ticket, Ok(resource.clone())));
        let clock = VirtualClock::default();
        let mut source = TreeSource::with_clock(view, clock.clone());
        source.set_semantics_enabled(true);
        let mut text = TextContext::new();
        partial.configure_text(&mut text, scale).unwrap();
        let size = [(1120. * scale) as u32, (820. * scale) as u32];
        let mut scene = Scene::new();
        let mut frame = |source: &mut TreeSource<RetainedGallery>, partial: &mut Renderer| {
            source.poll_async();
            source
                .render_frame(&mut scene, &mut text, (1120, 820), scale)
                .unwrap();
            assert!(text.take_native_paragraph_error().is_none());
            let actual = partial.render_scene(&scene, size, [1.; 4], true).unwrap();
            let expected = full.render_scene(&scene, size, [1.; 4], false).unwrap();
            assert_eq!(actual, expected, "animated image damage scale={scale}");
            actual
        };
        let red = frame(&mut source, &mut partial);
        assert!(source.animation_deadline().is_some());
        let count_color = |pixels: &[u8], rgba: [u8; 4]| {
            pixels
                .as_chunks::<4>()
                .0
                .iter()
                .filter(|p| **p == rgba)
                .count()
        };
        assert!(
            count_color(&red, [255, 0, 0, 255]) > 100_000,
            "image surface did not draw red"
        );
        clock.advance(Duration::from_millis(120)).unwrap();
        let blue = frame(&mut source, &mut partial);
        assert!(
            count_color(&blue, [0, 0, 255, 255]) > 100_000,
            "animation did not advance"
        );
        let uploads = partial.image_cache_stats().2;
        for _ in 0..16 {
            clock.advance(Duration::from_millis(120)).unwrap();
            frame(&mut source, &mut partial);
        }
        assert_eq!(
            partial.image_cache_stats().2,
            uploads,
            "warm animation uploaded textures"
        );
        state.set_paused(true);
        let paused = frame(&mut source, &mut partial);
        assert!(source.animation_deadline().is_none());
        clock.advance(Duration::from_secs(2)).unwrap();
        assert_eq!(
            frame(&mut source, &mut partial),
            paused,
            "paused image changed"
        );
        assert_eq!(
            partial.scene_damage_coverage(size),
            0.,
            "paused surface kept damaging pixels"
        );
        state.set_paused(false);
        frame(&mut source, &mut partial);
        assert!(source.animation_deadline().is_some());
        source.update(|view| view.shell.navigation.go(Page::Workspace));
        let hidden = frame(&mut source, &mut partial);
        assert!(source.animation_deadline().is_none());
        assert!(
            count_color(&hidden, [255, 0, 0, 255]) < 1000
                && count_color(&hidden, [0, 0, 255, 255]) < 1000,
            "unmounted image left stale pixels"
        );
        let pending = state.begin_loading();
        assert!(
            !state.complete(ticket, Ok(resource.clone())),
            "obsolete load replaced current state"
        );
        assert!(matches!(
            state.status(),
            plico_renderer::image_surface::ImageLoadStatus::Loading
        ));
        assert!(state.complete(pending, Err("Deterministic image load failure".into())));
        source.update(|view| view.shell.navigation.go(Page::Images));
        frame(&mut source, &mut partial);
        clock.advance(Duration::from_millis(250)).unwrap();
        let failed = frame(&mut source, &mut partial);
        assert!(source.animation_deadline().is_none());
        assert!(
            count_color(&failed, [255, 0, 0, 255]) < 1000
                && count_color(&failed, [0, 0, 255, 255]) < 1000,
            "failed load painted an old frame"
        );
        assert!(
            source
                .semantics()
                .nodes
                .iter()
                .any(|node| { node.label.as_deref() == Some("Deterministic image load failure") })
        );
        let retry = state.begin_loading();
        assert!(state.complete(retry, Ok(resource.clone())));
        let recovered = frame(&mut source, &mut partial);
        assert!(
            count_color(&recovered, [255, 0, 0, 255]) > 100_000,
            "retry did not restart playback"
        );
        assert!(source.animation_deadline().is_some());
    }
}

#[test]
#[ignore = "requires a working wgpu adapter and system fonts"]
fn mines_reveal_reuses_positioned_glyphs_and_partial_pixels_match_full() {
    let clock = VirtualClock::default();
    let mut game = gallery::mines::Mines::default();
    game.configure(16, 16, 40);
    game.reveal(8 * 16 + 8);
    let mut view = RetainedGallery::default();
    view.shell.navigation.go(Page::Mines);
    view.mines = game;
    let mut source = TreeSource::with_clock(view, clock.clone());
    let mut renderer = pollster::block_on(Renderer::new()).unwrap();
    let mut full = pollster::block_on(Renderer::new()).unwrap();
    let mut text = TextContext::new();
    renderer.configure_text(&mut text, 1.).unwrap();
    let mut scene = Scene::new();
    clock.set(Duration::from_millis(300)).unwrap();
    source
        .render_frame(&mut scene, &mut text, (1120, 820), 1.)
        .unwrap();
    renderer
        .render_scene(&scene, [1120, 820], [1.; 4], true)
        .unwrap();
    let cached = renderer.positioned_glyph_cache_stats();
    assert!(
        cached.2 > 0,
        "retained board must actually populate the glyph cache"
    );
    for ms in [350, 367, 400, 450, 500, 600] {
        clock.set(Duration::from_millis(ms)).unwrap();
        source
            .render_frame(&mut scene, &mut text, (1120, 820), 1.)
            .unwrap();
        let actual = renderer
            .render_scene(&scene, [1120, 820], [1.; 4], true)
            .unwrap();
        let expected = full
            .render_scene(&scene, [1120, 820], [1.; 4], false)
            .unwrap();
        assert_eq!(actual, expected, "partial replay at {ms} ms");
        assert_eq!(source.tree.last_layout_runs(), 0, "reveal at {ms} ms");
        assert_eq!(
            renderer.positioned_glyph_cache_stats(),
            cached,
            "reveal grew the glyph cache at {ms} ms"
        );
    }
}

#[test]
#[ignore = "requires a working wgpu adapter and system fonts"]
fn retained_scale_motion_shapes_text_once_and_keeps_static_quality() {
    use plico_renderer::{Glyph, PaintCommand};
    use plico_tree::prelude::*;
    use std::sync::Arc;

    struct Demo {
        scale: f32,
        shows: usize,
    }

    impl TreeView for Demo {
        fn show(&mut self, ui: &mut Ui<'_>) {
            self.shows += 1;
            column().size_full().show(ui, |ui| {
                column()
                    .size(260., 100.)
                    .padding(24.)
                    .scale(self.scale)
                    .show_animated(
                        ui,
                        Animation::tween(Duration::from_millis(240), Easing::EaseOut),
                        |ui| {
                            text("Native 123 中文").font_size(24.).weight(600).show(ui);
                        },
                    );
            });
        }
    }

    let glyph_runs = |scene: &Scene| -> Vec<Arc<[Glyph]>> {
        scene
            .flattened()
            .commands
            .into_iter()
            .filter_map(|command| match command {
                PaintCommand::GlyphRun { glyphs, .. } => Some(glyphs),
                _ => None,
            })
            .collect()
    };

    let clock = VirtualClock::default();
    let mut source = TreeSource::with_clock(
        Demo {
            scale: 1.,
            shows: 0,
        },
        clock.clone(),
    );
    let mut renderer = pollster::block_on(Renderer::new()).unwrap();
    // Use the portable text engine to observe the retained glyph allocations.
    let mut text = TextContext::new();
    let mut scene = Scene::new();
    source
        .render_frame(&mut scene, &mut text, (400, 200), 1.)
        .unwrap();
    let original = renderer
        .render_scene(&scene, [400, 200], [1.; 4], false)
        .unwrap();
    let shaped = glyph_runs(&scene);
    assert!(!shaped.is_empty(), "fixture must paint positioned glyphs");

    source.update(|view| view.scale = 1.2);
    source
        .render_frame(&mut scene, &mut text, (400, 200), 1.)
        .unwrap();
    assert!(source.has_anim());
    let shows = source.view().shows;
    let mut moving_runs = None;
    for ms in [16, 32, 64, 100, 160, 220] {
        clock.set(Duration::from_millis(ms)).unwrap();
        source
            .render_frame(&mut scene, &mut text, (400, 200), 1.)
            .unwrap();
        let current = renderer
            .render_scene(&scene, [400, 200], [1.; 4], false)
            .unwrap();
        assert!(
            current != original,
            "scale motion was never presented at {ms} ms"
        );
        assert_eq!(
            source.view().shows,
            shows,
            "motion re-evaluated the application"
        );
        assert_eq!(source.tree.last_layout_runs(), 0);
        let runs = glyph_runs(&scene);
        assert_eq!(
            runs, shaped,
            "scale motion changed glyph shaping at {ms} ms"
        );
        // Leaving unit scale switches to unhinted paint, which has its own cache entry.
        let cached = moving_runs.get_or_insert_with(|| runs.clone());
        assert!(
            runs.iter().zip(cached).all(|(a, b)| Arc::ptr_eq(a, b)),
            "scale motion re-encoded the moving glyph runs at {ms} ms"
        );
    }

    clock.set(Duration::from_millis(260)).unwrap();
    source
        .render_frame(&mut scene, &mut text, (400, 200), 1.)
        .unwrap();
    let animated = renderer
        .render_scene(&scene, [400, 200], [1.; 4], false)
        .unwrap();
    let mut baseline = TreeSource::new(Demo {
        scale: 1.2,
        shows: 0,
    });
    let mut direct = pollster::block_on(Renderer::new()).unwrap();
    let mut text = TextContext::new();
    let mut scene = Scene::new();
    baseline
        .render_frame(&mut scene, &mut text, (400, 200), 1.)
        .unwrap();
    let expected = direct
        .render_scene(&scene, [400, 200], [1.; 4], false)
        .unwrap();
    assert!(
        animated == expected,
        "settled text differs from exact static rasterization"
    );
    assert!(!source.has_anim());
}

#[test]
#[ignore = "requires a working wgpu adapter and system fonts"]
fn liquid_controls_present_while_the_lenses_are_deforming() {
    use plico_renderer::{
        Modifiers, PaintCommand, Point, PointerButton, PointerEvent, PointerPhase,
        PointerProperties, SemanticRole, UiEvent,
    };
    use plico_tree::{Size, TreeTester, prelude::*};

    struct Controls {
        action: liquid::ActionState,
        level: f64,
    }

    impl TreeView for Controls {
        fn show(&mut self, ui: &mut Ui<'_>) {
            column()
                .size_full()
                .padding(16.)
                .gap(12.)
                .align(Align::Start)
                .show(ui, |ui| {
                    liquid::action_button(ui, "Deploy", self.action);
                    liquid::glass_slider(ui, "Brightness", &mut self.level, 0.0..=100., 1., 200.);
                });
        }
    }

    let mut ui = TreeTester::with_viewport(
        Controls {
            action: liquid::ActionState::Idle,
            level: 40.,
        },
        Size::new(360., 190.),
    );
    let mut renderer = pollster::block_on(Renderer::new()).unwrap();
    renderer.configure_text(&mut ui.text, 1.).unwrap();
    ui.frame();

    let render = |renderer: &mut Renderer, scene: &Scene| {
        renderer
            .render_scene(scene, [360, 190], [1.; 4], true)
            .unwrap()
    };
    let slider = |ui: &mut TreeTester<Controls>| {
        ui.semantics()
            .node_by_role(SemanticRole::Slider, "Brightness", None)
            .unwrap()
            .clone()
    };
    let thumb = |scene: &Scene| {
        scene
            .flattened()
            .commands
            .into_iter()
            .find_map(|command| match command {
                PaintCommand::Shader { effect, transform }
                    if effect.values().get(13) == Some(&7.) =>
                {
                    Some((
                        transform.as_coeffs()[4],
                        effect.logical_size(),
                        effect.values()[23],
                    ))
                }
                _ => None,
            })
            .expect("glass slider control-lens draw")
    };
    let optics = |scene: &Scene| {
        scene
            .flattened()
            .commands
            .into_iter()
            .find_map(|command| match command {
                PaintCommand::Shader { effect, .. } if effect.values().get(24) == Some(&1.) => {
                    Some(effect.values()[11])
                }
                _ => None,
            })
            .expect("glass action droplet draw")
    };
    let initial = render(&mut renderer, &ui.scene);
    let (_, resting, rest_bend) = thumb(&ui.scene);
    let [left, top, right, bottom] = slider(&mut ui).bounds;
    let left = f64::from(left);
    let right = f64::from(right);
    let width = right - left;
    let y = f64::from((top + bottom) * 0.5);
    let grab = left + width * 0.4 + 14.;
    let pointer = |ui: &mut TreeTester<Controls>, phase: PointerPhase, x| {
        ui.source.dispatch(
            &mut ui.text,
            UiEvent::Pointer(PointerEvent {
                phase,
                position: Point { x, y },
                button: (phase != PointerPhase::Move).then_some(PointerButton::Primary),
                buttons: if phase == PointerPhase::Up { 0 } else { 1 },
                modifiers: Modifiers::empty(),
                properties: PointerProperties::default(),
            }),
        );
        ui.frame();
    };

    pointer(&mut ui, PointerPhase::Down, grab);
    assert_eq!(
        slider(&mut ui).numeric_value,
        Some(40.),
        "off-center grab jumped"
    );
    ui.advance(Duration::from_millis(60));
    let (_, pressed, bend) = thumb(&ui.scene);
    assert!(pressed[0] > resting[0] && pressed[1] > resting[1]);
    assert!(bend > rest_bend);
    assert!(render(&mut renderer, &ui.scene) != initial);

    pointer(&mut ui, PointerPhase::Move, grab + width * 0.25);
    assert_eq!(slider(&mut ui).numeric_value, Some(65.));
    for x in [left - 15., right + 15.] {
        pointer(&mut ui, PointerPhase::Move, x);
        ui.advance(Duration::from_millis(200));
        let (thumb_x, [thumb_width, _], _) = thumb(&ui.scene);
        assert!(thumb_x >= left - 0.01);
        assert!(thumb_x + f64::from(thumb_width) <= right + 0.01);
        assert_eq!(
            slider(&mut ui).numeric_value,
            Some(if x < left { 0. } else { 100. })
        );
        render(&mut renderer, &ui.scene);
    }
    pointer(&mut ui, PointerPhase::Up, right + 15.);
    assert!(ui.settle_for(180, Duration::from_millis(16)));
    let (_, settled, bend) = thumb(&ui.scene);
    assert!(
        settled
            .into_iter()
            .zip(resting)
            .all(|(a, b)| (a - b).abs() <= 1.)
    );
    assert_eq!(bend, rest_bend);

    let tap = left + width * 0.05;
    pointer(&mut ui, PointerPhase::Down, tap);
    pointer(&mut ui, PointerPhase::Up, tap);
    assert_eq!(slider(&mut ui).numeric_value, Some(5.));
    ui.press_key("ArrowRight");
    assert_eq!(slider(&mut ui).numeric_value, Some(6.));
    assert!(ui.settle_for(180, Duration::from_millis(16)));

    let separated = optics(&ui.scene);
    ui.source
        .update(|view| view.action = liquid::ActionState::Pending);
    ui.frame();
    for _ in 0..10 {
        ui.advance(Duration::from_millis(16));
        render(&mut renderer, &ui.scene);
    }
    assert!(optics(&ui.scene) < separated, "action lenses did not merge");
    assert!(ui.find("Deploy").unwrap().disabled);
    let spinning = render(&mut renderer, &ui.scene);
    ui.advance(Duration::from_millis(32));
    assert!(render(&mut renderer, &ui.scene) != spinning);

    ui.source
        .update(|view| view.action = liquid::ActionState::Success);
    ui.frame();
    assert!(ui.settle_for(220, Duration::from_millis(16)));
    render(&mut renderer, &ui.scene);
}

#[test]
#[ignore = "requires a working wgpu adapter"]
fn liquid_controls_present_slide_lens_through_drag_and_cancel() {
    use plico_renderer::{Modifiers, PaintCommand, Point, PointerButton, PointerPhase};
    use plico_tree::{Size, TreeTester, prelude::*};

    struct Slide(bool);
    impl TreeView for Slide {
        fn show(&mut self, ui: &mut Ui<'_>) {
            let control = if self.0 {
                liquid::slide_to_confirm_xl
            } else {
                liquid::slide_to_confirm
            };
            column().size_full().padding(16.).show(ui, |ui| {
                assert!(!control(ui, "Slide", liquid::ActionState::Idle, 288.));
            });
        }
    }

    let mut renderer = pollster::block_on(Renderer::new()).unwrap();
    for xl in [false, true] {
        let mut ui = TreeTester::with_viewport(Slide(xl), Size::new(320., 128.));
        renderer.configure_text(&mut ui.text, 1.).unwrap();
        ui.frame();
        let bounds = ui.find("Slide").unwrap().bounds;
        let [left, top, _, bottom] = bounds;
        let y = f64::from((top + bottom) * 0.5);
        let x = f64::from(left + (bottom - top) * 0.5);
        let pointer = |ui: &mut TreeTester<Slide>, phase, x| {
            ui.source.dispatch(
                &mut ui.text,
                support::pointer_events::event(
                    phase,
                    Point { x, y },
                    Some(PointerButton::Primary),
                    u32::from(phase != PointerPhase::Cancel),
                    Modifiers::empty(),
                ),
            );
            ui.frame();
        };
        let lens = |scene: &Scene| {
            scene.flattened().commands.into_iter().find_map(|command| {
                if let PaintCommand::Shader { effect, transform } = command
                    && effect.values().get(13) == Some(&7.)
                {
                    Some((
                        transform.as_coeffs()[4],
                        effect.logical_size(),
                        effect.values()[23],
                    ))
                } else {
                    None
                }
            })
        };
        let mut render = |scene: &Scene| {
            renderer
                .render_scene(scene, [320, 128], [0.2, 0.4, 0.8, 1.], true)
                .unwrap()
        };
        let initial = render(&ui.scene);
        pointer(&mut ui, PointerPhase::Down, x);
        ui.advance(Duration::from_millis(120));
        let (start, [width, _], bend) = lens(&ui.scene).expect("held glass thumb");
        assert!(width > if xl { 88. } else { 40. });
        assert!(bend > 0.);
        assert!(render(&ui.scene) != initial);
        pointer(&mut ui, PointerPhase::Move, x + 110.);
        ui.advance(Duration::from_millis(32));
        let (moved, [w, h], _) = lens(&ui.scene).expect("moving glass thumb");
        assert!(moved > start && w > h);
        assert_eq!(bounds, ui.find("Slide").unwrap().bounds);
        render(&ui.scene);
        pointer(&mut ui, PointerPhase::Cancel, x + 110.);
        assert!(ui.settle_for(180, Duration::from_millis(16)));
        assert!(lens(&ui.scene).is_none());
        assert!(render(&ui.scene) == initial);
    }
}
