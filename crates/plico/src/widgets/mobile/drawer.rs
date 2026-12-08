//! Sliding navigation panel from MyGO ui/mobile/bars.go (MIT, 2b2ff53d).

#[derive(Clone, Copy, Default)]
pub struct DrawerOptions {
    /// Logical pixels. Nonpositive widths use the 300-point platform default.
    pub width: f32,
    pub end: bool,
}
