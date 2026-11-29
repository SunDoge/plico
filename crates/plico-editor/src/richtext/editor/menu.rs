use super::{RichTextEditor, Text, layout::padding, ordered};
use plico::TextEditMenuLabels;
use plico_renderer::{
    Point, WidgetChanges, WidgetEventResult,
    platform::{
        ContextMenuRequest, EffectCompletion, EffectId, EffectPayload, EffectResult, MenuPosition,
        effect::MenuKeyboardFocus, initial_window_resource_key,
    },
};
use std::ops::Range;

struct Pending {
    id: EffectId,
    stamp: (u64, [usize; 2]),
}

pub(super) struct EditMenu {
    pub local_to_window: [f64; 6],
    pub changes: WidgetChanges,
    pub labels: TextEditMenuLabels,
    pub right_to_left: bool,
    pending: Option<Pending>,
}

impl Default for EditMenu {
    fn default() -> Self {
        Self {
            local_to_window: [1., 0., 0., 1., 0., 0.],
            changes: WidgetChanges::empty(),
            labels: TextEditMenuLabels::default(),
            right_to_left: false,
            pending: None,
        }
    }
}

// Platform item order follows MyGO ui/menu.go and ui/richtext/input.go.
impl RichTextEditor {
    pub(super) fn select_all(&mut self, len: usize) {
        self.document.set_selection(0, len);
        self.reveal = true;
    }

    pub(super) fn cut(&mut self, selected: &Text, range: Range<usize>) -> WidgetEventResult {
        self.copy_rich(selected);
        self.edit(|editor| editor.document.replace_range(range, ""))
    }

    pub(super) fn open_edit_menu(&mut self, pointer: Option<Point>) -> WidgetEventResult {
        let selection = self.document.selection();
        let range = ordered(selection);
        let mut changes = WidgetChanges::empty();
        if let Some(point) = pointer
            && let Some((hit, _, affinity)) = self.hit(point)
            && (range.is_empty() || hit < range.start || hit > range.end)
        {
            let marked = std::mem::take(&mut self.composition.text);
            if !marked.is_empty() && self.document.insert_text(marked) {
                changes |= WidgetChanges::VALUE;
            }
            self.preferred_x = None;
            self.move_to(hit, affinity, false);
            changes |= WidgetChanges::SELECTION | WidgetChanges::REDRAW;
        }
        let (text, [anchor, caret], _) = self.document.view_snapshot();
        let items = self.menu.labels.items(
            self.read_only,
            false,
            anchor != caret,
            self.document.can_undo(),
            !text.is_empty(),
        );
        let point = pointer.unwrap_or_else(|| {
            let [x, y, _, bottom] = self.caret.unwrap_or_else(|| {
                let [x, y] = padding(self.theme);
                [x, y, x, y]
            });
            Point {
                x: f64::from(x.clamp(0., self.size[0])),
                y: f64::from(y.max(bottom).clamp(0., self.size[1])),
            }
        });
        let [a, b, c, d, x, y] = self.menu.local_to_window;
        let id = self
            .effects
            .push(EffectPayload::ContextMenuShow(ContextMenuRequest {
                window_id: initial_window_resource_key(0),
                position: Some(MenuPosition {
                    x: (a * point.x + c * point.y + x).round() as i32,
                    y: (b * point.x + d * point.y + y).round() as i32,
                }),
                right_to_left: self.menu.right_to_left,
                keyboard_focus: pointer.is_none().then_some(MenuKeyboardFocus::First),
                items,
            }));
        self.menu.pending = Some(Pending {
            id,
            stamp: self.document.position_stamp(),
        });
        WidgetEventResult::handled_with(changes)
    }

    pub(super) fn complete_edit_menu(&mut self, completion: EffectCompletion) {
        if !self
            .menu
            .pending
            .as_ref()
            .is_some_and(|menu| menu.id == completion.id)
        {
            return;
        }
        let pending = self.menu.pending.take().unwrap();
        let EffectResult::ContextMenuSelection(Some(command)) = completion.result else {
            return;
        };
        if self.document.position_stamp() != pending.stamp {
            return;
        }
        let (text, selection, _) = self.document.view_snapshot();
        let range = ordered(selection);
        match command.as_str() {
            "copy" => self.copy_rich(&text.slice(range)),
            "selectAll" => {
                self.select_all(text.len());
                self.menu.changes |= WidgetChanges::SELECTION | WidgetChanges::REDRAW;
            }
            "cut" if !self.read_only && !range.is_empty() => {
                let result = self.cut(&text.slice(range.clone()), range);
                self.menu.changes |= result.changes();
            }
            "delete" if !self.read_only && !range.is_empty() && !cfg!(target_os = "macos") => {
                let result = self.edit(|editor| editor.document.replace_range(range, ""));
                self.menu.changes |= result.changes();
            }
            "undo" if !self.read_only && cfg!(target_os = "windows") => {
                let result = self.edit(|editor| editor.document.undo());
                self.menu.changes |= result.changes();
            }
            "paste" if !self.read_only => self.request_rich_paste(false, true),
            _ => {}
        }
    }
}
