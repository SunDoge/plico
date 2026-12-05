use super::*;

pub(super) struct Drag {
    pub(super) paragraph: Entity,
    pub(super) pointer: PointerId,
    pub(super) position: Point,
    pub(super) last_tick: Duration,
}

impl Adapter {
    fn text_selection_scroll(&self, engine: &Engine) -> Option<(NodeId, f32, f32, f32)> {
        let drag = self
            .selection
            .edge_drag
            .as_ref()
            .filter(|_| self.selection.dragging)?;
        let paragraph = self.selection.paragraph(drag.paragraph)?;
        if !self.modal_allows(engine, paragraph.entity) {
            return None;
        }
        let port = self
            .placed_ancestors(paragraph.node)
            .find(|p| p.scroll.scrollable[1])?;
        let local = self.layout_point(port.node_id, drag.position.x, drag.position.y)?;
        let scroll = port.scroll;
        let speed =
            crate::scroll_motion::edge_scroll_speed(local.y as f32, scroll.port[1], scroll.port[3])
                .clamp(-16., 16.);
        let offset = self
            .scroll_offsets
            .get(&port.node_id)
            .map_or(scroll.offset[1], |offset| offset[1]);
        let range = scroll.range[1];
        ((speed > 0. && offset < range) || (speed < 0. && offset > 0.)).then_some((
            port.node_id,
            offset,
            range,
            speed,
        ))
    }

    pub(crate) fn text_selection_scroll_pending(&self, engine: &Engine) -> bool {
        self.text_selection_scroll(engine).is_some()
    }

    pub(crate) fn advance_text_selection_scroll(
        &mut self,
        now: Duration,
        engine: &Engine,
    ) -> Option<NodeId> {
        let (id, offset, range, speed) = self.text_selection_scroll(engine)?;
        let drag = self.selection.edge_drag.as_mut()?;
        let elapsed = (now.saturating_sub(drag.last_tick).as_secs_f32() * 60.).min(3.);
        drag.last_tick = now;
        let next = (offset + speed * elapsed).clamp(0., range);
        if next == offset {
            return None;
        }
        self.scroll_to(id, 1, next, false, now);
        Some(id)
    }

    pub(crate) fn retarget_text_selection_drag(&mut self, engine: &Engine) {
        let Some(drag) = self
            .selection
            .edge_drag
            .as_ref()
            .filter(|_| self.selection.dragging)
        else {
            return;
        };
        if let Some(point) = self.selection_point(engine, drag.position, true) {
            let previous = (self.selection.anchor, self.selection.head);
            self.drag_selection(point);
            self.selection_dirty |= previous != (self.selection.anchor, self.selection.head);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use plico::{VirtualClock, prelude::*};
    use plico_renderer::{FrameSource, PointerButton, PointerEvent};

    struct Document;

    impl HostView for Document {
        #[component]
        fn show(&mut self, cx: &mut UiContext) {
            column(cx)
                .width(240)
                .height(150)
                .scroll_y(true)
                .selectable(true)
                + |cx| {
                    for row in 0_u64..80 {
                        text!(cx, "Paragraph {row}").key(row).height(24).shrink(0.);
                    }
                };
        }
    }

    fn pointer(source: &mut Source<Document>, phase: PointerPhase, position: Point) {
        let event = PointerEvent {
            phase,
            position,
            button: matches!(phase, PointerPhase::Down | PointerPhase::Up)
                .then_some(PointerButton::Primary),
            buttons: u32::from(matches!(phase, PointerPhase::Down | PointerPhase::Move)),
            modifiers: plico::Modifiers::empty(),
            properties: Default::default(),
        };
        assert!(source.handle_event(UiEvent::Pointer(event)).handled);
    }

    #[test]
    fn stationary_edge_drag_scrolls_and_extends_selection_in_rendered_frames() {
        let clock = VirtualClock::default();
        let mut source = Source::with_clock(Document, clock.clone());
        let mut scene = Scene::new();
        let mut text = TextContext::new();
        let mut frame = |source: &mut Source<Document>| {
            source
                .render_frame(&mut scene, &mut text, (280, 180), 1.)
                .unwrap();
        };
        frame(&mut source);
        let port = source
            .placed_nodes()
            .iter()
            .find(|node| node.scroll.scrollable[1])
            .unwrap()
            .node_id;
        pointer(&mut source, PointerPhase::Down, Point { x: 20., y: 37. });
        let edge = Point { x: 70., y: 165. };
        pointer(&mut source, PointerPhase::Move, edge);
        frame(&mut source);
        let first = source.selected_text().unwrap();
        let declarations = source.batch_stats().declaration_passes;
        assert!(source.has_anim());
        for _ in 0..8 {
            clock.advance(Duration::from_millis(16)).unwrap();
            frame(&mut source);
            assert_eq!(source.frame_diagnostics().backend.layout_runs, 0);
        }
        let offset = source.adapter.scroll_offsets[&port][1];
        assert!(offset > 100.);
        assert!(source.selected_text().unwrap().len() > first.len());
        assert_eq!(source.batch_stats().declaration_passes, declarations);
        pointer(&mut source, PointerPhase::Up, edge);
        clock.advance(Duration::from_millis(16)).unwrap();
        frame(&mut source);
        assert_eq!(source.adapter.scroll_offsets[&port][1], offset);
        assert!(!source.adapter.text_selection_scroll_pending(&source.engine));
    }
}
