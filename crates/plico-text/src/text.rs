//! Pango/Cairo text layout and rasterization with physical-pixel output.
//!
//! Inspired by MyGO's Linux text backend; see SOURCES.md. Contexts stay on their
//! creating thread; returned bitmaps contain no platform objects and can be sent
//! to the UI. Grayscale AA works on transparent surfaces without LCD fringes.
#[cfg(feature = "linux-text")]
pub mod atlas;
#[cfg(feature = "linux-text")]
mod fonts;
pub mod positioned;

#[cfg(feature = "linux-text")]
mod system;
use snafu::Snafu;
#[cfg(feature = "linux-text")]
use system::validate;
#[cfg(feature = "linux-text")]
pub use system::{SystemText, TextBitmap, TextRequest};

/// Errors are explicit; a caller may fall back to its ordinary text backend.
#[derive(Debug, Snafu)]
pub enum Error {
    /// Creating private backing storage for an application font failed.
    #[snafu(display("Application font storage failed: {source}"))]
    FontIo {
        /// Operating-system error.
        source: std::io::Error,
    },
    /// Fontconfig rejected a private font collection operation.
    #[snafu(display("Private font collection rejected: {reason}"))]
    FontCollection {
        /// Failure category, without font contents.
        reason: &'static str,
    },
    /// FreeType rejected a font resource or face index.
    #[snafu(display("Native font loading failed: {source}"))]
    FreeType {
        /// Native FreeType error.
        source: cairo::freetype::Error,
    },
    /// The bounded glyph atlas has no room for another glyph.
    #[snafu(display("System glyph atlas is full"))]
    AtlasFull,
    /// Invalid sizes, excessive input or excessive output allocation.
    #[snafu(display("Invalid or oversized system text request"))]
    InvalidRequest,
    /// Cairo rejected an operation.
    #[snafu(display("System text rasterization failed: {source}"))]
    Cairo {
        /// Native Cairo error.
        source: cairo::Error,
    },
    /// Cairo surface could not be borrowed for reading.
    #[snafu(display("System text pixel access failed: {source}"))]
    Pixels {
        /// Surface borrow error.
        source: cairo::BorrowError,
    },
}
