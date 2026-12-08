use super::*;
use kurbo::{Affine, Rect};
use peniko::{Color, Fill};
use plico_renderer::layout::PlacedNode;

struct Fixture {
    scene: Scene,
    background: Color,
    declarations: usize,
    font: Option<Vec<u8>>,
}

impl Default for Fixture {
    fn default() -> Self {
        Self {
            scene: Scene::new(),
            background: Color::BLACK,
            declarations: 0,
            font: None,
        }
    }
}

impl FrameSource for Fixture {
    fn build_frame(&mut self, text: &mut TextContext, _: u32, _: u32) -> Vec<PlacedNode> {
        self.declarations += 1;
        if let Some(bytes) = self.font.take() {
            text.load_font(bytes);
        }
        Vec::new()
    }
    fn paint_scene(
        &mut self,
        out: &mut Scene,
        _: &[PlacedNode],
        _: &mut TextContext,
        _: (u32, u32),
        _: f64,
    ) {
        *out = self.scene.clone();
    }
    fn base_color(&self) -> Color {
        self.background
    }
}

#[test]
#[ignore = "requires a working wgpu adapter"]
fn static_captures_skip_submissions_and_readbacks_until_their_inputs_change() {
    let mut session = CaptureSession::default();
    let mut source = Fixture::default();
    let options = CaptureOptions::new(16, 16);
    let mut grab =
        |source: &mut Fixture, options| session.render_retained(source, options).unwrap();
    let blank = grab(&mut source, options);
    for _ in 0..60 {
        assert_eq!(grab(&mut source, options), blank);
    }
    source.background = Color::WHITE;
    let white = grab(&mut source, options);
    assert_ne!(white, blank);
    source.scene.fill(
        Fill::NonZero,
        Affine::IDENTITY,
        Color::BLACK,
        None,
        &Rect::new(2., 2., 8., 8.),
    );
    let ink = grab(&mut source, options);
    assert_ne!(ink, white);
    // Neither the physical dimensions nor the background changes at this scale transition.
    let scaled = CaptureOptions {
        scale: 2.,
        ..CaptureOptions::new(8, 8)
    };
    grab(&mut source, scaled);
    let resized = CaptureOptions { width: 9, ..scaled };
    assert_eq!(grab(&mut source, resized).width(), 18);
    source.font = Some(
        include_bytes!("../../../../../backend/examples/web-preview/public/DejaVuSans.ttf")
            .to_vec(),
    );
    grab(&mut source, resized);
    grab(&mut source, resized);
    assert_eq!(source.declarations, 67);
    assert_eq!(
        session.capture_reuse_stats(),
        CaptureReuseStats {
            draws_and_readbacks: 6,
            reused_frames: 61
        }
    );
}

#[test]
#[ignore = "requires a working wgpu adapter"]
fn reused_and_freshly_drawn_frames_match_after_rebuilds_and_edits() {
    let mut session = CaptureSession::default();
    let mut source = Fixture::default();
    let options = CaptureOptions::new(32, 24);
    let mut patch = Scene::new();
    patch.fill(
        Fill::NonZero,
        Affine::translate((0.375, 0.625)),
        Color::from_rgba8(27, 96, 214, 160),
        None,
        &Rect::new(1., 1., 11., 9.),
    );
    let mut paint = |shift| {
        let mut rebuilt = Scene::new();
        rebuilt.append_cached_scene(patch.clone(), Affine::translate((shift, 2.)));
        source.scene = rebuilt;
        let retained = session.render_retained(&mut source, options).unwrap();
        let reference = session.render(&mut source, options).unwrap();
        assert_eq!(retained.rgba(), reference.rgba());
        retained
    };
    let first = paint(0.);
    let rebuilt = paint(0.);
    assert_eq!(first.rgba().as_ptr(), rebuilt.rgba().as_ptr());
    let shifted = paint(4.);
    assert_ne!(first, shifted);
    let shared = session.render_retained(&mut source, options).unwrap();
    assert_eq!(shared.rgba().as_ptr(), shifted.rgba().as_ptr());
    assert_eq!(
        session.capture_reuse_stats(),
        CaptureReuseStats {
            draws_and_readbacks: 2,
            reused_frames: 2,
        }
    );
}

#[test]
#[ignore = "requires a working wgpu adapter"]
fn nested_external_surface_updates_even_with_an_unchanged_handle_and_revision() {
    let mut session = CaptureSession::default();
    let gpu = session.renderer().unwrap().external_gpu_context();
    let texture = gpu.device.create_texture(&wgpu::TextureDescriptor {
        label: None,
        size: wgpu::Extent3d {
            width: 4,
            height: 4,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        texture_binding_view_dimension: None,
        format: wgpu::TextureFormat::Rgba8Unorm,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
    });
    let resource = Arc::new(plico_wgpu::ExternalTexture::new(texture, [4, 4]));
    let update = |pixel: [u8; 4]| {
        gpu.queue.write_texture(
            resource.texture().as_image_copy(),
            &pixel.repeat(16),
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(16),
                rows_per_image: Some(4),
            },
            resource.texture().size(),
        )
    };
    let mut fragment = Scene::new();
    fragment.draw_external_surface(
        plico_renderer::ExternalSurface::new(7, 1, [4, 4], "wgpu", resource.clone()),
        Affine::IDENTITY,
        1.,
    );
    let mut source = Fixture::default();
    source.scene.commands.push(PaintCommand::Fragment {
        scene: fragment,
        transform: Affine::IDENTITY,
    });
    for color in [[255, 0, 0, 255], [0, 255, 0, 255]] {
        update(color);
        let frame = session
            .render_retained(&mut source, CaptureOptions::new(4, 4))
            .unwrap();
        assert_eq!(&frame.rgba()[20..24], &color);
    }
    assert_eq!(session.capture_reuse_stats().draws_and_readbacks, 2);
}

#[test]
#[ignore = "requires a working wgpu adapter"]
fn equal_shader_commands_are_submitted_each_time() {
    struct Shader;
    impl plico_tree::TreeView for Shader {
        fn show(&mut self, ui: &mut plico_tree::Ui<'_>) {
            plico_tree::widgets::shader(&plico::effects::fluid_dots())
                .size(16., 16.)
                .show(ui)
                .unwrap();
        }
    }
    let mut source = plico_tree::TreeSource::with_clock(Shader, plico::VirtualClock::default());
    let mut session = CaptureSession::default();
    for _ in 0..2 {
        session
            .render_retained(&mut source, CaptureOptions::new(16, 16))
            .unwrap();
    }
    assert_eq!(
        session.capture_reuse_stats(),
        CaptureReuseStats {
            draws_and_readbacks: 2,
            reused_frames: 0
        }
    );
}
