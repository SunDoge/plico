#!/usr/bin/env bash
# Validate parented dialogs on KWin, or set WAYLAND_DIALOG_COMPOSITOR=weston.
# Pass --without-gtk to exercise the built-in dialog path.
# Pass --without-file-portal to exercise the GTK file chooser.
# Pass --builtin-file-chooser to exercise the file chooser without GTK or portal.
set -euo pipefail
source scripts/wayland-test-session.sh 1 960x720
outer="$XDG_RUNTIME_DIR/$WAYLAND_DISPLAY"
mkdir -p reports
out=$(mktemp -d "$PWD/reports/wayland-dialog.XXXXXXXX")
ns=$(mktemp -d)
trap 'kill "$server" 2>/dev/null || true; wait "$server" || true; rm -rf -- "$ns"' EXIT
features=${1:-}
if [[ $features == --without-gtk || $features == --builtin-file-chooser ]]; then
    if [[ $features == --builtin-file-chooser ]]; then
        export WAYLAND_DIALOG_NO_FILE_PORTAL=1
    fi
    features=
    mkdir "$ns/missing-gtk"
    cc -shared -x c /dev/null -o "$ns/missing-gtk/libgtk-4.so.1"
    cc -shared -x c /dev/null -o "$ns/missing-gtk/libgtk-3.so.0"
    export LD_LIBRARY_PATH="$ns/missing-gtk${LD_LIBRARY_PATH:+:$LD_LIBRARY_PATH}"
    export WAYLAND_DIALOG_EXPECT_GTK=none
elif [[ $features == --without-file-portal ]]; then
    features=
    export WAYLAND_DIALOG_NO_FILE_PORTAL=1
fi
cat >"$out/portal.py" <<'PY'
import os
from pathlib import Path
from gi.repository import Gio, GLib

bus = Gio.bus_get_sync(Gio.BusType.SESSION)
reply = bus.call_sync("org.freedesktop.DBus", "/org/freedesktop/DBus", "org.freedesktop.DBus",
                     "RequestName", GLib.Variant("(su)", ("org.freedesktop.portal.Desktop", 4)),
                     GLib.VariantType.new("(u)"), Gio.DBusCallFlags.NONE, -1, None)
assert reply.unpack()[0] == 1
xml = """<node><interface name="org.freedesktop.portal.FileChooser">
  <property name="version" type="u" access="read"/>
  <method name="OpenFile">
    <arg type="s" direction="in"/><arg type="s" direction="in"/>
    <arg type="a{sv}" direction="in"/><arg type="o" direction="out"/>
  </method>
  <method name="SaveFile">
    <arg type="s" direction="in"/><arg type="s" direction="in"/>
    <arg type="a{sv}" direction="in"/><arg type="o" direction="out"/>
  </method></interface></node>"""
iface = Gio.DBusNodeInfo.new_for_xml(xml).interfaces[0]

def choose(conn, sender, _path, _interface, method, parameters, invocation):
    parent, title, options = parameters.unpack()
    if os.environ.get("WAYLAND_DIALOG_COMPOSITOR") == "weston":
        assert parent == ""
    else:
        assert parent.startswith("wayland:")
    assert options["modal"]
    path = f"/org/freedesktop/portal/desktop/request/{sender[1:].replace('.', '_')}/{options['handle_token']}"
    print("parent=" + parent, flush=True)
    if title == "Plico pending probe":
        assert method == "OpenFile"

        def sender_gone(_conn, _sender, _path, _interface, _signal, parameters):
            name, old_owner, new_owner = parameters.unpack()
            if name == sender and old_owner and not new_owner:
                Path(os.environ["XDG_RUNTIME_DIR"], "portal-disconnected").touch()

        conn.signal_subscribe(
            "org.freedesktop.DBus", "org.freedesktop.DBus", "NameOwnerChanged",
            "/org/freedesktop/DBus", sender, Gio.DBusSignalFlags.NONE, sender_gone,
        )
        invocation.return_value(GLib.Variant("(o)", (path,)))
        Path(os.environ["XDG_RUNTIME_DIR"], "portal-pending").touch()
        print("pending chooser", flush=True)
        return
    response = 0
    if title == "Plico chooser probe":
        assert method == "OpenFile" and options["multiple"]
        uris = ["file:///tmp/plico%20dialog%20%231.txt"]
    elif title == "Plico save probe":
        assert method == "SaveFile" and options["current_name"] == "example.txt"
        uris = ["file:///tmp/example.txt"]
    else:
        assert title == "Plico directory probe" and method == "OpenFile" and options["directory"]
        response, uris = 1, []
    invocation.return_value(GLib.Variant("(o)", (path,)))
    reply = GLib.Variant("(ua{sv})", (response, {"uris": GLib.Variant("as", uris)}))
    conn.emit_signal(sender, path, "org.freedesktop.portal.Request", "Response", reply)

if not os.environ.get("WAYLAND_DIALOG_NO_FILE_PORTAL"):
    bus.register_object("/org/freedesktop/portal/desktop", iface, choose,
                        lambda *_: GLib.Variant("u", 4), None)
print("ready", flush=True)
GLib.MainLoop().run()
PY
dbus-run-session -- bash -euo pipefail -s -- "$outer" "$out" "$ns" "$features" <<'SESSION'
outer=$1 out=$2 ns=$3
features=()
if [[ -n $4 ]]; then features=(--features "$4"); fi
unset DISPLAY WAYLAND_SOCKET
export WAYLAND_DISPLAY=plico-dialog XDG_RUNTIME_DIR="$ns" XDG_CONFIG_HOME="$ns/config"
mkdir -p "$XDG_CONFIG_HOME"
/usr/bin/python3 "$out/portal.py" >"$out/portal.log" 2>&1 &
portal=$!
trap 'kill ${wm:-} ${app:-} "$portal" 2>/dev/null || true; wait || true' EXIT
for _ in {1..100}; do
    grep -q '^ready$' "$out/portal.log" && break
    sleep .05
done
grep -q '^ready$' "$out/portal.log"
if [[ ${WAYLAND_DIALOG_COMPOSITOR:-kwin} == weston ]]; then
    printf '[shell]\npanel-position=none\n' >"$ns/weston.ini"
    if [[ -n ${WESTON_TEST_SHELL_CLIENT:-} ]]; then
        printf 'client=%s\n' "$WESTON_TEST_SHELL_CLIENT" >>"$ns/weston.ini"
    fi
    "${WESTON_TEST_BIN:-weston}" --backend=wayland --renderer=gl --display="$outer" \
        --width=960 --height=720 --socket="$WAYLAND_DISPLAY" --config="$ns/weston.ini" \
        --log="$out/weston.log" &
    dialog_pattern='xdg_toplevel.*\.set_title\("Plico (modal|cancel) probe"\)'
else
    kwin_wayland --no-lockscreen --wayland-display "$outer" --width 960 --height 720 --socket "$WAYLAND_DISPLAY" >"$out/kwin.log" 2>&1 &
    dialog_pattern='zxdg_imported_v2.*set_parent_of'
fi
if [[ ${WAYLAND_DIALOG_EXPECT_GTK:-} == none ]]; then
    dialog_pattern='xdg_toplevel.*\.set_title\("Plico (modal|cancel) probe"\)'
fi
wm=$!
for _ in {1..100}; do
    [[ -S "$ns/$WAYLAND_DISPLAY" ]] && break
    sleep .05
done
[[ -S "$ns/$WAYLAND_DISPLAY" ]]
test_name=dialogs_use_their_wayland_parent
if [[ ${WAYLAND_DIALOG_NO_FILE_PORTAL:-} == 1 ]]; then
    test_name=file_chooser_falls_back_without_portal
    dialog_pattern='xdg_toplevel.*\.set_title\("Plico fallback (open|save|directory|pending)"\)'
    mkdir "$ns/picker"
    touch "$ns/picker/selected #1.txt"
fi
G_DEBUG=fatal-criticals WAYLAND_DEBUG=client timeout 90 bun run test:rust -p plico-shell "${features[@]}" --test wayland_dialog -- --ignored --nocapture "$test_name" >"$out/app.log" 2>&1 &
app=$!
answer_dialog() {
    local count=$1 key=$2
    for _ in {1..1200}; do
        if [[ $(grep -Ec "$dialog_pattern" "$out/app.log") -ge $count ]]; then
            sleep .3
            fakeland ctl key "$key"
            return
        fi
        kill -0 "$app" 2>/dev/null || break
        sleep .05
    done
    tail -30 "$out/app.log"
    cat "$out/portal.log"
    return 1
}
if [[ ${WAYLAND_DIALOG_NO_FILE_PORTAL:-} == 1 ]]; then
    answer_dialog 1 ctrl+l
    fakeland ctl key ctrl+a
    fakeland ctl type "$ns/picker/selected #1.txt"
    fakeland ctl key Return
    answer_dialog 2 Return
    if [[ ${WAYLAND_DIALOG_EXPECT_GTK:-} == none ]]; then
        answer_dialog 3 Return
    else
        answer_dialog 3 Escape
    fi
    for _ in {1..100}; do
        if grep -Fq '.set_title("Plico fallback pending")' "$out/app.log"; then
            sleep .3
            touch "$ns/hide-parent"
            break
        fi
        sleep .05
    done
    [[ -f "$ns/hide-parent" ]]
else
    answer_dialog 1 Return
    answer_dialog 2 Escape
fi
if [[ ${WAYLAND_DIALOG_EXPECT_GTK:-} == none && ${WAYLAND_DIALOG_NO_FILE_PORTAL:-} != 1 ]]; then
    for _ in {1..100}; do
        if [[ -f "$ns/portal-pending" ]] && grep -Fq '.set_title("Plico active probe")' "$out/app.log"; then
            touch "$ns/hide-parent"
            break
        fi
        sleep .05
    done
    [[ -f "$ns/hide-parent" ]]
fi
wait "$app" || { tail -30 "$out/app.log"; cat "$out/portal.log"; exit 1; }
unset app
if [[ ${WAYLAND_DIALOG_EXPECT_GTK:-} == none ]]; then
    awk '
        / -> / {
            line = $0
            sub(/^.* -> /, "", line)
            split(line, fields, /[(), ]+/)
            object = fields[1]
            sub(/\.[^.]+$/, "", object)
            if (line ~ /^xdg_wm_base#[0-9]+\.get_xdg_surface\(/) {
                surface[fields[4]] = fields[5]
                committed[fields[5]] = 0
            } else if (line ~ /^xdg_surface#[0-9]+\.get_toplevel\(/) {
                toplevel[fields[4]] = surface[object]
            } else if (line ~ /^xdg_wm_dialog_v1#[0-9]+\.get_xdg_dialog\(/) {
                dialog[fields[4]] = toplevel[fields[5]]
            } else if (line ~ /^wl_surface#[0-9]+\.commit\(/) {
                committed[object] = 1
            } else if ((line ~ /^xdg_toplevel#[0-9]+\.set_parent\(xdg_toplevel/ && committed[toplevel[object]]) ||
                        (line ~ /^xdg_dialog_v1#[0-9]+\.set_modal\(/ && committed[dialog[object]])) {
                print "Modal property set after the initial commit: " line > "/dev/stderr"
                exit 1
            }
        }
    ' "$out/app.log"
fi
if [[ ${WAYLAND_DIALOG_NO_FILE_PORTAL:-} == 1 ]]; then
    if [[ ${WAYLAND_DIALOG_EXPECT_GTK:-} == none ]]; then
        [[ $(grep -cE 'xdg_toplevel.*\.set_parent\(xdg_toplevel' "$out/app.log") == 4 ]]
        if grep -Eq 'wl_registry.*"xdg_wm_dialog_v1"' "$out/app.log"; then
            [[ $(grep -cE 'xdg_dialog_v1.*\.set_modal\(' "$out/app.log") == 4 ]]
        fi
    elif [[ ${WAYLAND_DIALOG_COMPOSITOR:-kwin} != weston ]]; then
        [[ $(grep -cE 'zxdg_imported_v2.*\.set_parent_of\(' "$out/app.log") == 4 ]]
    fi
    grep -F 'test result: ok. 1 passed' "$out/app.log"
    exit 0
fi
[[ -f "$ns/portal-disconnected" ]]
if [[ ${WAYLAND_DIALOG_COMPOSITOR:-kwin} == weston ]]; then
    [[ $(grep -c '^parent=$' "$out/portal.log") == 4 ]]
    if grep -Fq '.import_toplevel(' "$out/app.log"; then
        echo "Unexpected import on a compositor without xdg-foreign" >&2
        exit 1
    fi
else
    [[ $(grep -c '^parent=wayland:' "$out/portal.log") == 4 ]]
    handle=$(sed -n 's/^parent=wayland://p' "$out/portal.log" | sort -u)
    [[ -n "$handle" ]]
    grep -F ".handle(\"$handle\")" "$out/app.log"
    if [[ ${WAYLAND_DIALOG_EXPECT_GTK:-} != none ]]; then
        grep -F '.import_toplevel(' "$out/app.log" | grep -Fq "$handle"
    fi
fi
if [[ ${WAYLAND_DIALOG_EXPECT_GTK:-} == none ]]; then
    [[ $(grep -cE 'xdg_toplevel.*\.set_parent\(xdg_toplevel' "$out/app.log") == 3 ]]
    ! grep -Fq '.set_title("Plico queued probe")' "$out/app.log"
    if grep -Eq 'wl_registry.*"xdg_wm_dialog_v1"' "$out/app.log"; then
        [[ $(grep -cE 'xdg_dialog_v1.*\.set_modal\(' "$out/app.log") == 3 ]]
    fi
fi
grep -F 'test result:' "$out/app.log"
if [[ -z $4 ]]; then
    binary=$(sed -n 's/^ *Running unittests .* (\(.*\))$/\1/p; s/^ *Running tests\/wayland_dialog.rs (\(.*\))$/\1/p' "$out/app.log")
    [[ -x "$binary" ]]
    links=$(ldd "$binary")
    if grep -E 'lib(gtk|gdk)-[34][.]so' <<<"$links"; then
        echo "Default binary has a link-time GTK dependency" >&2
        exit 1
    fi
fi
SESSION
