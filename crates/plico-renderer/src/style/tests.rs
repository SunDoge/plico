use super::*;

#[test]
fn retained_paint_records_stay_compact() {
    if usize::BITS == 64 {
        // Foreground Gaussian sigma and corner easing added two inline f32s
        // (400 -> 416 bytes); `box_decoration: Option<Arc<...>>` adds one
        // pointer-sized slot (416 -> 424 bytes).
        assert!(
            std::mem::size_of::<Paint>() <= 424,
            "Paint grew to {} bytes",
            std::mem::size_of::<Paint>()
        );
    }
}

#[test]
fn renderer_paint_defaults_to_continuous_corners() {
    assert_eq!(Paint::default().corner_smoothing, 1.);
}

#[test]
fn transform_length_preserves_its_serialized_shape() {
    let value: IrLength = serde_json::from_str(r#"{"unit":"percent","value":0.5}"#).unwrap();
    assert_eq!(value, IrLength::Percent { value: 0.5 });
}
