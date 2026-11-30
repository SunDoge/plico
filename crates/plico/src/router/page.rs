//! Routed page presentation, following MyGO ui/router.go at 74c3f26d.
use super::{Entity, PageRef, UiContext, column};

pub(super) fn slide_backdrop(cx: &UiContext) -> (crate::Color, f32) {
    let mut parent = cx.engine.parent(cx.parent);
    while let Some(entity) = parent {
        let node = cx.engine.node(entity).expect("router ancestor");
        if let Some(color) = node.style.background
            && node.style.background_alpha > 0.
            && cx.theme().resolve_rgba(color) & 0xff != 0
        {
            return (color, node.style.background_alpha);
        }
        parent = cx.engine.parent(entity);
    }
    (crate::Color::Surface, 1.)
}

#[derive(Clone, Copy)]
pub(super) struct PageVisual {
    pub(super) backdrop: Option<(crate::Color, f32)>,
    pub(super) absolute: bool,
    pub(super) translate: f32,
    pub(super) opacity: f32,
    pub(super) dim: f32,
    pub(super) upper: bool,
    pub(super) leaving: bool,
}
impl PageVisual {
    pub(super) const fn current() -> Self {
        Self {
            backdrop: None,
            absolute: false,
            translate: 0.,
            opacity: 1.,
            dim: 0.,
            upper: false,
            leaving: false,
        }
    }
}

pub(super) fn declare_page<Route: Copy>(
    cx: &mut UiContext<'_>,
    page: PageRef<Route>,
    label: Option<&str>,
    visual: PageVisual,
    build: &mut impl FnMut(&mut UiContext<'_>, Route),
) -> Entity {
    let mut layout = column(cx)
        .key(page.id)
        .width_percent(100.)
        .min_width(0.)
        .min_height(0.)
        .grow(1.)
        .translate(visual.translate, 0.)
        .opacity(visual.opacity)
        .disabled(visual.leaving)
        .semantic_hidden(visual.leaving);
    if let Some((color, alpha)) = visual.backdrop {
        layout = layout.background(color).background_alpha(alpha);
    }
    if !visual.leaving {
        layout = layout
            .focus_target()
            .semantic_role(crate::WidgetRole::Group);
        if let Some(label) = label {
            layout = layout.aria_label(label);
        }
    }
    if visual.absolute {
        layout = layout.absolute(0., 0.).height_percent(100.);
    }
    if visual.upper {
        layout = layout.shadow(crate::BoxShadow {
            offset_x: 0.,
            offset_y: 0.,
            blur: 16.,
            spread: 0.,
            color: crate::Color::Literal(0x000000),
            opacity: 0.15,
        });
    }
    layout
        .children(|cx| {
            build(cx, page.route);
            if visual.dim > 0. {
                column(cx)
                    .key("router-dim")
                    .absolute(0., 0.)
                    .width_percent(100.)
                    .height_percent(100.)
                    .background(crate::Color::Literal(0x000000))
                    .background_alpha(visual.dim)
                    .semantic_hidden(true)
                    .end();
            }
            cx.parent
        })
        .inner
}
