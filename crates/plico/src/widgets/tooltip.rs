use crate::{InnerResponse, Key, Kind, Style, UiContext};
use std::borrow::Cow;

/// An immediate hover/focus tooltip that can also open on tap.
#[cfg_attr(
    feature = "archive",
    derive(rkyv::Archive, rkyv::Serialize, rkyv::Deserialize)
)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct InstantTooltip {
    /// Spacing between the anchor and the tooltip's layout box in logical pixels.
    pub gap: u16,
    /// How long the renderer keeps the body available after it closes.
    pub exit_ms: u16,
}
/// Describes its contained controls without retaining a callback or tooltip state.
pub struct Tooltip<'u, 'e, 't> {
    cx: &'u mut UiContext<'e>,
    key: Key,
    description: Cow<'t, str>,
}
pub fn tooltip<'u, 'e, 't>(
    cx: &'u mut UiContext<'e>,
    description: impl Into<Cow<'t, str>>,
) -> Tooltip<'u, 'e, 't> {
    let key = cx.engine.auto_key(cx.parent);
    Tooltip {
        cx,
        key,
        description: description.into(),
    }
}
impl crate::ImplicitKey for Tooltip<'_, '_, '_> {
    fn key_of(&self) -> Key {
        self.key
    }
    fn set_key(mut self, key: Key) -> Self {
        self.key = key;
        self
    }
}
impl Tooltip<'_, '_, '_> {
    pub fn children<R>(self, build: impl FnOnce(&mut UiContext<'_>) -> R) -> InnerResponse<R> {
        self.declare(build, None::<fn(&mut UiContext, bool)>, None)
    }

    /// Render a tooltip immediately and retain its body through the exit.
    /// The callback receives false during the exit interval.
    pub fn instant<R>(
        self,
        options: InstantTooltip,
        anchor: impl FnOnce(&mut UiContext) -> R,
        face: impl FnOnce(&mut UiContext, bool),
    ) -> InnerResponse<R> {
        self.declare(anchor, Some(face), Some(options))
    }

    fn declare<R>(
        self,
        build: impl FnOnce(&mut UiContext<'_>) -> R,
        face: Option<impl FnOnce(&mut UiContext<'_>, bool)>,
        instant_tooltip: Option<InstantTooltip>,
    ) -> InnerResponse<R> {
        let style = Style {
            component_tooltip: face.is_some(),
            instant_tooltip,
            font_size: self.cx.inherited.font_size,
            foreground: self.cx.inherited.foreground,
            font_weight: self.cx.inherited.font_weight,
            disabled: self.cx.inherited.disabled,
            ..Default::default()
        };
        let mut hovered = false;
        let (inner, clicked) = self.cx.element(
            self.key,
            Kind::TooltipAnchor,
            style,
            self.description.as_ref(),
            |cx| {
                hovered = cx.hovered();
                let result = build(cx);
                if let Some(face) = face {
                    use crate::TooltipPreviewRequest::{Anchor, ClosingAnchor};
                    let open = match cx.engine.tooltip_preview_request() {
                        Some(Anchor(owner)) if *owner == cx.parent => Some(true),
                        Some(ClosingAnchor(owner)) if *owner == cx.parent => Some(false),
                        _ => None,
                    };
                    if let Some(open) = open {
                        cx.tooltip_preview_portal(
                            cx.parent.raw(),
                            Key::Static("plico.anchor-tooltip"),
                            instant_tooltip.is_none(),
                            |cx| face(cx, open),
                        );
                    }
                }
                result
            },
        );
        InnerResponse {
            inner,
            response: crate::Response::new(clicked, !style.disabled, hovered, false),
        }
    }
}

/// Draw custom tooltip content only while its anchor is active. The host owns
/// hover delay, keyboard dismissal, positioning and pointer transparency.
#[crate::component]
pub fn tooltip_base<R>(
    cx: &mut UiContext,
    description: &str,
    anchor: impl FnOnce(&mut UiContext) -> R,
    face: impl FnOnce(&mut UiContext),
) -> InnerResponse<R> {
    tooltip(cx, description).declare(anchor, Some(|cx: &mut UiContext, _| face(cx)), None)
}

/// Native addition spelling for the consuming children operation.
impl<F, R> std::ops::Add<F> for Tooltip<'_, '_, '_>
where
    F: FnOnce(&mut UiContext<'_>) -> R,
{
    type Output = InnerResponse<R>;
    fn add(self, build: F) -> Self::Output {
        self.children(build)
    }
}
