use plico::{GridTemplate, Track, fr};

#[test]
fn grid_template_roundtrips_with_named_areas() {
    let template = GridTemplate {
        columns: vec![Track::Px(80.), fr(1.)],
        rows: vec![Track::Px(40.), fr(1.)],
        areas: vec!["header header".into(), "side main".into()],
        ..Default::default()
    };
    let json = serde_json::to_string(&template).unwrap();
    let decoded: GridTemplate = serde_json::from_str(&json).unwrap();
    assert_eq!(decoded, template);
    assert!(decoded.valid());
}
