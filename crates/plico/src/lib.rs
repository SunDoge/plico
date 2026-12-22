//! Renderer-free types and algorithms shared by the Plico Tree UI and hosts.
#![forbid(unsafe_code)]
extern crate self as plico;
mod asset;
mod bitmap;
pub use bitmap::{Bitmap, BitmapError};
pub mod chart;
mod clock;
mod cursor;
pub use cursor::{CursorStyle, PointerConstraint, RelativeMotion};
pub mod drawing;
#[doc(hidden)]
pub use plico_platform::builder_setters;
#[doc(hidden)]
pub use plico_platform::effect::MenuKeyboardFocus;
pub use plico_platform::effect::{ContextMenuCommand, ContextMenuItem, MenuMark, MenuShortcut};
mod native_drag;
pub use native_drag::{
    DragImage, DropAction, DropData, DropFormat, NativeDragOffer, NativeDragOptions,
    NativeDragOutcome, NativeDragResponse, NativeDrop,
};
#[doc(hidden)]
pub use native_drag::{DropAcceptance, NativeDragEvent, NativeDragPreview, NativeDragRequest};
mod view_input;
pub use view_input::ViewInput;
#[doc(hidden)]
pub mod avatar_appearance;
#[doc(hidden)]
pub mod color_edit;
pub mod icons;
mod ime;
mod indicator;
mod inline_link;
mod input;
#[doc(hidden)]
pub mod popup_attachment;
pub use ime::{ImeRangeResult, TextInputSnapshot, TextReplacement};
pub use inline_link::{
    InlineLink, InlineLinkActivation, InlineLinkMenuBuilder, InlineLinkMenuSelection,
};
mod keyboard;
pub use keyboard::{
    InvalidAccelerator, KeyEvent, KeyLocation, KeyPhase, Modifiers, Shortcut, StandardShortcut,
};
mod layout;
mod localization;
mod masonry;
pub use calendar::{CalendarDate, CalendarMode, CalendarState, WeekStart};
pub use localization::{
    DayPeriods, DecimalValidation, Localizer, TextEditMenuLabels, TimeInputFormat, english,
};
pub use masonry::{MasonryLayout, MasonrySlot};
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
pub use input::{ImeCommitSelection, InputEdit, InputNavigation, InputPresentation, TextBuffer};
pub use layout::*;
#[doc(hidden)]
pub use motion::OpticalSpring;
#[doc(hidden)]
pub use motion::ValueChannel;
pub use motion::{
    Animated, Animation, CarouselMotion, ContentTransition, ContentTransitionFrame, DragBounds,
    DragMotion, ListItemFrame, ListState, PinnedRect, SharedElementFrame, SharedElementGeometry,
    SharedElementMotion, SpringOptions, SpringPhysics, nearest_snap, nearest_snap_point,
};
pub use timeline::{
    Keyframe, KeyframeOptions, KeyframePlayback, LoopPhase, Placement, Pulse, REPEAT_FOREVER,
    TimelineOffset, TimelineOptions, TimelinePass, TimelinePlayhead, Tween, after_previous,
    at_label, at_time, with_previous,
};
mod versioned;
pub use versioned::{Revision, Versioned};
mod virtual_list;
#[doc(hidden)]
pub use virtual_list::VariableHeights;
#[doc(hidden)]
pub use virtual_list::row_snap::{RowSnapGeometry, SnapTargets};
mod decimal;
pub use decimal::DecimalDraft;
mod numeric;
pub use numeric::{NumberFormat, NumericRange, NumericTextRange};
mod shader;
pub use shader::{ShaderAsset, ShaderBuiltin, ShaderTransition, ShaderValue};
mod selection;
pub use plico_platform::document_link;
pub use plico_platform::effect::HapticFeedback;
#[doc(hidden)]
pub use plico_platform::embedded_view::EmbeddedViewKey;
pub use plico_platform::transfer;
pub use plico_platform::window::WindowCommand;
pub use plico_platform::window_lifecycle::AppLifecycleEvent;
pub use selection::{ClipboardContent, SelectedText, SelectionCopyMode};
#[doc(hidden)]
pub use selection::{edge_scroll_speed, grapheme_floor, unit_range};
mod time;
pub use time::TimeOfDay;
mod preferences;
pub use preferences::DisplayPreferences;
mod theme;
pub mod widgets;
pub use asset::{ImageAsset, ImageFit, ImagePlacement, SvgAsset};
pub use clock::{Clock, ClockError, FrameTime, SystemClock, VirtualClock};
pub use indicator::{MeterLevels, MeterOptions, ProgressOptions};
pub use model::{
    Align, BoxShadow, CheckState, Color, CornerRadii, CubicBezier, Easing, FontFamily, Justify,
    Key, Motion, Snap, TextSpan,
};
pub use plico_macros::Route;
pub use router::{BackGesture, DEFAULT_HISTORY_LIMIT, Route, Router, RouterTransition};
pub use theme::{Metrics, Theme, Tone};
#[doc(hidden)]
pub use widgets::SplitAxis;
/// Portable style translation shared by native-widget backends.
#[cfg(feature = "taffy")]
pub mod taffy_layout;
