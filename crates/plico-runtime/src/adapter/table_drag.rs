//! Pointer capture for table column gestures.
use super::*;
use plico::{CollectionEvent, TableColumnControl, TableColumnInput};
use plico_renderer::{Point, PointerEvent, PointerId, PointerType};

pub(super) struct ResizeClick {
    owner: Entity,
    column: u64,
    pointer: PointerId,
    point: Point,
    time: Duration,
}

#[derive(Clone, Copy)]
pub(super) struct TableDrag {
    owner: Entity,
    column: u64,
    control: TableColumnControl,
    pointer: PointerId,
    origin: f64,
    moved: bool,
}

impl TableDrag {
    fn send(self, engine: &mut Engine, input: TableColumnInput) {
        engine.queue_collection_event(
            self.owner,
            CollectionEvent::TableColumn {
                column: self.column,
                input,
            },
        );
    }
}

impl Adapter {
    pub(super) fn table_header_secondary_up(
        &mut self,
        engine: &mut Engine,
        hit: Option<Entity>,
    ) -> bool {
        let target = |entity| {
            let mut column = None;
            for id in std::iter::successors(Some(entity), |&id| engine.parent(id)) {
                let node = engine.node(id)?;
                if node.style.table_header_menu {
                    let owner = Self::collection_owner(engine, id)?;
                    return self.modal_allows(engine, owner).then_some((owner, column));
                }
                if node.kind == Kind::Collection {
                    break;
                }
                if let Some((id, _)) = node.style.table_column_control {
                    column = Some(id);
                }
            }
            None
        };
        let Some(pressed) = self.secondary_pressed.and_then(target) else {
            return false;
        };
        let released = hit.and_then(target);
        self.secondary_pressed = None;
        if released == Some(pressed) {
            let (owner, column) = pressed;
            engine.queue_collection_event(owner, CollectionEvent::TableHeaderMenu { column });
        }
        true
    }

    pub(crate) fn has_table_pointer_capture(&self) -> bool {
        self.table_drag.is_some() || self.table_cell_capture.is_some()
    }

    pub(super) fn arm_table_drag(&mut self, engine: &Engine, hit: Option<Entity>, p: PointerEvent) {
        if p.properties.pointer_type == PointerType::Touch {
            return;
        }
        let Some((owner, column, control)) = hit.and_then(|id| {
            let (column, control) = engine.node(id)?.style.table_column_control?;
            Some((Self::collection_owner(engine, id)?, column, control))
        }) else {
            self.table_resize_click = None;
            return;
        };
        if control != TableColumnControl::Resize {
            self.table_resize_click = None;
        }
        let Some(point) = self
            .backend_id(owner)
            .and_then(|id| self.layout_point(id, p.position.x, p.position.y))
        else {
            return;
        };
        self.table_drag = Some(TableDrag {
            owner,
            column,
            control,
            pointer: p.properties.id,
            origin: point.x,
            moved: false,
        });
    }

    pub(super) fn table_drag_event(&mut self, engine: &mut Engine, event: &UiEvent) -> bool {
        let Some(mut drag) = self.table_drag else {
            return false;
        };
        let cancel = !self.modal_allows(engine, drag.owner)
            || engine
                .node(drag.owner)
                .is_none_or(|node| node.style.disabled)
            || matches!(event, UiEvent::Focus(false))
            || matches!(event, UiEvent::Key(key) if key.phase == KeyPhase::Down && key.key == "Escape");
        if cancel {
            self.table_drag = None;
            self.table_resize_click = None;
            self.pressed = None;
            drag.send(engine, TableColumnInput::Cancel);
            return matches!(event, UiEvent::Key(_));
        }
        let UiEvent::Pointer(p) = event else {
            return false;
        };
        if p.properties.id != drag.pointer {
            return false;
        }
        if matches!(p.phase, PointerPhase::Cancel | PointerPhase::Leave)
            || (matches!(p.phase, PointerPhase::Enter | PointerPhase::Move) && p.buttons == 0)
        {
            self.table_drag = None;
            self.table_resize_click = None;
            self.pressed = None;
            drag.send(engine, TableColumnInput::Cancel);
            return true;
        }
        let released = p.phase == PointerPhase::Up && p.button == Some(PointerButton::Primary);
        if p.phase != PointerPhase::Move && !released {
            return false;
        }
        self.pointer_position = Some((p.position.x, p.position.y));
        let Some(point) = self
            .backend_id(drag.owner)
            .and_then(|id| self.layout_point(id, p.position.x, p.position.y))
        else {
            return false;
        };
        let delta = (point.x - drag.origin) as f32;
        let movable = matches!(
            drag.control,
            TableColumnControl::Resize | TableColumnControl::Header { movable: true, .. }
        );
        let resize = drag.control == TableColumnControl::Resize;
        drag.moved |= movable && delta.abs() >= if resize { 1. } else { 4. };
        if released {
            let same = self
                .pressed
                .is_some_and(|id| self.hit(engine, p.position.x, p.position.y) == Some(id));
            self.table_drag = None;
            self.pressed = None;
            self.hovered = self.hit(engine, p.position.x, p.position.y);
            if !drag.moved && same {
                match drag.control {
                    TableColumnControl::Header {
                        select_all: true, ..
                    } => drag.send(engine, TableColumnInput::SelectAll),
                    TableColumnControl::Header { sortable: true, .. } => {
                        drag.send(engine, TableColumnInput::Sort(p.modifiers))
                    }
                    _ => {}
                }
            }
            if resize && same && !drag.moved {
                let time = engine.time().now;
                let double = self.table_resize_click.take().is_some_and(|prior| {
                    prior.owner == drag.owner
                        && prior.column == drag.column
                        && prior.pointer == drag.pointer
                        && self.multi_click_settings().accepts(
                            prior.point,
                            p.position,
                            time.saturating_sub(prior.time),
                        )
                });
                if double {
                    self.table_fit = Some((drag.owner, drag.column));
                } else {
                    self.table_resize_click = Some(ResizeClick {
                        owner: drag.owner,
                        column: drag.column,
                        pointer: drag.pointer,
                        point: p.position,
                        time,
                    });
                }
            } else {
                self.table_resize_click = None;
            }
        } else {
            self.table_drag = Some(drag);
        }
        if drag.moved {
            drag.send(
                engine,
                TableColumnInput::Drag {
                    resize,
                    delta,
                    finished: released,
                },
            );
        }
        true
    }

    pub(crate) fn measure_table_fit(
        &mut self,
        engine: &mut Engine,
        text: &mut TextContext,
    ) -> bool {
        let Some((owner, column)) = self.table_fit.take() else {
            return false;
        };
        let mut width = 0.0_f32;
        let mut scratch = TaffyTree::new();
        for placed in &self.placed {
            let Some(&entity) = self.reverse.get(&placed.node_id) else {
                continue;
            };
            let Some(item) = engine.node(entity) else {
                continue;
            };
            let measure = item.style.table_size_probe == Some(column)
                || matches!(item.style.table_column_control, Some((id, TableColumnControl::Header { .. })) if id == column);
            if !measure
                || Self::collection_owner(engine, entity) != Some(owner)
                || self.visual_bounds(placed.node_id).is_none()
            {
                continue;
            }
            scratch.clear();
            let Some(root) = copy_measurement_tree(&self.tree, &mut scratch, placed.node_id) else {
                continue;
            };
            let mut style = scratch
                .style(root)
                .expect("copied measurement node")
                .clone();
            style.size.width = taffy::Dimension::max_content();
            style.min_size.width = auto();
            style.max_size.width = auto();
            scratch
                .set_style(root, style)
                .expect("copied measurement node");
            compute_layout_with_widgets(&mut scratch, root, [1., 1.], text, 1., |_, _| None);
            width = width.max(
                scratch
                    .layout(root)
                    .expect("measured column cell")
                    .size
                    .width,
            );
        }
        if width > 0. {
            engine.queue_collection_event(
                owner,
                CollectionEvent::TableColumn {
                    column,
                    input: TableColumnInput::Fit(width),
                },
            );
            return true;
        }
        false
    }
}

fn copy_measurement_tree(
    source: &TaffyTree<Paint>,
    scratch: &mut TaffyTree<Paint>,
    id: NodeId,
) -> Option<NodeId> {
    let style = source.style(id).ok()?.clone();
    let children = source.children(id).ok()?;
    if children.is_empty()
        && let Some(paint) = source.get_node_context(id)
    {
        return scratch.new_leaf_with_context(style, paint.clone()).ok();
    }
    let children: Vec<_> = children
        .into_iter()
        .map(|child| copy_measurement_tree(source, scratch, child))
        .collect::<Option<_>>()?;
    scratch.new_with_children(style, &children).ok()
}
