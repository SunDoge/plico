//! Host-agnostic declaration runtime: Engine adapter, Source, HostView and motion.
//! Window and GPU backends live in plico-desktop / plico-shell; no window deps here.
use peniko::Color;
use plico::{Capabilities, Color as Token, Engine, Entity, Kind, Theme};
use plico_renderer::{
    EventResponse, KeyPhase, PointerButton, PointerPhase, Scene, TextContext, UiEvent,
    layout::{PlacedNode, compute_and_walk_with_scroll},
};
use std::{
    collections::{HashMap, HashSet},
    sync::Arc,
};
use taffy::{geometry::Rect, prelude::*};

pub use plico_renderer::platform::{EffectCompletion, EffectPayload, EffectQueue, EffectRequest};
pub use plico_renderer::text::FontAsset;
pub use plico_renderer::{
    KeyEvent, WakeCallback, WindowCommand, WindowLevel, WindowOptions, WindowResizeEdges,
};

mod adapter;
mod button_state;
mod drawn_menu;
mod embedded_view;
mod input;
mod layout_style;
mod modal;
mod popover;
mod popup_motion;
mod presentation;
mod recipe;
mod scroll_motion;
mod scroll_reveal;
mod scroll_snap;
mod scrollbar_visibility;
mod selection;
mod shader;
mod shared_match;
mod slider;
mod source;
mod style_motion;
mod text_input_client;
mod toggle;
mod tooltip;
mod tracked_scroll;
mod transition;
mod view;

pub(crate) use adapter::Adapter;
pub use adapter::BackendStats;
pub(crate) use adapter::{make_paint, rgb, semantic_id};
pub use source::{BatchStats, FrameDiagnostics, HitTestDiagnostics, Source, SourceError};
pub use view::{HostView, NativeView};

#[doc(hidden)]
pub use plico as __ui_core;

#[cfg(not(target_arch = "wasm32"))]
mod surface;
#[cfg(not(target_arch = "wasm32"))]
pub use surface::SurfaceSource;

mod zoom;
pub use zoom::{ZoomController, ZoomSource};

/// Blend two packed RGB colors (`0xRRGGBB`) channel-wise.
///
/// `amount` is clamped to `0..=1`; alpha is carried by the caller.
pub(crate) fn mix_rgb(from: u32, to: u32, amount: f32) -> u32 {
    let amount = amount.clamp(0., 1.);
    let mix = |shift: u32| {
        let from = ((from >> shift) & 255) as f32;
        let to = ((to >> shift) & 255) as f32;
        (from + (to - from) * amount).round().clamp(0., 255.) as u32
    };
    (mix(16) << 16) | (mix(8) << 8) | mix(0)
}

/// Whether a theme's window surface reads as dark (MyGO `Theme.Dark`).
pub(crate) fn is_dark(theme: Theme) -> bool {
    theme.is_dark()
}

/// Semantic command protocol and deterministic headless test driver.
pub mod testing;

/// Native blocking tasks and retained worker-local services.
#[cfg(not(target_arch = "wasm32"))]
pub mod background;
