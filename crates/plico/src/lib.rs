//! Renderer-free types and algorithms shared by the Plico Tree UI and hosts.
#![forbid(unsafe_code)]
extern crate self as plico;
mod accessibility;
mod arena;
mod asset;
mod bitmap;
pub use bitmap::{Bitmap, BitmapError};
pub mod chart;
mod clock;
mod context_menu;
mod cursor;
pub use cursor::CursorStyle;
pub mod drawing;
#[doc(hidden)]
pub use context_menu::ContextMenuInvocation;
#[doc(hidden)]
pub use context_menu::MenuKeyboardFocus;
pub use context_menu::{
    ContextMenuCommand, ContextMenuItem, ContextMenuSelection, MenuMark, MenuShortcut,
};
mod drag_drop;
mod native_drag;
#[doc(hidden)]
pub use drag_drop::DragValue;
pub use drag_drop::{DragResponse, DropResponse};
pub use native_drag::{
    DragImage, DropAction, DropData, DropFormat, NativeDragOffer, NativeDragOptions,
    NativeDragOutcome, NativeDragResponse, NativeDrop, NativeDropResponse,
};
#[doc(hidden)]
pub use native_drag::{DropAcceptance, NativeDragEvent, NativeDragPreview, NativeDragRequest};
mod gestures;
mod view_input;
pub use view_input::{ViewInput, ViewInputHandler};
#[doc(hidden)]
pub mod avatar_appearance;
#[doc(hidden)]
pub mod color_edit;
pub mod icons;
mod indicator;
mod inline_link;
#[doc(hidden)]
pub mod popup_attachment;
pub use gestures::GestureInput;
mod input;
mod scroll_state;
mod text_input_client;
pub use inline_link::{
    InlineLink, InlineLinkActivation, InlineLinkMenuBuilder, InlineLinkMenuSelection,
    InlineTooltipRequest, TooltipPreviewRequest,
};
#[doc(hidden)]
pub use text_input_client::TextInputBinding;
pub use text_input_client::{
    ImeRangeResult, TextClientEdit, TextInputCharacterRect, TextInputClient, TextInputSnapshot,
    TextReplacement,
};
mod keyboard;
pub use keyboard::{
    KeyEvent, KeyLocation, KeyPhase, Modifiers, Shortcut, ShortcutConflict, ShortcutMap,
    StandardShortcut,
};
mod layout;
mod local;
mod rebuild;
pub use rebuild::RebuildHandle;
mod localization;
mod masonry;
pub use localization::{
    DayPeriods, DecimalValidation, Localizer, TextEditMenuLabels, TimeInputFormat, english,
};
pub use masonry::{MasonryLayout, MasonrySlot};
mod storage;
pub use calendar::{CalendarDate, CalendarMode, CalendarState, WeekStart};
pub use local::LocalState;
#[doc(hidden)]
pub use storage::{StateStorage, StorageKey};
pub use storage::{StateStorageSnapshot, StorageError};
mod calendar;
pub mod effects;
pub mod materials;
mod model;
mod motion;
mod timeline;
pub use materials::{BackdropBlur, Elevation, GlassStyle, LiquidGlass, ScrollEdgeSide};
mod router;
#[doc(hidden)]
pub use input::visual_word_boundary;
pub use input::{InputEdit, InputNavigation, InputPresentation, TextBuffer};
pub use layout::*;
#[doc(hidden)]
pub use motion::OpticalSpring;
#[doc(hidden)]
pub use motion::ValueChannel;
pub use motion::{
    Animation, CarouselMotion, ContentTransition, ContentTransitionFrame, DragBounds, DragMotion,
    ListItemFrame, ListState, PinnedRect, SharedElementFrame, SharedElementGeometry,
    SharedElementMotion, SpringOptions, SpringPhysics, nearest_snap, nearest_snap_point,
};
pub use scroll_state::{ScrollAlign, ScrollIntoViewOptions, ScrollPosition, ScrollState};
#[doc(hidden)]
pub use scroll_state::{ScrollRequest, TrackedScrollMotion};
pub use timeline::{
    Keyframe, KeyframeOptions, KeyframePlayback, LoopPhase, Placement, Pulse, REPEAT_FOREVER,
    TimelineOffset, TimelineOptions, TimelinePass, TimelinePlayhead, Tween, after_previous,
    at_label, at_time, with_previous,
};
mod visibility;
pub use visibility::VisibleRegion;
mod virtual_list;
#[doc(hidden)]
pub use virtual_list::VariableHeights;
#[doc(hidden)]
pub use virtual_list::row_snap::{RowSnapGeometry, SnapTargets};
mod decimal;
pub use decimal::DecimalDraft;
mod numeric;
pub use numeric::{
    NumberFormat, NumericRange, NumericTextRange, SliderResponse, ValueControlResponse,
};
mod shader;
pub use shader::{ShaderAsset, ShaderBuiltin, ShaderParams, ShaderTransition, ShaderValue};
mod selection;
pub use plico_platform::document_link;
pub use plico_platform::effect::HapticFeedback;
#[doc(hidden)]
pub use plico_platform::embedded_view::EmbeddedViewKey;
pub use plico_platform::transfer;
pub use plico_platform::window_lifecycle::AppLifecycleEvent;
pub use selection::{ClipboardContent, SelectedText, SelectionCopyMode};
#[doc(hidden)]
pub use selection::{edge_scroll_speed, grapheme_floor, unit_range};
mod snapshot;
mod text_style;
mod time;
pub use time::TimeOfDay;
mod preferences;
pub use preferences::DisplayPreferences;
mod theme;
pub mod widgets;
pub use accessibility::{AccessibilityMetadata, AccessibilityRelations};
pub use arena::{Arena, Entity};
pub use asset::{ImageAsset, ImageFit, ImagePlacement, SvgAsset};
pub use clock::{Clock, ClockError, FrameTime, SystemClock, VirtualClock};
pub use indicator::{MeterLevels, MeterOptions, ProgressOptions};
pub use model::{
    Align, BoxShadow, Changes, CheckState, Color, CornerRadii, CubicBezier, Easing, FocusAxis,
    FontFamily, Justify, Key, Kind, LinearGradient, Motion, Presentation, Size, SliderSpec,
    SliderThumb, Snap, Style, StyleDiff, StyleProperties, TextSpan, WidgetRole,
};
#[doc(hidden)]
pub use model::{JoinedEdge, TableColumnControl};
pub use plico_macros::Route;
pub use router::{BackGesture, DEFAULT_HISTORY_LIMIT, Route, Router, RouterTransition};
pub use snapshot::{PathKey, ViewNode};
pub use theme::{Metrics, Theme, Tone};
#[doc(hidden)]
pub use widgets::SplitAxis;
/// Semantic roles for a read-only table assembled from ordinary layouts.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TableRole {
    Table,
    Row,
    Cell,
    ColumnHeader,
}
/// Implementation surface that `plico-macros` generated code links against.
///
/// These are as public and stable as any other API: the macros compile into
/// downstream code that references these items by path. `site_id` and the
/// FNV-1a hasher back deterministic identity across builds; `bitflags` is
/// re-exported because generated invalidation flags need it in scope.
pub mod macro_support {
    /// Shared setter definitions used by framework builders and property editors.
    #[doc(hidden)]
    pub use crate::__plico_text_style_methods as text_style_methods;
    pub use bitflags::bitflags;
    /// Deterministic namespace hash, evaluated at compile time by macros.
    pub const fn site_id(namespace: &str, site: u32) -> u64 {
        let bytes = namespace.as_bytes();
        let mut hash = 0xcbf29ce484222325u64;
        let mut i = 0;
        while i < bytes.len() {
            hash = (hash ^ bytes[i] as u64).wrapping_mul(0x100000001b3);
            i += 1;
        }
        (hash ^ site as u64).wrapping_mul(0x100000001b3)
    }
    /// FNV-1a hasher for runtime scope identity. Unlike `DefaultHasher`, its
    /// output is stable across compiler versions, so declaration paths and
    /// persisted snapshots share identities with `site_id`.
    pub struct StableHasher(u64);
    impl Default for StableHasher {
        fn default() -> Self {
            Self::new()
        }
    }
    impl StableHasher {
        pub const fn new() -> Self {
            Self(0xcbf29ce484222325)
        }
        pub fn write(&mut self, bytes: &[u8]) {
            for &b in bytes {
                self.0 = (self.0 ^ b as u64).wrapping_mul(0x100000001b3);
            }
        }
        pub fn write_u64(&mut self, value: u64) {
            self.write(&value.to_le_bytes());
        }
        pub fn finish(&self) -> u64 {
            self.0
        }
    }
    /// Stable seed for one logical key: equal keys hash equally across builds,
    /// and the discriminant byte keeps different variants from colliding.
    pub fn key_seed(key: crate::Key) -> u64 {
        let mut hash = StableHasher::new();
        match key {
            crate::Key::Static(s) => {
                hash.write(&[0]);
                hash.write(s.as_bytes());
            }
            crate::Key::Number(n) => {
                hash.write(&[1]);
                hash.write_u64(n);
            }
            crate::Key::Auto(n) => {
                hash.write(&[2]);
                hash.write_u64(n as u64);
            }
            crate::Key::Generated(n) => {
                hash.write(&[3]);
                hash.write_u64(n);
            }
        }
        hash.finish()
    }
}

mod capabilities;
pub use capabilities::Capabilities;

/// Portable style translation shared by native-widget backends.
#[cfg(feature = "taffy")]
pub mod taffy_layout;
