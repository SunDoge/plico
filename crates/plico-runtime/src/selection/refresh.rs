//! Update placed text without rebuilding an unchanged document index.
use super::*;

struct ParagraphPatch {
    index: usize,
    text: Arc<str>,
    width: f32,
    layout: plico_renderer::paragraph::ParagraphLayout,
}

impl TextSelection {
    pub(super) fn selects_paragraph(&self, paragraph: &Paragraph) -> bool {
        let Some(((first, _), (last, _))) = self.ordered_endpoints() else {
            return false;
        };
        let first = &self.paragraphs[first];
        let last = &self.paragraphs[last];
        first.group == paragraph.group
            && (first.group_index..=last.group_index).contains(&paragraph.group_index)
    }

    pub(super) fn clear_invalid_selection(&mut self) {
        self.anchor = None;
        self.head = None;
        self.dragging = false;
        self.edge_drag = None;
        self.last_press = None;
        self.start = None;
        self.keyboard = keyboard::Navigation::default();
    }
}

impl Adapter {
    pub(crate) fn patch_selection_paragraphs(
        &mut self,
        engine: &Engine,
        tcx: &mut TextContext,
    ) -> bool {
        // The caller proved that layout preserved paragraph slots and widths.
        // Reuse the index only when every synced node is
        // represented by a dirty paint entry. Untracked changes to ancestors
        // can alter selection ownership without moving any boxes.
        if self.selection_paragraphs_dirty
            || self.selection.layout_generation != tcx.cache_generation()
            || self.stats.created != 0
            || self.stats.removed != 0
            || self.stats.child_writes != 0
            || self.paint_dirty.is_empty()
            || self.stats.sync_visits != self.paint_dirty.len()
        {
            return false;
        }
        let mut replacements = Vec::with_capacity(self.paint_dirty.len());
        let mut selection_invalid = false;
        for &id in &self.paint_dirty {
            let Some(replacement) = self.selection_paragraph_patch(engine, tcx, id) else {
                return false;
            };
            let text = &replacement.text;
            let previous = &self.selection.paragraphs[replacement.index];
            selection_invalid |= !text.starts_with(previous.text.as_ref())
                && self.selection.selects_paragraph(previous);
            selection_invalid |= [self.selection.anchor, self.selection.head]
                .into_iter()
                .flatten()
                .filter(|end| end.entity == previous.entity)
                .any(|end| {
                    !text.is_char_boundary(end.byte) || grapheme_floor(text, end.byte) != end.byte
                });
            replacements.push(replacement);
        }
        replacements.sort_unstable_by_key(|patch| patch.index);
        if replacements
            .windows(2)
            .any(|pair| pair[0].index == pair[1].index)
        {
            return false;
        }
        for patch in replacements {
            let paragraph = &mut self.selection.paragraphs[patch.index];
            paragraph.text = patch.text;
            paragraph.width = patch.width;
            paragraph.layout = patch.layout;
            paragraph.visual_carets.take();
            paragraph.painted_range.set(None);
            self.stats.selection_visits += 1;
        }
        if selection_invalid {
            self.selection.clear_invalid_selection();
        }
        true
    }

    fn selection_paragraph_patch(
        &self,
        engine: &Engine,
        tcx: &mut TextContext,
        id: NodeId,
    ) -> Option<ParagraphPatch> {
        let &entity = self.reverse.get(&id)?;
        let node = engine.node(entity)?;
        let caps = node.capabilities();
        if !self.synced_scratch.contains(&entity)
            || !node.children.is_empty()
            || !caps.contains(Capabilities::TEXT_SELECT)
            || caps.contains(Capabilities::TEXT_EDIT)
            || !self.modal_allows(engine, entity)
        {
            return None;
        }
        let &index = self.selection.paragraph_indices.get(&entity)?;
        let paragraph = &self.selection.paragraphs[index];
        let placed = self
            .placed
            .get(paragraph.placed_index)
            .filter(|node| node.node_id == id)?;
        if self.selection_group(engine, id) != Some(paragraph.group) {
            return None;
        }
        Some(ParagraphPatch {
            index,
            text: placed.paint.text.clone()?,
            width: placed.content_size[0],
            layout: plico_renderer::scene::layout_node_paragraph(tcx, placed)?,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use plico::prelude::*;

    struct Document(&'static str);

    impl HostView for Document {
        #[component]
        fn show(&mut self, cx: &mut UiContext) {
            column(cx).width(200).selectable(true)
                + |cx| {
                    text(cx, "first").width(200).height(24);
                    text(cx, self.0).width(200).height(24);
                    text(cx, "last").width(200).height(24);
                };
        }
    }

    #[test]
    fn local_text_patch_preserves_append_and_clears_a_replaced_selected_middle_paragraph() {
        let mut source = Source::new(Document("middle"));
        let mut tcx = TextContext::new();
        let mut scene = Scene::new();
        let mut frame = |s: &mut Source<Document>| {
            s.render_frame(&mut scene, &mut tcx, (280, 140), 1.)
                .unwrap();
        };
        frame(&mut source);
        let owner = source.adapter.selection.paragraphs[0].group;
        source.adapter.select_all_text(owner);
        frame(&mut source);
        source.adapter.hit(&source.engine, 10., 30.);
        let hit_topology_builds = source.adapter.hit_cache_stats().0;
        source.update(|doc| doc.0 = "middle extended");
        frame(&mut source);
        assert_eq!(
            source.selected_text().as_deref(),
            Some("first\n\nmiddle extended\n\nlast")
        );
        assert_eq!(source.frame_diagnostics().backend.selection_visits, 1);
        assert_eq!(source.frame_diagnostics().backend.presentation_visits, 1);
        assert!(!source.adapter.placed_indices_changed);
        source.adapter.hit(&source.engine, 10., 30.);
        assert_eq!(source.adapter.hit_cache_stats().0, hit_topology_builds);

        source.update(|doc| doc.0 = "replacement");
        frame(&mut source);
        assert!(source.selected_text().is_none());
        assert_eq!(source.frame_diagnostics().backend.selection_visits, 1);
        assert!(
            source
                .placed_nodes()
                .iter()
                .all(|node| node.paint.selection_rects.is_empty())
        );
    }
}
