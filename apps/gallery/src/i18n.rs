//! The gallery uses its own Fluent messages alongside the framework widget catalog.
use plico_i18n::{Catalog, FluentArgs};
use std::sync::{Arc, OnceLock};
mod retained;
pub(crate) use retained::LocalizationPage;

#[derive(Default, Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Language {
    #[default]
    #[serde(rename = "en")]
    English,
    #[serde(rename = "zh-CN", alias = "zh")]
    Chinese,
}
pub fn catalog_for(preferred: &[&str]) -> &'static Catalog {
    match plico_i18n::match_locale(preferred, &["en", "zh-CN"]) {
        Some("zh-CN") => catalog(Language::Chinese),
        _ => catalog(Language::English),
    }
}

pub fn catalog(language: Language) -> &'static Catalog {
    static EN: OnceLock<Arc<Catalog>> = OnceLock::new();
    static ZH: OnceLock<Catalog> = OnceLock::new();
    let english = EN.get_or_init(|| {
        Arc::new(
            Catalog::new("en-US", [include_str!("../locales/en.ftl")])
                .and_then(|catalog| {
                    catalog.with_inherited_resources([("en", plico_i18n::widgets::EN)])
                })
                .expect("validated English catalog"),
        )
    });
    match language {
        Language::English => english,
        Language::Chinese => ZH.get_or_init(|| {
            Catalog::new(
                "zh-CN",
                [
                    plico_i18n::widgets::ZH_CN,
                    include_str!("../locales/zh-CN.ftl"),
                ],
            )
            .expect("validated Chinese catalog")
            .with_fallback(english.clone())
        }),
    }
}

pub fn count_message(language: Language, id: &str, count: i64) -> String {
    let mut args = FluentArgs::new();
    args.set("count", count);
    catalog(language)
        .format(id, Some(&args))
        .expect("validated count message")
        .into_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn calendar_catalog_follows_reader_script_and_app_fallback() {
        for (preferred, expected) in [
            (&["zh_SG.UTF-8"][..], Language::Chinese),
            (&["zh-Hant", "zh-Hans"][..], Language::Chinese),
            (&["zh-HK"][..], Language::English),
            (&["ja", "en-GB"][..], Language::English),
        ] {
            assert!(std::ptr::eq(catalog_for(preferred), catalog(expected)));
        }
    }
}
