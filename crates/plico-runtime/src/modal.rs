//! Modal focus scopes and event isolation, shared by native and replayed views.
use super::*;
pub(super) fn contains(engine: &Engine, root: Entity, target: Entity) -> bool {
    std::iter::successors(Some(target), |entity| engine.parent(*entity))
        .any(|entity| entity == root)
}
pub(super) fn find_anchor(engine: &Engine, entity: Entity, token: u64) -> Option<Entity> {
    let node = engine.node(entity)?;
    if node.style.anchor_id == Some(token) {
        return Some(entity);
    }
    node.children
        .iter()
        .find_map(|&child| find_anchor(engine, child, token))
}
pub(super) fn highlighted_suggestion(engine: &Engine, panel: Entity) -> Option<Entity> {
    engine.node(panel)?.children.iter().copied().find(|&item| {
        engine.node(item).is_some_and(|n| {
            n.style.role == Some(plico::WidgetRole::Option) && n.style.selected == Some(true)
        })
    })
}

pub(super) enum MenuDismissal {
    OnOpener,
    Outside,
}

/// Resolve the scope once when visiting a sequence of tab stops.
pub(super) struct ModalInputScope<'a> {
    excluded: &'a [Entity],
    departing: Option<Entity>,
    restricted: bool,
    panel: Option<Entity>,
    select_owner: Option<Entity>,
    menu_panels: Vec<Entity>,
}

impl ModalInputScope<'_> {
    pub(super) fn contains(&self, engine: &Engine, entity: Entity) -> bool {
        let has_exclusions = !self.excluded.is_empty() || self.departing.is_some();
        let mut allowed = !self.restricted || self.select_owner == Some(entity);
        let mut anchor = None;
        for ancestor in std::iter::successors(Some(entity), |&child| engine.parent(child)) {
            if self.departing == Some(ancestor) || self.excluded.contains(&ancestor) {
                return false;
            }
            if !allowed {
                allowed = self.panel == Some(ancestor) || self.menu_panels.contains(&ancestor);
                if !allowed && anchor.is_none() && self.panel.is_some() {
                    anchor = engine.passive_popup_anchor(ancestor);
                }
            }
            if allowed && !has_exclusions {
                return true;
            }
        }
        allowed
            || self
                .panel
                .zip(anchor)
                .is_some_and(|(panel, anchor)| find_anchor(engine, panel, anchor).is_some())
    }
}

fn is_passive_popup_of(engine: &Engine, panel: Entity, entity: Entity) -> bool {
    std::iter::successors(Some(entity), |&child| engine.parent(child))
        .find_map(|entity| engine.passive_popup_anchor(entity))
        .is_some_and(|anchor| find_anchor(engine, panel, anchor).is_some())
}

impl Adapter {
    pub(super) fn select_owner(&self, engine: &Engine) -> Option<Entity> {
        let panel = self.select_panel?;
        let (root, owner) = *self.modal_stack.last()?;
        owner.filter(|_| Some(root) == engine.parent(panel) && self.departing_popup != Some(root))
    }

    pub(super) fn is_select_option(&self, engine: &Engine, entity: Entity) -> bool {
        self.select_owner(engine).is_some()
            && engine.parent(entity) == self.select_panel
            && engine.node(entity).is_some_and(|node| {
                node.style.role == Some(plico::WidgetRole::Option) && !node.style.disabled
            })
    }

    pub(super) fn highlight_select(&mut self, option: Option<Entity>) {
        if self.select_highlight != option {
            self.select_highlight = option;
            if option.is_some() {
                self.reveal_target = option;
            }
        }
    }

    fn sync_select_focus(&mut self, engine: &Engine) -> bool {
        let panel = self.modal_dialog(engine).filter(|&panel| {
            let Some(node) = engine.node(panel) else {
                return false;
            };
            node.style.role == Some(plico::WidgetRole::ListBox)
                && !node.children.iter().any(|&child| {
                    engine
                        .node(child)
                        .is_some_and(|child| child.kind == Kind::TextInput)
                })
                && self
                    .modal_stack
                    .last()
                    .and_then(|&(_, owner)| owner)
                    .and_then(|owner| engine.node(owner))
                    .is_some_and(|owner| owner.style.role == Some(plico::WidgetRole::ComboBox))
        });
        let fresh = panel != self.select_panel;
        self.select_panel = panel;
        if let (Some(panel), Some(owner)) = (panel, self.select_owner(engine)) {
            if fresh
                || self
                    .select_highlight
                    .is_none_or(|e| !self.is_select_option(engine, e))
            {
                let options = engine.node(panel).unwrap().children;
                let selected = options.iter().copied().find(|&e| {
                    engine.node(e).is_some_and(|node| {
                        node.style.role == Some(plico::WidgetRole::Option)
                            && node.style.selected == Some(true)
                    })
                });
                let active = selected.and_then(|e| {
                    if self.is_select_option(engine, e) {
                        Some(e)
                    } else {
                        options
                            .iter()
                            .copied()
                            .find(|&e| self.is_select_option(engine, e))
                    }
                });
                self.highlight_select(active);
            }
            self.focused = Some(owner);
            self.popup_open_last = None;
            return true;
        }
        self.select_highlight = None;
        false
    }

    pub(super) fn is_popup_panel(&self, engine: &Engine, entity: Entity) -> bool {
        engine
            .parent(entity)
            .and_then(|parent| engine.node(parent))
            .is_some_and(|node| node.kind == Kind::Overlay && node.style.popup_anchor.is_some())
    }
    pub(super) fn accessible_modal(&self, engine: &Engine) -> Option<Entity> {
        self.modal_stack.iter().rev().find_map(|(root, _)| {
            let node = engine.node(*root)?;
            if node.style.popup_anchor.is_some() {
                return None;
            }
            node.children
                .iter()
                .copied()
                .find(|e| engine.node(*e).is_some_and(|n| n.kind == Kind::Dialog))
        })
    }

    pub(super) fn modal_root(&self) -> Option<Entity> {
        self.modal_stack
            .iter()
            .rev()
            .find_map(|&(root, _)| (self.departing_popup != Some(root)).then_some(root))
    }
    pub(super) fn modal_dialog(&self, engine: &Engine) -> Option<Entity> {
        Self::overlay_panel(engine, self.modal_root()?)
    }

    pub(super) fn overlay_panel(engine: &Engine, root: Entity) -> Option<Entity> {
        engine
            .node(root)?
            .children
            .iter()
            .copied()
            .find(|e| engine.node(*e).is_some_and(|n| n.kind == Kind::Dialog))
    }

    pub(super) fn modal_input_scope(&self, engine: &Engine) -> Option<ModalInputScope<'_>> {
        let root = self.modal_root();
        if root.is_none() && self.inactive_overlays.is_empty() && self.departing_popup.is_none() {
            return None;
        }
        Some(ModalInputScope {
            excluded: &self.inactive_overlays,
            departing: self.departing_popup,
            restricted: root.is_some(),
            panel: root.and_then(|root| Self::overlay_panel(engine, root)),
            select_owner: self.select_owner(engine),
            menu_panels: self
                .drawn_menu_start(engine)
                .map_or_else(Vec::new, |start| {
                    self.modal_stack[start..]
                        .iter()
                        .filter_map(|&(root, _)| Self::overlay_panel(engine, root))
                        .collect()
                }),
        })
    }
    pub(super) fn modal_allows(&self, engine: &Engine, entity: Entity) -> bool {
        if self
            .inactive_overlays
            .iter()
            .copied()
            .chain(self.departing_popup)
            .any(|root| contains(engine, root, entity))
        {
            return false;
        }
        self.modal_root().is_none_or(|_| {
            self.select_owner(engine) == Some(entity)
                || self.drawn_menu_start(engine).is_some_and(|start| {
                    self.modal_stack[start..].iter().any(|&(root, _)| {
                        Self::overlay_panel(engine, root)
                            .is_some_and(|panel| contains(engine, panel, entity))
                    })
                })
                || self.modal_dialog(engine).is_some_and(|dialog| {
                    contains(engine, dialog, entity) || is_passive_popup_of(engine, dialog, entity)
                })
        })
    }
    fn restore_passive_popup_focus(&mut self, engine: &Engine, mut focus: Option<Entity>) {
        let original = focus;
        for &root in self.passive_popups.iter().rev() {
            if engine.node(root).is_some_and(|node| {
                node.style.modal_open
                    && node.style.layout.popup_pass_through
                    && !node.style.popup_preview
            }) {
                continue;
            }
            let Some(root_id) = self.backend_id(root) else {
                continue;
            };
            // A closed popup's children may already be absent from Engine.
            // Its retained layout still has their last parent chain.
            let inside =
                std::iter::successors(focus.and_then(|entity| self.backend_id(entity)), |&id| {
                    self.tree.parent(id)
                })
                .any(|id| id == root_id);
            if inside {
                focus = self.passive_popup_restore.get(&root).copied().flatten();
            }
        }
        if focus != original {
            self.focused = focus.filter(|&entity| {
                engine
                    .node(entity)
                    .is_some_and(|node| !node.style.disabled && !node.style.checkbox_read_only)
            });
            self.reveal_focus = self.focused.is_some();
        }
    }

    pub(super) fn sync_modal_focus(&mut self, engine: &Engine, previous_focus: Option<Entity>) {
        self.restore_passive_popup_focus(engine, previous_focus);
        let previous_inactive =
            (!self.selectable_nodes.is_empty()).then(|| self.inactive_overlays.clone());
        self.inactive_overlays.clear();
        self.passive_popups.clear();
        self.tips.open_tooltip_popups.clear();
        let roots: Vec<_> = engine
            .root_overlays()
            .iter()
            .copied()
            .filter(|&entity| {
                let Some(node) = engine
                    .node(entity)
                    .filter(|node| node.kind == Kind::Overlay)
                else {
                    return false;
                };
                if node.style.modal_open && !node.style.popup_preview {
                    if let Some(token) = node.style.popup_anchor {
                        self.tips.open_tooltip_popups.push((entity, token));
                    }
                    if node.style.layout.popup_pass_through {
                        self.passive_popups.push(entity);
                        self.passive_popup_restore
                            .entry(entity)
                            .or_insert(self.focused);
                        false
                    } else {
                        !node.style.popup_keeps_focus
                    }
                } else {
                    self.inactive_overlays.push(entity);
                    false
                }
            })
            .collect();
        self.passive_popup_restore
            .retain(|entity, _| self.passive_popups.contains(entity));
        let shared = self
            .modal_stack
            .iter()
            .zip(&roots)
            .take_while(|((old, _), new)| old == *new)
            .count();
        if let Some(previous_inactive) = previous_inactive {
            self.selection_paragraphs_dirty |= shared != roots.len()
                || shared != self.modal_stack.len()
                || previous_inactive != self.inactive_overlays
                || self.departing_popup.is_some();
        }
        while self.modal_stack.len() > shared {
            let (removed, restore) = self.modal_stack.pop().unwrap();
            if self.departing_popup != Some(removed) {
                let hover_in_parent = restore
                    .filter(|&opener| {
                        engine.node(opener).is_some_and(|n| {
                            n.style.layout.menu_on_press
                                && n.style.role.is_some_and(plico::WidgetRole::is_menu_item)
                        })
                    })
                    .and_then(|opener| {
                        let panel = Self::overlay_panel(engine, self.modal_stack.last()?.0)?;
                        self.focused
                            .filter(|&focus| focus != opener && contains(engine, panel, focus))
                    });
                self.focused = hover_in_parent.or(restore).filter(|e| {
                    engine
                        .node(*e)
                        .is_some_and(|n| !n.style.disabled && !n.style.checkbox_read_only)
                });
            } else {
                self.departing_popup = None;
            }
        }
        for root in roots.iter().skip(shared) {
            let context_menu = engine
                .node(*root)
                .is_some_and(|n| n.style.layout.drawn_context_panel);
            let restore = engine
                .node(*root)
                .and_then(|n| n.style.popup_anchor)
                .and_then(|token| find_anchor(engine, engine.root(), token))
                .filter(|&anchor| {
                    engine.node(anchor).is_some_and(|node| {
                        !node.style.pointer_keeps_focus
                            && (!context_menu || node.capabilities().contains(Capabilities::FOCUS))
                    })
                })
                .map(|anchor| engine.toolbar_overflow_proxy(anchor).unwrap_or(anchor))
                .or(self.focused);
            self.modal_stack.push((*root, restore));
            self.focused = None;
            self.pressed = None;
            self.hovered = None;
            self.scrollbar_drag = None;
        }
        // A frozen exit can still paint after its input scope has ended.
        // MyGO ui/scope.go (MIT), revisions 16efab09 and e2674dac.
        self.departing_popup = None;
        if self.sync_select_focus(engine) {
            return;
        }
        if let Some(dialog) = self.modal_dialog(engine)
            && self.focused.is_none_or(|e| !self.modal_allows(engine, e))
        {
            fn first(engine: &Engine, root: Entity, input_only: bool) -> Option<Entity> {
                let n = engine.node(root)?;
                if !n.style.disabled
                    && !n.style.checkbox_read_only
                    && (if input_only {
                        n.kind == Kind::TextInput
                    } else {
                        n.kind != Kind::Dialog && n.capabilities().contains(Capabilities::FOCUS)
                    })
                {
                    return Some(root);
                }
                n.children
                    .iter()
                    .find_map(|child| first(engine, *child, input_only))
            }
            fn selected(engine: &Engine, e: Entity) -> Option<Entity> {
                let n = engine.node(e)?;
                if n.style.role == Some(plico::WidgetRole::Option)
                    && n.style.selected == Some(true)
                    && !n.style.disabled
                {
                    return Some(e);
                }
                n.children.iter().find_map(|child| selected(engine, *child))
            }
            fn last_item(engine: &Engine, e: Entity) -> Option<Entity> {
                let n = engine.node(e)?;
                n.children
                    .iter()
                    .rev()
                    .find_map(|child| last_item(engine, *child))
                    .or_else(|| {
                        (!n.style.disabled
                            && n.style.role.is_some_and(plico::WidgetRole::is_menu_item))
                        .then_some(e)
                    })
            }
            let open_last = self
                .modal_stack
                .last()
                .and_then(|(_, restore)| *restore)
                .is_some_and(|restore| self.popup_open_last == Some(restore));
            self.popup_open_last = None;
            if self.drawn_menu_start(engine).is_some() {
                self.focused = if self.focus_visible {
                    Some(crate::drawn_menu::initial_focus(engine, dialog, open_last))
                } else {
                    Some(dialog)
                };
                self.reveal_focus = true;
                return;
            }
            self.focused = open_last
                .then(|| last_item(engine, dialog))
                .flatten()
                .or_else(|| selected(engine, dialog))
                .or_else(|| first(engine, dialog, true))
                .or_else(|| first(engine, dialog, false));
            self.reveal_focus = true;
        }
    }
    pub(super) fn suggestion_panels<'a>(
        &self,
        engine: &'a Engine,
    ) -> impl Iterator<Item = (Entity, Entity)> + 'a {
        engine.root_popup_candidates().iter().filter_map(|&root| {
            let overlay = engine.node(root)?;
            if !overlay.style.popup_keeps_focus || !overlay.style.modal_open {
                return None;
            }
            let panel = overlay
                .children
                .iter()
                .copied()
                .find(|&e| engine.node(e).is_some_and(|n| n.kind == Kind::Dialog))?;
            Some((root, panel))
        })
    }

    pub(super) fn active_suggestion(&self, engine: &Engine) -> Option<Entity> {
        let style = engine.node(self.focused?)?.style;
        let token = style.input_suggestion_anchor.or(style.anchor_id)?;
        self.suggestion_panels(engine).find_map(|(root, panel)| {
            (engine.node(root)?.style.popup_anchor == Some(token))
                .then(|| highlighted_suggestion(engine, panel))
                .flatten()
        })
    }

    fn select_key(&mut self, engine: &mut Engine, key: &plico::KeyEvent) -> bool {
        if key.phase != KeyPhase::Down
            || !(key.modifiers.is_empty() || key.modifiers == plico::Modifiers::SHIFT)
            || self
                .select_owner(engine)
                .is_none_or(|owner| Some(owner) != self.focused)
        {
            return false;
        }
        let Some(node) = self.select_panel.and_then(|panel| engine.node(panel)) else {
            return false;
        };
        let options = node.children;
        let active = self.select_highlight;
        let at = active.and_then(|active| options.iter().position(|&e| e == active));
        let name = key.key.as_str();
        let eligible = |&e: &Entity| self.is_select_option(engine, e);
        if name.chars().count() == 1 && !name.chars().any(|c| c.is_control() || c.is_whitespace()) {
            let items: Vec<_> = options.iter().copied().filter(eligible).collect();
            let at = items.iter().position(|&item| Some(item) == active);
            if let Some(container) = self.backend_id(node.entity)
                && let Some(next) =
                    self.type_select_in(engine, container, &items, at, name, engine.time().now)
            {
                self.highlight_select(Some(next));
            }
            return true;
        }
        if !key.modifiers.is_empty() {
            return false;
        }
        let next = match name {
            "ArrowDown" => options[at.map_or(0, |i| i + 1)..]
                .iter()
                .copied()
                .find(eligible),
            "ArrowUp" => options[..at.unwrap_or(1).min(options.len())]
                .iter()
                .rev()
                .copied()
                .find(eligible),
            "Home" => options.iter().copied().find(eligible),
            "End" => options.iter().rev().copied().find(eligible),
            "Enter" | " " | "Space" => {
                if let Some(active) = active.filter(eligible)
                    && !key.repeat
                {
                    engine.queue_click(active);
                }
                return true;
            }
            _ => None,
        };
        if let Some(next) = next {
            self.highlight_select(Some(next));
        }
        next.is_some() || matches!(name, "ArrowDown" | "ArrowUp" | "Home" | "End")
    }

    fn passive_popup_panel(&self, engine: &Engine, root: Entity) -> Option<Entity> {
        engine.node(root)?.children.iter().copied().find(|&entity| {
            engine
                .node(entity)
                .is_some_and(|node| node.kind == Kind::Dialog)
                && self.modal_allows(engine, entity)
        })
    }

    /// Return whether a nonmodal popup handled Escape or was dismissed by a
    /// pointer press. The caller still dispatches a pointer press normally.
    pub(super) fn dismiss_passive_popup(&self, engine: &mut Engine, event: &UiEvent) -> bool {
        let point = match event {
            UiEvent::Key(key)
                if key.phase == KeyPhase::Down
                    && !key.repeat
                    && key.key == "Escape"
                    && key.modifiers.is_empty() =>
            {
                None
            }
            UiEvent::Pointer(pointer)
                if pointer.phase == PointerPhase::Down
                    && pointer.button == Some(PointerButton::Primary) =>
            {
                Some(pointer.position)
            }
            _ => return false,
        };
        for &root in self.passive_popups.iter().rev() {
            let Some(popup) = engine.node(root) else {
                continue;
            };
            let Some(panel) = self.passive_popup_panel(engine, root) else {
                continue;
            };
            let style = popup.style;
            if let Some(point) = point {
                let anchor = style
                    .popup_anchor
                    .and_then(|token| find_anchor(engine, engine.root(), token));
                if [Some(panel), anchor].into_iter().flatten().any(|entity| {
                    self.backend_id(entity)
                        .is_some_and(|id| self.visual_contains(id, point.x, point.y))
                }) || !style.dismiss_on_backdrop
                {
                    return false;
                }
            } else if !style.dismiss_on_escape
                || self
                    .focused
                    .and_then(|e| engine.input(e))
                    .is_some_and(|(b, _)| b.is_composing())
            {
                return false;
            }
            engine.queue_click(root);
            return true;
        }
        false
    }

    fn point_in_modal_panels(
        &self,
        engine: &Engine,
        panel: Option<Entity>,
        drawn_menu: Option<usize>,
        point: plico_renderer::Point,
    ) -> bool {
        let inside = panel
            .and_then(|e| self.nodes.get(&e))
            .is_some_and(|node| self.visual_contains(node.id, point.x, point.y));
        inside
            || drawn_menu.is_some_and(|start| {
                self.modal_stack[start..].iter().any(|&(root, _)| {
                    Self::overlay_panel(engine, root)
                        .and_then(|panel| self.backend_id(panel))
                        .is_some_and(|id| self.visual_contains(id, point.x, point.y))
                })
            })
            || self.suggestion_panels(engine).any(|(_, panel)| {
                self.modal_allows(engine, panel)
                    && self
                        .backend_id(panel)
                        .is_some_and(|id| self.visual_contains(id, point.x, point.y))
            })
            || self.passive_popups.iter().any(|&root| {
                self.passive_popup_panel(engine, root)
                    .and_then(|panel| self.backend_id(panel))
                    .is_some_and(|id| self.visual_contains(id, point.x, point.y))
            })
    }

    /// Close a menu before dispatching an outside press to the control beneath it.
    /// The opener itself only toggles closed. Context-menu targets retain their
    /// normal primary action. See MyGO ui/popovermenu_test.go.
    pub(super) fn dismiss_menu_for_press(
        &mut self,
        engine: &mut Engine,
        event: &UiEvent,
    ) -> Option<MenuDismissal> {
        let UiEvent::Pointer(pointer) = event else {
            return None;
        };
        if pointer.phase != PointerPhase::Down || pointer.button != Some(PointerButton::Primary) {
            return None;
        }
        let panel = self.modal_dialog(engine)?;
        if engine.node(panel)?.style.role != Some(plico::WidgetRole::Menu) {
            return None;
        }
        let drawn_menu = self.drawn_menu_start(engine);
        let start = drawn_menu.unwrap_or(self.modal_stack.len() - 1);
        let (root, restore) = self.modal_stack[start];
        let style = engine.node(root)?.style;
        if !style.modal_open
            || !style.dismiss_on_backdrop
            || self.point_in_modal_panels(engine, Some(panel), drawn_menu, pointer.position)
        {
            return None;
        }
        engine.queue_click(root);
        self.inactive_overlays
            .extend(self.modal_stack.drain(start..).map(|(root, _)| root));
        self.selection_paragraphs_dirty |= !self.selectable_nodes.is_empty();
        self.pressed = None;
        self.hovered = None;
        self.backdrop_pressed = None;
        self.focused = restore;
        let opener = style
            .popup_anchor
            .and_then(|token| find_anchor(engine, engine.root(), token));
        let hit_opener = !style.layout.drawn_context_panel
            && opener.is_some_and(|opener| {
                self.hit(engine, pointer.position.x, pointer.position.y)
                    .is_some_and(|hit| contains(engine, opener, hit))
            });
        Some(if hit_opener {
            MenuDismissal::OnOpener
        } else {
            MenuDismissal::Outside
        })
    }

    pub(super) fn modal_event(
        &mut self,
        engine: &mut Engine,
        event: &UiEvent,
    ) -> Option<EventResponse> {
        let root = self.modal_root()?;
        let style = engine.node(root)?.style;
        let consume = || EventResponse {
            handled: true,
            request_redraw: true,
            consume_key_text: true,
            ..EventResponse::IGNORED
        };
        if let UiEvent::Key(key) = event {
            if self.select_key(engine, key) {
                return Some(consume());
            }
            let panel = self.modal_dialog(engine);
            let role = panel.and_then(|e| engine.node(e)?.style.role);
            if key.phase == KeyPhase::Down
                && role == Some(plico::WidgetRole::Menu)
                && self.focused.and_then(|e| engine.input(e)).is_none()
                && let Some(panel) = panel
                && self.menu_type_select(engine, panel, key)
            {
                return Some(consume());
            }
            if let Some(start) = self.menu_navigation_start(engine)
                && key.phase == KeyPhase::Down
                && (key.modifiers.is_empty()
                    || key.key == "Tab" && key.modifiers == plico::Modifiers::SHIFT)
            {
                let rtl = style.layout.direction == plico::Direction::Rtl
                    || panel
                        .and_then(|e| engine.node(e))
                        .is_some_and(|n| n.style.layout.direction == plico::Direction::Rtl);
                let (into, out) = if rtl {
                    ("ArrowLeft", "ArrowRight")
                } else {
                    ("ArrowRight", "ArrowLeft")
                };
                if let Some(panel) = panel
                    && self.focused.and_then(|e| engine.input(e)).is_none()
                    && self.drawn_menu_navigate(engine, panel, key.key.as_str(), into, out)
                {
                    return Some(consume());
                }
                if self.modal_stack.len() > start + 1 && key.key == out {
                    engine.queue_click(root);
                    return Some(consume());
                }
                if key.key == into
                    && let Some(item) = self.focused
                    && engine.node(item).is_some_and(|n| {
                        n.style.layout.menu_on_press
                            && n.style.expanded == Some(false)
                            && !n.style.disabled
                    })
                {
                    self.focus_visible = true;
                    engine.queue_click(item);
                    return Some(consume());
                }
                if key.key == "Tab" {
                    let (menu, restore) = self.modal_stack[start];
                    engine.queue_click(menu);
                    self.inactive_overlays
                        .extend(self.modal_stack.drain(start..).map(|(root, _)| root));
                    self.selection_paragraphs_dirty |= !self.selectable_nodes.is_empty();
                    self.focused = restore;
                    self.reveal_focus = true;
                    return None;
                }
            }
            let input = self.focused.and_then(|e| engine.input(e));
            let leave_filter = role == Some(plico::WidgetRole::ListBox)
                && key.modifiers.is_empty()
                && matches!(key.key.as_str(), "ArrowDown" | "ArrowUp")
                && input
                    .is_some_and(|(buffer, _)| !buffer.is_composing() && !buffer.is_multiline())
                && self
                    .focused
                    .and_then(|e| engine.node(e))
                    .is_some_and(|n| n.style.input_navigation && !n.style.input_read_only);
            if matches!(
                role,
                Some(plico::WidgetRole::ListBox | plico::WidgetRole::Menu)
            ) && key.phase == KeyPhase::Down
                && (input.is_none() || leave_filter)
                && self.select_owner(engine).is_none()
            {
                let eligible = |e: &Entity| {
                    engine.node(*e).is_some_and(|n| {
                        matches!(
                            n.style.role,
                            Some(
                                plico::WidgetRole::Option
                                    | plico::WidgetRole::MenuItem
                                    | plico::WidgetRole::MenuItemCheckBox
                                    | plico::WidgetRole::MenuItemRadio
                            )
                        )
                    }) && self.modal_allows(engine, *e)
                        && panel.is_some_and(|panel| contains(engine, panel, *e))
                };
                let order = &self.tab_order;
                // Start just beyond the focused item, wrapping at either edge.
                let split = || {
                    self.focused
                        .filter(eligible)
                        .and_then(|focus| order.iter().position(|&e| e == focus))
                };
                let forward = || {
                    let (before, after) = order.split_at(split().map_or(0, |i| i + 1));
                    after.iter().chain(before).copied().filter(eligible)
                };
                let name = key.key.as_str();
                let next = match name {
                    "ArrowDown" => forward().next(),
                    "ArrowUp" => {
                        let (before, after) = order.split_at(split().unwrap_or(0));
                        after.iter().chain(before).rev().copied().find(eligible)
                    }
                    "Home" => order.iter().copied().find(eligible),
                    "End" => order.iter().rev().copied().find(eligible),
                    value
                        if value.chars().count() == 1
                            && value != " "
                            && key.modifiers.is_empty() =>
                    {
                        let prefix = value.to_lowercase();
                        forward().find(|&id| {
                            engine
                                .accessible_name(id)
                                .is_some_and(|name| name.to_lowercase().starts_with(&prefix))
                        })
                    }
                    _ => None,
                };
                if let Some(next) = next {
                    self.focused = Some(next);
                    self.focus_visible = true;
                    self.reveal_focus = true;
                    return Some(EventResponse {
                        text_input: leave_filter.then_some(false),
                        ..consume()
                    });
                }
                if matches!(
                    name,
                    "ArrowDown" | "ArrowUp" | "Home" | "End" | "Enter" | " " | "Space"
                ) && !order.iter().any(eligible)
                {
                    return Some(consume());
                }
            }
            if key.key == "Escape" && key.phase == KeyPhase::Down {
                if key.modifiers.is_empty()
                    && !key.repeat
                    && self
                        .focused
                        .and_then(|entity| {
                            Some((engine.node(entity)?.style, engine.input(entity)?.0))
                        })
                        .is_some_and(|(style, buffer)| {
                            !style.input_read_only
                                && (style.input_find_navigation
                                    || (style.input_clear_on_escape && !buffer.is_empty()))
                        })
                {
                    return None;
                }
                if self
                    .focused
                    .and_then(|e| engine.node(e))
                    .is_some_and(|node| {
                        node.kind == Kind::TextInput
                            && (node.style.anchor_id.is_some()
                                || node.style.input_suggestion_anchor.is_some())
                            && (node.style.expanded == Some(true)
                                || node.style.input_cancel_on_escape)
                    })
                {
                    return None;
                }
                if self
                    .focused
                    .and_then(|e| engine.input(e))
                    .is_some_and(|(buffer, _)| buffer.is_composing())
                {
                    return None;
                }
                if style.modal_open && style.dismiss_on_escape && !key.repeat {
                    engine.queue_click(root);
                }
                return Some(consume());
            }
            if key.key == "Tab" && key.phase == KeyPhase::Down && style.popup_anchor.is_some() {
                let panel = self.modal_dialog(engine);
                let plain = panel
                    .and_then(|panel| engine.node(panel))
                    .is_some_and(|node| {
                        !matches!(
                            node.style.role,
                            Some(plico::WidgetRole::Menu | plico::WidgetRole::ListBox)
                        )
                    });
                if plain
                    && let Some(panel) = panel
                    && let Some(at) = self
                        .tab_order
                        .iter()
                        .position(|&candidate| Some(candidate) == self.focused)
                {
                    let remaining = if key.modifiers.shift() {
                        &self.tab_order[..at]
                    } else {
                        &self.tab_order[at + 1..]
                    };
                    if remaining
                        .iter()
                        .any(|&candidate| contains(engine, panel, candidate))
                    {
                        // Let ordinary Tab traversal move between the panel's controls.
                        return None;
                    }
                }
                engine.queue_click(root);
                self.departing_popup = Some(root);
                self.selection_paragraphs_dirty |= !self.selectable_nodes.is_empty();
                // Restore the trigger before ordinary traversal. The closing popup
                // remains mounted for animation but must not trap focus.
                self.focused = self.modal_stack.last().and_then(|(_, restore)| *restore);
                self.reveal_focus = true;
                return None;
            }
            if !style.modal_open {
                return Some(consume());
            }
            if key.key == "Tab" {
                let scope = self.modal_input_scope(engine);
                if !self.tab_order.iter().any(|&entity| {
                    scope
                        .as_ref()
                        .is_none_or(|scope| scope.contains(engine, entity))
                }) {
                    return Some(consume());
                }
            }
        }
        let point = match event {
            UiEvent::Pointer(pointer) => Some(pointer.position),
            UiEvent::Wheel(wheel) => Some(wheel.position),
            _ => None,
        };
        if let Some(point) = point {
            let panel = self.modal_dialog(engine);
            let inside =
                self.point_in_modal_panels(engine, panel, self.drawn_menu_start(engine), point);
            if let UiEvent::Pointer(pointer) = event {
                if matches!(pointer.phase, PointerPhase::Cancel | PointerPhase::Leave) {
                    self.backdrop_pressed = None;
                }
                if pointer.phase == PointerPhase::Down
                    && pointer.button == Some(PointerButton::Primary)
                {
                    self.backdrop_pressed = (!inside).then_some(root);
                }
                if pointer.phase == PointerPhase::Up
                    && pointer.button == Some(PointerButton::Primary)
                {
                    let backdrop = self.backdrop_pressed.take() == Some(root);
                    if backdrop && !inside && style.modal_open && style.dismiss_on_backdrop {
                        engine.queue_click(root);
                    }
                }
            }
            // A drag captured inside the modal can move outside its previous frame's
            // bounds before the panel has followed the pointer (e.g. a bottom sheet).
            let captured_drag = matches!(event, UiEvent::Pointer(pointer) if matches!(
                pointer.phase, PointerPhase::Move | PointerPhase::Up | PointerPhase::Cancel
            )) && self.pressed.is_some_and(|owner| {
                self.modal_allows(engine, owner)
                    && engine
                        .node(owner)
                        .is_some_and(|node| node.style.tracks_pointer_drag)
            });
            if !style.modal_open || !inside && !captured_drag {
                self.hovered = None;
                self.pressed = None;
                return Some(consume());
            }
        }
        None
    }
}
