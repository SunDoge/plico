use plico::WeekStart::{Monday, Sunday};
use plico_i18n::{
    HourCycle::{Twelve, TwentyFour},
    Region,
};

#[test]
fn compose_territory_without_changing_the_readers_script() {
    let british = Some((Monday, TwentyFour));
    let american = Some((Sunday, Twelve));
    for (language, locale, preferences, want) in [
        ("en", "en-GB", british, "en-GB-u-fw-mon-hc-h23"),
        ("en", "de-DE", british, "en-DE-u-fw-mon-hc-h23"),
        ("zh-Hant", "en-US", american, "zh-Hant-US-u-fw-sun-hc-h12"),
        ("de", "", None, "de"),
        ("zh-HK", "de-DE", british, "zh-Hant-DE-u-fw-mon-hc-h23"),
        ("zh-TW", "fr-FR", british, "zh-Hant-FR-u-fw-mon-hc-h23"),
        ("zh", "zh-TW", american, "zh-Hans-TW-u-fw-sun-hc-h12"),
        ("sr-ME", "en-US", american, "sr-Latn-US-u-fw-sun-hc-h12"),
        ("de-AT", "en-US", american, "de-US-u-fw-sun-hc-h12"),
        ("fr-CA", "fr", None, "fr-CA"),
        ("ar-XB", "en-US", american, "en-US-u-fw-sun-hc-h12"),
        ("en-XA", "", None, "en"),
        ("ja-u-nu-latn", "", None, "ja"),
    ] {
        assert_eq!(
            Region {
                locale,
                preferences
            }
            .format_locale(language),
            want
        );
    }
}

#[cfg(feature = "embedded-data")]
#[test]
fn calendar_and_clock_follow_overrides_while_messages_keep_their_language() {
    use plico::Localizer;
    use plico_i18n::Catalog;
    let region = Region {
        locale: "en-US",
        preferences: Some((Monday, TwentyFour)),
    };
    let catalog = Catalog::with_region("en-GB", [], region)
        .unwrap()
        .with_inherited_resources([("en-GB", "title = British"), ("en-US", "title = American")])
        .unwrap();
    assert_eq!(catalog.locale(), "en-GB");
    assert_eq!(catalog.format("title", None).unwrap(), "British");
    assert_eq!(catalog.week_start(), Monday);
    assert!(catalog.time_input_format().day_periods.is_none());
}
