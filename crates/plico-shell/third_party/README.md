# MyGO native window corners

`src/macos_window_frame.rs` adapts the native content layer rounding, clear
NSWindow backing and shadow invalidation from `internal/darwin/window.go`,
`roundContent`, MyGO revision `ee3d4bd9bd741f197de231b9fd9b002e9db55577`.
Copyright (c) 2026 MyGo contributors, MIT; see `mygo-LICENSE`.

Plico uses typed AppKit/Core Animation Rust bindings, retains the application
background in the GPU scene, and disables implicit animations while updating the
native contour. Radius stays in AppKit points; the native layer scales with the
window. On macOS, the frame no longer adds a separate circular GPU clip.

`src/macos_preferences.rs` also adapts NSWorkspace display preference queries and
`NSWorkspaceAccessibilityDisplayOptionsDidChangeNotification` registration from
MyGO `internal/darwin/{system,app}.go` at that revision. Plico uses an owned
notification token, an atomic dirty flag and its event-loop wake handle; the
observer is removed when the shell is dropped. Queries run on the UI thread in
an autorelease pool. No per-frame system preference polling is performed.


`src/macos_frame_clock.rs` references MyGO `internal/darwin/surface.go`, revision
`ee3d4bd9bd741f197de231b9fd9b002e9db55577` (MIT, see `mygo-LICENSE`): NSView-associated
display links, common run-loop modes, default frame-rate range, continuous
requests without repeated native start/stop, and idle/invisible pausing. Plico's
callback owns only a wake handle and handshake state; winit remains the event
and redraw host. No transaction-presentation implementation is copied.


`src/linux_preferences.rs` references MyGO `internal/linux/system.go` at the
same revision: notification-driven preference snapshots, portal contrast, GTK
animation/HighContrast fallbacks. Plico uses a process-shared background zbus
Settings observer and weak per-window subscriptions; it does not bind GTK or
copy the GLib ABI. Portal `reduced-motion` is preferred as a standard source,
with GNOME requests combined when those keys are exposed. MIT attribution is
retained in `mygo-LICENSE`.

`src/desktop/session/` follows MyGO's `internal/{darwin,linux,windows}/power.go`
notification sources at revision `74c3f26d8725e839a611e7ce0ef38388a906db20`
(MIT, see `mygo-LICENSE`). Plico observes them using AppKit, zbus and a Win32
window owned by its event loop, and releases all subscriptions at shutdown.


`src/macos_input.rs` and the host multi-click policy reference MyGO
`internal/darwin/surface.go`'s NSEvent click semantics and
`internal/platform/clicks.go` at `ee3d4bd9bd741f197de231b9fd9b002e9db55577` (MIT).
Plico reads the public doubleClickInterval property and keeps classification
on the injected runtime clock; native event counts/timestamps are not copied.


The custom drag-region double-click branch in `src/macos_input.rs` and
`src/titlebar_action.rs` follows MyGO `internal/darwin/window.go::TitleBarDoubleClicked`
and `ui/input.go` at the same MIT revision: AppleActionOnDoubleClick chooses
no action, miniaturization or native zoom. Plico adds same-window/mouse-event
validation and a bounded per-window event identity gate. See `mygo-LICENSE`.

`src/app.rs` also references MyGO `internal/darwin/surface.go::RequestFrame`
(`ee3d4bd9bd741f197de231b9fd9b002e9db55577`, MIT) for withholding ordinary
window presentation while out of sight. Plico preserves its own host-action,
semantic and explicit-capture settlement before the presentation gate.

The titlebar adapter prepares an owned AppKit target/action before dispatch,
allowing Plico's shared pre-hide acquisition barrier to run before a custom
header double-click invokes performMiniaturize. MyGO's existing double-click
preference mapping remains the reference; the renderer barrier ordering is
Plico-specific. The native target is retained across the local autorelease pool.

`src/frame_pacing.rs` / `src/macos_frame_clock.rs` also reference MyGO
`internal/darwin/surface.go::RequestFrame`'s immediate first frame after a pause
longer than two refresh intervals. Plico uses injected monotonic timing for the
handshake and CADisplayLink.duration for the current display interval.

The desktop context menu backends reference MyGO revision `f651b106`,
`internal/{darwin,windows,linux}/menu.go` and `internal/linux/flyout.go`
(MIT, see `mygo-LICENSE`). AppKit tracks an NSMenu relative to its owning
view. Plico draws Windows and Linux popup contents with its own renderer.

The custom popup translates the item spacing, mark columns and opaque light
and dark palettes from `internal/windows/menudraw.go` at the same revision.

The native window backdrop modules follow MyGO `internal/darwin/window.go`
(`SetVibrancy`) and `internal/windows/window.go` (`glassMargins`), revision
`492277accf7678376b04cc5a37d97cc55769c10f` (MIT, see `mygo-LICENSE`).
Plico places AppKit vibrancy below the winit Metal surface and extends the
DWM frame behind DirectComposition on Windows.
