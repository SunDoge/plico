//! Route native accessibility actions to their addressed controls.
use super::*;

impl Adapter {
    pub fn semantic_action(
        &mut self,
        engine: &mut Engine,
        action: plico_renderer::SemanticAction,
        revision: u64,
    ) -> bool {
        use plico_renderer::SemanticAction;
        let target = match action {
            SemanticAction::ActivateTextLink { .. } => {
                return false;
            }
            SemanticAction::Click { target }
            | SemanticAction::Focus { target }
            | SemanticAction::Blur { target }
            | SemanticAction::ReplaceText { target, .. }
            | SemanticAction::SetTextSelection { target, .. }
            | SemanticAction::SetNumericValue { target, .. }
            | SemanticAction::Increment { target }
            | SemanticAction::Decrement { target }
            | SemanticAction::ScrollIntoView { target } => target,
            SemanticAction::SetExpanded { target, .. } => target,
        };
        // Semantic actions address the exposed accessibility tree, not the
        // keyboard Tab sequence. Roving containers intentionally keep only
        // the selected tab/radio/tree item in `tab_order`, but assistive
        // technology must still be able to activate any exposed peer.
        let snapshot = self.semantics_shared(engine, revision);
        let exposed = snapshot.exposed_nodes();
        let Some(semantic) = exposed.into_iter().find(|node| node.id == target) else {
            return false;
        };
        if target as u32 == 0 {
            return self.inline_link_semantic_action(engine, target, action);
        }
        let placed_entity = |id| {
            self.placed
                .iter()
                .filter_map(|placed| self.reverse.get(&placed.node_id).copied())
                .find(|entity| semantic_id(*entity) == id)
        };
        let e = placed_entity(target).or_else(|| {
            if semantic.role == plico_renderer::SemanticRole::Row
                && matches!(action, SemanticAction::ScrollIntoView { .. })
            {
                semantic
                    .children
                    .iter()
                    .find_map(|&child| placed_entity(child))
            } else {
                None
            }
        });
        let Some(e) = e else {
            return false;
        };
        if !self.modal_allows(engine, e) || !engine.node(e).is_some_and(|n| !n.style.disabled) {
            return false;
        }
        if matches!(action, SemanticAction::ScrollIntoView { .. }) {
            self.reveal_target = Some(e);
            return true;
        }
        if engine.node(e).is_some_and(|n| n.style.checkbox_read_only) {
            return false;
        }
        if let SemanticAction::SetTextSelection {
            revision,
            selection,
            ..
        } = action
        {
            let Some(text) = snapshot
                .input_text
                .get(&target)
                .filter(|text| text.revision == revision)
            else {
                return false;
            };
            let version = self
                .semantic
                .borrow()
                .input_text
                .get(&e)
                .map(|doc| doc.version);
            return match version {
                Some(InputDocumentVersion::Buffer(revision)) => engine
                    .input(e)
                    .is_some_and(|(buffer, _)| buffer.select_accessible(revision, selection)),
                Some(InputDocumentVersion::Client { binding, revision }) => {
                    let Some(client) = engine
                        .text_input_client(e)
                        .filter(|client| client.id == binding)
                    else {
                        return false;
                    };
                    let utf16 = selection.map(|offset| {
                        text.runs
                            .iter()
                            .flat_map(|run| run.value.chars())
                            .take(offset)
                            .map(char::len_utf16)
                            .sum()
                    });
                    client.client.set_accessible_text_selection(revision, utf16)
                }
                None => false,
            };
        }
        let action = if let SemanticAction::ReplaceText { range, text, .. } = action {
            if !semantic.states.text_editable || semantic.states.read_only || semantic.disabled {
                return false;
            }
            if let Some(binding) = engine.text_input_client(e) {
                binding.client.replace_accessible_text(range, &text);
            } else if let Some((buffer, _)) = engine.input(e) {
                let max_length = engine.node(e).unwrap().style.layout.input_max_length;
                let text = zeroize::Zeroizing::new(text);
                let edit = match range {
                    plico::TextReplacement::All => plico::InputEdit::ReplaceAll(text),
                    plico::TextReplacement::Selection => plico::InputEdit::Insert(text),
                };
                buffer.edit_user(edit, engine.time().now, max_length);
            } else {
                return false;
            }
            SemanticAction::Focus { target }
        } else {
            action
        };
        if let SemanticAction::SetExpanded { expanded, .. } = action {
            if engine
                .node(e)
                .is_some_and(|node| node.style.expanded == Some(expanded))
            {
                return true;
            }
            if Self::sidebar_owner(engine, e).is_some()
                && engine.node(e).is_some_and(|node| {
                    node.style.expanded.is_some()
                        && node.kind.capabilities().contains(Capabilities::ACTIVATE)
                })
            {
                engine.queue_click(e);
                return true;
            }
            if engine.node(e).is_some_and(|node| {
                node.style.layout.tree_managed_disclosure && node.style.expanded.is_some()
            }) {
                engine.queue_collection_event(e, plico::CollectionEvent::TreeExpansion(expanded));
                return true;
            }
            return Self::disclose_collection_item(engine, e, Some(expanded), false);
        }
        let target_node = engine.node(e).unwrap();
        if target_node.kind == Kind::TextInput
            && target_node.style.input_numeric_range.is_some()
            && !target_node.style.input_read_only
        {
            let direction = match action {
                SemanticAction::Increment { .. } => Some(plico::InputNavigation::Previous),
                SemanticAction::Decrement { .. } => Some(plico::InputNavigation::Next),
                _ => None,
            };
            if let Some(direction) = direction {
                let Some((buffer, _)) = engine.input(e) else {
                    return false;
                };
                if buffer.is_composing() {
                    return false;
                }
                buffer.edit(plico::InputEdit::Navigate(direction));
                return true;
            }
        }
        let caps = target_node.kind.capabilities();
        let semantic_group = target_node.style.role == Some(plico::WidgetRole::Group);
        let allowed = match action {
            SemanticAction::Focus { .. } | SemanticAction::Blur { .. } => {
                self.hosted_focus_target == Some(e)
                    || semantic.states.embedded_view.is_some()
                    || target_node.style.layout.focus_target
                    || !semantic_group && caps.contains(Capabilities::FOCUS)
            }
            SemanticAction::Click { .. } => {
                caps.intersects(Capabilities::ACTIVATE | Capabilities::FOCUS)
            }
            SemanticAction::SetNumericValue { .. }
            | SemanticAction::Increment { .. }
            | SemanticAction::Decrement { .. } => {
                !semantic_group
                    && !semantic.states.read_only
                    && caps.contains(Capabilities::VALUE_EDIT)
            }
            _ => false,
        };
        if !allowed {
            return false;
        }
        let handles_steps = target_node.style.role == Some(plico::WidgetRole::SpinButton)
            && engine
                .collection_shortcuts(e)
                .is_some_and(|keys| keys.contains(&"ArrowUp") && keys.contains(&"ArrowDown"));
        let step_key = match action {
            SemanticAction::SetNumericValue { value, .. } if handles_steps => {
                if !value.is_finite() {
                    return false;
                }
                engine.queue_collection_event(e, plico::CollectionEvent::SetNumericValue(value));
                return true;
            }
            SemanticAction::Increment { .. } if handles_steps => Some("ArrowUp"),
            SemanticAction::Decrement { .. } if handles_steps => Some("ArrowDown"),
            _ => None,
        };
        let action = if let Some(key) = step_key {
            // A composed spin button owns its stepping rules, including wraparound.
            let event =
                plico::KeyEvent::logical(plico::KeyPhase::Down, key, plico::Modifiers::empty());
            engine.queue_collection_event(e, plico::CollectionEvent::Key(event));
            SemanticAction::Focus { target }
        } else if matches!(action, SemanticAction::Click { .. })
            && engine.node(e).is_some_and(|n| {
                n.kind.capabilities().contains(Capabilities::FOCUS)
                    && !n.kind.capabilities().contains(Capabilities::ACTIVATE)
            })
        {
            SemanticAction::Focus { target }
        } else {
            action
        };
        let old_focus = self.focused;
        if let Some((owner, thumb)) = engine.range_owner(e)
            && let Some(range) = engine.node(owner).and_then(|node| node.numeric)
        {
            let low = engine.pending_value(owner).unwrap_or(range.value);
            let high = engine
                .pending_high_value(owner)
                .or(range.high)
                .unwrap_or(low);
            let current = if thumb == plico::SliderThumb::Minimum {
                low
            } else {
                high
            };
            let value = match action {
                SemanticAction::SetNumericValue { value, .. } => Some(value),
                SemanticAction::Increment { .. } => Some(current + range.increment()),
                SemanticAction::Decrement { .. } => Some(current - range.increment()),
                _ => None,
            };
            if let Some(value) = value {
                if !value.is_finite() {
                    return false;
                }
                if thumb == plico::SliderThumb::Minimum {
                    engine.queue_value(owner, range.snap_to_grid(value).min(high));
                } else {
                    engine.queue_high_value(owner, range.snap_to_grid(value).max(low));
                }
                return true;
            }
        }
        let target_node = engine.node(e).unwrap();
        if let Some(range) = target_node.numeric {
            let current = engine.pending_value(e).unwrap_or(range.value);
            let stepper = target_node.style.role == Some(plico::WidgetRole::SpinButton);
            let step = action_step(&target_node, range, engine.theme().metrics);
            let value = match action {
                SemanticAction::SetNumericValue { value, .. } => Some(value),
                SemanticAction::Increment { .. } => Some(current + step),
                SemanticAction::Decrement { .. } => Some(current - step),
                _ => None,
            };
            if let Some(value) = value {
                if !value.is_finite() {
                    return false;
                }
                let normalized = if stepper || target_node.kind == Kind::Slider {
                    range.snap_to_grid(value)
                } else {
                    range.normalize(value)
                };
                engine.queue_value(e, normalized);
                return true;
            }
        } else if matches!(
            action,
            SemanticAction::SetNumericValue { .. }
                | SemanticAction::Increment { .. }
                | SemanticAction::Decrement { .. }
        ) {
            return false;
        }
        match action {
            SemanticAction::Click { .. }
                if engine
                    .node(e)
                    .is_some_and(|n| n.kind == Kind::CollectionItem) =>
            {
                if !self.activate_collection_item(engine, e, plico::Modifiers::empty(), false) {
                    return false;
                }
                self.focus_visible = true;
            }
            SemanticAction::Click { .. } => {
                if !engine
                    .node(e)
                    .is_some_and(|n| n.kind.capabilities().contains(Capabilities::ACTIVATE))
                {
                    return false;
                }
                if let Some(owner) = Self::sidebar_owner(engine, e)
                    && engine
                        .node(e)
                        .is_some_and(|node| node.style.selected.is_some())
                {
                    self.focused = Some(owner);
                    self.focus_visible = true;
                    self.reveal_target = Some(e);
                }
                engine.queue_click(e);
            }
            SemanticAction::Focus { .. } => {
                if self.is_select_option(engine, e) {
                    self.highlight_select(Some(e));
                    return true;
                }
                let sidebar = Self::sidebar_owner(engine, e);
                self.reveal_target = sidebar.map(|_| e);
                self.focused = sidebar.or(Some(e));
                self.focus_visible = true;
                self.reveal_focus = true;
            }
            SemanticAction::Blur { .. }
                if self.focused == Some(Self::sidebar_owner(engine, e).unwrap_or(e))
                    || self.drawn_menu_focused_panel(engine) == Some(e) =>
            {
                self.focused = None;
            }
            _ => {}
        }
        if old_focus != self.focused
            && let Some((buffer, _)) = old_focus.and_then(|e| engine.input(e))
        {
            buffer.edit(plico::InputEdit::ClearPreedit);
        }
        true
    }
}
