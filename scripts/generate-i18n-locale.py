"""Generate CLDR script and parent lookup tables from ICU4X datagen's cached source."""

import json
import os
from pathlib import Path
import sys
import tempfile
from zipfile import ZipFile

cldr_tag, data_dir = sys.argv[1:]
data_dir = Path(data_dir)
cache = Path(os.environ.get("ICU4X_SOURCE_CACHE", Path(tempfile.gettempdir()) / "icu4x-source-cache"))
archive = cache / f"github.com/unicode-org/cldr-json/releases/download/{cldr_tag}/cldr-{cldr_tag}-json-full.zip"

with ZipFile(archive) as source:
    parents = json.loads(source.read("cldr-core/supplemental/parentLocales.json"))["supplemental"]["parentLocales"]["parentLocale"]
    scripts = json.loads(source.read("cldr-core/scriptMetadata.json"))["scriptMetadata"]
    likely = json.loads(source.read("cldr-core/supplemental/likelySubtags.json"))["supplemental"]["likelySubtags"]

rtl_scripts = {script for script, metadata in scripts.items() if metadata["rtl"] == "YES"}
# ISO 15924 Aran is the Nastaʿlīq style of Arabic, listed separately by MyGO.
rtl_scripts.add("Aran")
rtl_languages = {key for key, tag in likely.items() if "-" not in key and tag.split("-")[1] in rtl_scripts}
# Store only regions whose likely writing direction flips their language's default.
exceptions = set()
for key, target in likely.items():
    parts = key.split("-")
    if len(parts) != 2 or len(parts[1]) not in (2, 3):
        continue
    if (parts[0] in rtl_languages) != (target.split("-")[1] in rtl_scripts):
        exceptions.add(key)

with (data_dir / "direction.bin").open("wb") as file:
    for key in sorted(rtl_scripts | rtl_languages | exceptions):
        assert len(key) <= 7, key
        file.write(key.encode().ljust(7, b"\0"))

# CLDR supplemental parent locales may name a non-prefix parent or skip to root.
with (data_dir / "parents.txt").open("w") as file:
    for child, parent in sorted(parents.items()):
        file.write(f"{child} {parent}\n")

# A presence bit distinguishes an unknown language from a known Latin-script
# language. Only non-Latin defaults need an additional script index.
present = bytearray((26**2 + 26**3 + 7) // 8)
by_language = {key: tag.split("-")[1] for key, tag in likely.items() if "-" not in key}
script_names = sorted(set(by_language.values()) - {"Latn"})
assert len(script_names) < 256
records = []
for language, script in by_language.items():
    assert language.isascii() and language.isalpha() and len(language) in (2, 3)
    ordinal = 0
    for letter in language:
        ordinal = ordinal * 26 + ord(letter) - ord("a")
    if len(language) == 3:
        ordinal += 26**2
    present[ordinal // 8] |= 1 << (ordinal % 8)
    if script != "Latn":
        records.append(ordinal.to_bytes(2, "big") + bytes([script_names.index(script)]))

with (data_dir / "language-scripts.bin").open("wb") as file:
    file.write(bytes([len(script_names)]))
    file.write("".join(script_names).encode())
    file.write(present)
    file.write(b"".join(sorted(records)))
