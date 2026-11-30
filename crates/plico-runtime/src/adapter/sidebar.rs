//! Container focus and selection for MyGO-style source lists.
use super::*;

impl Adapter {
    pub(super) fn sidebar_owner(engine: &Engine, item: Entity) -> Option<Entity> {
        let node = engine.node(item)?;
        if node.style.role != Some(plico::WidgetRole::TreeItem) {
            return None;
        }
        let owner =
            std::iter::successors(engine.parent(item), |&id| engine.parent(id)).find(|&id| {
                engine
                    .node(id)
                    .is_some_and(|node| node.style.role == Some(plico::WidgetRole::Tree))
            })?;
        engine
            .node(owner)
            .is_some_and(|node| node.style.sidebar_owner && !node.style.disabled)
            .then_some(owner)
    }

    fn sidebar_items<'a>(
        &'a self,
        engine: &'a Engine,
        owner: Entity,
    ) -> impl Iterator<Item = Entity> + 'a {
        let index = self
            .backend_id(owner)
            .and_then(|id| self.placed_indices.get(&id))
            .copied();
        let (depth, children) = index.map_or((0, &[][..]), |index| {
            (self.placed[index].depth, &self.placed[index + 1..])
        });
        children
            .iter()
            .take_while(move |node| node.depth > depth)
            .filter_map(|node| self.reverse.get(&node.node_id).copied())
            .filter(move |&item| {
                engine
                    .node(item)
                    .is_some_and(|node| node.style.selected.is_some() && !node.style.disabled)
                    && Self::sidebar_owner(engine, item) == Some(owner)
                    && self.modal_allows(engine, item)
            })
    }

    pub(super) fn sidebar_selection(&self, engine: &Engine, owner: Entity) -> Option<Entity> {
        if !engine
            .node(owner)
            .is_some_and(|node| node.style.sidebar_owner)
        {
            return None;
        }
        self.sidebar_items(engine, owner).find(|&item| {
            engine
                .node(item)
                .is_some_and(|node| node.style.selected == Some(true))
        })
    }

    pub(super) fn sidebar_key(&mut self, engine: &mut Engine, event: &plico::KeyEvent) -> bool {
        let Some(owner) = self.focused.filter(|&owner| {
            engine
                .node(owner)
                .is_some_and(|node| node.style.sidebar_owner && !node.style.disabled)
        }) else {
            return false;
        };
        let key = event.key.as_str();
        let navigation =
            event.modifiers.is_empty() && matches!(key, "ArrowUp" | "ArrowDown" | "Home" | "End");
        let search = (event.modifiers.is_empty() || event.modifiers == plico::Modifiers::SHIFT)
            && key.chars().count() == 1
            && !key.chars().any(|ch| ch.is_control() || ch.is_whitespace());
        if !navigation && !search {
            return false;
        }
        let items = self.sidebar_items(engine, owner).collect::<Vec<_>>();
        let Some(end) = items.len().checked_sub(1) else {
            return navigation;
        };
        let at = items.iter().position(|&item| {
            engine
                .node(item)
                .is_some_and(|node| node.style.selected == Some(true))
        });
        let next = if search {
            let Some(container) = self.backend_id(owner) else {
                return false;
            };
            self.type_select_in(engine, container, &items, at, key, engine.time().now)
        } else {
            let index = match key {
                "ArrowDown" => at.map_or(0, |index| (index + 1).min(end)),
                "ArrowUp" => at.map_or(0, |index| index.saturating_sub(1)),
                "End" => end,
                _ => 0,
            };
            Some(items[index])
        };
        if let Some(next) = next {
            self.focus_visible = true;
            self.reveal_target = Some(next);
            if at.map(|index| items[index]) != Some(next) {
                engine.queue_click(next);
            }
            return true;
        }
        navigation
    }
}
