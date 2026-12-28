mod tests {

    use plico_text::ParagraphRequest;
    use std::sync::Arc;
    #[test]
    #[ignore = "requires a Windows GPU adapter and installed system fonts"]
    fn offscreen_paragraphs_do_not_generate_native_coverage() {
        let mut renderer = crate::render_fixture::fresh_renderer();
        let request = Arc::new(ParagraphRequest::new("Hello ffi", 16.));
        let mut scene = plico_renderer::Scene::new();
        scene.draw_paragraph(request.clone(), kurbo::Affine::translate((20., 1000.)));
        let prepared = renderer.prepare_scene(&scene, [320, 180]).unwrap();
        assert!(prepared.draws().is_empty());
        assert_eq!(renderer.paragraph_cache_stats().rasterizations, 0);
        scene.commands.clear();
        scene.draw_paragraph(request, kurbo::Affine::translate((20., 20.)));
        let prepared = renderer.prepare_scene(&scene, [320, 180]).unwrap();
        assert!(!prepared.draws().is_empty());
        assert_eq!(renderer.paragraph_cache_stats().rasterizations, 1);
    }
}
