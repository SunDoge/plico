//! Fixed-size interactive drawing surface that routes window keys and pointer
//! events as [`plico::ViewInput`].

use std::rc::Rc;

use plico::ViewInput;
use plico::drawing::{Drawing, Rect};
use plico_renderer::{PointerButton, PointerPhase, SemanticNode, SemanticRole, UiEvent};

use crate::{
    AccessCx, BoxConstraints, DirtyFlags, EventCx, EventResult, LayoutCx, PaintCx, Scene, Size, Ui,
    Widget, WidgetSpec,
};

type InputHandler = Rc<dyn Fn(ViewInput) -> bool>;
type DrawHandler = Rc<dyn Fn(&mut Drawing, Rect)>;

/// Declare an interactive drawing surface that receives window-level keys and
/// pointer input via [`plico::ViewInput`].
#[track_caller]
pub fn game_surface(
    ui: &mut Ui<'_>,
    label: &str,
    width: f32,
    height: f32,
    on_input: impl Fn(ViewInput) -> bool + 'static,
    draw: impl Fn(&mut Drawing, Rect) + 'static,
) {
    ui.widget(GameSurfaceSpec {
        label: label.to_owned(),
        width,
        height,
        on_input: Rc::new(on_input),
        draw: Rc::new(draw),
    });
}

struct GameSurfaceSpec {
    label: String,
    width: f32,
    height: f32,
    on_input: InputHandler,
    draw: DrawHandler,
}

struct GameSurfaceWidget {
    label: String,
    width: f32,
    height: f32,
    on_input: InputHandler,
    draw: DrawHandler,
}

impl WidgetSpec for GameSurfaceSpec {
    type Widget = GameSurfaceWidget;
    type Response = ();

    fn mount(self) -> (Self::Widget, Self::Response) {
        (
            GameSurfaceWidget {
                label: self.label,
                width: self.width,
                height: self.height,
                on_input: self.on_input,
                draw: self.draw,
            },
            (),
        )
    }

    fn update(self, w: &mut Self::Widget) -> (DirtyFlags, Self::Response) {
        let mut dirty = DirtyFlags::PAINT;
        if w.label != self.label {
            w.label = self.label;
            dirty |= DirtyFlags::ACCESS;
        }
        if (w.width - self.width).abs() > f32::EPSILON
            || (w.height - self.height).abs() > f32::EPSILON
        {
            w.width = self.width;
            w.height = self.height;
            dirty |= DirtyFlags::LAYOUT;
        }
        w.on_input = self.on_input;
        w.draw = self.draw;
        (dirty, ())
    }
}

impl Widget for GameSurfaceWidget {
    fn layout(&mut self, _cx: &mut LayoutCx<'_>, _constraints: BoxConstraints) -> Size {
        Size::new(self.width, self.height)
    }

    fn paint(&self, cx: &mut PaintCx<'_>, scene: &mut Scene) {
        let mut drawing = Drawing::default();
        let viewport = Rect::new(0., 0., f64::from(self.width), f64::from(self.height));
        (self.draw)(&mut drawing, viewport);
        plico_renderer::drawing::paint(scene, &drawing, cx.theme());
    }

    fn focusable(&self) -> bool {
        true
    }

    fn interactive(&self) -> bool {
        true
    }

    fn wants_window_keys(&self) -> bool {
        true
    }

    fn focus_changed(&mut self, focused: bool) -> DirtyFlags {
        if !focused {
            let _ = (self.on_input)(ViewInput::Blur);
        }
        DirtyFlags::empty()
    }

    fn on_event(&mut self, cx: &mut EventCx<'_>, event: &UiEvent) -> EventResult {
        match event {
            UiEvent::Key(ev) => {
                if (self.on_input)(ViewInput::Key(ev.clone())) {
                    EventResult::REBUILD
                } else {
                    EventResult::IGNORED
                }
            }
            UiEvent::Pointer(ev) => {
                let rect = cx.rect();
                let local = [
                    (ev.position.x - rect.x0) as f32,
                    (ev.position.y - rect.y0) as f32,
                ];
                let over = rect.contains((ev.position.x, ev.position.y));
                let button = ev.button.map(|b| match b {
                    PointerButton::Primary => 0,
                    PointerButton::Secondary => 1,
                    PointerButton::Auxiliary => 2,
                    _ => 3,
                });
                let handled = match ev.phase {
                    PointerPhase::Down => (self.on_input)(ViewInput::PointerButton {
                        point: local,
                        button,
                        down: true,
                    }),
                    PointerPhase::Up => (self.on_input)(ViewInput::PointerButton {
                        point: local,
                        button,
                        down: false,
                    }),
                    PointerPhase::Move => {
                        (self.on_input)(ViewInput::PointerMove { point: local, over })
                    }
                    PointerPhase::Cancel => (self.on_input)(ViewInput::PointerCancel),
                    _ => false,
                };
                if handled {
                    EventResult::REBUILD
                } else {
                    EventResult::IGNORED
                }
            }
            _ => EventResult::IGNORED,
        }
    }

    fn accessibility(&self, _cx: &AccessCx<'_>, node: &mut SemanticNode) {
        node.role = SemanticRole::Group;
        node.label = Some(self.label.clone());
    }

    crate::impl_widget_any!();
}
