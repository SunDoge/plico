#!/usr/bin/env bash
# Run from the repository root with the DuckDB CLI on PATH.
set -eu
dir=$(mktemp -d)
trap 'rm -rf "$dir"' EXIT
file="$dir/frames.jsonl"
report() {
    duckdb -bail -csv -cmd "SET VARIABLE recording = '$file';" < scripts/frame_report.sql
}

cat > "$file" <<'JSON'
{"kind":"header","version":1}
{"kind":"cpu","frame_id":1,"presented":true,"redraw_ms":3}
{"kind":"cpu","frame_id":2,"presented":true,"redraw_ms":5,"scene_prepare_ms":1.25,"queue_present_ms":0.125}
{"kind":"gpu","frame_id":2,"gpu_ms":4}
{"kind":"gpu","frame_id":1,"gpu_ms":6}
{"kind":"cpu","frame_id":3,"presented":true,"redraw_ms":1}
{"kind":"cpu","frame_id":4,"presented":false,"redraw_ms":99}
{"kind":"gpu","frame_id":5,"gpu_ms":10}
{"kind":"display","frame_id":2,"displayed_ns":26000000,"refresh_ns":8000000,"discarded":false}
{"kind":"display","frame_id":1,"displayed_ns":10000000,"refresh_ns":8000000,"discarded":false}
{"kind":"display","frame_id":3,"discarded":true}
{"kind":"end","dropped":1}
JSON
duckdb -bail -csv -cmd "SET VARIABLE recording = '$file';" <<'SQL' > "$dir/result"
.read scripts/frame_report.sql
SELECT interval_ms, refresh_ms FROM frame_display WHERE frame_id = 2;
SELECT frame_id, gpu_ms FROM frames ORDER BY frame_id;
SQL
grep -qx '16.0,8.0' "$dir/result"
grep -qx 'true,1,4,3,2,1,1,1' "$dir/result"
grep -qx '1,6.0' "$dir/result"
grep -qx '2,4.0' "$dir/result"
grep -qx '3,NULL' "$dir/result"
grep -qx 'redraw_ms,3,3.0,5.0,5.0' "$dir/result"

grep -qx 'scene_prepare_ms,1,1.25,1.25,1.25' "$dir/result"
grep -qx 'queue_present_ms,1,0.125,0.125,0.125' "$dir/result"

head -2 "$file" > "$dir/partial"
printf '{"kind":"gpu","frame' >> "$dir/partial"
mv "$dir/partial" "$file"
report > "$dir/result"
grep -qx 'false,NULL,1,1,0,0,1,0' "$dir/result"
printf '\n{"kind":"cpu","frame_id":2}\n' >> "$file"
if report > /dev/null 2>&1; then
    echo 'Corrupt interior record accepted' >&2
    exit 1
fi
