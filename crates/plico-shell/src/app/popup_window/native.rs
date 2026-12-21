//! Native xdg_popup adapter for the shared menu model.
use super::*;
use std::cell::Cell;

pub(in crate::app) struct MenuSource {
    model: Menu,
    selection: Rc<Cell<Option<String>>>,
    effects: crate::EffectQueue,
    dark: bool,
    transparent: bool,
}

impl MenuSource {
    pub(in crate::app) fn new(
        text: &mut plico_renderer::TextContext,
        menu: &crate::ContextMenuRequest,
        selection: Rc<Cell<Option<String>>>,
        dark: bool,
        transparent: bool,
    ) -> (Self, WindowOptions) {
        let (width, height) = dimensions(text, &menu.items, false);
        let options = WindowOptions::new()
            .title("Menu")
            .initial_inner_size(width, height)
            .decorations(false)
            .resizable(false)
            .background(if transparent {
                plico_renderer::platform::WindowBackground::Transparent
            } else {
                plico_renderer::platform::WindowBackground::Opaque
            });
        (
            Self {
                model: Menu::new(menu, width, height),
                selection,
                effects: Default::default(),
                dark,
                transparent,
            },
            options,
        )
    }
    fn dismiss(&mut self, value: Option<String>) {
        self.selection.set(value);
        self.effects.push(crate::EffectPayload::WindowControl {
            window_id: None,
            command: WindowCommand::Close,
        });
    }
    fn navigate(&mut self, key: &plico_renderer::KeyEvent) {
        match self.model.key(&key.key, key.repeat) {
            PopupKeyResult::Dismiss => self.dismiss(None),
            PopupKeyResult::Select(value) => self.dismiss(Some(value)),
            PopupKeyResult::KeepOpen => {}
        }
    }
}
impl FrameSource for MenuSource {
    fn base_color(&self) -> Color {
        if self.transparent {
            Color::TRANSPARENT
        } else {
            panel_color(self.dark)
        }
    }
    fn take_effect(&mut self) -> Option<crate::EffectRequest> {
        self.effects.pop()
    }
    fn semantic_snapshot(&self) -> Option<Arc<crate::SemanticSnapshot>> {
        Some(Arc::new(self.model.snapshot([
            self.model.width as f32,
            self.model.height as f32,
        ])))
    }
    fn handle_semantic_action(&mut self, action: crate::SemanticAction) -> bool {
        if let Some(id) = self.model.apply_actions([action]) {
            self.dismiss(Some(id));
        }
        true
    }
    fn handle_event(&mut self, event: UiEvent) -> EventResponse {
        match event {
            UiEvent::WindowMetrics(metrics) => self
                .model
                .set_viewport(metrics.logical_width, metrics.logical_height),
            UiEvent::Key(k) if k.phase == plico_renderer::KeyPhase::Down => self.navigate(&k),
            UiEvent::Pointer(p) => match p.phase {
                PointerPhase::Move | PointerPhase::Enter => self
                    .model
                    .point(LogicalPosition::new(p.position.x, p.position.y)),
                PointerPhase::Leave if self.model.pointer_selection => self.model.selected = None,
                PointerPhase::Up if p.button == Some(PointerButton::Primary) => {
                    self.model
                        .point(LogicalPosition::new(p.position.x, p.position.y));
                    if let Some(id) = self.model.activate(false) {
                        self.dismiss(Some(id));
                    }
                }
                _ => return EventResponse::IGNORED,
            },
            UiEvent::Wheel(e) => {
                let step = match e.delta_mode {
                    WheelDeltaMode::Line => plico_renderer::WHEEL_LINE_DELTA,
                    WheelDeltaMode::Pixel => f64::from(ROW),
                };
                if !self.model.scroll(e.delta_y / step, e.phase) {
                    return EventResponse::IGNORED;
                }
            }
            _ => return EventResponse::IGNORED,
        }
        EventResponse::handled()
    }
    fn paint_scene(
        &mut self,
        scene: &mut plico_renderer::Scene,
        text: &mut plico_renderer::TextContext,
        (width, height): (u32, u32),
        scale: f64,
    ) {
        self.model.set_viewport(width, height);
        let back = self
            .model
            .draw(scene, text, scale, f64::from(height), self.dark);
        if !self.transparent {
            return;
        }
        crate::window_frame::clip_window_frame(
            scene,
            [
                (width as f64 * scale).round() as u32,
                (height as f64 * scale).round() as u32,
            ],
            f64::from(PANEL_RADIUS) * scale,
            back,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn menu_surface_and_clear_color_agree_without_a_compositor() {
        let request = crate::ContextMenuRequest {
            window_id: crate::initial_window_resource_key(0),
            position: None,
            right_to_left: false,
            keyboard_focus: None,
            items: vec![ContextMenuItem::Item {
                label: "Copy".into(),
                id: "copy".into(),
                enabled: true,
                checked: false,
            }],
        };
        let mut text = plico_renderer::TextContext::new();
        for transparent in [false, true] {
            for dark in [false, true] {
                let (menu, opts) =
                    MenuSource::new(&mut text, &request, Rc::default(), dark, transparent);
                assert_eq!(opts.background.requires_alpha(), transparent);
                assert_eq!(
                    menu.base_color(),
                    if transparent {
                        Color::TRANSPARENT
                    } else {
                        panel_color(dark)
                    }
                );
            }
        }
    }
}
