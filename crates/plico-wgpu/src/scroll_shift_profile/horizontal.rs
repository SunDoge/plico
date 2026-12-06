use super::{Renderer, Scene, extent, profile_production_frames};
use kurbo::{Affine, Rect};
use peniko::{Color, Fill};

#[test]
#[ignore = "manual GPU comparison of retained horizontal scrolling"]
fn profile_horizontal_scroll_copy() {
    profile_scroll_copy(false);
}

#[test]
#[ignore = "manual GPU comparison of retained diagonal scrolling"]
fn profile_diagonal_scroll_copy() {
    profile_scroll_copy(true);
}

fn profile_scroll_copy(diagonal: bool) {
    let instance = wgpu::Instance::new(crate::instance_descriptor());
    let mut renderer = pollster::block_on(Renderer::new_compatible(&instance, None, true)).unwrap();
    let size = [1280, 800];
    let destination = renderer.device.create_texture(&wgpu::TextureDescriptor {
        label: Some("horizontal scroll profile"),
        size: extent(1280., 800.),
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        #[cfg(not(plico_wgpu_30))]
        texture_binding_view_dimension: None,
        format: wgpu::TextureFormat::Rgba8Unorm,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
        view_formats: &[],
    });
    let destination = destination.create_view(&Default::default());
    let mut content = Scene::new();
    for x in 0..21 {
        for y in 0..17 {
            let left = f64::from(x) * 70.;
            let top = f64::from(y) * 44.;
            let card = Rect::new(left + 4., top + 4., left + 66., top + 40.);
            content.draw_box_shadow(
                Affine::IDENTITY,
                card + kurbo::Vec2::new(0., 2.),
                Color::from_rgba8(22, 39, 65, 90),
                4.,
                2.,
            );
            content.fill(
                Fill::NonZero,
                Affine::IDENTITY,
                Color::from_rgb8(190, 201, 210 + ((x + y) % 20) as u8),
                None,
                &card.to_rounded_rect(4.),
            );
        }
    }
    let clip = Rect::new(8., 8., 1272., 782.);
    let frames: Vec<_> = (0..32)
        .map(|step| {
            let mut scene = Scene::new();
            scene.push_clip_layer(Affine::IDENTITY, &clip);
            let dx = -3. * f64::from(step);
            let dy = if diagonal { -2. * f64::from(step) } else { 0. };
            scene.append_cached_scene(content.clone(), Affine::translate((dx, dy)));
            scene.pop_layer();
            scene
        })
        .collect();
    eprintln!("horizontal scroll adapter={:?}", renderer.adapter_info());
    profile_production_frames(
        &mut renderer,
        &frames,
        size,
        &destination,
        if diagonal {
            "diagonal retained 1280×800"
        } else {
            "horizontal retained 1280×800"
        },
        Some(96),
    );
}
