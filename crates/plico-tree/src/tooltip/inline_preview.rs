//! A lazily declared overlay for an inline link's currently visible preview.

use std::sync::Arc;

use super::Tooltips;
use crate::{
    BoxConstraints, DirtyFlags, Key, LayoutCx, NodeId, PaintCx, Point, Size, Ui, Widget, WidgetSpec,
};

impl Tooltips {
    pub(super) fn inline_preview_request(&self) -> Option<(NodeId, Key, &Arc<str>)> {
        let (inline, _) = self.inline_entry(self.shown?)?;
        let (key, url) = inline.preview.as_ref()?;
        Some((inline.anchor, *key, url))
    }

    pub(crate) fn changed_preview_anchors(&self) -> [Option<NodeId>; 2] {
        let current = self
            .inline_preview_request()
            .map(|(anchor, key, _)| (anchor, key));
        if current == self.declared_preview {
            return [None, None];
        }
        [
            self.declared_preview.map(|(anchor, _)| anchor),
            current.map(|(anchor, _)| anchor),
        ]
    }

    pub(crate) fn finish_preview_declaration(&mut self) {
        self.declared_preview = self
            .inline_preview_request()
            .map(|(anchor, key, _)| (anchor, key));
        self.mounted_preview = self
            .mounted_preview
            .filter(|&(anchor, key, _)| self.declared_preview == Some((anchor, key)));
    }

    pub(crate) fn inline_preview_node(&self) -> Option<NodeId> {
        let (anchor, key, _) = self.inline_preview_request()?;
        let active = self.mounted_preview?;
        ((active.0, active.1) == (anchor, key)).then_some(active.2)
    }
}

impl Ui<'_> {
    /// Declare a custom overlay only while a link in this selection scope is previewed.
    /// Return None from the factory to use the link's built-in tooltip.

    pub fn inline_tooltip<F>(&mut self, build: impl FnOnce(&str) -> Option<F>)
    where
        F: FnOnce(&mut Ui<'_>, &str),
    {
        let Some((anchor, key, url)) = self.tree.tooltips.inline_preview_request() else {
            return;
        };
        if self.tree.selection_scope(anchor) != Some(self.parent) {
            return;
        }
        let url = Arc::clone(url);
        if let Some(content) = build(&url) {
            let (layer, _, _) = self.container(InlineLayer { anchor, key }, |ui| {
                crate::widgets::column().show(ui, |ui| content(ui, &url));
            });
            self.tree.tooltips.mounted_preview = Some((anchor, key, layer));
        } else {
            self.tree.tooltips.mounted_preview = None;
        }
    }
}

#[derive(Clone, Copy, PartialEq)]
struct InlineLayer {
    anchor: NodeId,
    key: Key,
}

impl Widget for InlineLayer {
    fn is_overlay(&self) -> bool {
        true
    }

    fn is_inert(&self) -> bool {
        true
    }

    fn overlay_anchor(&self) -> Option<NodeId> {
        Some(self.anchor)
    }

    fn layout(&mut self, cx: &mut LayoutCx<'_>, constraints: BoxConstraints) -> Size {
        let Some(anchor) = cx.tree.tooltips.inline_rect(self.anchor) else {
            return Size::ZERO;
        };
        let Some(child) = cx.children().first().copied() else {
            return Size::ZERO;
        };
        let margin = f64::from(cx.theme().metrics.spacing);
        let viewport = constraints.max;
        let cap = Size::new(
            (viewport.width - 2. * margin as f32).clamp(0., 360.),
            (viewport.height - 2. * margin as f32).max(0.),
        );
        let size = cx.layout_child(child, BoxConstraints::loose(cap));
        cx.place_child(child, Point::ZERO);
        let width = f64::from(size.width);
        let height = f64::from(size.height);
        let gap = margin * 1.5;
        let above = anchor.y0 - gap - height;
        let y = (if above >= margin {
            above
        } else {
            anchor.y1 + gap
        })
        .clamp(
            margin,
            (f64::from(viewport.height) - height - margin).max(margin),
        );
        let x = (anchor.center().x - width * 0.5).clamp(
            margin,
            (f64::from(viewport.width) - width - margin).max(margin),
        );
        cx.tree
            .set_child_origin(cx.node_id, Point::new(x as f32, y as f32));
        size
    }

    fn paint(&self, cx: &mut PaintCx<'_>, scene: &mut plico_renderer::Scene) {
        if cx.tree.tooltips.inline_preview_node() == Some(cx.node_id) {
            cx.paint_children(scene);
        }
    }

    crate::impl_widget_any!();
}

impl WidgetSpec for InlineLayer {
    type Widget = Self;
    type Response = ();

    fn mount(self) -> (Self, ()) {
        (self, ())
    }

    fn update(self, widget: &mut Self) -> (DirtyFlags, ()) {
        let changed = self != *widget;
        *widget = self;
        (
            if changed {
                DirtyFlags::LAYOUT | DirtyFlags::PAINT
            } else {
                DirtyFlags::empty()
            },
            (),
        )
    }
}
