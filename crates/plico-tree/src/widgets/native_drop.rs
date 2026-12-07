use plico::{DropAcceptance, DropAction, DropData, DropFormat, NativeDragOffer, NativeDrop};

use crate::{
    BoxConstraints, BoxStyle, DirtyFlags, FlexDirection, Key, LayoutCx, PaintCx, Scene, Size, Ui,
    Widget, WidgetSpec,
};

pub(crate) struct DropWidget {
    acceptance: DropAcceptance,
    style: BoxStyle,
    layout: super::flex::TaffyLayout,
}

impl DropWidget {
    pub(crate) fn acceptance(
        &self,
        offer: &NativeDragOffer,
        final_drop: bool,
    ) -> Option<DropAcceptance> {
        if self.style.disabled
            || (final_drop
                && offer
                    .proposed_action
                    .is_some_and(|action| !self.acceptance.actions.contains(&action)))
        {
            return None;
        }
        let mut formats = Vec::new();
        for format in &self.acceptance.formats {
            if offer.formats.contains(format) && !formats.contains(format) {
                formats.push(*format);
            }
        }
        (!formats.is_empty()).then(|| DropAcceptance {
            formats,
            actions: self.acceptance.actions.clone(),
        })
    }

    pub(crate) fn filter_drop(&self, mut drop: NativeDrop) -> Option<NativeDrop> {
        if self.style.disabled
            || drop
                .action
                .is_some_and(|action| !self.acceptance.actions.contains(&action))
        {
            return None;
        }
        drop.data.retain(|data| {
            self.acceptance.formats.contains(&match data {
                DropData::Text(_) => DropFormat::Text,
                DropData::Uris(_) => DropFormat::UriList,
                DropData::Html(_) => DropFormat::Html,
                DropData::Png(_) => DropFormat::Png,
            })
        });
        (!drop.data.is_empty()).then_some(drop)
    }
}

impl Widget for DropWidget {
    fn taffy_style(&self) -> taffy::Style {
        self.style.to_taffy_flex(FlexDirection::Column)
    }

    fn layout(&mut self, cx: &mut LayoutCx<'_>, constraints: BoxConstraints) -> Size {
        self.layout.run(self.taffy_style(), cx, constraints)
    }

    fn clips_children(&self) -> bool {
        self.style.clip
    }

    fn paint(&self, cx: &mut PaintCx<'_>, scene: &mut Scene) {
        cx.paint_box(scene, &self.style);
        cx.paint_box_children(scene, &self.style);
    }

    crate::impl_widget_any!();
}

/// A column that accepts representations from a system drag.
#[must_use = "call .show(ui, ...) to declare the drop target"]
pub struct NativeDropTarget {
    key: Option<Key>,
    acceptance: DropAcceptance,
    style: BoxStyle,
}

#[derive(Default)]
pub struct NativeDropTargetResponse {
    pub over: Option<NativeDragOffer>,
    /// Completed drops since the previous declaration.
    pub dropped: Vec<NativeDrop>,
}

/// A native drop destination. The innermost matching destination takes precedence.
/// An empty actions list accepts copy. An empty formats list declines all drops.
pub fn native_drop_target(formats: &[DropFormat], actions: &[DropAction]) -> NativeDropTarget {
    NativeDropTarget {
        key: None,
        acceptance: DropAcceptance {
            formats: formats.to_vec(),
            actions: if actions.is_empty() {
                vec![DropAction::Copy]
            } else {
                actions.to_vec()
            },
        },
        style: BoxStyle::default(),
    }
}

impl NativeDropTarget {
    crate::impl_box_style_methods!(style);

    pub fn key(mut self, key: impl std::hash::Hash) -> Self {
        self.key = Some(Key::of(key));
        self
    }

    #[track_caller]
    pub fn show<R>(
        self,
        ui: &mut Ui<'_>,
        children: impl FnOnce(&mut Ui<'_>, NativeDropTargetResponse) -> R,
    ) -> R {
        let (id, ()) = ui.widget(DropSpec(self));
        ui.tree.native_drops.targets.insert(id);
        let response = NativeDropTargetResponse {
            over: ui.tree.native_drops.offer_for(id).cloned(),
            dropped: ui.tree.native_drops.take_for(id),
        };
        ui.with_parent(id, |ui| children(ui, response))
    }
}

struct DropSpec(NativeDropTarget);

impl WidgetSpec for DropSpec {
    type Widget = DropWidget;
    type Response = ();

    fn explicit_key(&self) -> Option<Key> {
        self.0.key
    }

    fn mount(self) -> (DropWidget, ()) {
        (
            DropWidget {
                acceptance: self.0.acceptance,
                style: self.0.style,
                layout: super::flex::TaffyLayout::default(),
            },
            (),
        )
    }

    fn update(self, widget: &mut DropWidget) -> (DirtyFlags, ()) {
        widget.acceptance = self.0.acceptance;
        let dirty = if widget.style == self.0.style {
            DirtyFlags::empty()
        } else {
            widget.style = self.0.style;
            DirtyFlags::LAYOUT | DirtyFlags::PAINT
        };
        (dirty, ())
    }
}
