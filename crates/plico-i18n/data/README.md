# ICU4X locale data

`icu4x.postcard` is a generated ICU4X 2.3.0 blob (27,091 bytes), restricted to
English (`en`, `en-US`, `en-GB`), Japanese (`ja`), Simplified Chinese (`zh`, `zh-CN`) and Traditional Chinese (`zh-Hant`, `zh-Hant-TW`), with only decimal
formatting, Gregorian date/month/weekday labels, regional week starts, time patterns and
day periods, and locale fallback markers.
`locale-rules.postcard` (13,522 bytes) contains CLDR aliases and common likely subtags for BCP 47 and POSIX normalization. This global data also serves catalogs built with custom formatting data. `direction.bin` (2,415 bytes) is used by the writing-direction API and contains sorted, seven-byte zero-padded keys for RTL scripts, RTL languages and region-specific overrides. It is derived from the same CLDR distribution's script metadata and full likely subtags, including uncommon languages. Arabic's Nastaʿlīq script variant follows MyGO.

`parents.txt` (2,532 bytes) contains CLDR's explicit message-parent overrides. `language-scripts.bin` (5,794 bytes) records the default script of 7,208 languages to prevent text fallback across writing systems. Both tables are generated from the same CLDR release and are used by the message-inheritance API.

`plural-rules.postcard` (7,082 bytes) holds the full CLDR cardinal and ordinal rules. It includes locale aliases in the lookup index so the plural API can drop subtags without applying message-parent rules. Applications can use it independently of a formatting catalog.

Language negotiation uses the written-language confidence, explicit region groups and
paradigm locales of `golang.org/x/text v0.43.0` (CLDR 32), as pinned by MyGO at
`2b2ff53d`. Its registry bitmap and `match.txt` supplement the ICU4X parser
and common likely-subtag data. Run `sh scripts/i18n-match/generate.sh` to export
these tables and the 246-case regression fixture. The fixture projects both
upstream matcher suites through MyGO's high-confidence cutoff and preserves
the original supported spelling. The Go license is in `licenses/Go-BSD.txt`.

No ICU `compiled_data` feature is enabled by this crate.

Rebuild from the repository root:

```sh
cargo install icu4x-datagen --version 2.3.0 --locked --features unstable
sh scripts/generate-i18n-data.sh
```

The script pins CLDR 48.2.1 and Unicode 17.0.0 and deduplicates inherited locale records. Pass locale arguments to generate
a different subset, e.g. `sh scripts/generate-i18n-data.sh en en-US de de-DE`.
Applications can disable `embedded-data` and supply their own blob using
`Catalog::with_data`; message files are included separately by the application.
Ordinary builds never invoke datagen or download CLDR data.

The data follows Unicode License V3, included as `LICENSE-UNICODE`.
The explicit-marker/blob-provider approach and generator script were adapted
from Wabou (Apache-2.0): `crates/wabou-runtime/src/intl.rs` and
`scripts/generate-icu-data.sh`. Plico maintains its own copy; Wabou is not a build
or runtime dependency.
