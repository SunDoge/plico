//! Focus and accessibility nodes for links inside a single shaped paragraph.
use plico::{InlineLink, InlineLinkActivation};
use plico_renderer::{
    KeyPhase, PointerButton, PointerPhase, Scene, SemanticNode, SemanticRole, UiEvent,
    platform::accessibility::SemanticRelations,
};

use crate::{
    AccessCx, BoxConstraints, DirtyFlags, EventCx, EventResult, Key, LayoutCx, NodeId, PaintCx,
    Point, Size, Ui, Widget, WidgetSpec, style::resolve_color,
};

pub(super) fn valid(text: &str, link: &InlineLink) -> bool {
    let range = link.range();
    !range.is_empty() && text.is_char_boundary(range.start) && text.is_char_boundary(range.end)
}

pub(super) fn key(link: &InlineLink) -> Key {
    Key::of((link.range(), link.url(), link.reference_target()))
}

pub(super) fn declare(
    ui: &mut Ui<'_>,
    id: NodeId,
    content: &str,
    links: &[InlineLink],
) -> Option<InlineLinkActivation> {
    let tooltips = links.iter().any(|link| {
        link.has_component_preview() || link.tooltip().is_some_and(|tip| !tip.is_empty())
    });
    ui.tree.tooltips.set_inline_anchor(id, tooltips);
    ui.with_parent(id, |ui| {
        let mut activation = None;
        for (index, link) in links
            .iter()
            .enumerate()
            .filter(|(_, link)| link.can_activate() && valid(content, link))
        {
            let range = link.range();
            let key = Key::of((key(link), index));
            let (_, activated) = ui.widget(LinkSpec {
                key,
                index,
                label: &content[range],
                description: link.description(),
            });
            if activated {
                activation = Some(link.activation());
            }
        }
        activation
    })
}

pub(super) fn layout(cx: &mut LayoutCx<'_>, content: &str, links: &super::TextLinks) {
    let mut children = cx.children().into_iter();
    let mut regions = links.regions.iter().peekable();
    for (index, link) in links.links.iter().enumerate() {
        while regions.peek().is_some_and(|(owner, _)| *owner < index) {
            regions.next();
        }
        if !link.can_activate() || !valid(content, link) {
            continue;
        }
        let Some(child) = children.next() else { break };
        let bounds = std::iter::from_fn(|| regions.next_if(|(owner, _)| *owner == index))
            .map(|(_, bounds)| *bounds)
            .reduce(|bounds, next| bounds.union(next));
        cx.tree.set_layout_hidden(child, bounds.is_none());
        if let Some(bounds) = bounds {
            cx.layout_child(
                child,
                BoxConstraints::tight(Size::new(bounds.width() as f32, bounds.height() as f32)),
            );
            cx.place_child(child, Point::new(bounds.x0 as f32, bounds.y0 as f32));
        }
    }
}

struct LinkSpec<'a> {
    key: Key,
    index: usize,
    label: &'a str,
    description: Option<&'a str>,
}

struct LinkTarget {
    index: usize,
    label: String,
    description: Option<String>,
    activated: bool,
}

pub(super) fn focused_index(widget: &dyn Widget) -> Option<usize> {
    widget
        .as_any()
        .downcast_ref::<LinkTarget>()
        .map(|target| target.index)
}

impl WidgetSpec for LinkSpec<'_> {
    type Widget = LinkTarget;
    type Response = bool;

    fn explicit_key(&self) -> Option<Key> {
        Some(self.key)
    }

    fn mount(self) -> (Self::Widget, bool) {
        (
            LinkTarget {
                index: self.index,
                label: self.label.to_owned(),
                description: self.description.map(str::to_owned),
                activated: false,
            },
            false,
        )
    }

    fn update(self, widget: &mut Self::Widget) -> (DirtyFlags, bool) {
        let changed =
            widget.label != self.label || widget.description.as_deref() != self.description;
        if changed {
            self.label.clone_into(&mut widget.label);
            widget.description = self.description.map(str::to_owned);
        }
        (
            if changed {
                DirtyFlags::ACCESS
            } else {
                DirtyFlags::empty()
            },
            std::mem::take(&mut widget.activated),
        )
    }
}

impl Widget for LinkTarget {
    fn layout(&mut self, _: &mut LayoutCx<'_>, constraints: BoxConstraints) -> Size {
        constraints.min
    }

    crate::widget::capabilities!(focusable = true);

    fn pointer_hit_test(&self, _: kurbo::Point) -> bool {
        // The parent owns pointer hits so the text stays selectable across links.
        false
    }

    fn activate(&mut self) -> EventResult {
        self.activated = true;
        EventResult::REBUILD
    }

    fn on_event(&mut self, _: &mut EventCx<'_>, event: &UiEvent) -> EventResult {
        match event {
            UiEvent::Key(key)
                if key.phase == KeyPhase::Down
                    && key.modifiers.is_empty()
                    && matches!(key.key.as_str(), "Enter" | " " | "Space") =>
            {
                self.activate()
            }
            // Semantic clicks are dispatched to the node directly.
            UiEvent::Pointer(pointer)
                if pointer.phase == PointerPhase::Up
                    && pointer.button == Some(PointerButton::Primary) =>
            {
                self.activate()
            }
            _ => EventResult::IGNORED,
        }
    }

    fn paint(&self, cx: &mut PaintCx<'_>, scene: &mut Scene) {
        if cx.focus_visible() {
            let rect = cx.rect().inflate(1., 1.).to_rounded_rect(2.);
            scene.stroke_shape(
                &kurbo::Stroke::new(1.),
                resolve_color(cx.theme(), crate::Color::Accent),
                &rect,
            );
        }
    }

    fn accessibility(&self, _: &AccessCx<'_>, node: &mut SemanticNode) {
        node.role = SemanticRole::Link;
        node.label = Some(self.label.clone());
        if let Some(description) = &self.description {
            node.relations = Some(Box::new(SemanticRelations {
                description: Some(description.clone()),
                ..SemanticRelations::default()
            }));
        }
    }
}
