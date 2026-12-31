#!/usr/bin/env bash
# Build once, then compile the foreign consumers from a relocated SDK.
set -euo pipefail
crate=$(cd "$(dirname "$0")/.." && pwd)
cd "$crate/../.."
sdk=$(python3 "$crate/scripts/build-linux.py")
work=$(mktemp -d)
trap 'rm -r -- "$work"' EXIT
cp -R "$sdk" "$work/sdk"
sdk="$work/sdk"

cargo tree --locked -p plico-ffi --edges normal --prefix none > "$work/deps"
if grep -E '^plico-(tree|desktop|ui|shadcn|shell|tyle) ' "$work/deps"; then
    echo "Unexpected component or application dependency in plico-ffi" >&2
    exit 1
fi

cd "$work"
unset WAYLAND_DISPLAY WAYLAND_SOCKET DISPLAY
export PKG_CONFIG_PATH="$sdk/lib/pkgconfig"
export LD_LIBRARY_PATH="$sdk/lib${LD_LIBRARY_PATH:+:$LD_LIBRARY_PATH}"
export LC_ALL=C
read -ra includes <<< "$(pkg-config --cflags plico-ffi)"
read -ra shared <<< "$(pkg-config --libs plico-ffi)"
read -ra native <<< "$(pkg-config --variable=native_libs plico-ffi)"
common=(-std=c11 -Wall -Wextra -Werror -pedantic -pthread "${includes[@]}")

# Only stable C entry points may appear in the shared library's public API.
"${CC:-cc}" -E -P "$sdk/include/plico.h" | grep -oE 'plico_[a-z0-9_]+\(' | tr -d '(' | sort > declared
nm -D --defined-only "$sdk/lib/libplico_ffi.so" | awk '{print $3}' | sort > exported
diff -u declared exported
printf 'Validated %s C exports\n' "$(wc -l < exported)"
printf '#include <plico.h>\nint main(){return plico_abi_version() < PLICO_ABI_V1;}\n' |
    "${CXX:-c++}" -x c++ -std=c++17 -Wall -Wextra -Werror -pedantic \
        "${includes[@]}" - "${shared[@]}" -o cpp
./cpp

for mode in shared static; do
    mkdir "$mode"
    echo "Checking $mode linking"
    libs=("${shared[@]}")
    if [[ "$mode" == static ]]; then
        libs=("$sdk/lib/libplico_ffi.a" "${native[@]}")
    fi
    for src in "$sdk"/examples/*.c "$crate"/tests/*.c; do
        name=$(basename "$src" .c)
        "${CC:-cc}" "${common[@]}" "$src" "${libs[@]}" -o "$mode/$name"
    done
    "${CC:-cc}" "${common[@]}" -DWINDOW_TEST "$sdk/examples/passes.c" \
        "${libs[@]}" -o "$mode/texture-window"
    readelf -d "$mode/offscreen" > "$mode/needed"
    if grep -Fq 'libplico_ffi.so' "$mode/needed"; then
        [[ "$mode" == shared ]]
    else
        [[ "$mode" == static ]]
    fi
    for test in contracts offscreen passes; do
        timeout 30 "$mode/$test"
    done
    (
        cd "$mode"
        timeout 30 xvfb-run -a -s '-screen 0 1440x900x24' env XDG_SESSION_TYPE=x11 bash -eu <<'X11'
./lifecycle
./texture-window
./input &
pid=$!
trap 'kill "$pid" 2>/dev/null || true' EXIT
win=$(xdotool search --sync --onlyvisible --name '^Plico input$' | head -1)
xdotool windowfocus --sync "$win"
xdotool mousemove --window "$win" 72 90 click 1
xdotool key ctrl+c
xdotool key ctrl+v
xdotool windowsize "$win" 480 280
wait "$pid"
trap - EXIT
X11
    )
done
