use super::*;

#[derive(Default)]
pub(super) struct PopupAnchors(HashMap<u64, Candidates>);

enum Candidates {
    One(Entity),
    Multiple(Vec<Entity>),
}

impl PopupAnchors {
    pub(super) fn get(&self, token: u64) -> &[Entity] {
        match self.0.get(&token) {
            Some(Candidates::One(entity)) => std::slice::from_ref(entity),
            Some(Candidates::Multiple(entities)) => entities,
            None => &[],
        }
    }

    pub(super) fn insert(&mut self, token: u64, entity: Entity) {
        use std::collections::hash_map::Entry;
        match self.0.entry(token) {
            Entry::Vacant(slot) => {
                slot.insert(Candidates::One(entity));
            }
            Entry::Occupied(mut slot) => match slot.get_mut() {
                Candidates::One(first) => {
                    *slot.get_mut() = Candidates::Multiple(vec![*first, entity]);
                }
                Candidates::Multiple(entities) => entities.push(entity),
            },
        }
    }

    pub(super) fn remove(&mut self, token: u64, entity: Entity) {
        use std::collections::hash_map::Entry;
        if let Entry::Occupied(mut slot) = self.0.entry(token) {
            match slot.get_mut() {
                Candidates::One(current) if *current == entity => {
                    slot.remove();
                }
                Candidates::One(_) => {}
                Candidates::Multiple(entities) => {
                    entities.retain(|&current| current != entity);
                    if let [remaining] = entities.as_slice() {
                        *slot.get_mut() = Candidates::One(*remaining);
                    }
                }
            }
        }
    }
}

impl Engine {
    /// Retained nodes publishing this anchor token, in unspecified order.
    #[doc(hidden)]
    pub fn popup_anchor_candidates(&self, token: u64) -> &[Entity] {
        self.popup_anchors.get(token)
    }
}

/// Root nodes that can participate in placement or suggestion navigation.
#[derive(Default)]
pub(super) struct RootPopupCandidates {
    count: usize,
    dirty: bool,
    committed: Vec<Entity>,
}

impl RootPopupCandidates {
    fn is_candidate(style: &Style) -> bool {
        style.popup_anchor.is_some() || (style.popup_keeps_focus && style.modal_open)
    }

    pub(super) fn update(&mut self, previous: &Style, next: &Style) {
        match (Self::is_candidate(previous), Self::is_candidate(next)) {
            (false, true) => self.count += 1,
            (true, false) => self.count -= 1,
            _ => return,
        }
        self.dirty = true;
    }

    pub(super) fn remove(&mut self, style: &Style) {
        if Self::is_candidate(style) {
            self.count -= 1;
            self.dirty = true;
        }
    }

    pub(super) fn commit(&mut self, root: &Node, nodes: &Arena<Node>) {
        if !std::mem::take(&mut self.dirty) && !root.order_dirty {
            return;
        }
        self.committed.clear();
        if self.count > 0 {
            self.committed
                .extend(root.children.iter().copied().filter(|&entity| {
                    nodes
                        .get(entity)
                        .is_some_and(|node| Self::is_candidate(&node.style))
                }));
        }
    }
}

impl Engine {
    /// Root candidates for popup placement and input suggestions in committed order.
    #[doc(hidden)]
    pub fn root_popup_candidates(&self) -> &[Entity] {
        &self.root_popup_candidates.committed
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn candidate(cx: &mut UiContext, key: &'static str, style: Style) {
        cx.element(key.into(), Kind::Column, style, "", |_| {});
    }

    #[test]
    fn root_candidates_follow_memo_order_style_changes_and_removal() {
        let mut engine = Engine::default();
        let anchored = Style {
            popup_anchor: Some(10),
            ..Default::default()
        };
        let suggestion = Style {
            popup_keeps_focus: true,
            modal_open: true,
            ..Default::default()
        };
        let place_memo = |cx: &mut UiContext| {
            cx.memo((), |cx| candidate(cx, "anchored", anchored));
        };
        for reverse in [false, true] {
            let stats = engine
                .frame_declarations(|cx| {
                    if reverse {
                        candidate(cx, "suggestion", suggestion);
                        place_memo(cx);
                    } else {
                        place_memo(cx);
                        candidate(cx, "suggestion", suggestion);
                    }
                })
                .unwrap();
            if reverse {
                assert!(stats.memo_nodes > 0);
            }
            let expected = if reverse {
                ["suggestion", "anchored"]
            } else {
                ["anchored", "suggestion"]
            };
            assert_eq!(
                engine.root_popup_candidates(),
                expected.map(|key| engine.find(engine.root(), key).unwrap())
            );
        }
        engine
            .frame_declarations(|cx| {
                candidate(
                    cx,
                    "suggestion",
                    Style {
                        modal_open: false,
                        ..suggestion
                    },
                );
                place_memo(cx);
            })
            .unwrap();
        assert_eq!(
            engine.root_popup_candidates(),
            [engine.find(engine.root(), "anchored").unwrap()]
        );
        engine
            .frame_declarations(|cx| candidate(cx, "suggestion", Style::default()))
            .unwrap();
        assert!(engine.root_popup_candidates().is_empty());
    }
}
