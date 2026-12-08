//! Revealable row actions from MyGO ui/mobile/swipe.go (MIT, 2b2ff53d).

use crate::Color;
/// Description of an 80-point action on one side of the row.
#[derive(Clone, Copy, Default)]
pub struct SwipeAction<'a> {
    pub label: &'a str,
    pub color: Option<Color>,
    pub destructive: bool,
}

#[derive(Clone, Copy, Default)]
pub struct SwipeOptions<'a> {
    pub leading: &'a [SwipeAction<'a>],
    pub trailing: &'a [SwipeAction<'a>],
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SwipeSelection {
    Leading(usize),
    Trailing(usize),
}
