use crate::{InnerResponse, Key, Kind, Style, UiContext};
use std::borrow::Cow;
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
        self.declare(build, None::<fn(&mut UiContext)>)
    }

    fn declare<R>(
        self,
        build: impl FnOnce(&mut UiContext<'_>) -> R,
        face: Option<impl FnOnce(&mut UiContext<'_>)>,
    ) -> InnerResponse<R> {
        let style = Style {
            component_tooltip: face.is_some(),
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
                if let Some(face) = face
                    && cx.engine.tooltip_preview_request()
                        == Some(&crate::TooltipPreviewRequest::Anchor(cx.parent))
                {
                    cx.tooltip_preview_portal(
                        cx.parent.raw(),
                        Key::Static("plico.anchor-tooltip"),
                        face,
                    );
                }
                result
            },
        );
        InnerResponse {
            inner,
            response: crate::Response::new(clicked, !style.disabled, hovered),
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
    tooltip(cx, description).declare(anchor, Some(face))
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
