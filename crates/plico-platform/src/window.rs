//! Backend-neutral native-window requests.

use serde::{Deserialize, Serialize};

/// Stacking level requested for a native window.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum WindowLevel {
    /// Keep the window below ordinary application windows where supported.
    AlwaysOnBottom,
    /// Use the platform's ordinary application-window level.
    #[default]
    Normal,
    /// Keep the window above ordinary application windows where supported.
    AlwaysOnTop,
}

/// Whether a native window participates in pointer hit testing.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum WindowInputMode {
    /// Deliver pointer input to the window normally.
    #[default]
    Interactive,
    /// Let pointer input pass through to windows underneath where supported.
    Passthrough,
}

/// Native compositor material used behind transparent window content.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum WindowBackground {
    /// Fully opaque window background.
    #[default]
    Opaque,
    /// Preserve alpha without applying a system backdrop effect.
    Transparent,
    /// Request Wayland background blur, macOS behind-window vibrancy, or
    /// Windows 11 22H2+ Acrylic. Unsupported hosts retain a transparent surface.
    /// The frame source must leave alpha in the regions that reveal the material.
    Blurred,
    /// Windows 11 Mica material; unsupported platforms may fall back.
    Mica,
    /// Windows 11 Mica Alt material; unsupported platforms may fall back.
    MicaAlt,
}

impl WindowBackground {
    /// The scene clear and the presentation surface must both preserve alpha
    /// to reveal this background. Window corners can also require surface alpha.
    pub fn requires_alpha(self) -> bool {
        self != Self::Opaque
    }
}

bitflags::bitflags! {
    /// Edges that may start a resize gesture on a custom, undecorated window.
    /// Native decorations and compositor shortcuts are controlled by the OS;
    /// use minimum/maximum sizes to constrain dimensions for those paths too.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
    pub struct WindowResizeEdges: u8 {
        /// Left border.
        const LEFT = 1;
        /// Right border.
        const RIGHT = 2;
        /// Top border.
        const TOP = 4;
        /// Bottom border.
        const BOTTOM = 8;
    }
}
impl Default for WindowResizeEdges {
    fn default() -> Self {
        Self::all()
    }
}

/// Preferred toplevel icon. Desktop environments may override this from the application ID.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum WindowIcon {
    /// XDG icon theme name, resolved by the compositor on Wayland.
    Named(String),
    /// Square, straight-alpha RGBA8 pixels in row-major order.
    Rgba {
        /// Edge length in pixels.
        size: u32,
        /// Exactly four bytes per pixel.
        pixels: Vec<u8>,
    },
}
impl WindowIcon {
    /// Validate pixel dimensions before passing data to a native backend.
    pub fn rgba(&self) -> Option<(u32, &[u8])> {
        match self {
            Self::Rgba { size, pixels }
                if (1..=1024).contains(size) && pixels.len() == (size * size * 4) as usize =>
            {
                Some((*size, pixels))
            }
            _ => None,
        }
    }
}

/// Requested properties used when creating a native window.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WindowOptions {
    /// Initial native window title.
    pub title: String,
    /// Wayland application ID, usually the desktop file stem.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub app_id: Option<String>,
    /// Optional native window icon.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub icon: Option<WindowIcon>,
    /// Requested logical client-area size.
    pub initial_inner_size: (u32, u32),
    /// Requested initial outer-window position in logical desktop coordinates.
    /// Platforms that do not support programmatic placement ignore it.
    #[serde(default)]
    pub initial_position: Option<(i32, i32)>,
    /// Start the window maximized.
    #[serde(default)]
    pub maximized: bool,
    /// Start the window fullscreen.
    #[serde(default)]
    pub fullscreen: bool,
    /// Optional minimum logical client-area size.
    pub min_inner_size: Option<(u32, u32)>,
    /// Optional maximum logical client-area size. A conflicting minimum wins.
    #[serde(default)]
    pub max_inner_size: Option<(u32, u32)>,
    /// Allowed custom-decoration resize edges. Does not restrict native borders.
    #[serde(default)]
    pub resize_edges: WindowResizeEdges,
    /// Whether the user may resize the window.
    pub resizable: bool,
    /// Whether the OS draws its standard title bar and border.
    pub decorations: bool,
    /// Ask the native window system to draw an outer window shadow.
    /// Transparent overlays can disable this without changing their content.
    #[serde(default = "default_window_shadow")]
    pub has_shadow: bool,
    /// Let the pure-Rust Linux host supply a shadow, continuous contour and
    /// resize margin when native decorations are disabled. Ignored elsewhere.
    #[serde(default)]
    pub linux_csd: bool,
    /// Extend app content into a transparent macOS titlebar, retaining the
    /// system window shadow. With decorations disabled the app supplies the
    /// window buttons too. Ignored on other platforms.
    #[serde(default)]
    pub titlebar_overlay: bool,
    /// Custom header height in window points. Zero leaves positioning to AppKit.
    #[serde(default)]
    pub titlebar_height: u32,
    /// Client-area corner radius in logical pixels. macOS uses native continuous
    /// content-layer corners. Windows 11 maps any positive value to its system
    /// rounded-corner preference. Linux uses this radius when `linux_csd` is
    /// enabled for an undecorated window; decorated windows leave their contour
    /// to the window system. Other paths use a visual GPU clip.
    #[serde(default)]
    pub corner_radius: u32,
    /// Whether to place the initial window in the center of the primary monitor.
    #[serde(default)]
    pub centered: bool,
    /// Native compositor material visible through transparent app content.
    pub background: WindowBackground,
    /// Requested initial stacking level.
    pub window_level: WindowLevel,
    /// Requested initial pointer hit-test behavior.
    pub input_mode: WindowInputMode,
    /// Whether the first show requests keyboard focus. Platform dependent.
    #[serde(default = "default_activate_on_show")]
    pub activate_on_show: bool,
}

fn default_activate_on_show() -> bool {
    true
}

fn default_window_shadow() -> bool {
    true
}

impl Default for WindowOptions {
    fn default() -> Self {
        Self {
            title: "plico".into(),
            app_id: None,
            icon: None,
            initial_inner_size: (800, 600),
            initial_position: None,
            maximized: false,
            fullscreen: false,
            min_inner_size: None,
            max_inner_size: None,
            resize_edges: WindowResizeEdges::all(),
            resizable: true,
            decorations: true,
            has_shadow: true,
            linux_csd: false,
            titlebar_overlay: false,
            titlebar_height: 0,
            corner_radius: 0,
            centered: false,
            background: WindowBackground::Opaque,
            window_level: WindowLevel::Normal,
            input_mode: WindowInputMode::Interactive,
            activate_on_show: true,
        }
    }
}

impl WindowOptions {
    /// Extend application content into the desktop header. AppKit retains
    /// its native traffic lights. Linux and Windows use client controls.
    pub fn custom_header_bar(self, enabled: bool) -> Self {
        self.decorations(!enabled || cfg!(target_os = "macos"))
            .titlebar_overlay(enabled && cfg!(target_os = "macos"))
    }

    /// Construct options with platform-friendly defaults.
    pub fn new() -> Self {
        Self::default()
    }

    /// Open with a title and a logical client-area size. All other options
    /// keep the platform defaults and can be configured on the returned value.
    pub fn titled(title: impl Into<String>, width: u32, height: u32) -> Self {
        Self::new().title(title).initial_inner_size(width, height)
    }

    /// Request a transparent, undecorated, pointer-transparent floating window.
    ///
    /// The native Wayland host uses the compositor's overlay layer when
    /// layer-shell is available. An initial position selects a display when
    /// the compositor exposes its logical geometry. Other window managers
    /// decide stacking and placement. Use a transparent scene base to expose alpha.
    pub fn floating_overlay() -> Self {
        Self::new()
            .decorations(false)
            .has_shadow(false)
            .background(WindowBackground::Transparent)
            .window_level(WindowLevel::AlwaysOnTop)
            .input_mode(WindowInputMode::Passthrough)
            .activate_on_show(false)
    }

    crate::builder_setters! {
        /// Set the Wayland application ID independently of the executable name.
        app_id(id: impl Into<String>) => app_id = Some(id.into());
        /// Set a theme name or a square RGBA8 window icon (up to 1024 pixels per side).
        icon(icon: WindowIcon) => icon = Some(icon);
        /// Set the initial native window title.
        title(title: impl Into<String>) => title = title.into();
        /// Set the requested logical client-area size, clamped to at least 1×1.
        initial_inner_size(width: u32, height: u32) => initial_inner_size = (width.max(1), height.max(1));
        /// Request an initial outer-window position in logical desktop coordinates.
        initial_position(x: i32, y: i32) => initial_position = Some((x, y));
        /// Start the window maximized.
        maximized(maximized: bool);
        /// Start the window fullscreen.
        fullscreen(fullscreen: bool);
        /// Set the minimum logical client-area size, clamped to at least 1×1.
        min_inner_size(width: u32, height: u32) => min_inner_size = Some((width.max(1), height.max(1)));
        /// Set the maximum logical client-area size, clamped to at least 1×1.
        /// Equal minimum and maximum widths/heights lock that dimension where
        /// supported by the window manager. A conflicting minimum takes precedence.
        max_inner_size(width: u32, height: u32) => max_inner_size = Some((width.max(1), height.max(1)));
        /// Select draggable edges for custom decorations. Native decorations and
        /// OS shortcuts are unaffected; `resizable(false)` disables all edges.
        resize_edges(edges: WindowResizeEdges);
    }

    /// Normalize size constraints and clamp the initial size. Minimums take
    /// precedence over conflicting maximums, independently of builder order.
    pub fn normalized(mut self) -> Self {
        let minimum = self.min_inner_size.map(|(w, h)| (w.max(1), h.max(1)));
        self.min_inner_size = minimum;
        let floor = minimum.unwrap_or((1, 1));
        self.max_inner_size = self
            .max_inner_size
            .map(|(w, h)| (w.max(floor.0), h.max(floor.1)));
        let ceiling = self.max_inner_size.unwrap_or((u32::MAX, u32::MAX));
        self.initial_inner_size = (
            self.initial_inner_size.0.clamp(floor.0, ceiling.0),
            self.initial_inner_size.1.clamp(floor.1, ceiling.1),
        );
        self
    }

    /// Custom resize edges after applying `resizable` and locked dimensions.
    pub fn effective_resize_edges(&self) -> WindowResizeEdges {
        if !self.resizable {
            return WindowResizeEdges::empty();
        }
        let mut edges = self.resize_edges;
        if let (Some(min), Some(max)) = (self.min_inner_size, self.max_inner_size) {
            if min.0 >= max.0 {
                edges.remove(WindowResizeEdges::LEFT | WindowResizeEdges::RIGHT);
            }
            if min.1 >= max.1 {
                edges.remove(WindowResizeEdges::TOP | WindowResizeEdges::BOTTOM);
            }
        }
        edges
    }

    crate::builder_setters! {
        /// Control whether the user may resize the window.
        resizable(resizable: bool);
        /// Clip client content to rounded corners on an alpha-capable native surface.
        /// Linux delegates the outer contour to its compositor/CSD because a client
        /// clip cannot supply the matching native border and shadow.
        corner_radius(radius: u32);
        /// Enable or disable native window-manager decorations.
        /// On Linux, decorated windows leave the outer contour to the window system;
        /// `corner_radius` does not additionally clip their client area. Enable
        /// `linux_csd` to give undecorated windows a Plico-drawn frame.
        decorations(decorations: bool);
        /// Enable or disable the native outer window shadow.
        has_shadow(has_shadow: bool);
        /// Enable the pure-Rust Linux client-side frame for undecorated windows.
        /// The application remains responsible for its titlebar contents and drag
        /// regions; the host supplies the outer contour, shadow and resize margin.
        linux_csd(enabled: bool);
        /// Use an app-drawn header beneath the native macOS window controls.
        /// The app must reserve space for traffic lights and supply drag regions.
        /// Other platforms retain their existing native decorations.
        titlebar_overlay(enabled: bool);
        /// Initial native control band, updated by the measured custom header.
        titlebar_height(points: u32);
        /// Place the initial window in the center of the primary monitor when supported.
        centered(centered: bool);
        /// Select the native compositor material behind transparent app content.
        background(background: WindowBackground);
        /// Set the initial native stacking level.
        window_level(window_level: WindowLevel);
        /// Request whether the first show activates this window, where supported.
        activate_on_show(activate: bool);
        /// Set the initial pointer hit-test behavior.
        input_mode(input_mode: WindowInputMode);
    }
}

/// Command addressed to a native window.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum WindowCommand {
    /// Request that the window close.
    Close,
    /// Minimize the window.
    Minimize,
    /// Set or clear the maximized state.
    SetMaximized(bool),
    /// Toggle maximization using the current native state.
    ToggleMaximized,
    /// Set or clear borderless fullscreen.
    SetFullscreen(bool),
    /// Toggle fullscreen using the current native state.
    ToggleFullscreen,
    /// Replace the native window title.
    SetTitle(String),
    /// Restore the title supplied in the initial window options.
    RestoreTitle,
    /// Request an informational window manager attention indicator.
    RequestAttention,
    /// Enable or disable native window-manager decorations at runtime.
    SetDecorations(bool),
    /// Toggle full-size titlebar content on macOS without removing standard buttons.
    SetTitlebarOverlay(bool),
    /// Height of the custom header in window points, after application zoom.
    /// AppKit centers its standard controls in this band. Other hosts ignore it.
    SetTitlebarHeight(u32),
    /// Request a stacking level, subject to window manager support.
    SetWindowLevel(WindowLevel),
    /// Begin an OS-managed window drag from the current pointer gesture.
    /// macOS titlebar double clicks follow the system action instead.
    StartDragging,
    /// Restore a hidden or surface-released logical window.
    Show,
}

impl WindowCommand {
    /// Runtime counterpart of [WindowOptions::custom_header_bar].
    pub fn custom_header_bar(enabled: bool) -> Self {
        if cfg!(target_os = "macos") {
            Self::SetTitlebarOverlay(enabled)
        } else {
            Self::SetDecorations(!enabled)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn window_identity_roundtrips_and_rejects_invalid_pixels() {
        let options = WindowOptions::new()
            .app_id("dev.plico.Test")
            .icon(WindowIcon::Rgba {
                size: 1,
                pixels: vec![1, 2, 3, 4],
            });
        let restored: WindowOptions =
            serde_json::from_value(serde_json::to_value(&options).unwrap()).unwrap();
        assert_eq!(restored, options);
        assert_eq!(restored.icon.unwrap().rgba(), Some((1, &[1, 2, 3, 4][..])));
        for size in [0, 2, u32::MAX] {
            assert!(
                WindowIcon::Rgba {
                    size,
                    pixels: vec![0; 4]
                }
                .rgba()
                .is_none()
            );
        }
    }

    #[test]
    fn options_clamp_invalid_initial_dimensions_at_the_contract_boundary() {
        let options = WindowOptions::new()
            .initial_inner_size(0, 0)
            .min_inner_size(0, 0);

        assert_eq!(options.initial_inner_size, (1, 1));
        assert_eq!(options.min_inner_size, Some((1, 1)));
    }

    #[test]
    fn titlebar_overlay_is_opt_in_and_old_options_keep_native_decorations() {
        let options = WindowOptions::new().titlebar_overlay(true);
        assert!(options.decorations && options.titlebar_overlay);
        let mut json = serde_json::to_value(&options).unwrap();
        assert_eq!(json["titlebarOverlay"], true);
        let restored: WindowOptions = serde_json::from_value(json.clone()).unwrap();
        assert_eq!(restored, options);
        json.as_object_mut().unwrap().remove("titlebarOverlay");
        json.as_object_mut().unwrap().remove("linuxCsd");
        json.as_object_mut().unwrap().remove("hasShadow");
        let legacy: WindowOptions = serde_json::from_value(json).unwrap();
        assert!(legacy.decorations && !legacy.titlebar_overlay);
        assert!(legacy.has_shadow);
        assert!(!legacy.linux_csd);
    }

    #[test]
    fn window_options_have_a_stable_serialized_contract() {
        let options = WindowOptions::new()
            .title("Contract")
            .background(WindowBackground::Transparent)
            .input_mode(WindowInputMode::Passthrough)
            .window_level(WindowLevel::AlwaysOnTop);
        let encoded = serde_json::to_string(&options).expect("serialize window options");
        let decoded: WindowOptions =
            serde_json::from_str(&encoded).expect("deserialize window options");

        assert_eq!(decoded, options);
    }
}

#[cfg(test)]
mod compatibility_tests {
    use super::*;

    #[test]
    fn window_options_accept_the_old_renderer_field() {
        let mut value = serde_json::to_value(WindowOptions::new()).unwrap();
        let object = value.as_object_mut().unwrap();
        object.insert("renderer".into(), serde_json::json!("wgpu"));
        object.remove("activateOnShow");
        let old: WindowOptions = serde_json::from_value(value).unwrap();
        assert!(old.activate_on_show);
    }
}

#[cfg(test)]
mod resize_tests {
    use super::*;

    #[test]
    fn old_options_default_to_unbounded_size_and_all_edges() {
        let mut json = serde_json::to_value(WindowOptions::new()).unwrap();
        let object = json.as_object_mut().unwrap();
        object.remove("maxInnerSize");
        object.remove("resizeEdges");
        let options: WindowOptions = serde_json::from_value(json).unwrap();
        assert_eq!(options.max_inner_size, None);
        assert_eq!(options.resize_edges, WindowResizeEdges::all());
        let options = options.resize_edges(WindowResizeEdges::BOTTOM | WindowResizeEdges::RIGHT);
        let restored: WindowOptions =
            serde_json::from_str(&serde_json::to_string(&options).unwrap()).unwrap();
        assert_eq!(restored, options);
    }

    #[test]
    fn size_bounds_lock_one_axis_and_clamp_the_initial_size() {
        let options = WindowOptions::new()
            .initial_inner_size(900, 100)
            .min_inner_size(480, 240)
            .max_inner_size(480, 900)
            .normalized();
        assert_eq!(options.initial_inner_size, (480, 240));
        assert_eq!(
            options.effective_resize_edges(),
            WindowResizeEdges::TOP | WindowResizeEdges::BOTTOM
        );
        let horizontal = WindowOptions::new()
            .min_inner_size(320, 400)
            .max_inner_size(1200, 400)
            .normalized();
        assert_eq!(
            horizontal.effective_resize_edges(),
            WindowResizeEdges::LEFT | WindowResizeEdges::RIGHT
        );
        assert!(options.resizable(false).effective_resize_edges().is_empty());
        let fixed = WindowOptions::new()
            .min_inner_size(480, 400)
            .max_inner_size(480, 400)
            .normalized();
        assert!(fixed.effective_resize_edges().is_empty());
    }

    #[test]
    fn minimum_wins_over_conflicting_maximum_in_either_builder_order() {
        let a = WindowOptions::new()
            .max_inner_size(200, 100)
            .min_inner_size(400, 300)
            .normalized();
        let b = WindowOptions::new()
            .min_inner_size(400, 300)
            .max_inner_size(200, 100)
            .normalized();
        assert_eq!(a, b);
        assert_eq!(a.max_inner_size, Some((400, 300)));
        assert_eq!(
            WindowOptions::new()
                .max_inner_size(0, 0)
                .normalized()
                .initial_inner_size,
            (1, 1)
        );
    }
}
