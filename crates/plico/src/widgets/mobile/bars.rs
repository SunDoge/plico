//! Top and bottom navigation bars from MyGO ui/mobile/bars.go (MIT).
use super::Look;
use crate::Color;
use crate::SvgAsset;

#[derive(Clone, Copy, Default)]
pub struct TopBarOptions {
    pub look: Look,
    pub large: bool,
    pub background: Option<Color>,
}

pub struct Destination<'a> {
    pub label: &'a str,
    pub icon: Option<&'a SvgAsset>,
    pub badge: &'a str,
}

#[derive(Clone, Copy, Default)]
pub struct BottomBarOptions<'a> {
    /// Accessible name for this destination group.
    pub label: Option<&'a str>,
    pub look: Look,
}
