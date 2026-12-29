//! Draggable bottom sheet & platform action sheet for `plico-tree`
//! following MyGO `ui/mobile/sheet.go` (MIT).

use crate::widget::prelude::*;
use plico::{Align, Color, Justify};

pub use plico::widgets::mobile::{ActionSheetOptions, SheetAction, SheetOptions};

use super::overlay::{ModalOverlay, Placement};
use super::slide_panel::Slide;
use super::{is_cupertino, resolve_look, with_look};
use crate::style::FlexDirection;
use crate::widgets::{button_base, column, text};

pub(super) const DRAG_THRESHOLD: f32 = 8.;

fn detent_tops(detents: &[f32], vh: f32) -> Vec<f32> {
    if detents.is_empty() {
        vec![vh * 0.5]
    } else {
        detents
            .iter()
            .map(|&frac| (vh * (1. - frac.clamp(0.1, 0.98))).max(0.))
            .collect()
    }
}

/// Draggable bottom sheet with configurable detents and optional dismissal lock.
#[rustfmt::skip]
pub fn sheet(
    ui: &mut Ui<'_>,
    open: &mut bool,
    label: &str,
    options: SheetOptions<'_>,
    content: impl FnOnce(&mut Ui<'_>),
) {
    let [_, vh] = ui.viewport_size();
    let safe = ui.safe_area();
    let inherited = resolve_look(ui, options.look);
    let mut tops = detent_tops(options.detents, vh);
    // The bottom safe area includes the software keyboard. Keep the requested
    // content height above it, stopping below the status bar.
    for top in &mut tops {
        *top = (*top - safe.bottom).max(safe.top);
    }
    let slide = Slide::sheet(vh, tops, options.background.unwrap_or(Color::Surface), options.no_dismiss);
    slide.show(ui, open, label, |ui| {
        with_look(ui, inherited, |ui| {
            column().width_full().padding_top(12.).padding_bottom(safe.bottom.max(12.)).gap(8.).show(ui, |ui| {
                if !options.no_grabber {
                    grabber(ui);
                }
                content(ui);
            });
        });
    });
}

#[rustfmt::skip]
fn grabber(ui: &mut Ui<'_>) {
    crate::widgets::row().width_full().center().child(
        crate::widgets::box_().width(32.).capsule(4.).background(Color::Muted)).show(ui);
}

/// Platform-styled list of actions and cancellation choices.
#[rustfmt::skip]
pub fn action_sheet(
    ui: &mut Ui<'_>,
    open: &mut bool,
    actions: &[SheetAction<'_>],
    options: ActionSheetOptions<'_>,
) -> Option<usize> {
    if !*open {
        return None;
    }
    let [vw, vh] = ui.viewport_size();
    let safe = ui.safe_area();
    let apple = is_cupertino(ui, options.look);
    let row_height = if apple { 57. } else { 52. };
    let title = if options.title.is_empty() { "Actions" } else { options.title };
    let cancel_label = if options.cancel.is_empty() { "Cancel" } else { options.cancel };

    let mut chosen: Option<usize> = None;
    let mut close_requested = false;

    let (overlay_id, dismissed_by_overlay) =
        ui.widget(ModalOverlay::new([vw, vh], 0.4, false, Placement::Bottom));
    ui.with_parent(overlay_id, |ui| {
        let (panel_id, ()) = ui.widget(ActionSheetPanelWidget {
            label: title.to_owned(),
            width: vw,
            vh,
            bottom_inset: safe.bottom,
        });
        ui.with_parent(panel_id, |ui| {
            column().width_full().padding_x(if apple { 8. } else { 0. }).padding_top(8.)
                .padding_bottom(safe.bottom + if apple { 8. } else { 0. }).gap(8.).show(ui, |ui| {
                column().width_full().background(Color::Surface).radius(if apple { 14. } else { 16. }).clip(true)
                    .show(ui, |ui| {
                    if !options.title.is_empty() || (apple && !options.message.is_empty()) {
                        column().width_full().padding(14.).gap(4.)
                            .align(if apple { Align::Center } else { Align::Start }).show(ui, |ui| {
                            if !options.title.is_empty() {
                                text(options.title).font_size(14.).weight(600).color(Color::Muted).show(ui);
                            }
                            if apple && !options.message.is_empty() {
                                text(options.message).font_size(13.).color(Color::Muted).show(ui);
                            }
                        });
                    }
                    for (i, action) in actions.iter().enumerate() {
                        let color = if action.disabled {
                            Color::Muted
                        } else if action.destructive { Color::Danger } else { Color::Foreground };
                        let resp = button_base(action.label).key(i).disabled(action.disabled)
                            .size(FULL, row_height).padding_x(16.).align(Align::Center)
                            .justify(if apple { Justify::Center } else { Justify::Start })
                            .child(text(action.label).font_size(17.).color(color)).show(ui).response;
                        if resp.clicked() && !action.disabled {
                            chosen = Some(i);
                            close_requested = true;
                        }
                    }
                });
                if apple {
                    let resp = button_base(cancel_label).size(FULL, row_height).radius(14.)
                        .background(Color::Surface).center().child(
                            text(cancel_label).font_size(17.).weight(600).color(Color::Accent)).show(ui).response;
                    if resp.clicked() {
                        close_requested = true;
                    }
                }
            });
        });
    });

    if dismissed_by_overlay || close_requested {
        *open = false;
        ui.request_rebuild();
    }
    chosen
}

struct ActionSheetPanelWidget {
    label: String,
    width: f32,
    vh: f32,
    bottom_inset: f32,
}

impl ActionSheetPanelWidget {
    fn box_style(&self) -> BoxStyle {
        BoxStyle::default().width(self.width)
    }
}

impl WidgetSpec for ActionSheetPanelWidget {
    crate::widget::mount_self!();

    fn update(self, w: &mut Self::Widget) -> (DirtyFlags, Self::Response) {
        let mut dirty = DirtyFlags::empty();
        dirty |= update_fields!(w, self, ACCESS => label);
        if (w.width - self.width).abs() > 0.5
            || (w.vh - self.vh).abs() > 0.5
            || (w.bottom_inset - self.bottom_inset).abs() > 0.5
        {
            w.width = self.width;
            w.vh = self.vh;
            w.bottom_inset = self.bottom_inset;
            dirty |= DirtyFlags::ALL;
        }
        (dirty, ())
    }
}

impl Widget for ActionSheetPanelWidget {
    fn taffy_style(&self) -> taffy::Style {
        self.box_style().to_taffy_flex(FlexDirection::Column)
    }

    fn layout(&mut self, cx: &mut LayoutCx<'_>, constraints: BoxConstraints) -> Size {
        let loose = BoxConstraints {
            min: Size::new(self.width, 0.),
            max: Size::new(self.width, constraints.max.height),
        };
        cx.layout_children(self.taffy_style(), loose)
    }

    crate::widget::capabilities!(interactive = true);

    fn accessibility(&self, _cx: &AccessCx<'_>, node: &mut SemanticNode) {
        node.set_role_and_label(SemanticRole::Dialog, &self.label);
    }
}
