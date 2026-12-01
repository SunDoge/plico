#!/bin/sh
# Export the exact CLDR matching rules used by the MyGO reference.
# Go is needed only to update the checked-in file.
set -eu
here=$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)
source=$(go mod download -json golang.org/x/text@v0.43.0 | python3 -c 'import json,sys; print(json.load(sys.stdin)["Dir"])')
tmp=$(mktemp -d)
trap 'chmod -R u+w "$tmp" && rm -rf "$tmp"' EXIT
cp -R "$source/." "$tmp/"
chmod -R u+w "$tmp"
cp "$here/registered.go" "$tmp/internal/language/plico_registry.go"
cp "$here/export_test.go" "$tmp/language/plico_export_test.go"
cp "$here/fixtures_test.go" "$tmp/language/plico_fixtures_test.go"
(cd "$tmp" && GOWORK=off PLICO_MATCH_TABLE="$here/../../crates/plico-i18n/data/match.txt" go test -count=1 ./language -run '^TestExportPlico')
