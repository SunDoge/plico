use super::*;

/// A scoped name for a retained node, created with [`UiContext::node_handle`].
///
/// Queries resolve this name in the current engine. They return an empty
/// result when no node matches, including before the first declaration.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct NodeHandle {
    pub(super) identity: Identity,
    pub(super) anchor: u64,
}

impl NodeHandle {
    /// The popup anchor installed by a builder's `handle` method.
    pub fn popover_anchor(self) -> crate::PopoverAnchor {
        crate::PopoverAnchor(self.anchor)
    }

    pub(super) fn belongs_to(self, cx: &UiContext<'_>) -> bool {
        self.identity.parent == cx.parent && self.identity.scope == cx.scope
    }
}

impl Engine {
    pub(super) fn observe_node_reference(&self, entity: Entity) {
        self.hovered_within(entity);
        self.presentation_bounds(entity);
    }
}

impl UiContext<'_> {
    /// Name a node in this parent and scope. Use a static label or a stable
    /// business key for list items. Bind the name with a builder's `handle` method.
    pub fn node_handle(&self, key: impl Into<Key>) -> NodeHandle {
        let key = key.into();
        NodeHandle {
            identity: Identity {
                parent: self.parent,
                scope: self.scope,
                key,
            },
            anchor: self.anchor_token(key),
        }
    }

    /// Whether the pointer is over the named node or any of its descendants.
    pub fn is_hovered(&self, handle: NodeHandle) -> bool {
        self.engine.hovered_identity(handle.identity)
    }

    /// Whether the named node owns the keyboard focus.
    pub fn is_node_focused(&self, handle: NodeHandle) -> bool {
        self.engine
            .focused()
            .is_some_and(|focused| self.engine.find_identity(handle.identity) == Some(focused))
    }

    /// The last presented border box in window coordinates as
    /// `[left, top, right, bottom]`.
    pub fn rect(&self, handle: NodeHandle) -> Option<[f32; 4]> {
        self.engine
            .find_identity(handle.identity)
            .and_then(|entity| self.engine.presentation_bounds(entity))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::widgets::{button, button_base, column, text};

    #[crate::component]
    fn build(cx: &mut UiContext) -> ([Entity; 2], NodeHandle, bool, Option<[f32; 4]>) {
        let handle = cx.node_handle("card");
        let card = column(cx)
            .handle(handle)
            .when_hovered(|card| card.background(Color::Accent))
            .children(|cx| cx.layout_entity())
            .inner;
        let action = button_base(cx, "Action")
            .when_hovered(|button| button.background(Color::ControlHover))
            .when_focused(|button| button.border(2., Color::Focus))
            .children(|cx| cx.layout_entity())
            .inner;
        let (hovered, rect) = column(cx)
            .children(|cx| (cx.is_hovered(handle), cx.rect(handle)))
            .inner;
        ([card, action], handle, hovered, rect)
    }

    #[test]
    fn uses_retained_interaction_and_geometry_before_building_children() {
        let mut engine = Engine::default();
        let mut before = None;
        engine
            .frame_declarations(|cx| before = Some(build(cx)))
            .unwrap();
        let ([card, action], handle, hovered, rect) = before.unwrap();
        assert!(!hovered);
        assert_eq!(rect, None);
        assert!(engine.update_hover_regions(|entity| entity == card));
        let bounds = [10., 20., 130., 100.];
        assert!(engine.set_presentation_bounds(card, Some(bounds)));
        engine.set_hovered(Some(action));
        engine.set_focused(Some(action));

        engine
            .frame_declarations(|cx| {
                assert_eq!(build(cx), ([card, action], handle, true, Some(bounds)));
            })
            .unwrap();
        assert_eq!(
            engine.node(card).unwrap().style.background,
            Some(Color::Accent)
        );
        let style = engine.node(action).unwrap().style;
        assert_eq!(style.background, Some(Color::ControlHover));
        assert_eq!(style.border_width, 2.);

        engine.frame_declarations(|_| {}).unwrap();
        engine
            .frame_declarations(|cx| {
                assert!(!cx.is_hovered(handle));
                assert!(!cx.is_node_focused(handle));
                assert_eq!(cx.rect(handle), None);
            })
            .unwrap();
    }

    #[test]
    fn style_snippets_share_mutable_setters_and_preserve_widget_defaults() {
        fn chrome(style: &mut Style) {
            style.radius(12.).padding(8);
            if style.background.is_some() {
                style.border(2., Color::Accent);
            }
            style.gap(6).font_size(15);
        }

        let mut engine = Engine::default();
        engine
            .frame_declarations(|cx| {
                let value = Style::new().apply(chrome);
                assert_eq!(value.radius, 12.);
                column(cx).replace_style(value).end();
                button(cx).text("Themed").style(chrome);
                button_base(cx, "Bare").style(chrome).children(|_| {});
                text(cx, "Text").style(chrome);
            })
            .unwrap();
        let tree = engine.snapshot();
        assert_eq!(tree.len(), 4);
        assert!(
            tree.iter()
                .all(|node| node.style.radius == 12. && node.style.font_size == 15)
        );
        assert!(tree[1].style.background.is_some());
        assert_eq!(tree[1].style.border_color, Color::Accent);
        assert_eq!(tree[2].style.background, None);
    }

    #[test]
    fn leaf_handles_publish_bounds_and_popup_anchors() {
        let mut engine = Engine::default();
        let mut handles = None;
        engine
            .frame_declarations(|cx| {
                let [plain, composite, caption] =
                    ["plain", "composite", "caption"].map(|name| cx.node_handle(name));
                button(cx).text("Plain").handle(plain);
                button_base(cx, "Composite")
                    .handle(composite)
                    .replace_style(Style::new().apply(|s| {
                        s.radius(8.);
                    }))
                    .children(|_| {});
                text(cx, "Caption").handle(caption);
                handles = Some([plain, composite, caption]);
            })
            .unwrap();
        let handles = handles.unwrap();
        let bounds = [5., 10., 90., 35.];
        for handle in handles {
            let entity = engine.find_identity(handle.identity).unwrap();
            assert_eq!(
                engine.declared_popup_anchor(handle.popover_anchor().0),
                Some(entity)
            );
            assert!(engine.set_presentation_bounds(entity, Some(bounds)));
        }
        engine
            .frame_declarations(|cx| {
                for handle in handles {
                    assert_eq!(cx.rect(handle), Some(bounds));
                }
            })
            .unwrap();
    }
}
