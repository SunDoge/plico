"""Generate fixed-width, sorted CLDR direction keys from ICU4X datagen's cached source."""

import json
import os
from pathlib import Path
import sys
import tempfile
from zipfile import ZipFile

cldr_tag, output = sys.argv[1:]
cache = Path(os.environ.get("ICU4X_SOURCE_CACHE", Path(tempfile.gettempdir()) / "icu4x-source-cache"))
archive = cache / f"github.com/unicode-org/cldr-json/releases/download/{cldr_tag}/cldr-{cldr_tag}-json-full.zip"

with ZipFile(archive) as source:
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

with Path(output).open("wb") as file:
    for key in sorted(rtl_scripts | rtl_languages | exceptions):
        assert len(key) <= 7, key
        file.write(key.encode().ljust(7, b"\0"))
