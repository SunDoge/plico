//! MyGO ui/mobile/sheet.go (MIT, 2b2ff53d). Heights are fractions of the viewport.
mod actions;
use super::Look;
use crate::Color;
pub use actions::{ActionSheetOptions, SheetAction};

#[derive(Clone, Copy, Default)]
pub struct SheetOptions<'a> {
    pub look: Look,
    /// Opens at the first detent. An empty list uses half the window height.
    pub detents: &'a [f32],
    pub no_grabber: bool,
    pub no_dismiss: bool,
    pub background: Option<Color>,
}
