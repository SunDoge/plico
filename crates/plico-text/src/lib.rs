//! Portable paragraph contracts and optional native text implementations.
//! Layout geometry uses logical pixels and UTF-8 byte offsets. No GPU or
//! window system is required to measure or rasterize native text.
#![warn(missing_docs)]

#[cfg(any(
    all(target_os = "linux", feature = "linux-text"),
    all(target_os = "macos", feature = "macos-text"),
    all(target_os = "windows", feature = "windows-text"),
))]
mod engine;
#[cfg(any(
    all(target_os = "linux", feature = "linux-text"),
    all(target_os = "macos", feature = "macos-text"),
    all(target_os = "windows", feature = "windows-text"),
))]
pub use engine::*;
mod fixed;
pub use fixed::FixedTextEngine;
mod font;
mod heights;
#[cfg(all(target_os = "linux", feature = "linux-text"))]
mod linux_paragraph;
#[cfg(all(target_os = "macos", feature = "macos-text"))]
mod macos_paragraph;
/// Stable raster windows for compositors clipping long lines.
#[doc(hidden)]
pub mod native_raster_window;
mod paragraph;
#[cfg(all(target_os = "windows", feature = "windows-text"))]
mod windows_paragraph;
pub use font::FontAsset;
pub use heights::ParagraphHeights;
pub use paragraph::*;

#[cfg(all(target_os = "linux", feature = "linux-glyphs"))]
pub mod text;

#[cfg(any(
    all(feature = "windows-text", any(target_os = "windows", test)),
    all(feature = "macos-text", any(target_os = "macos", test))
))]
mod text_direction;
#[cfg(any(
    all(target_os = "windows", feature = "windows-text"),
    all(target_os = "macos", feature = "macos-text"),
    all(test, any(feature = "windows-text", feature = "macos-text"))
))]
mod text_indices;
/// DirectWrite layout and UTF-8 editing geometry (experimental Windows service).
#[cfg(all(target_os = "windows", feature = "windows-text"))]
pub mod windows_text;

/// Microsoft Terminal-compatible grayscale coverage correction (experimental).
#[cfg(feature = "windows-text")]
pub mod directwrite_correction;

/// Experimental CoreText line/paragraph metrics, rasterization and UTF-8 geometry.
#[cfg(all(target_os = "macos", feature = "macos-text"))]
pub mod macos_text;

#[cfg(all(feature = "macos-text", any(target_os = "macos", test)))]
mod raster_bounds;

#[cfg(all(feature = "macos-text", any(target_os = "macos", test)))]
mod paragraph_geometry;

/// System-owned vertical-rl layout/rasterization for bounded document text.
#[cfg(feature = "vertical-text")]
pub mod vertical;

#[cfg(all(target_os = "linux", feature = "linux-text"))]
pub use linux_paragraph::ParagraphCacheStats;

#[cfg(all(target_os = "macos", feature = "macos-text"))]
pub use macos_paragraph::{MacosTextCacheStats, PreparedParagraph};

#[cfg(all(target_os = "windows", feature = "windows-text"))]
pub use windows_paragraph::WindowsTextCacheStats;
