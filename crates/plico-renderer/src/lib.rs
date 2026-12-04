//! Shared layout, text, paint and widget contracts for native and browser hosts.
#![warn(missing_docs)]
pub use plico::{BackGesture, DisplayPreferences, FrameTime, transfer};
#[doc(hidden)]
pub use plico::{
    DropAcceptance, DropAction, DropData, DropFormat, NativeDragEvent, NativeDragOffer,
    NativeDragOutcome, NativeDragPreview, NativeDragRequest, NativeDrop,
};
pub mod animated_image;
pub mod corner_shape;
pub mod damage;
pub mod filter;
pub use damage::DamageRegion;
pub mod image;
pub mod layout;
/// Renderer and value animation algorithms shared by native and web hosts.
pub use plico_motion as motion;
pub mod paint;
mod paint_shape;
pub use paint_shape::{PaintShape, PrimitiveShape, RecordedPathMetadata};
pub mod paragraph;
pub mod platform;
pub use platform::accessibility::SemanticRelations;
pub mod scene;
pub mod scrollbar;
pub mod shader;
pub mod shortcut;
pub mod source;
pub mod style;
pub mod svg;
pub mod text;
pub mod vector_path;
pub mod widget;
pub use crate::platform::{EffectCompletion, EffectRequest};
pub use paint::{
    ExternalSurface, Glyph, NormalizedCoord, PaintCommand, PaintScene, PictureSource, Scene,
    ShadowProfile, SvgDocument,
};
pub use shader::{BackdropGaussian, ShaderEffect, ShaderEffectId, ShaderEffectSource};
pub use source::{
    AppLifecycleEvent, ClipboardRequest, ColorScheme, EventResponse, FileDropEvent, FileDropPhase,
    FrameBudgetSample, FrameSource, FrameSourceError, FrameStats, GestureEvent, GesturePhase,
    GpuContext, ImeEvent, ImeState, KeyEvent, KeyLocation, KeyPhase, Modifiers, MultiClickSettings,
    Point, PointerButton, PointerEvent, PointerId, PointerPhase, PointerProperties, PointerType,
    ScreenshotRequest, SemanticAction, SemanticCurrent, SemanticNode, SemanticPopup, SemanticRole,
    SemanticSnapshot, SemanticSortDirection, SemanticStates, SemanticToggleState, UiEvent,
    WHEEL_LINE_DELTA, WakeCallback, WheelDeltaMode, WheelEvent, WindowCommand, WindowInputMode,
    WindowLevel, WindowMetrics, WindowOptions, WindowResizeEdges,
};
pub use text::TextContext;
pub use widget::{
    MeasureContext, NativeWidgetPlugin, PaintContext, Widget, WidgetAccessibility,
    WidgetAvailableSpace, WidgetChanges, WidgetEventResult, WidgetFactory, WidgetGeometry,
    WidgetHarness, WidgetImePurpose, WidgetImeState, WidgetNodeEvent, WidgetRasterImage,
    WidgetRasterImageError, WidgetStyle, WidgetTextSelection, WidgetTextSelectionKind,
    decode_widget_config,
};

mod style_ir;

pub mod image_canvas;
pub mod image_surface;
