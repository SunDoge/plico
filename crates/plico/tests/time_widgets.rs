use plico::TimeOfDay;

#[test]
fn time_of_day_validates_formats_and_deserializes() {
    let time = TimeOfDay::new(9, 5).unwrap();
    assert_eq!(time.to_string(), "09:05");
    assert_eq!(time.minutes(), 9 * 60 + 5);
    assert_eq!(TimeOfDay::from_minutes(545), Some(time));
    assert_eq!(TimeOfDay::new(24, 0), None);
    assert_eq!(TimeOfDay::new(23, 60), None);
    assert_eq!(TimeOfDay::from_minutes(1440), None);
    let json = serde_json::to_string(&time).unwrap();
    assert_eq!(json, r#"{"hour":9,"minute":5}"#);
    assert_eq!(serde_json::from_str::<TimeOfDay>(&json).unwrap(), time);
    assert!(serde_json::from_str::<TimeOfDay>(r#"{"hour":24,"minute":0}"#).is_err());
}
