# plico-window-wayland

Native Wayland driver and standalone Linux host for a Plico Tree view or an existing
`FrameSource`. Run from the workspace root in a Wayland session with
libxkbcommon development files installed.

```sh
cargo run --locked --release -p plico-window-wayland --example wayland-counter
mise run test:rust -- -p plico-window-wayland --lib
bash scripts/wayland-counter-smoke.sh 1.75
bash scripts/wayland-windows-smoke.sh
bash scripts/wayland-sway-smoke.sh
bash scripts/wayland-sway-smoke.sh ime
bash scripts/wayland-suspend-smoke.sh
bash scripts/wayland-input-smoke.sh
bash scripts/wayland-pointer-smoke.sh
bash scripts/wayland-resize-smoke.sh
bash scripts/wayland-hotkeys-smoke.sh
bash scripts/wayland-drag-smoke.sh
bash scripts/wayland-touch-drag-smoke.sh
bash scripts/wayland-webview-smoke.sh 1.5
bash scripts/wayland-drag-smoke.sh sender
bash scripts/wayland-drag-smoke.sh receiver
bash scripts/wayland-clipboard-smoke.sh
bash scripts/wayland-accessibility-smoke.sh
bash scripts/wayland-orca-smoke.sh
bash scripts/wayland-dolphin-smoke.sh
bash scripts/wayland-ime-smoke.sh
bash scripts/wayland-primary-smoke.sh
bash scripts/test-window-glass.sh --fakeland
```

The smoke test requires Fakeland on PATH. It creates a separate compositor,
resizes the window, clicks Increment and Notifications, enters hello, presses
Backspace and Tab, and closes the window. Check that the final screenshot
shows count 1, a checked switch and the text hell. Inspect the protocol log
for buffer allocations and viewport requests. The test adds a second output,
changes scale twice, unplugs it and checks the physical viewport after each
scale change. The suspend test verifies that an animation parks while the
window is suspended, explicit redraws and captures work without presenting,
and presentation resumes when the compositor restores the window.

The input test injects touch, pinch and swipe events at fractional scale.
The pointer test switches a Tree view between confinement, lock and free
movement. It verifies both accelerated and unaccelerated deltas. Implement
`TreeView::pointer_constraint` and `TreeView::on_relative_motion` to opt in.
Provide a way to release the lock, such as Escape. Unsupported compositors
retain ordinary mouse behavior. Losing focus releases the protocol object.
The library tests use an in-process Wayland server to check pen axes, cursor
shape requests, drag serials, direct-input resize, cancellation and device
removal. If both the cursor-shape protocol and a usable Xcursor theme are
unavailable, the mouse and pen display a built-in arrow at the cursor surface's
scale. The tests exercise this fallback with an empty Xcursor search path.
They also unplug a tablet while the pen is pressed and reuse the same pen on
another tablet, checking that the previous contact and grab are cleared.
The resize test uses a nested KWin desktop to verify that an
undecorated window receives clicks on its last content pixel and only
resizes along permitted axes when dragged from outside its content. The hotkeys test requires
KWin and the KDE GlobalShortcuts portal. It runs them with a private home
and session bus, hides the window and restores it with the same shortcut.

The host requests server decorations and drives animation with wl_surface
callbacks. With wp_viewporter it keeps buffer scale at one and crops the
active physical pixels to the logical destination. Fractional scale is
optional. Without viewporter it uses integer scale and exact-size buffers.
Only Vulkan surfaces supporting COPY_DST opt into bounded buffer reuse.
Spare capacity persists until a larger growth or sufficient contraction.

The Linux wgpu shell selects this driver when WAYLAND_DISPLAY or
WAYLAND_SOCKET is set. It owns one connection for multiple windows and
xdg_popup menus. The shell supplies extensions, clipboard, accessibility,
window factories, HUD and recording via the shared plico-window contract.
Standalone run_source callers provide their own services.

Each wl_seat has its own keyboard, IME, tablet, pointer, touch contacts,
drag offers and selections. Queued events retain the seat through popup
forwarding. A window loses keyboard focus when its last keyboard leaves.
The Tree still has one focused widget per window. The private compositor
tests simultaneous touch IDs, unplug during contact and two keyboards
typing into different windows with independent modifiers.

The driver supports keyboard repeat, scrolling, touch,
tablet pen axes and buttons, touchpad gestures, drag and drop, and client decorations when server
decorations are unavailable. Text-input-v3 sends composition edits to
the existing Plico editor. The counter smoke test checks cursor geometry,
surrounding text and disable on blur. The windows test exercises the shell
including menu selection, capture, window recreation, activation tokens and
decoration changes. The clipboard test checks selection ownership and transfer
of text, HTML, file URIs and custom MIME data between two clients.
The PRIMARY test requires wl-clipboard. It selects and pastes within one
field, exchanges UTF-8 with another process and checks the regular clipboard
is unchanged. The
accessibility test invokes a button via AT-SPI on an isolated bus.
The Orca test reads speech output from the reader's debug log with audio
disabled. Only Orca's keyboard helper needs Xvfb. The application uses Wayland.
The Dolphin test drags a temporary file with a Unicode name, a space and a
hash sign into Plico and verifies the decoded path and copy operation.
The drag test runs two clients, sends a drag icon and verifies both a large
UTF-8 transfer and its HTML alternative. The optional sender and receiver
arguments replace one peer with GTK 4 via system Python and PyGObject.
The GTK receiver checks the entire Unicode text under the C locale.
The touch drag test uses nested KWin to route the contact between two
processes, checks the touch serial against start_drag and verifies both
representations at the target. Failed reads reject the whole drop.
The IME test runs KWin with Fcitx5 Pinyin
on a private bus, records the candidate window and checks preedit, commit
and surrounding text. The glass test compares a checkerboard behind a
translucent window with KWin blur on and off. Physical pen input and touchpad gestures still require desktop tests.

The compositor controls toplevel positioning and stacking. A frame callback
permits the next frame and does not report actual presentation time.

## Application identity

Use `WindowOptions::app_id("dev.plico.Example")` to match a desktop file.
By default the executable stem identifies the application. When the compositor
advertises xdg-toplevel-icon-v1, `WindowOptions::icon` accepts an XDG theme
name or square RGBA8 pixels. Without this protocol the desktop resolves the
application icon from its desktop entry.

The icon, pointer constraint, keyboard focus and primary selection implementations adapt [Winit's Wayland backend](https://github.com/rust-windowing/winit/tree/d597ced770f3263f66ab901cc27bf7984e314465/winit-wayland/src)
under [Apache-2.0](../../licenses/Winit-Apache-2.0.txt). Icon submission shares the SHM
pixel conversion with drag previews and supports theme names.
