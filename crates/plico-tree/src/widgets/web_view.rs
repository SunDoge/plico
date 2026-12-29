//! A retained slot for a platform-owned browser. The platform mounts and owns
//! the browser itself. Plico lays out the slot and paints its children above it.

use crate::widget::prelude::*;

use plico::EmbeddedViewKey;
use plico_renderer::corner_shape::corner_shape;

use super::flex::{Flex, FlexWidget, column};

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
    crate::widget::delegate_widget!(flex: taffy_style, layout);

    crate::widget::capabilities!(clips_children = true);

    fn paint(&self, cx: &mut PaintCx<'_>, scene: &mut Scene) {
        let shape = self.style.contour(cx.rect()).shape();
        cx.paint_box(scene, &self.style);
        if let Some(opening) = cx.embedded_view_opening() {
            let hole = corner_shape(
                opening,
                self.content_radii(opening),
                self.style.corner_smoothing,
            );
            if let Some(image) = cx.tree.embedded_views.images.get(&self.view) {
                let transform = super::image::bitmap_transform(image, opening);
                let brush = peniko::ImageBrushRef::from(image).with_alpha(self.style.opacity);
                scene.push_clip(&hole);
                scene.draw_image(brush, transform);
                scene.pop_layer();
            } else {
                scene.erase(Affine::IDENTITY, &hole, self.style.opacity);
            }
        }
        scene.push_clip(&shape);
        cx.paint_children(scene);
        scene.pop_layer();
    }

    fn accessibility(&self, _cx: &AccessCx<'_>, node: &mut SemanticNode) {
        node.role = SemanticRole::WebView;
        node.label = self.label.clone();
        node.disabled = self.style.disabled;
        node.states.embedded_view = Some(self.view);
    }
}

#[must_use = "call .show(ui, |ui| { ... }) to render"]
#[derive(plico::Defaults)]
#[required(view)]
pub struct WebView {
    key: Option<Key>,
    style: BoxStyle,
    view: EmbeddedViewKey,
    label: Option<String>,
}

impl WebView {
    impl_box_style_methods!(style);

    plico::builder_setters! {
        key(key: impl Hash) => key = Some(Key::of(key));
        aria_label(label: impl Into<String>) => label = Some(label.into());
    }

    child_component!(container);

    fn layout_builder(&self) -> Flex {
        column().with_box_style(self.style)
    }
}

impl WidgetSpec for WebView {
    crate::widget::keyed_spec!(WebViewWidget => Response);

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
        dirty |= update_fields!(widget, self, PAINT_ACCESS => view, label);
        (dirty, response)
    }
}

pub fn web_view(view: EmbeddedViewKey) -> WebView {
    WebView::with_defaults(view)
}
