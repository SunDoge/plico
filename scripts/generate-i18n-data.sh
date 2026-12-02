#!/usr/bin/env sh
# Adapted from Wabou's generate-icu-data.sh: explicit locales and data markers.
set -eu
repo_root=$(CDPATH= cd -- "$(dirname -- "$0")/.." && pwd)
datagen=${ICU4X_DATAGEN:-icu4x-datagen}
cldr=48.2.1
if [ "$#" -eq 0 ]; then set -- en en-US en-GB ja zh zh-CN zh-Hant zh-Hant-TW; fi
"$datagen" \
  --cldr-tag "$cldr" --unicode-tag 17.0.0 \
  --markers DecimalDigitsV1 DecimalSymbolsV1 \
    LocaleLikelySubtagsLanguageV1 LocaleParentsV1 CalendarWeekV1 \
    DatetimeNamesWeekdayV1 DatetimeNamesYearGregorianV1 \
    DatetimeNamesMonthGregorianV1 DatetimePatternsDateGregorianV1 \
    DatetimeNamesDayperiodV1 DatetimePatternsTimeV1 \
  --locales "$@" --deduplication retain-base-languages --format blob \
  --out "$repo_root/crates/plico-i18n/data/icu4x.postcard" --overwrite
# Language aliases, likely scripts/regions and directions are global CLDR tables.
# Keep them independent of app-specific date/number data and its chosen languages.
"$datagen" \
  --cldr-tag "$cldr" --unicode-tag 17.0.0 \
  --markers LocaleAliasesV1 LocaleLikelySubtagsLanguageV1 LocaleLikelySubtagsScriptRegionV1 \
  --locales und --format blob --out "$repo_root/crates/plico-i18n/data/locale-rules.postcard" --overwrite
python3 "$repo_root/scripts/generate-i18n-locale.py" "$cldr" "$repo_root/crates/plico-i18n/data"
# Plural selection is independent of the app's installed message catalogs.
"$datagen" --cldr-tag "$cldr" --unicode-tag 17.0.0 \
  --markers PluralsCardinalV1 PluralsOrdinalV1 --locales full \
  --deduplication none --format blob \
  --out "$repo_root/crates/plico-i18n/data/plural-rules.postcard" --overwrite
