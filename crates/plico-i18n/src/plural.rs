//! Cardinal and ordinal rules following MyGO i18n/plural.go, MIT, revision 2b2ff53d.
pub use icu_plurals::{PluralCategory, PluralRuleType, PluralRules};
use icu_provider_blob::BlobDataProvider;
use std::sync::LazyLock;

static DATA: LazyLock<BlobDataProvider> = LazyLock::new(|| {
    BlobDataProvider::try_new_from_static_blob(include_bytes!("../data/plural-rules.postcard"))
        .expect("validated CLDR plural rules")
});

/// Load reusable CLDR rules for quantities or positions. Pass a borrowed
/// [`crate::Decimal`] to `category_for` to preserve trailing fraction zeros.
/// Missing languages use the root rule, which always selects Other.
pub fn plural_rules(locale: &str, kind: PluralRuleType) -> PluralRules {
    let id = crate::locale::parse(locale)
        .ok()
        .map(|locale| locale.id.to_string());
    let mut tag = id.as_deref();
    while let Some(candidate) = tag {
        if let Ok(locale) = candidate.parse::<icu_locale_core::Locale>()
            && let Ok(rules) =
                PluralRules::try_new_with_buffer_provider(&*DATA, locale.into(), kind.into())
        {
            return rules;
        }
        tag = candidate.rsplit_once('-').map(|(parent, _)| parent);
    }
    PluralRules::try_new_with_buffer_provider(&*DATA, Default::default(), kind.into())
        .expect("generated CLDR root plural rules")
}

/// Parse a decimal exactly as written, including significant fraction zeros and
/// CLDR compact notation (`1.20c6`, also accepted as `1.20e6`).
pub fn plural_operands(input: &str) -> Result<icu_plurals::PluralOperands, crate::Error> {
    let invalid = || crate::Error::PluralOperand {
        input: input.into(),
    };
    let number = input.trim();
    let unsigned = number.strip_prefix(['-', '+']).unwrap_or(number);
    let (mantissa, exponent) = match unsigned.split_once(['c', 'C', 'e', 'E']) {
        Some((mantissa, exp)) => (
            mantissa,
            exp.parse::<usize>()
                .ok()
                .filter(|&e| e <= 100)
                .ok_or_else(invalid)?,
        ),
        None => (unsigned, 0),
    };
    let (whole, fraction) = match mantissa.split_once('.') {
        Some((_, "")) => return Err(invalid()),
        Some(parts) => parts,
        None => (mantissa, ""),
    };
    if mantissa.is_empty()
        || !whole
            .bytes()
            .chain(fraction.bytes())
            .all(|b| b.is_ascii_digit())
    {
        return Err(invalid());
    }
    let shifted = exponent.min(fraction.len());
    let (shift, fraction) = fraction.split_at(shifted);
    let trimmed = fraction.trim_end_matches('0');
    // MyGO preserves the low 18 digits and sets a high sentinel. This keeps
    // modulo rules exact for long numbers without mistaking them for small ones.
    fn digits(bytes: impl Iterator<Item = u8>) -> u64 {
        const MOD: u64 = 1_000_000_000_000_000_000;
        let mut value = 0;
        let mut large = false;
        for byte in bytes {
            value = (value % MOD) * 10 + u64::from(byte - b'0');
            large |= value >= MOD;
        }
        value % MOD + if large { MOD } else { 0 }
    }
    Ok(icu_plurals::RawPluralOperands {
        i: digits(
            whole
                .bytes()
                .chain(shift.bytes())
                .chain(std::iter::repeat_n(b'0', exponent - shifted)),
        ),
        v: fraction.len(),
        w: trimmed.len(),
        f: digits(fraction.bytes()),
        t: digits(trimmed.bytes()),
        c: exponent,
    }
    .into())
}
