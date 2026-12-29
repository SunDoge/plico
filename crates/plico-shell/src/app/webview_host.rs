use super::{
    ExtensionContext, WindowResourceKey,
    webview::{Host, HostState},
};
use std::rc::{Rc, Weak};

use plico_renderer::platform::{EmbeddedViewKey, EmbeddedViewPlacement};
use std::sync::atomic::{AtomicU32, Ordering};

/// Errors attaching a native browser or controlling one of its pages.
#[derive(Debug, snafu::Snafu)]
pub enum WebViewError {
    /// The window or page has been destroyed.
    #[snafu(display("the window or browser page has closed"))]
    Closed,
    /// The host requires a compatible surface, including an alpha-capable
    /// underlay when WebKit or WebView2 composites below the UI.
    #[snafu(display("the window has no usable native browser surface"))]
    WindowUnavailable,
    /// Another underlay host is already attached or the surface is opaque.
    #[cfg(target_os = "macos")]
    #[snafu(display("the window already has an underlay host or cannot composite alpha"))]
    HostUnavailable,
    /// No more identifiers can be allocated.
    #[snafu(display("web view resource keys are exhausted"))]
    KeyExhausted,
    /// WebKit declined the requested navigation.
    #[cfg(target_os = "macos")]
    #[snafu(display("WebKit rejected the navigation request"))]
    NavigationRejected,
    /// WebKitGTK or its display connection failed.
    #[cfg(target_os = "linux")]
    #[snafu(display("WebKitGTK: {message}"))]
    Native {
        /// Diagnostic from the native host.
        message: String,
    },
    /// Initialization failed asynchronously.
    #[cfg(target_os = "windows")]
    #[snafu(display("WebView2 initialization failed: {message}"))]
    Initialization {
        /// Diagnostic from the WebView2 runtime.
        message: String,
    },
    /// A native operation returned an HRESULT error.
    #[cfg(target_os = "windows")]
    #[snafu(context(false), display("WebView2: {source}"))]
    Native {
        /// Error returned by the native API.
        source: windows::core::Error,
    },
}

pub(super) fn next_key() -> Result<EmbeddedViewKey, WebViewError> {
    static NEXT: AtomicU32 = AtomicU32::new(1);
    let slot = NEXT
        .try_update(Ordering::Relaxed, Ordering::Relaxed, |slot| {
            slot.checked_add(1)
        })
        .map_err(|_| WebViewError::KeyExhausted)?;
    EmbeddedViewKey::from_parts(slot, 1).ok_or(WebViewError::KeyExhausted)
}

pub(super) fn is_placed(placements: &[EmbeddedViewPlacement], key: EmbeddedViewKey) -> bool {
    placements.iter().any(|placement| placement.key == key)
}

/// Access to the native browser resources owned by a single window.
pub struct WebViews(Weak<HostState>);

impl WebViews {
    /// Attach the platform browser to one window. The window must support
    /// transparency for a native underlay. On Windows, supply the directory
    /// for WebView2's profile and cache.
    pub fn attach(
        context: &mut ExtensionContext<'_>,
        key: WindowResourceKey,
        #[cfg(target_os = "windows")] data_directory: &std::path::Path,
    ) -> Result<Self, WebViewError> {
        let host = Host::new(
            context,
            key,
            #[cfg(target_os = "windows")]
            data_directory,
        )?;
        let views = Self(Rc::downgrade(&host.0));
        context
            .attach_embedded_view_host(key, Box::new(host))
            .then_some(views)
            .ok_or(cfg_select! {
                target_os = "macos" => WebViewError::HostUnavailable,
                _ => WebViewError::WindowUnavailable,
            })
    }

    /// Create a persistent page for a `web_view` layout slot.
    /// WebView2 initializes its native controller asynchronously.
    pub fn create(&self) -> Result<WebView, WebViewError> {
        let host = self.0.upgrade().ok_or(WebViewError::Closed)?;
        let key = Self::create_page(&host)?;
        Ok(WebView {
            state: self.0.clone(),
            key,
        })
    }
}

/// A persistent page. The window owns its placement and lifetime.
pub struct WebView {
    state: Weak<HostState>,
    pub(super) key: EmbeddedViewKey,
}

impl WebView {
    pub(super) fn host(&self) -> Result<Rc<HostState>, WebViewError> {
        self.state.upgrade().ok_or(WebViewError::Closed)
    }

    /// Load a standalone HTML document.
    #[cfg(not(target_os = "windows"))]
    pub fn load_html(&self, html: &str) -> Result<(), WebViewError> {
        self.load_markup(html, None)
    }

    /// Resolve relative resources against an explicit WebKit base URL.
    #[cfg(not(target_os = "windows"))]
    pub fn load_html_with_base(&self, html: &str, base: &url::Url) -> Result<(), WebViewError> {
        self.load_markup(html, Some(base))
    }

    /// Stable resource key passed to the layout.
    pub fn key(&self) -> EmbeddedViewKey {
        self.key
    }

    /// Retire the page after the window releases its last accepted placement.
    pub fn close(self) {
        if let Some(host) = self.state.upgrade() {
            self.retire(&host);
        }
    }
}
