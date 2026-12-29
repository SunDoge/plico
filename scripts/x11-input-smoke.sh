#!/usr/bin/env bash
# Requires Xvfb, xdotool, Vulkan, dbus-run-session and Fcitx5 with Pinyin.
set -euo pipefail
if [[ ${1:-} != --isolated ]]; then
    cargo test --locked --profile ci -p plico-window-x11 --lib --no-run
    exec xvfb-run -a dbus-run-session -- bash "$0" --isolated
fi
unset WAYLAND_DISPLAY WAYLAND_SOCKET
export XMODIFIERS=@im=fcitx XDG_SESSION_TYPE=x11 LANG=C.UTF-8
if [[ -z "${VK_DRIVER_FILES:-}" && -f /usr/share/vulkan/icd.d/lvp_icd.json ]]; then
    export VK_DRIVER_FILES=/usr/share/vulkan/icd.d/lvp_icd.json
fi
tmp=$(mktemp -d)
config=$tmp/config
mkdir -p "$config/fcitx5" "$tmp/runtime"
chmod 700 "$tmp/runtime"
cat >"$config/fcitx5/profile" <<'EOF'
[Groups/0]
Name=Default
Default Layout=us
DefaultIM=pinyin

[Groups/0/Items/0]
Name=keyboard-us
Layout=

[Groups/0/Items/1]
Name=pinyin
Layout=

[GroupOrder]
0=Default
EOF
mkdir -p "$config/fcitx5/conf"
printf "PreeditMode=Composing pinyin\n" > "$config/fcitx5/conf/pinyin.conf"
printf "[Behavior]\nPreeditEnabledByDefault=True\n" > "$config/fcitx5/config"
echo UseOnTheSpot=True > "$config/fcitx5/conf/xim.conf"
env XDG_CONFIG_HOME="$config" XDG_CACHE_HOME="$tmp/cache" \
    XDG_DATA_HOME="$tmp/data" XDG_RUNTIME_DIR="$tmp/runtime" \
    fcitx5 --disable wayland,waylandim,ibus,notifications,notificationitem >"$tmp/fcitx.log" 2>&1 &
pid=$!
trap 'kill "$pid" || true; wait "$pid" || true; rm -rf "$tmp"' EXIT
for _ in {1..100}; do
    if fcitx5-remote -n 2>/dev/null | grep -q .; then break; fi
    sleep .05
done
fcitx5-remote -n || { cat "$tmp/fcitx.log" >&2; exit 1; }
timeout 120 mise run test:rust -- -p plico-window-x11 --lib -- --include-ignored --test-threads=1
