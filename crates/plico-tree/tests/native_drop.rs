use plico::{DropAction, DropData, DropFormat, NativeDragEvent, NativeDragOffer, NativeDrop};
use plico_renderer::{FrameSource, Scene, TextContext, UiEvent};
use plico_tree::prelude::*;

#[derive(Default)]
struct App {
    hide_inner: bool,
    inner_hover: bool,
    outer_hover: bool,
    received: Vec<(&'static str, NativeDrop)>,
}

impl TreeView for App {
    fn show(&mut self, ui: &mut Ui<'_>) {
        self.inner_hover = false;
        column().show(ui, |ui| {
            native_drop_target(&[DropFormat::Text, DropFormat::UriList], &[])
                .size(200., 120.)
                .show(ui, |ui, outer| {
                    self.outer_hover = outer.over.is_some();
                    self.received
                        .extend(outer.dropped.into_iter().map(|drop| ("outer", drop)));
                    if self.hide_inner {
                        column().size(60., 60.).show(ui, |_| {});
                    } else {
                        native_drop_target(
                            &[DropFormat::Html, DropFormat::Text],
                            &[DropAction::Move],
                        )
                        .size(60., 60.)
                        .show(ui, |ui, inner| {
                            self.inner_hover = inner.over.is_some();
                            self.received
                                .extend(inner.dropped.into_iter().map(|drop| ("inner", drop)));
                            text("Nested drop target").show(ui);
                        });
                    }
                });
        });
    }
}

fn offer() -> NativeDragOffer {
    NativeDragOffer {
        id: 42,
        position: Some([20., 20.]),
        formats: vec![DropFormat::Text, DropFormat::Html, DropFormat::UriList],
        proposed_action: Some(DropAction::Copy),
    }
}

fn payload() -> NativeDrop {
    NativeDrop {
        data: vec![DropData::Text("Transferred".into())],
        action: Some(DropAction::Copy),
    }
}

#[test]
fn negotiates_nested_drop_and_delivers_once_to_the_reserved_target() {
    let mut source = TreeSource::new(App::default());
    let mut text = TextContext::new();
    source
        .render_frame(&mut Scene::new(), &mut text, (300, 300), 1.)
        .unwrap();
    let hover = source.dispatch(
        &mut text,
        UiEvent::NativeDrag(NativeDragEvent::Hover(offer())),
    );
    let acceptance = hover.native_drop.unwrap();
    assert_eq!(acceptance.formats, [DropFormat::Html, DropFormat::Text]);
    assert_eq!(acceptance.actions, [DropAction::Move]);
    assert!(source.view.inner_hover);
    assert!(!source.view.outer_hover);

    source.dispatch(&mut text, UiEvent::NativeDrag(NativeDragEvent::Leave(41)));
    assert!(source.view.inner_hover);

    // The nested target accepts move only. The final copy is reserved by its parent.
    let request = source.dispatch(
        &mut text,
        UiEvent::NativeDrag(NativeDragEvent::RequestDrop(offer())),
    );
    let acceptance = request.native_drop.unwrap();
    assert_eq!(acceptance.formats, [DropFormat::Text, DropFormat::UriList]);
    assert_eq!(acceptance.actions, [DropAction::Copy]);
    assert!(!source.view.inner_hover);

    for expected_handled in [true, false] {
        let response = source.dispatch(
            &mut text,
            UiEvent::NativeDrag(NativeDragEvent::Drop {
                id: 42,
                drop: Some(payload()),
            }),
        );
        assert_eq!(response.handled, expected_handled);
    }
    assert_eq!(source.view.received, [("outer", payload())]);
}

#[test]
fn rejects_outside_and_ignores_completion_for_unmounted_target() {
    let mut source = TreeSource::new(App::default());
    let mut text = TextContext::new();
    source
        .render_frame(&mut Scene::new(), &mut text, (300, 300), 1.)
        .unwrap();
    let mut away = offer();
    away.position = Some([299., 299.]);
    let response = source.dispatch(&mut text, UiEvent::NativeDrag(NativeDragEvent::Hover(away)));
    assert!(response.native_drop.unwrap().formats.is_empty());
    let mut moving = offer();
    moving.proposed_action = Some(DropAction::Move);
    assert_eq!(
        source
            .dispatch(
                &mut text,
                UiEvent::NativeDrag(NativeDragEvent::RequestDrop(moving))
            )
            .native_drop
            .unwrap()
            .actions,
        [DropAction::Move]
    );

    source.update(|app| app.hide_inner = true);
    let response = source.dispatch(
        &mut text,
        UiEvent::NativeDrag(NativeDragEvent::Drop {
            id: 42,
            drop: Some(NativeDrop {
                action: Some(DropAction::Move),
                ..payload()
            }),
        }),
    );
    assert!(!response.handled);
    assert!(source.view.received.is_empty());
}

#[test]
fn cancelled_drop_clears_its_reservation_without_disturbing_a_new_hover() {
    let mut source = TreeSource::new(App::default());
    let mut text = TextContext::new();
    source
        .render_frame(&mut Scene::new(), &mut text, (300, 300), 1.)
        .unwrap();
    let request = source.dispatch(
        &mut text,
        UiEvent::NativeDrag(NativeDragEvent::RequestDrop(offer())),
    );
    assert_eq!(request.native_drop.unwrap().actions, [DropAction::Copy]);
    source.dispatch(
        &mut text,
        UiEvent::NativeDrag(NativeDragEvent::Hover(NativeDragOffer {
            id: 43,
            ..offer()
        })),
    );
    assert!(source.view.inner_hover);
    for drop in [None, Some(payload())] {
        let response = source.dispatch(
            &mut text,
            UiEvent::NativeDrag(NativeDragEvent::Drop { id: 42, drop }),
        );
        assert!(!response.handled);
        assert!(source.view.inner_hover);
        assert!(source.view.received.is_empty());
    }
    let response = source.dispatch(
        &mut text,
        UiEvent::NativeDrag(NativeDragEvent::Drop { id: 43, drop: None }),
    );
    assert!(!response.handled);
    assert!(response.request_redraw);
    assert!(!source.view.inner_hover);
}
