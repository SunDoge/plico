use super::*;
use std::time::Instant;

#[test]
#[ignore = "manual CPU raster benchmark"]
fn profile_nested_clip_raster_viewport() {
    let root = Rect::new(0., 0., 2400., 1500.);
    let parent = Rect::new(1000.25, 500.5, 1240.75, 660.25).inflate(1., 1.);
    let viewports = [root, parent];
    let inner = kurbo::Ellipse::new((2100., 580.), (1040., 710.), 0.1);
    let mut samples = [Vec::new(), Vec::new()];
    let mut bytes = [0; 2];
    for round in 0..40 {
        let mut scene = plico_renderer::Scene::new();
        scene.fill(
            Fill::NonZero,
            Affine::translate((f64::from(round) / 16., 0.)),
            peniko::Color::WHITE,
            None,
            &inner,
        );
        for step in 0..2 {
            let mode = (round % 2) as usize ^ step;
            let mut cache = PathCache::default();
            let start = Instant::now();
            let (raster, _) = cache
                .raster_coverage(&scene.commands[0], viewports[mode])
                .unwrap()
                .unwrap();
            samples[mode].push(start.elapsed());
            bytes[mode] = raster.data.data().len();
        }
    }
    for samples in &mut samples {
        samples.sort_unstable();
    }
    assert!(bytes[1] * 20 < bytes[0]);
    eprintln!(
        "root viewport: {} bytes, p50 {:.3?}; ancestor viewport: {} bytes, p50 {:.3?}",
        bytes[0], samples[0][20], bytes[1], samples[1][20],
    );
}
