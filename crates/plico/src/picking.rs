//! Window-local selection of a retained element for inspection.
use crate::{Engine, Entity};

#[derive(Default)]
pub(crate) struct ElementPicker {
    root: Option<Entity>,
    hover: Option<Entity>,
    selected: Option<(Entity, Entity)>,
}
impl ElementPicker {
    pub fn toggle(&mut self, root: Entity) {
        self.root = (self.root != Some(root)).then_some(root);
        self.hover = None;
        self.selected = None;
    }
    pub fn close(&mut self, root: Entity) {
        if self.root == Some(root) {
            self.root = None;
            self.hover = None;
        }
        self.take(root);
    }
    pub fn remove(&mut self, id: Entity) {
        self.close(id);
        if self.hover == Some(id) {
            self.hover = None;
        }
        if self.selected.is_some_and(|(_, target)| target == id) {
            self.selected = None;
        }
    }
    pub fn hover(&self, root: Entity) -> Option<Entity> {
        self.hover.filter(|_| self.root == Some(root))
    }
    pub fn take(&mut self, root: Entity) -> Option<Entity> {
        self.selected
            .take_if(|(owner, _)| *owner == root)
            .map(|(_, target)| target)
    }
}
impl Engine {
    #[doc(hidden)]
    pub fn picking_root(&self) -> Option<Entity> {
        self.picker.root
    }
    #[doc(hidden)]
    pub fn hover_pick(&mut self, id: Option<Entity>) -> bool {
        if self.picker.hover == id {
            return false;
        }
        self.picker.hover = id;
        self.bump_declaration_context();
        true
    }
    #[doc(hidden)]
    pub fn finish_pick(&mut self, id: Option<Entity>) {
        self.picker.selected = self.picker.root.take().zip(id);
        self.picker.hover = None;
        self.bump_declaration_context();
    }
}
