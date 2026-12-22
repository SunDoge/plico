use plico_material::Palette;
use plico_tyle::{NativeComponents, ScriptError, ScriptView};

#[derive(Clone, tyle::Tyle)]
struct Roles {
    highest: u32,
    low: u32,
    outline: u32,
    primary: u32,
    track: u32,
}

#[derive(Clone, tyle::Tyle)]
pub struct SyncPage {
    roles: Roles,
    pub done: bool,
}

pub fn page(p: Palette) -> Result<ScriptView<SyncPage>, ScriptError> {
    let rgba = |ink| p.theme.resolve_rgba(ink);
    let roles = Roles {
        highest: rgba(p.surface_highest),
        low: rgba(p.surface_low),
        outline: rgba(p.outline_variant),
        primary: rgba(p.primary),
        track: rgba(p.secondary_container),
    };
    let source = concat!(
        include_str!("../../tyle/material.tyl"),
        "\n",
        include_str!("sync.tyl")
    );
    Ok(NativeComponents::default()
        .with_progress_bar()?
        .with_progress_ring()?
        .compile(source, SyncPage { roles, done: false })?
        .with_theme(p.theme))
}
