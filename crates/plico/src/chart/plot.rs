// Translated from MyGO ui/chart/chart.go. See third_party/README.md.

use super::Tick;

/// Where an axis sits relative to the drawing area.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    Left,
    Right,
    Top,
    Bottom,
}

/// Axes are optional. Labels participate in the plot's layout.
#[derive(Clone, Copy, Debug, Default)]
pub struct Axes<'a> {
    pub left: &'a [Tick],
    pub right: &'a [Tick],
    pub top: &'a [Tick],
    pub bottom: &'a [Tick],
}
