#![cfg(not(target_arch = "wasm32"))]
#[path = "../../../tests/support/pointer.rs"]
mod pointer_events;
use std::{cell::RefCell, rc::Rc, time::Duration};

use plico::RouterTransition;
use plico_renderer::platform::effect::{
    EffectCompletion, EffectId, EffectPayload, EffectResult, EffectScope,
};
use plico_renderer::{
    EffectRequest, FrameSource, Modifiers, PaintContext, Point, PointerButton, PointerPhase, Scene,
    TextContext, UiEvent, Widget, WidgetEventResult, WidgetGeometry,
};
use plico_tree::prelude::{Router, TreeSource, TreeView, Ui, button, column, hosted};

struct Demo {
    native: Rc<RefCell<Native>>,
    router: Router<bool>,
    overlay: bool,
}

impl Demo {
    fn source(overlay: bool) -> TreeSource<Self> {
        let mut router = Router::new(false);
        router.history.transition = RouterTransition::None;
        TreeSource::new(Self {
            native: Rc::default(),
            router,
            overlay,
        })
    }
}

impl TreeView for Demo {
    fn show(&mut self, ui: &mut Ui<'_>) {
        self.router.show(ui, |ui, hidden| {
            if !hidden {
                column()
                    .padding(10.)
                    .width(220.)
                    .height(180.)
                    .show(ui, |ui| {
                        hosted(&self.native).width(150.).height(100.).show(ui);
                        if self.overlay {
                            button("Cover")
                                .absolute(10., 10.)
                                .width(80.)
                                .height(80.)
                                .show(ui);
                        }
                    });
            }
        });
    }
}
#[derive(Default)]
struct Native {
    focused: bool,
    point: Option<Point>,
    mounts: usize,
    geometries: Vec<WidgetGeometry>,
    action: Option<EffectRequest>,
    clipboard: Option<(EffectId, Option<String>)>,
}
impl Widget for Native {
    fn mounted(&mut self) -> plico_renderer::WidgetChanges {
        self.mounts += 1;
        Default::default()
    }
    fn paint(&mut self, cx: &mut PaintContext<'_>) {
        cx.scene_mut().fill(
            peniko::Fill::NonZero,
            kurbo::Affine::IDENTITY,
            peniko::Color::BLACK,
            None,
            &kurbo::Rect::new(0., 0., 10., 10.),
        );
    }
    fn handle_event(&mut self, event: &UiEvent) -> WidgetEventResult {
        if let UiEvent::Pointer(p) = event {
            self.point = Some(p.position);
        }
        WidgetEventResult::HANDLED
    }
    fn layout_changed(&mut self, g: WidgetGeometry) {
        self.geometries.push(g);
    }
    fn focus_changed(&mut self, b: bool) -> plico_renderer::WidgetChanges {
        self.focused = b;
        Default::default()
    }
    fn ime_cursor_area(&self) -> Option<[f32; 4]> {
        Some([1., 2., 3., 4.])
    }
    fn accepts_focus(&self) -> bool {
        true
    }
    fn accepts_text_input(&self) -> bool {
        true
    }
    fn take_effect(&mut self) -> Option<EffectRequest> {
        self.action.take()
    }
    fn complete_effect(&mut self, completion: EffectCompletion) {
        if let EffectResult::ClipboardText(text) = completion.result {
            self.clipboard = Some((completion.id, text));
        }
    }
}
fn pointer(x: f64, y: f64) -> UiEvent {
    pointer_events::event(
        PointerPhase::Down,
        Point { x, y },
        Some(PointerButton::Primary),
        1,
        Modifiers::empty(),
    )
}
#[test]
fn layout_local_input_ime_and_visibility_preserve_native_instance() {
    let mut s = Demo::source(false);
    let native = Rc::clone(&s.view().native);
    let mut text = TextContext::new();
    let mut scene = Scene::new();
    s.render_frame(&mut scene, &mut text, (300, 220), 2.)
        .unwrap();
    assert!(!scene.commands.is_empty());
    let geometry = *native.borrow().geometries.last().unwrap();
    assert_eq!(geometry.content_size, [150., 100.]);
    assert_eq!(geometry.device_scale, 2.);
    let x = geometry.local_to_window[4];
    let y = geometry.local_to_window[5];
    s.handle_event(pointer(x + 5., y + 7.));
    assert_eq!(native.borrow().point, Some(Point { x: 5., y: 7. }));
    assert!(native.borrow().focused);
    assert_eq!(
        s.ime_state().unwrap().cursor_area,
        [x + 1., y + 2., x + 3., y + 4.]
    );
    s.update(|view| view.router.history.go(true));
    s.prepare_layout(&mut text, 300, 220).unwrap();
    assert!(!native.borrow().focused);
    s.update(|view| {
        view.router.history.back();
    });
    s.prepare_layout(&mut text, 300, 220).unwrap();
    assert_eq!(native.borrow().mounts, 1);
}
#[test]
fn higher_plico_controls_win_hits_and_clipboard_actions_use_effects() {
    let mut s = Demo::source(true);
    let native = Rc::clone(&s.view().native);
    let mut text = TextContext::new();
    s.prepare_layout(&mut text, 300, 220).unwrap();
    s.handle_event(pointer(30., 30.));
    assert!(native.borrow().point.is_none());
    native.borrow_mut().action = Some(EffectRequest {
        id: EffectId(17),
        scope: EffectScope::Runtime,
        payload: EffectPayload::ClipboardRead,
    });
    let EffectRequest { id, payload, .. } = s.take_effect().unwrap();
    assert_eq!(payload, EffectPayload::ClipboardRead);
    s.complete_effect(EffectCompletion {
        id,
        op: payload.op(),
        result: EffectResult::ClipboardText(Some("reply".into())),
    });
    assert_eq!(
        native.borrow().clipboard,
        Some((EffectId(17), Some("reply".into())))
    );
}

#[test]
fn surface_routes_concurrent_view_and_widget_completions_with_their_original_ids() {
    #[derive(Default)]
    struct Client {
        native: Rc<RefCell<Native>>,
        pending: Option<EffectRequest>,
        reply: Option<EffectCompletion>,
    }
    impl TreeView for Client {
        fn show(&mut self, ui: &mut Ui<'_>) {
            hosted(&self.native).width(100.).height(60.).show(ui);
        }

        fn take_effect(&mut self) -> Option<EffectRequest> {
            self.pending.take()
        }

        fn complete_effect(&mut self, completion: EffectCompletion) {
            self.reply = Some(completion);
        }
    }

    let request = EffectRequest {
        id: EffectId(1),
        scope: EffectScope::Runtime,
        payload: EffectPayload::ClipboardRead,
    };
    let native = Rc::new(RefCell::new(Native {
        action: Some(request.clone()),
        ..Native::default()
    }));
    let mut source = TreeSource::new(Client {
        native: Rc::clone(&native),
        pending: Some(request),
        ..Client::default()
    });
    source
        .prepare_layout(&mut TextContext::new(), 300, 200)
        .unwrap();

    let widget = source.take_effect().unwrap();
    let view = source.take_effect().unwrap();
    assert_ne!(widget.id, view.id);

    for (request, value) in [(view, "view response"), (widget, "widget response")] {
        source.complete_effect(EffectCompletion {
            id: request.id,
            op: request.payload.op(),
            result: EffectResult::ClipboardText(Some(value.into())),
        });
    }

    let completion = source.view().reply.as_ref().unwrap();
    assert_eq!(completion.id, EffectId(1));
    assert_eq!(
        completion.result,
        EffectResult::ClipboardText(Some("view response".into()))
    );
    assert_eq!(
        native.borrow().clipboard,
        Some((EffectId(1), Some("widget response".into())))
    );
}

#[test]
fn non_text_surface_declined_key_reaches_window_fallback() {
    struct ShortcutView {
        surface: Rc<RefCell<Passive>>,
        invoked: bool,
    }
    impl TreeView for ShortcutView {
        fn show(&mut self, ui: &mut Ui<'_>) {
            hosted(&self.surface).width(200.).height(100.).show(ui);
        }
        fn on_unhandled_key(&mut self, key: &plico_renderer::KeyEvent, _: Duration) -> bool {
            self.invoked = key.key == "q";
            self.invoked
        }
    }
    #[derive(Default)]
    struct Passive(bool);
    impl Widget for Passive {
        fn paint(&mut self, _: &mut PaintContext) {}
        fn accepts_focus(&self) -> bool {
            true
        }
        fn focus_changed(&mut self, focused: bool) -> plico_renderer::WidgetChanges {
            self.0 = focused;
            Default::default()
        }
    }
    let surface = Rc::new(RefCell::new(Passive::default()));
    let mut source = TreeSource::new(ShortcutView {
        surface: Rc::clone(&surface),
        invoked: false,
    });
    let mut text = TextContext::new();
    source.prepare_layout(&mut text, 300, 200).unwrap();
    source.handle_event(pointer(10., 10.));
    assert!(surface.borrow().0);
    let result = source.handle_event(UiEvent::Key(plico_renderer::KeyEvent {
        phase: plico_renderer::KeyPhase::Down,
        key: "q".into(),
        key_without_modifiers: "q".into(),
        code: "KeyQ".into(),
        text: None,
        text_with_all_modifiers: None,
        location: plico_renderer::KeyLocation::Standard,
        modifiers: Modifiers::CONTROL,
        repeat: false,
        synthetic: false,
    }));
    assert!(source.view().invoked);
    assert!(result.handled && result.consume_key_text && result.request_redraw);
}

#[test]
fn hidden_history_slot_cannot_capture_the_visible_pages_widget() {
    struct Pages {
        router: Router<usize>,
        surfaces: [Rc<RefCell<Native>>; 2],
    }
    impl TreeView for Pages {
        fn show(&mut self, ui: &mut Ui<'_>) {
            self.router.show(ui, |ui, page| {
                column().size_full().show(ui, |ui| {
                    hosted(&self.surfaces[page])
                        .key("surface")
                        .width(if page == 0 { 100. } else { 150. })
                        .height(80.)
                        .show(ui);
                });
            });
        }
    }
    let mut router = Router::new(0);
    router.history.transition = RouterTransition::None;
    let surfaces: [Rc<RefCell<Native>>; 2] = std::array::from_fn(|_| Rc::default());
    let mut source = TreeSource::new(Pages {
        router,
        surfaces: surfaces.clone(),
    });
    let mut text = TextContext::new();
    for (page, expected_width) in [(0, 100.), (1, 150.), (0, 100.)] {
        source.update(|pages| match page {
            1 => pages.router.history.go(1),
            _ => {
                pages.router.history.back();
            }
        });
        source.prepare_layout(&mut text, 320, 200).unwrap();
        for surface in &surfaces {
            surface.borrow_mut().point = None;
        }
        source.handle_event(pointer(10., 10.));
        let active = surfaces[page].borrow();
        assert_eq!(
            active.geometries.last().unwrap().content_size[0],
            expected_width
        );
        assert_eq!(active.mounts, 1);
        assert_eq!(active.point, Some(Point { x: 10., y: 10. }));
        assert!(surfaces[1 - page].borrow().point.is_none());
    }
}
