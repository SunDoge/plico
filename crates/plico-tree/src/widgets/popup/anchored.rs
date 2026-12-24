//! Public builders for button-anchored and node-anchored popovers.

use std::borrow::Cow;

use plico::{AttachmentPoint, Direction, Motion};
use plico_renderer::{SemanticPopup, SemanticRole};

use crate::{
    LiquidGlass, NodeId, Ui,
    widgets::{Button, button},
};

use super::{BoundGlass, PanelGeometry, Placement, PopupAccess, Portal};

#[expect(
    clippy::large_enum_variant,
    reason = "the ordinary button builder stays inline without a heap allocation"
)]
enum Opener<'a> {
    Button(Button<'a>),
    Node(NodeId),
}

/// A non-modal portal with a button or an existing node as its anchor.
#[must_use = "call .show(ui, |ui| ...) to render"]
pub struct AnchoredPopover<'a> {
    label: Cow<'a, str>,
    opener: Opener<'a>,
    geometry: PanelGeometry,
    open: &'a mut bool,
    points: [AttachmentPoint; 2],
    width: f32,
    max_height: f32,
    gap: f32,
    margin: f32,
    motion: Motion,
    material: Option<BoundGlass>,
    focus_on_open: bool,
    dismiss_on_tab: bool,
    preview: bool,
}

impl<'a> AnchoredPopover<'a> {
    pub fn width(mut self, width: f32) -> Self {
        if width.is_finite() {
            self.width = width.max(0.);
        }
        self
    }

    /// Limit panel height while allowing short content to size naturally.
    pub fn max_height(mut self, height: f32) -> Self {
        if height.is_finite() {
            self.max_height = height.max(0.);
        }
        self
    }

    /// Disable the popup's built-in button and close its panel.
    pub fn disabled(mut self, disabled: bool) -> Self {
        if let Opener::Button(trigger) = self.opener {
            self.opener = Opener::Button(trigger.disabled(disabled));
        }
        self
    }

    /// Set a fixed panel height, bounded by the room available at its anchor.
    pub fn height(mut self, height: f32) -> Self {
        if height.is_finite() {
            self.geometry.height = Some(height.max(0.));
        }
        self
    }

    /// Apply a positive uniform scale without changing the panel's measured size.
    pub fn scale(mut self, scale: f32) -> Self {
        if scale.is_finite() && scale > 0. {
            self.geometry.scale = scale;
        }
        self
    }

    plico::builder_setters! {
        /// Keep the resolved attachment point fixed while scaling the panel.
        attached_origin() => geometry.attached_origin = true;
        /// Supply a standard button with custom styling or an icon for the anchor.
        trigger(trigger: Button<'a>) => opener = Opener::Button(trigger);
        /// Paint a preview while closed. Activating the trigger opens the interactive panel.
        preview(visible: bool);
        /// Focus the first editable or enabled control when the panel opens.
        focus_on_open(focus: bool);
        /// Dismiss on Tab or Shift+Tab and resume traversal next to the anchor.
        dismiss_on_tab(dismiss: bool);
    }

    pub(in crate::widgets) fn stretch_glass(mut self) -> Self {
        self.geometry.stretch_glass = Some(super::StretchGlass::bind());
        self
    }

    /// Morph the trigger into a centered glass panel.
    pub fn glass_centered(self) -> Self {
        self.stretch_glass()
            .attachment(AttachmentPoint::Center, AttachmentPoint::Center)
            .gap(0.)
            .material(LiquidGlass::regular())
    }

    pub fn material(mut self, material: LiquidGlass) -> Self {
        self.material = Some(BoundGlass::new(material));
        self
    }

    pub(in crate::widgets) fn icon_trigger(mut self, asset: &plico::SvgAsset) -> Self {
        self.opener = Opener::Button(
            button("")
                .aria_label(self.label.clone())
                .icon(asset)
                .ghost()
                .padding(4.),
        );
        self
    }

    pub(in crate::widgets) fn has_glass_motion(&self) -> bool {
        self.geometry.stretch_glass.is_some()
    }

    pub(in crate::widgets) fn preferred_width(&self) -> f32 {
        self.width
    }

    pub fn attachment(mut self, target: AttachmentPoint, panel: AttachmentPoint) -> Self {
        self.points = [target, panel];
        self
    }

    pub fn gap(mut self, gap: f32) -> Self {
        if gap.is_finite() {
            self.gap = gap.max(0.);
        }
        self
    }

    pub fn edge_margin(mut self, margin: f32) -> Self {
        if margin.is_finite() {
            self.margin = margin.max(0.);
        }
        self
    }

    pub fn motion(mut self, motion: Motion) -> Self {
        self.motion = motion;
        self
    }

    /// Set the tooltip on the button rendered by this builder.
    pub fn tooltip(mut self, tooltip: impl Into<Cow<'a, str>>) -> Self {
        if let Opener::Button(trigger) = self.opener {
            self.opener = Opener::Button(trigger.tooltip(tooltip));
        }
        self
    }

    pub fn show<R>(self, ui: &mut Ui<'_>, body: impl FnOnce(&mut Ui<'_>) -> R) -> Option<R> {
        self.show_popup(ui, SemanticPopup::Dialog, None, |ui| (body(ui), false))
    }

    pub(in crate::widgets) fn show_popup<R>(
        self,
        ui: &mut Ui<'_>,
        kind: SemanticPopup,
        content: Option<&mut dyn FnMut(&mut Ui)>,
        body: impl FnOnce(&mut Ui<'_>) -> (R, bool),
    ) -> Option<R> {
        ui.scope(|ui| {
            let disabled = matches!(&self.opener, Opener::Button(trigger) if trigger.is_disabled());
            let (anchor, response) = match self.opener {
                Opener::Button(trigger) => {
                    if disabled {
                        *self.open = false;
                    }
                    let button = trigger.popup(kind, *self.open);
                    if let Some(content) = content {
                        let (id, out) = button.show_children_id(ui, content);
                        (id, out.response)
                    } else {
                        button.show_id(ui)
                    }
                }
                Opener::Node(anchor) => (anchor, crate::Response::default()),
            };
            if response.clicked() {
                *self.open = !*self.open;
                ui.request_rebuild();
            }
            let menu = kind == SemanticPopup::Menu;
            let place = Placement {
                anchor,
                target: None,
                points: self.points,
                width: Some(self.width),
                height_limit: self.max_height,
                margin: self.margin,
                gap: self.gap,
                direction: ui.env::<Direction>().copied().unwrap_or(Direction::Ltr),
            };
            let role = if menu {
                SemanticRole::Menu
            } else {
                SemanticRole::Dialog
            };
            let preview = self.preview && !*self.open && !disabled;
            let mut visible = *self.open || preview;
            let result = Portal {
                label: &self.label,
                place,
                role,
                motion: self.motion,
                keyboard: response.keyboard_activation,
            }
            .show_configured(
                ui,
                &mut visible,
                if preview {
                    PopupAccess::Preview
                } else if menu {
                    PopupAccess::interactive(self.focus_on_open || response.clicked())
                } else {
                    PopupAccess::Dialog {
                        focus_on_open: self.focus_on_open,
                        dismiss_on_tab: self.dismiss_on_tab,
                    }
                },
                self.material,
                self.geometry,
                body,
            );
            if !preview {
                *self.open = visible;
            }
            result
        })
    }
}

/// Declare a naturally sized trigger and a portal below it, flipping at the window edge.
pub fn anchored_popover<'a>(
    label: impl Into<Cow<'a, str>>,
    open: &'a mut bool,
) -> AnchoredPopover<'a> {
    let label = label.into();
    AnchoredPopover {
        opener: Opener::Button(button(label.clone())),
        geometry: PanelGeometry::default(),
        label,
        open,
        points: [AttachmentPoint::Bottom, AttachmentPoint::Top],
        width: 220.,
        max_height: f32::INFINITY,
        gap: 8.,
        margin: 12.,
        motion: Motion::Quick,
        material: None,
        focus_on_open: false,
        dismiss_on_tab: false,
        preview: false,
    }
}

/// Attach a non-modal portal to an existing node. Declare it next to the
/// anchor to keep its controls adjacent to the anchor in keyboard order.
pub fn popover_at<'a>(
    label: impl Into<Cow<'a, str>>,
    anchor: NodeId,
    open: &'a mut bool,
) -> AnchoredPopover<'a> {
    let mut popover = anchored_popover(label, open);
    popover.opener = Opener::Node(anchor);
    popover
}
