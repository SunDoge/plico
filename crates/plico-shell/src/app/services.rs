//! A launch-time table of function pointers. Never construct the full table
//! and clear entries: that would keep all implementations reachable at link time.
use super::*;
use crate::{EffectRequest, EffectResult};

/// None means the service accepted the request and will complete it asynchronously.
pub(super) type Submit = fn(&mut App, EffectRequest) -> Option<EffectResult>;

type Screenshot =
    fn(&mut dyn FrameSource, plico_renderer::ScreenshotRequest, Result<image::RgbaImage, String>);

#[derive(Clone, Copy)]
pub(super) struct Clipboard {
    pub submit: Submit,
    #[cfg(all(target_os = "linux", feature = "wgpu"))]
    pub poll: fn(&mut App) -> bool,
    pub input: fn(&mut App, ClipboardRequest, &mut EventResponse),
}

/// Services installed for each window on one desktop event loop.
///
/// The empty set handles input, window commands and application lifecycle.
/// An unregistered effect receives an explicit Unsupported completion.
#[derive(Clone, Copy)]
#[must_use]
pub struct DesktopServices {
    pub(super) screenshot: Option<Screenshot>,
    #[cfg(all(
        any(target_os = "linux", target_os = "windows", target_os = "macos"),
        feature = "wgpu"
    ))]
    pub(super) text_fallback: Option<fn(&mut plico_renderer::TextContext)>,
    pub(super) clipboard: Option<Clipboard>,
    pub(super) dialogs: Option<Submit>,
    pub(super) notifications: Option<Submit>,
    pub(super) open_url: Option<Submit>,
    #[cfg(all(
        any(target_os = "linux", target_os = "windows", target_os = "macos"),
        feature = "wgpu"
    ))]
    pub(super) native: native::Hooks,
}

impl Default for DesktopServices {
    fn default() -> Self {
        Self {
            screenshot: None,
            #[cfg(all(
                any(target_os = "linux", target_os = "windows", target_os = "macos"),
                feature = "wgpu"
            ))]
            text_fallback: Some(plico_renderer::TextContext::enable_portable_fallback),
            clipboard: None,
            dialogs: None,
            notifications: None,
            open_url: None,
            #[cfg(all(
                any(target_os = "linux", target_os = "windows", target_os = "macos"),
                feature = "wgpu"
            ))]
            native: native::Hooks::default(),
        }
    }
}

impl DesktopServices {
    pub(super) fn with_source_screenshots(mut self) -> Self {
        self.screenshot = Some(|source, mut request, image| {
            let result = image.and_then(|image| {
                crate::renderer::write_png_file(&image, &mut request.file, &request.path)
                    .map(|_| request.path.clone())
                    .map_err(|error| error.to_string())
            });
            drop(request.file);
            source.complete_screenshot(&request.path, result);
        });
        self
    }

    /// Require native layout for ordinary text. Unsupported paragraphs (including
    /// multiline ellipsis) fail the frame. Explicit portable users such as
    /// password reveal and rich editors still link and use their own shaper.
    #[cfg(all(
        any(target_os = "linux", target_os = "windows", target_os = "macos"),
        feature = "wgpu"
    ))]
    pub fn native_text_only(mut self) -> Self {
        self.text_fallback = None;
        self
    }

    /// Start with just the window, input and application lifecycle.
    pub fn new() -> Self {
        Self::default()
    }

    /// Register the enabled desktop services. Extensions still belong to EventLoopOptions.
    /// For an explicit allowlist, start with `new` or `interactive` instead.
    pub fn full() -> Self {
        let services = Self::interactive();
        #[cfg(feature = "clipboard")]
        let services = services.clipboard();
        #[cfg(feature = "dialogs")]
        let services = services.dialogs();
        #[cfg(feature = "open-url")]
        let services = services.open_url();
        #[cfg(feature = "notifications")]
        let services = services.notifications();
        #[cfg(all(
            any(target_os = "linux", target_os = "windows", target_os = "macos"),
            feature = "wgpu"
        ))]
        let services = services.context_menus().drag_previews();
        #[cfg(all(
            feature = "wgpu",
            any(
                all(target_os = "linux", feature = "linux-dbus"),
                target_os = "windows",
                target_os = "macos"
            )
        ))]
        let services = services.display_idle();
        services
    }

    /// System appearance and motion preferences, plus assistive technologies.
    pub fn interactive() -> Self {
        let services = Self::new();
        #[cfg(all(
            any(target_os = "linux", target_os = "windows", target_os = "macos"),
            feature = "wgpu"
        ))]
        #[cfg(any(not(target_os = "linux"), feature = "linux-dbus"))]
        let services = services.system_preferences().accessibility();
        services
    }

    /// Register both effect-based transfers and keyboard copy/cut/paste.
    #[cfg(any(feature = "clipboard", all(target_os = "linux", feature = "wayland")))]
    pub fn clipboard(mut self) -> Self {
        self.clipboard = Some(Clipboard {
            submit: App::clipboard_effect,
            #[cfg(all(target_os = "linux", feature = "wgpu"))]
            poll: App::deliver_pastes,
            input: App::clipboard_input,
        });
        self
    }

    /// Install file, directory and message dialogs.
    #[cfg(feature = "dialogs")]
    pub fn dialogs(mut self) -> Self {
        self.dialogs = Some(App::dialog_effect);
        #[cfg(all(target_os = "linux", feature = "wgpu"))]
        self.native.enable_dialogs();
        self
    }

    /// Enable system notifications.
    #[cfg(feature = "notifications")]
    pub fn notifications(mut self) -> Self {
        self.notifications = Some(App::notification_effect);
        self
    }

    /// Allow validated external URLs to open in the system handler.
    #[cfg(feature = "open-url")]
    pub fn open_url(mut self) -> Self {
        self.open_url = Some(App::url_effect);
        self
    }
}
