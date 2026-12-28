use plico::{DropAcceptance, DropAction, DropFormat, NativeDragOffer, NativeDrop};

use crate::widget::prelude::*;

/// A column that accepts representations from a system drag.
#[must_use = "call .show(ui, ...) to declare the drop target"]
pub struct NativeDropTarget {
    key: Option<Key>,
    acceptance: DropAcceptance,
    style: BoxStyle,
}

impl NativeDropTarget {
    fn accepts(&self, action: Option<DropAction>) -> bool {
        !self.style.disabled
            && action.is_none_or(|action| self.acceptance.actions.contains(&action))
    }

    pub(crate) fn acceptance(
        &self,
        offer: &NativeDragOffer,
        final_drop: bool,
    ) -> Option<DropAcceptance> {
        // The proposed action can still change while hovering.
        let action = if final_drop {
            offer.proposed_action
        } else {
            None
        };
        if !self.accepts(action) {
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
        if !self.accepts(drop.action) {
            return None;
        }
        drop.data
            .retain(|data| self.acceptance.formats.contains(&data.format()));
        (!drop.data.is_empty()).then_some(drop)
    }
}

impl Widget for NativeDropTarget {
    crate::widget::impl_taffy_box_style!(Column);

    fn clips_children(&self) -> bool {
        self.style.clip
    }

    fn paint(&self, cx: &mut PaintCx<'_>, scene: &mut Scene) {
        cx.paint_box(scene, &self.style);
        cx.paint_box_children(scene, &self.style);
    }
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
    impl_box_style_methods!(style);

    pub fn key(mut self, key: impl Hash) -> Self {
        self.key = Some(Key::of(key));
        self
    }

    pub fn show<R>(
        self,
        ui: &mut Ui<'_>,
        children: impl FnOnce(&mut Ui<'_>, NativeDropTargetResponse) -> R,
    ) -> R {
        let (id, ()) = ui.widget(self);
        ui.tree.native_drops.targets.insert(id);
        let response = NativeDropTargetResponse {
            over: ui.tree.native_drops.offer_for(id).cloned(),
            dropped: ui.tree.native_drops.take_for(id),
        };
        ui.with_parent(id, |ui| children(ui, response))
    }
}

impl WidgetSpec for NativeDropTarget {
    fn explicit_key(&self) -> Option<Key> {
        self.key
    }

    retain_fields!(Self {
        SYNC => key, acceptance;
        LAYOUT_PAINT => style;
    });
}
