//! Locale identity and writing direction following MyGO i18n/i18n.go,
//! revision 2b2ff53d (MIT; see repository licenses/MyGo-MIT.txt).
use crate::Error;
use icu_locale::{LocaleCanonicalizer, LocaleExpander};
use icu_locale_core::{
    Locale,
    subtags::{Script, script},
};
use icu_provider::buf::AsDeserializingBufferProvider;
use icu_provider_blob::BlobDataProvider;
use plico::Direction;
use std::sync::LazyLock;

struct Rules {
    expander: LocaleExpander,
    canonicalizer: LocaleCanonicalizer,
}

static RULES: LazyLock<Rules> = LazyLock::new(|| {
    let provider =
        BlobDataProvider::try_new_from_static_blob(include_bytes!("../data/locale-rules.postcard"))
            .expect("validated CLDR locale rules");
    let expander = LocaleExpander::try_new_common_with_buffer_provider(&provider)
        .expect("generated likely subtags");
    let data = provider.as_deserializing();
    Rules {
        canonicalizer: LocaleCanonicalizer::try_new_with_expander_unstable(&data, expander.clone())
            .expect("generated locale aliases"),
        expander,
    }
});

/// Canonical BCP 47 tag, accepting POSIX language, codeset and script modifiers.
/// A malformed tag, bare `und`, or the POSIX invariant locale has no language.
pub fn normalize(locale: &str) -> Option<String> {
    parse(locale).ok().map(|tag| tag.to_string())
}

pub(super) fn maximize(
    id: &icu_locale_core::LanguageIdentifier,
) -> icu_locale_core::LanguageIdentifier {
    let mut expanded = id.clone();
    RULES.expander.maximize(&mut expanded);
    expanded
}

pub(super) fn likely_script(id: &icu_locale_core::LanguageIdentifier) -> Option<Script> {
    maximize(id).script
}

/// Writing direction of the explicit or CLDR-inferred script; defaults to LTR.
pub fn direction(locale: &str) -> Direction {
    parse(locale).map_or(Direction::Ltr, |tag| tag_direction(&tag))
}

fn tag_direction(tag: &Locale) -> Direction {
    let id = &tag.id;
    let rtl = if let Some(script) = id.script.filter(|s| *s != script!("Zzzz")) {
        direction_key(script.as_str(), None)
    } else {
        let language = id.language.as_str();
        let regional_override = id
            .region
            .is_some_and(|region| direction_key(language, Some(region.as_str())));
        direction_key(language, None) != regional_override
    };
    if rtl { Direction::Rtl } else { Direction::Ltr }
}

// Generated fixed-width CLDR records contain RTL scripts, RTL languages and
// language-region exceptions. Direction does not require the full likely-subtags table.
fn direction_key(tag: &str, region: Option<&str>) -> bool {
    const DATA: &[u8] = include_bytes!("../data/direction.bin");
    let mut key = [0u8; 7];
    let bytes = tag.as_bytes();
    let end = region.map_or(bytes.len(), |r| bytes.len() + r.len() + 1);
    if end > 7 {
        return false;
    }
    key[..bytes.len()].copy_from_slice(bytes);
    if let Some(region) = region {
        key[bytes.len()] = b'-';
        key[bytes.len() + 1..end].copy_from_slice(region.as_bytes());
    }
    DATA.as_chunks::<7>().0.binary_search(&key).is_ok()
}

pub(super) fn parse(input: &str) -> Result<Locale, Error> {
    let invalid = |details: &str| Error::Locale {
        locale: input.to_owned(),
        details: details.to_owned(),
    };
    let locale = input.trim();
    let (base, modifier) = locale.split_once('@').unwrap_or((locale, ""));
    if modifier.contains('@') {
        return Err(invalid("multiple POSIX locale modifiers"));
    }
    let base = base.split_once('.').map_or(base, |(tag, _)| tag);
    if matches!(base, "" | "C" | "POSIX") {
        return Err(invalid("invariant locale has no language"));
    }
    let bcp47 = if base.contains('_') {
        std::borrow::Cow::Owned(base.replace('_', "-"))
    } else {
        std::borrow::Cow::Borrowed(base)
    };
    let mut tag: Locale = bcp47
        .parse()
        .map_err(|e: icu_locale_core::ParseError| invalid(&e.to_string()))?;
    if tag == Locale::UNKNOWN {
        return Err(invalid("undefined language"));
    }
    RULES.canonicalizer.canonicalize(&mut tag);
    let script: Option<Script> = match modifier.to_ascii_lowercase().as_str() {
        "latin" => Some(script!("Latn")),
        "cyrillic" => Some(script!("Cyrl")),
        "arabic" => Some(script!("Arab")),
        "devanagari" => Some(script!("Deva")),
        "hebrew" => Some(script!("Hebr")),
        _ => None,
    };
    if let Some(script) = script {
        if tag.id.region.is_none() {
            let mut likely = tag.id.clone();
            RULES.expander.maximize(&mut likely);
            tag.id.region = likely.region;
        }
        tag.id.script = Some(script);
    }
    Ok(tag)
}
