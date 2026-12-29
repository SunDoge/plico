//! The same paragraph engine, density and atlas used by a desktop Tree window.
use super::{Cases, Options, color, rgba, window_probe};
use kurbo::Affine;
use plico_renderer::{Scene, TextContext, text::ParagraphRequest};
use std::sync::Arc;

pub(super) fn render(options: &Options, cases: &Cases) {
    assert!(
        cases.font_files.is_empty()
            && !options.no_hint
            && options.snap == "none"
            && options.x_steps.is_none()
            && options.outline_mode.is_none()
            && options.embolden_tolerance.is_none()
            && !options.export_outlines
            && options.outline_flatness.is_none()
            && !options.check_artifacts,
        "native fixtures use installed fonts and the desktop raster policy"
    );
    let mut renderer = pollster::block_on(plico_wgpu::Renderer::new()).expect("desktop renderer");
    println!("{:?}", renderer.adapter_info());
    let background = color(&cases.background);
    let family: Arc<str> = cases
        .font_family
        .as_deref()
        .unwrap_or(plico_renderer::text::DEFAULT_UI_FONT_FAMILY)
        .into();
    for &scale in &cases.scales {
        assert!(scale.is_finite() && scale > 0., "positive finite scale");
        let mut text = TextContext::new();
        renderer
            .configure_text(&mut text, scale)
            .expect("native text");
        let mut scene = Scene::new();
        let mut measurements = Vec::with_capacity(cases.rows.len());
        for row in &cases.rows {
            let mut request =
                ParagraphRequest::with_family(row.text.as_str().into(), row.size, family.clone());
            request.font_weight = row.weight;
            request.color = rgba(row.color.as_deref().unwrap_or(&cases.foreground));
            request.color[3] = row.alpha.unwrap_or(255);
            request.line_height = row.line_height.map(|height| (height, false));
            request.width = row.width;
            request.wrap = row.width.is_some() && !row.ellipsis;
            request.ellipsis = row.ellipsis;
            request.max_lines = usize::from(row.ellipsis);
            let request = Arc::new(request);
            let layout = text
                .native_paragraph(request.clone())
                .expect("native paragraph");
            let geometry = layout.geometry();
            let baseline = f64::from(geometry.baselines[0].expect("first baseline"));
            let top = match (row.top, row.baseline) {
                (Some(top), None) => top,
                (None, Some(y)) => y - baseline,
                _ => panic!("specify either top or baseline for each native paragraph"),
            };
            // Only fixed-leading, plain text fixtures compare visual line breaks.
            let mut lines = Vec::new();
            if let Some(height) = row.line_height.filter(|_| request.wrap) {
                let count = (geometry.size[1] / height).round() as usize;
                assert!(count <= row.text.chars().count() + 1, "invalid line count");
                for n in 0..count {
                    let range = layout
                        .line_range_at((n as f32 + 0.5) * height)
                        .expect("visual line range");
                    lines.push(&row.text[range]);
                }
            }
            measurements.push(serde_json::json!({
                "width": geometry.size[0], "height": geometry.size[1],
                "baseline": top + baseline, "lines": lines,
            }));
            if !cases.measure_only {
                scene.draw_paragraph(
                    request,
                    Affine::scale(scale) * Affine::translate((row.x, top)),
                );
            }
        }
        let size = [cases.width, cases.height].map(|v| (f64::from(v) * scale).round() as u32);
        let file = |ext: &str| {
            options
                .output
                .join(format!("plico-text-quality-{scale}x.{ext}"))
        };
        std::fs::write(file("json"), serde_json::to_vec(&measurements).unwrap())
            .expect("save logical measurements");
        if cases.measure_only {
            continue;
        }
        let pixels = renderer
            .render_scene(&scene, size, background.components, false)
            .expect("render native paragraphs");
        image::save_buffer(
            file("png"),
            &pixels,
            size[0],
            size[1],
            image::ColorType::Rgba8,
        )
        .expect("save physical pixels");
        if options.window {
            window_probe::show(scene, cases.width, cases.height, scale, background);
        }
    }
}
