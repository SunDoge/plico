//! Placement shared by retained native UI and an embedded platform view host.

use crate::ResourceKey;

/// Resource family for a platform view owned by a window.
pub enum EmbeddedViewResource {}

/// A generational key allocated by the window that owns the platform view.
pub type EmbeddedViewKey = ResourceKey<EmbeddedViewResource>;

/// One visible platform view, in its native window's logical coordinates.
///
/// A missing key in the next frame hides its view while retaining its page.
/// The host owns the view's lifetime, independent of its declaration.
#[derive(Debug, Clone, PartialEq)]
pub struct EmbeddedViewPlacement {
    pub key: EmbeddedViewKey,
    /// Window-space bounds [left, top, right, bottom].
    pub frame: [f64; 4],
    /// Visible rectangular bounds after clipping to ancestors and the window.
    pub clip: [f64; 4],
    /// Layout viewport before positive axis-aligned presentation scaling.
    pub layout_size: [f64; 2],
    /// Content-box corner radii in layout units, clockwise from top left.
    pub radii: [f64; 4],
    /// Shape interpolation from circular arcs to continuous corners.
    pub corner_smoothing: f32,
    /// Input occlusion from controls above the embedded view, in paint order.
    pub covers: Vec<[f64; 4]>,
    /// Composed presentation opacity.
    pub opacity: f32,
    /// Whether this occurrence may take input.
    pub interactive: bool,
}
