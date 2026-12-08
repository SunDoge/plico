//! Cupertino and Material choices from MyGO ui/mobile/sheet.go (MIT, 2b2ff53d).
use super::Look;

pub struct SheetAction<'a> {
    pub label: &'a str,
    pub destructive: bool,
    pub disabled: bool,
}

#[derive(Clone, Copy, Default)]
pub struct ActionSheetOptions<'a> {
    pub look: Look,
    pub title: &'a str,
    pub message: &'a str,
    pub cancel: &'a str,
}
