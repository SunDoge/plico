//! Minimal `Ui` declaration cursor.
//!
//! Deliberately does NOT carry widget constructor methods (no `ui.text`, no `ui.button`,
//! no 14 hardcoded widget fields). All built-in and custom widgets are standalone owned
//! builders that submit via `.show(ui)` / `.show(ui, |ui| { ... })`.

use std::any::TypeId;
use std::hash::Hash;
use std::panic::Location;

use crate::{
    key::{Key, NodeId},
    style::{FrameTime, Theme},
    tree::{PassThroughWidget, TreeInner},
    widget::{Widget, WidgetSpec},
};

/// Minimal immediate tree-building cursor.
pub struct Ui<'t> {
    pub(crate) tree: &'t mut TreeInner,
    theme: &'t Theme,
    time: FrameTime,
    parent: NodeId,
    cursor: usize,
    new_children: Vec<(Key, NodeId)>,
    fast_path: bool,
}

impl<'t> Ui<'t> {
    pub(crate) fn new(
        tree: &'t mut TreeInner,
        theme: &'t Theme,
        time: FrameTime,
        parent: NodeId,
        mut scratch: Vec<(Key, NodeId)>,
    ) -> Self {
        scratch.clear();
        Self {
            tree,
            theme,
            time,
            parent,
            cursor: 0,
            new_children: scratch,
            fast_path: true,
        }
    }

    /// Active theme snapshot.
    #[inline]
    pub fn theme(&self) -> &Theme {
        self.theme
    }

    /// Injected deterministic frame clock.
    #[inline]
    pub fn time(&self) -> FrameTime {
        self.time
    }

    /// Read a typed environment value provided by an enclosing [`Ui::provide`].
    #[inline]
    pub fn env<T: 'static>(&self) -> Option<&T> {
        self.tree.env.get::<T>()
    }

    /// Provide a typed environment value `T` for the duration of `body`.
    pub fn provide<T: 'static, R>(&mut self, value: T, body: impl FnOnce(&mut Ui<'_>) -> R) -> R {
        self.tree.env.push(value);
        let result = body(self);
        self.tree.env.pop::<T>();
        result
    }

    /// Create an isolated identity scope at the caller's source location.
    #[track_caller]
    pub fn scope<R>(&mut self, body: impl FnOnce(&mut Ui<'_>) -> R) -> R {
        let key = Key::caller(Location::caller());
        let id = self.reconcile_passthrough(key, PassThroughWidget::scope);
        self.with_parent(id, body)
    }

    /// Create an explicitly keyed identity scope for dynamic lists.
    pub fn keyed<R>(&mut self, key: impl Hash, body: impl FnOnce(&mut Ui<'_>) -> R) -> R {
        let key = Key::of(key);
        let id = self.reconcile_passthrough(key, PassThroughWidget::scope);
        self.with_parent(id, body)
    }

    /// True O(1) hierarchical memoization: when `dep` equals the previous frame's
    /// dependency, neither `body` nor any retained descendant is visited.
    #[track_caller]
    pub fn memo<D: PartialEq + 'static>(&mut self, dep: D, body: impl FnOnce(&mut Ui<'_>)) {
        let key = Key::caller(Location::caller());
        let id = self.next_child(key, TypeId::of::<PassThroughWidget>(), || {
            Box::new(PassThroughWidget::scope())
        });
        let hit = self
            .tree
            .pod(id)
            .widget
            .as_deref()
            .and_then(|w| w.as_any().downcast_ref::<PassThroughWidget>())
            .is_some_and(|m| {
                m.dep_type == Some(TypeId::of::<D>())
                    && m.dep.as_deref().and_then(|d| d.downcast_ref::<D>()) == Some(&dep)
            });
        if hit {
            return;
        }
        if let Some(w) = self.tree.pod_mut(id).widget.as_deref_mut()
            && let Some(m) = w.as_any_mut().downcast_mut::<PassThroughWidget>()
        {
            m.dep_type = Some(TypeId::of::<D>());
            m.dep = Some(Box::new(dep));
        }
        self.with_parent(id, body);
    }

    /// Component-local state retained on the node and automatically freed on unmount.
    /// Zero `Rc<RefCell>`: borrows `&mut L` directly alongside `&mut Ui`.
    #[track_caller]
    pub fn local<L: 'static, R>(
        &mut self,
        init: impl FnOnce() -> L,
        body: impl FnOnce(&mut L, &mut Ui<'_>) -> R,
    ) -> R {
        let mut init = Some(init);
        let key = Key::caller(Location::caller());
        let id = self.next_child(key, TypeId::of::<PassThroughWidget>(), || {
            Box::new(PassThroughWidget::local((init.take().unwrap())()))
        });
        let mut slot = {
            let w = self
                .tree
                .pod_mut(id)
                .widget
                .as_deref_mut()
                .expect("local slot widget")
                .as_any_mut()
                .downcast_mut::<PassThroughWidget>()
                .expect("PassThroughWidget");
            if w.local_type != Some(TypeId::of::<L>()) {
                w.local_type = Some(TypeId::of::<L>());
                w.local = Some(Box::new((init.take().unwrap())()));
            }
            w.local.take().expect("re-entrant local state access")
        };
        let result = {
            let value = slot.downcast_mut::<L>().expect("local state type matches");
            self.with_parent(id, |ui| body(value, ui))
        };
        if let Some(w) = self.tree.pod_mut(id).widget.as_deref_mut()
            && let Some(m) = w.as_any_mut().downcast_mut::<PassThroughWidget>()
        {
            m.local = Some(slot);
        }
        result
    }

    /// Mount or update an open leaf [`WidgetSpec`] at the caller's site (or explicit key).
    #[track_caller]
    pub fn widget<S: WidgetSpec>(&mut self, spec: S) -> (NodeId, S::Response) {
        let caller = Location::caller();
        let key = spec.explicit_key().unwrap_or_else(|| Key::caller(caller));
        self.reconcile_spec(key, spec)
    }

    /// Mount or update an open container [`WidgetSpec`] and declare its children.
    #[track_caller]
    pub fn container<S: WidgetSpec, R>(
        &mut self,
        spec: S,
        children: impl FnOnce(&mut Ui<'_>) -> R,
    ) -> (NodeId, S::Response, R) {
        let caller = Location::caller();
        let key = spec.explicit_key().unwrap_or_else(|| Key::caller(caller));
        let (id, response) = self.reconcile_spec(key, spec);
        let inner = self.with_parent(id, children);
        (id, response, inner)
    }

    /// Query whether a retained widget currently owns hover/focus.
    #[inline]
    pub fn is_hovered(&self, id: NodeId) -> bool {
        self.tree.hovered == Some(id)
    }

    #[inline]
    pub fn is_focused(&self, id: NodeId) -> bool {
        self.tree.focused == Some(id)
    }

    /// Reusable formatting buffer for zero-allocation `fmt!` text.
    #[inline]
    pub(crate) fn format_into(&mut self, args: std::fmt::Arguments<'_>) -> &str {
        use std::fmt::Write;
        self.tree.format_buf.clear();
        let _ = self.tree.format_buf.write_fmt(args);
        self.tree.format_buf.as_str()
    }

    #[inline]
    fn reconcile_passthrough(
        &mut self,
        key: Key,
        make: impl FnOnce() -> PassThroughWidget,
    ) -> NodeId {
        self.next_child(key, TypeId::of::<PassThroughWidget>(), || Box::new(make()))
    }

    #[inline]
    fn reconcile_spec<S: WidgetSpec>(&mut self, key: Key, spec: S) -> (NodeId, S::Response) {
        self.tree.visited += 1;
        let target_type = TypeId::of::<S::Widget>();
        let idx = self.cursor;
        self.cursor += 1;

        // Fast path: exact key & widget type match at cursor index (O(1), 0 allocs!)
        let fast_hit = if self.fast_path {
            let parent = self.tree.pod(self.parent);
            match parent.children.get(idx) {
                Some(&(existing_key, existing_id))
                    if existing_key == key
                        && self.tree.pod(existing_id).widget_type == target_type =>
                {
                    Some(existing_id)
                }
                _ => None,
            }
        } else {
            None
        };

        if let Some(id) = fast_hit {
            let pod = self.tree.pod_mut(id);
            let widget = pod
                .widget
                .as_deref_mut()
                .expect("valid widget")
                .as_any_mut()
                .downcast_mut::<S::Widget>()
                .expect("widget type matches");
            let (dirty, response) = spec.update(widget);
            pod.dirty.insert(dirty);
            return (id, response);
        }

        // Slow path: materialize matched prefix once, search remaining old children
        if self.fast_path {
            self.fast_path = false;
            self.new_children.clear();
            let parent = self.tree.pod_mut(self.parent);
            self.new_children.extend_from_slice(&parent.children[..idx]);
            parent.children.drain(..idx);
        }

        let reused = {
            let parent = self.tree.pod_mut(self.parent);
            parent
                .children
                .iter()
                .position(|(k, _)| *k == key)
                .map(|pos| parent.children.swap_remove(pos).1)
        };

        if let Some(id) = reused {
            if self.tree.pod(id).widget_type == target_type {
                let pod = self.tree.pod_mut(id);
                let widget = pod
                    .widget
                    .as_deref_mut()
                    .expect("valid widget")
                    .as_any_mut()
                    .downcast_mut::<S::Widget>()
                    .expect("widget type matches");
                let (dirty, response) = spec.update(widget);
                pod.dirty.insert(dirty);
                self.new_children.push((key, id));
                return (id, response);
            }
            self.tree.remove_subtree(id);
        }

        let (widget, response) = spec.mount();
        let id = self.tree.alloc_pod(target_type, Box::new(widget));
        self.new_children.push((key, id));
        (id, response)
    }

    #[inline]
    fn next_child(
        &mut self,
        key: Key,
        target_type: TypeId,
        make: impl FnOnce() -> Box<dyn Widget>,
    ) -> NodeId {
        self.tree.visited += 1;
        let idx = self.cursor;
        self.cursor += 1;

        if self.fast_path {
            let parent = self.tree.pod(self.parent);
            if let Some(&(existing_key, existing_id)) = parent.children.get(idx)
                && existing_key == key
                && self.tree.pod(existing_id).widget_type == target_type
            {
                return existing_id;
            }
            self.fast_path = false;
            self.new_children.clear();
            let parent = self.tree.pod_mut(self.parent);
            self.new_children.extend_from_slice(&parent.children[..idx]);
            parent.children.drain(..idx);
        }

        let reused = {
            let parent = self.tree.pod_mut(self.parent);
            parent
                .children
                .iter()
                .position(|(k, _)| *k == key)
                .map(|pos| parent.children.swap_remove(pos).1)
        };

        if let Some(id) = reused {
            if self.tree.pod(id).widget_type == target_type {
                self.new_children.push((key, id));
                return id;
            }
            self.tree.remove_subtree(id);
        }

        let id = self.tree.alloc_pod(target_type, make());
        self.new_children.push((key, id));
        id
    }

    #[inline]
    fn with_parent<R>(&mut self, child_id: NodeId, body: impl FnOnce(&mut Ui<'_>) -> R) -> R {
        let scratch = self.tree.child_scratch.pop().unwrap_or_default();
        let mut child_ui = Ui::new(self.tree, self.theme, self.time, child_id, scratch);
        let result = body(&mut child_ui);
        child_ui.finish_parent();
        result
    }

    #[inline]
    pub(crate) fn finish_parent(&mut self) {
        if self.fast_path {
            let parent = self.tree.pod_mut(self.parent);
            if parent.children.len() > self.cursor {
                let tail: Vec<_> = parent.children.drain(self.cursor..).collect();
                for (_, id) in tail {
                    self.tree.remove_subtree(id);
                }
            }
        } else {
            let old_tail = {
                let parent = self.tree.pod_mut(self.parent);
                let tail = std::mem::take(&mut parent.children);
                std::mem::swap(&mut parent.children, &mut self.new_children);
                tail
            };
            for (_, id) in old_tail {
                self.tree.remove_subtree(id);
            }
        }
        let buf = std::mem::take(&mut self.new_children);
        self.tree.child_scratch.push(buf);
    }
}
