//! In-process drag payloads are script IDs, never native handles or files.
use crate::{NativeComponents, ScriptError};
use plico_tree::widgets::{column, drag_drop_scope, drag_source, drop_target_for};

#[derive(Clone, Copy)]
struct Payload(i64);

#[derive(tyle::Tyle)]
struct DragScope {
    enabled: bool,
}

#[derive(tyle::Tyle)]
struct DragItem {
    id: i64,
    width: f32,
    height: f32,
}

#[derive(tyle::Tyle)]
struct DropZone {
    prefix: String,
    width: f32,
    height: f32,
}

impl NativeComponents {
    pub fn with_drag_drop_scope(mut self) -> Result<Self, ScriptError> {
        self.register_container("drag_drop_scope", |ui, scope: &DragScope, children| {
            ui.provide(Enabled(scope.enabled), |ui| {
                if scope.enabled {
                    drag_drop_scope::<Payload, _>(ui, children);
                } else {
                    children(ui);
                }
            });
            None
        })?;
        Ok(self)
    }

    pub fn with_drag_source(mut self) -> Result<Self, ScriptError> {
        self.register_container("drag_source", |ui, item: &DragItem, children| {
            if ui.env::<Enabled>().is_some_and(|value| value.0) {
                drag_source(Payload(item.id))
                    .size(item.width, item.height)
                    .show(ui, children);
            } else {
                plico_tree::widgets::row()
                    .size(item.width, item.height)
                    .show(ui, children);
            }
            None
        })?;
        Ok(self)
    }

    pub fn with_drop_target(mut self) -> Result<Self, ScriptError> {
        self.register_container("drop_target", |ui, zone: &DropZone, children| {
            let (id, _) = column().size(zone.width, zone.height).show_id(ui, children);
            if !ui.env::<Enabled>().is_some_and(|value| value.0) {
                return None;
            }
            let response = drop_target_for::<Payload>(ui, id);
            let over = response.over.map(|p| p.0);
            ui.local(
                || None,
                |last, _| {
                    let previous = std::mem::replace(last, over);
                    let (phase, payload) = match (response.dropped, previous, over) {
                        (Some(payload), _, _) => ("drop", payload.0),
                        (_, prev, Some(id)) if prev != Some(id) => ("enter", id),
                        (_, Some(id), None) => ("leave", id),
                        _ => return None,
                    };
                    Some(format!("{}{phase},{payload}", zone.prefix))
                },
            )
        })?;
        Ok(self)
    }
}

#[derive(Clone, Copy)]
struct Enabled(bool);
