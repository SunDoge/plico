//! Collection ownership of inline rename gestures. Editors receive input
//! through the ordinary TextInput pathway once they have been opened.
use super::*;
use plico::{CollectionEvent, KeyEvent};
use plico_renderer::Point;

impl Adapter {
    pub(super) fn collection_rename_key(
        &self,
        engine: &mut Engine,
        owner: Entity,
        key: &KeyEvent,
    ) -> bool {
        if !key.modifiers.is_empty()
            || !(key.key == "F2" || cfg!(target_os = "macos") && key.key == "Enter")
        {
            return false;
        }
        let mut has_editor = false;
        let mut target = None;
        for &editor in &self.collection_editors {
            if !engine.node(editor).is_some_and(|node| !node.style.disabled) {
                continue;
            }
            let Some((row, collection)) = engine.collection_edit_row(editor) else {
                continue;
            };
            if collection != owner {
                continue;
            }
            has_editor = true;
            if engine.node(row).is_some_and(|row| {
                row.style
                    .collection_item
                    .is_some_and(|(_, _, active)| active)
            }) && let Some(index) = self
                .backend_id(editor)
                .and_then(|id| self.placed_indices.get(&id))
                && target.is_none_or(|(first, _)| *index < first)
            {
                target = Some((*index, editor));
            }
        }
        if !key.repeat {
            if let Some((_, editor)) = target {
                engine.queue_click(editor);
            } else if has_editor {
                engine.queue_collection_event(owner, CollectionEvent::Rename);
            }
        }
        has_editor
    }

    pub(super) fn collection_rename_click(
        &self,
        engine: &mut Engine,
        row: Entity,
        position: Point,
        selected_click: bool,
        submitted: bool,
    ) {
        if !selected_click && !submitted {
            return;
        }
        let mut clicked = None;
        for &editor in &self.collection_editors {
            if !engine
                .collection_edit_row(editor)
                .is_some_and(|(item, _)| item == row)
            {
                continue;
            }
            if submitted {
                engine.queue_collection_event(editor, CollectionEvent::RenameClick { after: None });
            } else if let Some(label) = engine
                .node(editor)
                .filter(|node| !node.style.disabled)
                .and_then(|node| node.children.first().copied())
                .filter(|&child| {
                    engine
                        .node(child)
                        .is_some_and(|node| node.kind == Kind::Text)
                })
                && let Some(id) = self.backend_id(label)
                && self.visual_contains(id, position.x, position.y)
                && let Some(&index) = self.placed_indices.get(&id)
                && clicked.is_none_or(|(last, _)| index > last)
            {
                clicked = Some((index, editor));
            }
        }
        if let Some((_, editor)) = clicked {
            // Use the same click threshold as row submission. A host with
            // slower double-click settings must still get the second click.
            let after = engine
                .time()
                .now
                .saturating_add(self.multi_click_settings().interval);
            engine.queue_collection_event(
                editor,
                CollectionEvent::RenameClick { after: Some(after) },
            );
        }
    }
}
