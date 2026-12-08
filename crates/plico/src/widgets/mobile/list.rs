//! Grouped mobile lists from MyGO ui/mobile/list.go (MIT, 2b2ff53d).
use super::Look;

#[derive(Clone, Copy, Default)]
pub struct RowOptions<'a> {
    pub look: Look,
    pub subtitle: &'a str,
    pub disclosure: bool,
}
