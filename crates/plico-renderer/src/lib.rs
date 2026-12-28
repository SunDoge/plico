//! Shared layout, text, paint and widget contracts for native and browser hosts.
#![warn(missing_docs)]
pub use plico::{BackGesture, Defaults, DisplayPreferences, FrameTime, transfer};
#[doc(hidden)]
pub use plico::{
    DropAcceptance, DropAction, DropData, DropFormat, NativeDragEvent, NativeDragOffer,
    NativeDragOutcome, NativeDragPreview, NativeDragRequest, NativeDrop,
};
pub mod animated_image;
pub mod corner_shape;
pub mod damage;
pub mod drawing;
pub mod filter;
pub use damage::DamageRegion;
pub mod image;
/// Renderer and value animation algorithms shared by native and web hosts.
pub mod paint;
mod paint_shape;
pub use paint_shape::{ContinuousBox, PaintShape, PrimitiveShape, RecordedPathMetadata};
pub mod paragraph;
pub mod platform;
pub use platform::accessibility::SemanticRelations;
pub mod scene;
pub use scene::BoxContour;
pub mod shader;
pub mod shortcut;
pub mod source;
pub mod style;
pub mod svg;
pub mod testing;
pub mod text;
#[doc(hidden)]
pub mod theme_transition;
pub mod widget;
pub mod zoom;
pub use crate::platform::{EffectCompletion, EffectRequest};
pub use paint::{
    ExternalSurface, Glyph, Layer, NormalizedCoord, PaintCommand, PictureSource, Scene, ShadowKind,
    ShadowProfile, SvgDocument,
};
pub use plico::TextInputSnapshot;
pub use shader::{BackdropGaussian, ShaderEffect, ShaderEffectId, ShaderEffectSource};
pub use source::{
    AppLifecycleEvent, ClipboardRequest, ColorScheme, EventResponse, FrameBudgetSample,
    FrameSource, FrameSourceError, FrameStats, GestureEvent, GesturePhase, GpuContext, ImeEvent,
    ImeState, KeyEvent, KeyLocation, KeyPhase, Modifiers, MultiClickSettings, Point, PointerButton,
    PointerEvent, PointerId, PointerPhase, PointerProperties, PointerType, ScreenshotRequest,
    SemanticAction, SemanticCurrent, SemanticNode, SemanticPopup, SemanticRole, SemanticSnapshot,
    SemanticSortDirection, SemanticStates, SemanticToggleState, TabletPadControl, TabletPadEvent,
    TabletToolKind, TouchGeometry, UiEvent, WHEEL_LINE_DELTA, WakeCallback, WheelDeltaMode,
    WheelEvent, WindowCommand, WindowIcon, WindowInputMode, WindowLevel, WindowMetrics,
    WindowOptions, WindowResizeEdges,
};
pub use text::TextContext;
pub use widget::{
    MeasureContext, PaintContext, Widget, WidgetAccessibility, WidgetAvailableSpace, WidgetChanges,
    WidgetEventResult, WidgetGeometry, WidgetHarness, WidgetImePurpose, WidgetImeState,
    WidgetRasterImage, WidgetRasterImageError, WidgetStyle,
};

pub mod image_canvas;
pub mod image_surface;
pub mod preedit;
