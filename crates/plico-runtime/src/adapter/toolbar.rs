//! Project toolbar overflow without unmounting a command or its local state.
use super::*;

pub(super) struct Probe {
    toolbar: Entity,
    trigger: Entity,
    children: Vec<Entity>,
}

impl Adapter {
    pub(super) fn prepare_toolbar_probes(&mut self, engine: &Engine) -> Vec<Probe> {
        let mut probes = Vec::with_capacity(self.toolbar_nodes.len());
        for &toolbar in &self.toolbar_nodes {
            let Some(node) = engine.node(toolbar) else {
                continue;
            };
            let Some(trigger) = engine.find(toolbar, Engine::TOOLBAR_MORE_KEY) else {
                continue;
            };
            let mut children = Vec::new();
            for &entity in node.children {
                let retained = &self.nodes[&entity];
                let mut style = retained.style.clone();
                if style.position == taffy::Position::Absolute
                    || style.display == taffy::Display::None
                {
                    continue;
                }
                style.flex_shrink = 0.;
                style.flex_grow = 0.;
                if self.tree.style(retained.id).unwrap() != &style {
                    self.tree.set_style(retained.id, style).unwrap();
                }
                if entity != trigger {
                    children.push(entity);
                }
            }
            probes.push(Probe {
                toolbar,
                trigger,
                children,
            });
        }
        probes
    }

    pub(super) fn finish_toolbar_probes(
        &mut self,
        engine: &mut Engine,
        probes: Vec<Probe>,
    ) -> (bool, bool) {
        let mut overflow = HashMap::new();
        let mut relayout = false;
        for Probe {
            toolbar,
            trigger,
            children,
        } in probes
        {
            let bar = &self.nodes[&toolbar];
            let layout = self.tree.layout(bar.id).unwrap();
            let room = (layout.size.width
                - layout.padding.left
                - layout.padding.right
                - layout.border.left
                - layout.border.right
                - layout.scrollbar_size.width)
                .max(0.);
            let style = engine.node(toolbar).unwrap().style;
            let gap = match style.layout.gap[0] {
                Some(plico::Length::Percent(value)) => room * value / 100.,
                Some(plico::Length::Px(value)) => value,
                Some(plico::Length::Auto) => 0.,
                None => style.gap,
            };
            let width = |entity: Entity| {
                let layout = self.tree.layout(self.nodes[&entity].id).unwrap();
                layout.size.width + layout.margin.left + layout.margin.right
            };
            let total = children.iter().copied().map(width).sum::<f32>()
                + gap * children.len().saturating_sub(1) as f32;
            let mut fits = children.len();
            if total > room + 0.5 {
                let room = room - width(trigger) - gap;
                let mut used = 0.;
                fits = children
                    .iter()
                    .copied()
                    .enumerate()
                    .take_while(|&(i, entity)| {
                        used += width(entity) + if i == 0 { 0. } else { gap };
                        used <= room + 0.5
                    })
                    .count();
            }
            if fits != children.len() {
                overflow.insert(toolbar, children[fits..].to_vec());
            }
            for (index, entity) in children.iter().copied().chain([trigger]).enumerate() {
                let retained = &self.nodes[&entity];
                let mut style = retained.style.clone();
                let hidden = if entity == trigger {
                    fits == children.len()
                } else {
                    index >= fits
                };
                if hidden {
                    style.display = taffy::Display::None;
                }
                if self.tree.style(retained.id).unwrap() != &style {
                    self.tree.set_style(retained.id, style).unwrap();
                    relayout = true;
                }
            }
        }
        (relayout, engine.set_toolbar_overflow(overflow))
    }
}
