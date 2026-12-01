use plico_i18n::{base, match_locale};

#[test]
fn upstream_written_language_matrix() {
    let mut misses = Vec::new();
    for row in include_str!("fixtures/language-match.txt").lines() {
        let fields: Vec<_> = row.split('|').collect();
        let preferred: Vec<_> = fields[0].split(',').filter(|s| !s.is_empty()).collect();
        let supported: Vec<_> = fields[1].split(',').filter(|s| !s.is_empty()).collect();
        let actual = match_locale(&preferred, &supported).unwrap_or("");
        if actual != fields[2] {
            misses.push(format!("{row}, got {actual}"));
        }
    }
    assert!(misses.is_empty(), "{}", misses.join("\n"));
}

#[test]
fn mygo_match_and_base() {
    for (desired, supported, want) in [
        ("zh-TW", "en zh-Hans zh-Hant", "zh-Hant"),
        ("zh-HK", "en zh-TW", "zh-TW"),
        ("zh-TW", "en zh-Hans", ""),
        ("zh", "en zh-Hant zh-Hans", "zh-Hans"),
        ("zh_CN.UTF-8", "en zh-Hans", "zh-Hans"),
        ("es-MX", "en es-ES", "es-ES"),
        ("es-MX", "en es-ES es-419", "es-419"),
        ("pt-PT", "en pt-BR", "pt-BR"),
        ("en-AU", "zh-Hans en-US en-GB", "en-GB"),
        ("fr-CA de", "en de fr", "fr"),
        ("fr-CA de", "en de", "de"),
        ("ja", "en zh-Hans", ""),
        ("ja zh-Hans", "en zh-Hans", "zh-Hans"),
        ("nb-NO", "en no", "no"),
        ("no", "en nb", "nb"),
        ("iw", "en he", "he"),
        ("sr-Cyrl", "en sr-Latn", ""),
        ("sr_RS@latin", "en sr-Latn", "sr-Latn"),
        ("en-XA", "en en-XA", "en-XA"),
        ("C", "en", ""),
        ("", "en", ""),
        ("en", "", ""),
        ("en-gb", "zh-hans en-gb", "en-gb"),
        // Reference outputs for late region pinning, region groups, and
        // the registration order of intelligible versus canonical languages.
        (
            "zh-Hant cmn zh-Hans-HK",
            "zh-MO zh-Hant-CN zh-Hans-HK zh-CN",
            "zh-Hans-HK",
        ),
        ("es-ES pt es-MX", "pt-AO pt-PT es-CU pt-AO", "es-CU"),
        ("es-CL pt-PT es", "pt-AO pt-BR es-419 pt-PT", "es-419"),
        ("es-CU pt-AO es-MX", "pt-BR es-US es pt-PT", "es-US"),
        ("nb", "no nn", "nn"),
        ("en-US", "en-XA en-001 en-AU en-CA", "en-001"),
        ("zh-TW", "cmn zh-MO", "zh-MO"),
        ("de", "en de", "de"),
        ("de en", "de", "de"),
        ("de en", "en", "en"),
        ("d", "een de", ""),
    ] {
        let p: Vec<_> = desired.split_whitespace().collect();
        let s: Vec<_> = supported.split_whitespace().collect();
        for _ in 0..2 {
            assert_eq!(
                match_locale(&p, &s).unwrap_or(""),
                want,
                "{desired} / {supported}"
            );
        }
    }
    for (locale, expected) in [
        ("zh-Hant-TW", "zh"),
        ("iw", "he"),
        ("en", "en"),
        ("", ""),
        ("sr_RS@latin", "sr"),
    ] {
        assert_eq!(base(locale).as_deref().unwrap_or(""), expected);
    }
}
