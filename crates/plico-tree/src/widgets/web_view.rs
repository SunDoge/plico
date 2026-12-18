//! A retained slot for a platform-owned browser. The platform mounts and owns
//! the browser itself. Plico lays out the slot and paints its children above it.
use std::hash::Hash;

use kurbo::{Affine, Rect};
use plico::EmbeddedViewKey;
use plico_renderer::{
    Scene, SemanticNode, SemanticRole, corner_shape::corner_shape, style::CornerRadii,
};

use super::flex::{Flex, FlexWidget, column};
use crate::{
    AccessCx, BoxConstraints, BoxStyle, DirtyFlags, InnerResponse, Key, LayoutCx, PaintCx,
    Response, Size, Ui, Widget, WidgetSpec, impl_box_style_methods,
};

pub struct WebViewWidget {
    flex: FlexWidget,
    pub(crate) style: BoxStyle,
    pub(crate) view: EmbeddedViewKey,
    label: Option<String>,
}

impl WebViewWidget {
    fn content_insets(&self) -> [f32; 4] {
        self.style
            .padding
            .values()
            .map(|padding| padding + self.style.border_width)
    }

    pub(crate) fn content_rect(&self, outer: Rect) -> Rect {
        let [top, right, bottom, left] = self.content_insets().map(f64::from);
        Rect::new(
            outer.x0 + left,
            outer.y0 + top,
            outer.x1 - right,
            outer.y1 - bottom,
        )
    }

    pub(crate) fn content_radii(&self, content: Rect) -> CornerRadii {
        let outside = CornerRadii::uniform(self.style.radius);
        let max = content.width().min(content.height()) as f32 * 0.5;
        let radii = outside.inset_sides(self.content_insets());
        CornerRadii {
            top_left: radii.top_left.min(max),
            top_right: radii.top_right.min(max),
            bottom_right: radii.bottom_right.min(max),
            bottom_left: radii.bottom_left.min(max),
        }
    }
}

impl Widget for WebViewWidget {
    fn taffy_style(&self) -> taffy::Style {
        self.flex.taffy_style()
    }

    fn clips_children(&self) -> bool {
        true
    }

    fn layout(&mut self, cx: &mut LayoutCx<'_>, constraints: BoxConstraints) -> Size {
        self.flex.layout(cx, constraints)
    }

    fn paint(&self, cx: &mut PaintCx<'_>, scene: &mut Scene) {
        let radii = CornerRadii::uniform(self.style.radius);
        let shape = corner_shape(cx.rect(), radii, self.style.corner_smoothing);
        cx.paint_box(scene, &self.style);
        if let Some(opening) = cx.embedded_view_opening() {
            let hole = corner_shape(
                opening,
                self.content_radii(opening),
                self.style.corner_smoothing,
            );
            if let Some(image) = cx.tree.embedded_views.images.get(&self.view) {
                let transform = Affine::translate(opening.origin().to_vec2())
                    * Affine::scale_non_uniform(
                        opening.width() / f64::from(image.width),
                        opening.height() / f64::from(image.height),
                    );
                let brush = peniko::ImageBrush {
                    image,
                    sampler: peniko::ImageSampler {
                        alpha: self.style.opacity,
                        ..Default::default()
                    },
                };
                scene.push_clip_layer(Affine::IDENTITY, &hole);
                scene.draw_image(brush, transform);
                scene.pop_layer();
            } else {
                scene.erase(Affine::IDENTITY, &hole, self.style.opacity);
            }
        }
        scene.push_clip_layer(Affine::IDENTITY, &shape);
        cx.paint_children(scene);
        scene.pop_layer();
    }

    fn accessibility(&self, _cx: &AccessCx<'_>, node: &mut SemanticNode) {
        node.role = SemanticRole::WebView;
        node.label = self.label.clone();
        node.disabled = self.style.disabled;
        node.states.embedded_view = Some(self.view);
    }

    crate::impl_widget_any!();
}

#[must_use = "call .show(ui, |ui| { ... }) to render"]
pub struct WebView {
    key: Option<Key>,
    style: BoxStyle,
    view: EmbeddedViewKey,
    label: Option<String>,
}

impl WebView {
    impl_box_style_methods!(style);

    pub fn key(mut self, key: impl Hash) -> Self {
        self.key = Some(Key::of(key));
        self
    }

    pub fn aria_label(mut self, label: impl Into<String>) -> Self {
        self.label = Some(label.into());
        self
    }

    pub fn show<R>(
        self,
        ui: &mut Ui<'_>,
        children: impl FnOnce(&mut Ui<'_>) -> R,
    ) -> InnerResponse<R> {
        let (_, response, inner) = ui.container(self, children);
        InnerResponse { inner, response }
    }

    fn layout_builder(&self) -> Flex {
        column().with_box_style(self.style)
    }
}

impl WidgetSpec for WebView {
    type Widget = WebViewWidget;
    type Response = Response;

    fn explicit_key(&self) -> Option<Key> {
        self.key
    }

    fn mount(self) -> (Self::Widget, Self::Response) {
        let (flex, response) = self.layout_builder().mount();
        (
            WebViewWidget {
                flex,
                style: self.style,
                view: self.view,
                label: self.label,
            },
            response,
        )
    }

    fn update(self, widget: &mut Self::Widget) -> (DirtyFlags, Self::Response) {
        let (mut dirty, response) = self.layout_builder().update(&mut widget.flex);
        widget.style = self.style;
        if self.view != widget.view || self.label != widget.label {
            widget.view = self.view;
            widget.label = self.label;
            dirty |= DirtyFlags::ACCESS | DirtyFlags::PAINT;
        }
        (dirty, response)
    }
}

pub fn web_view(view: EmbeddedViewKey) -> WebView {
    WebView {
        key: None,
        style: BoxStyle::default(),
        view,
        label: None,
    }
}
