use plico::{
    DropAction, DropData, DropFormat, NativeDragEvent, NativeDragOffer, NativeDragOutcome,
    NativeDrop, prelude::*,
};
use plico_renderer::UiEvent;
use plico_runtime::{HostView, testing::Tester};

#[derive(Default)]
struct DropTargets {
    nested: bool,
    outer_over: bool,
    inner_over: bool,
    drops: Vec<(&'static str, NativeDrop)>,
}

impl HostView for DropTargets {
    #[component]
    fn show(&mut self, cx: &mut UiContext<'_>) {
        self.inner_over = false;
        column(cx).width(170.).height(160.).children(|cx| {
            let outer = cx.native_drop(
                &[DropFormat::Text, DropFormat::UriList],
                &[DropAction::Copy],
            );
            self.outer_over = outer.over.is_some();
            if let Some(drop) = outer.dropped {
                self.drops.push(("outer", drop));
            }
            if self.nested {
                column(cx).width(120.).height(80.).children(|cx| {
                    let inner = cx.native_drop(
                        &[DropFormat::UriList, DropFormat::UriList],
                        &[DropAction::Move, DropAction::Copy],
                    );
                    self.inner_over = inner.over.is_some();
                    if let Some(drop) = inner.dropped {
                        self.drops.push(("inner", drop));
                    }
                    text(cx, "A descendant inside the target");
                });
            }
        });
    }
}

fn fixture() -> Tester<DropTargets> {
    Tester::new(
        DropTargets {
            nested: true,
            ..Default::default()
        },
        260,
        240,
    )
    .unwrap()
}

fn offer(id: i64, formats: Vec<DropFormat>, x: f64) -> NativeDragOffer {
    NativeDragOffer {
        id,
        formats,
        position: Some([x, 30.]),
        proposed_action: Some(DropAction::Copy),
    }
}

#[test]
fn external_formats_match_innermost_target_and_data_goes_to_release_owner_once() {
    let mut ui = fixture();
    let hover = offer(10, vec![DropFormat::Text], 30.);
    let response = ui
        .dispatch_event(UiEvent::NativeDrag(NativeDragEvent::Hover(hover)))
        .unwrap();
    assert_eq!(response.native_drop.unwrap().formats, [DropFormat::Text]);
    assert!(ui.view().outer_over);
    assert!(!ui.view().inner_over);

    let hover = offer(10, vec![DropFormat::Text, DropFormat::UriList], 30.);
    let response = ui
        .dispatch_event(UiEvent::NativeDrag(NativeDragEvent::Hover(hover)))
        .unwrap();
    let acceptance = response.native_drop.unwrap();
    assert_eq!(acceptance.formats, [DropFormat::UriList]);
    assert_eq!(acceptance.actions, [DropAction::Move, DropAction::Copy]);
    assert!(ui.view().inner_over);
    assert!(!ui.view().outer_over);

    let release = offer(10, vec![DropFormat::Text, DropFormat::UriList], 155.);
    assert_eq!(
        release.preferred(&[DropFormat::Png, DropFormat::UriList, DropFormat::Text]),
        Some(DropFormat::UriList)
    );
    let response = ui
        .dispatch_event(UiEvent::NativeDrag(NativeDragEvent::RequestDrop(release)))
        .unwrap();
    assert_eq!(
        response.native_drop.unwrap().formats,
        [DropFormat::Text, DropFormat::UriList]
    );
    assert!(!ui.view().inner_over && !ui.view().outer_over);
    assert!(ui.view().drops.is_empty());

    let completion = NativeDragEvent::Drop {
        id: 10,
        drop: Some(NativeDrop {
            data: vec![
                DropData::Text("payload".into()),
                DropData::Uris(vec!["https://example.org/item".into()].into()),
            ],
            action: Some(DropAction::Copy),
        }),
    };
    ui.dispatch_event(UiEvent::NativeDrag(completion.clone()))
        .unwrap();
    ui.dispatch_event(UiEvent::NativeDrag(completion)).unwrap();
    assert_eq!(ui.view().drops.len(), 1);
    assert_eq!(ui.view().drops[0].0, "outer");
    let data = ui.view().drops[0].1.transfer_data().unwrap();
    assert_eq!(data.items().len(), 1);
    assert_eq!(
        data.formats(),
        [DropFormat::Text.mime(), DropFormat::UriList.mime()]
    );
    assert_eq!(data.urls().unwrap(), ["https://example.org/item"]);
    assert_eq!(data.read(plico::transfer::TEXT).unwrap(), b"payload");
}

#[test]
fn leaving_clears_feedback_and_unmounting_retires_pending_target() {
    let mut ui = fixture();
    let hover = offer(20, vec![DropFormat::UriList], 30.);
    ui.dispatch_event(UiEvent::NativeDrag(NativeDragEvent::Hover(hover.clone())))
        .unwrap();
    ui.dispatch_event(UiEvent::NativeDrag(NativeDragEvent::Leave(99)))
        .unwrap();
    assert!(ui.view().inner_over);
    ui.dispatch_event(UiEvent::NativeDrag(NativeDragEvent::Leave(20)))
        .unwrap();
    assert!(!ui.view().inner_over);

    ui.dispatch_event(UiEvent::NativeDrag(NativeDragEvent::RequestDrop(hover)))
        .unwrap();
    ui.update_view(|view| view.nested = false).unwrap();
    ui.dispatch_event(UiEvent::NativeDrag(NativeDragEvent::Drop {
        id: 20,
        drop: Some(NativeDrop {
            data: vec![DropData::Uris(vec!["file:///tmp/example".into()].into())],
            action: Some(DropAction::Copy),
        }),
    }))
    .unwrap();
    assert!(ui.view().drops.is_empty());
}

#[test]
fn an_offer_outside_registered_destinations_is_rejected() {
    let mut ui = fixture();
    let hover = offer(30, vec![DropFormat::UriList], 230.);
    let response = ui
        .dispatch_event(UiEvent::NativeDrag(NativeDragEvent::Hover(hover)))
        .unwrap();
    assert!(response.native_drop.unwrap().formats.is_empty());
}

#[derive(Default)]
struct NativeSource {
    reads: std::sync::Arc<std::sync::atomic::AtomicUsize>,
    empty: bool,
    transfer: Option<plico::transfer::Data>,
    image: Option<DragImage>,
    actions: Vec<DropAction>,
    active: bool,
    clicks: usize,
    outcomes: Vec<NativeDragOutcome>,
}

impl HostView for NativeSource {
    #[component]
    fn show(&mut self, cx: &mut UiContext<'_>) {
        let read = self.reads.clone();
        let empty = self.empty;
        if button_base(cx, "Export")
            .width(120.)
            .height(44.)
            .children(|cx| {
                let options = NativeDragOptions {
                    preview: self.image.as_ref(),
                    actions: &self.actions,
                };
                let response = if let Some(data) = &self.transfer {
                    cx.native_drag_transfer(data, options)
                } else {
                    cx.native_drag_from_with(
                        move || {
                            read.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                            if empty {
                                Vec::new()
                            } else {
                                vec![DropData::Text("from plico".into())]
                            }
                        },
                        options,
                    )
                };
                self.active = response.dragging;
                self.outcomes.extend(response.outcome);
                text(cx, "Export");
            })
            .response
            .clicked()
        {
            self.clicks += 1;
        }
    }
}

fn move_pressed(ui: &mut Tester<NativeSource>, x: f64) -> plico_renderer::EventResponse {
    use plico_renderer::{Point, PointerEvent, PointerPhase, PointerProperties};

    ui.dispatch_event(UiEvent::Pointer(PointerEvent {
        phase: PointerPhase::Move,
        position: Point { x, y: 20. },
        button: None,
        buttons: 1,
        modifiers: plico_renderer::Modifiers::empty(),
        properties: PointerProperties::default(),
    }))
    .unwrap()
}

#[test]
fn native_source_is_read_at_threshold_and_reports_the_matching_result_once() {
    use std::sync::atomic::Ordering::Relaxed;

    let image = DragImage {
        image: plico::ImageAsset::new(b"preview"),
        hotspot: [7, 3],
    };
    let mut ui = Tester::new(
        NativeSource {
            image: Some(image.clone()),
            ..Default::default()
        },
        200,
        120,
    )
    .unwrap();
    ui.press_at(20., 20.).unwrap();
    assert!(move_pressed(&mut ui, 23.).start_native_drag.is_none());
    assert_eq!(ui.view().reads.load(Relaxed), 0);
    let start = move_pressed(&mut ui, 30.).start_native_drag.unwrap();
    assert_eq!(
        start.data.read(plico::transfer::TEXT).unwrap(),
        b"from plico"
    );
    assert_eq!(start.actions.as_ref(), &[DropAction::Copy]);
    assert_eq!(start.image, Some(image));
    assert_eq!(start.preview.unwrap().grab, [20, 20]);
    assert_eq!(ui.view().reads.load(Relaxed), 1);
    assert!(ui.view().active);

    ui.dispatch_event(UiEvent::Focus(false)).unwrap();
    assert!(
        ui.view().active,
        "OS focus can leave the origin during a native drag"
    );
    ui.dispatch_event(UiEvent::NativeDrag(NativeDragEvent::Finished {
        id: start.id + 1,
        outcome: NativeDragOutcome::Canceled,
    }))
    .unwrap();
    assert!(ui.view().active);
    let completed = UiEvent::NativeDrag(NativeDragEvent::Finished {
        id: start.id,
        outcome: NativeDragOutcome::Dropped(Some(DropAction::Copy)),
    });
    ui.dispatch_event(completed.clone()).unwrap();
    ui.dispatch_event(completed).unwrap();
    ui.release_at(30., 20.).unwrap();
    assert!(!ui.view().active);
    assert_eq!(
        ui.view().outcomes,
        [NativeDragOutcome::Dropped(Some(DropAction::Copy))]
    );
    assert_eq!(ui.view().clicks, 0);
}

#[test]
fn no_native_data_leaves_the_button_click_intact() {
    let mut ui = Tester::new(
        NativeSource {
            empty: true,
            ..Default::default()
        },
        200,
        120,
    )
    .unwrap();
    ui.press_at(20., 20.).unwrap();
    assert!(move_pressed(&mut ui, 30.).start_native_drag.is_none());
    ui.release_at(30., 20.).unwrap();
    assert_eq!(ui.view().clicks, 1);
    assert!(!ui.view().active);
}

#[path = "native_drag/touch.rs"]
mod touch;

#[test]
fn release_selects_the_nearest_target_accepting_the_final_operation() {
    struct Targets(Vec<&'static str>);
    impl HostView for Targets {
        fn show(&mut self, cx: &mut UiContext<'_>) {
            column(cx).width(160.).height(120.).children(|cx| {
                if cx.native_drop(&[DropFormat::Text], &[]).dropped.is_some() {
                    self.0.push("copy");
                }
                column(cx).width(120.).height(80.).children(|cx| {
                    if cx
                        .native_drop(&[DropFormat::Text], &[DropAction::Move])
                        .dropped
                        .is_some()
                    {
                        self.0.push("move");
                    }
                });
            });
        }
    }
    let mut ui = Tester::new(Targets(Vec::new()), 200, 160).unwrap();
    for (id, action) in [
        (1, DropAction::Copy),
        (2, DropAction::Move),
        (3, DropAction::Link),
    ] {
        let mut drop = offer(id, vec![DropFormat::Text], 30.);
        drop.proposed_action = Some(action);
        let accepted = ui
            .dispatch_event(UiEvent::NativeDrag(NativeDragEvent::RequestDrop(drop)))
            .unwrap()
            .native_drop
            .unwrap();
        if action == DropAction::Link {
            assert!(accepted.formats.is_empty());
        } else {
            assert_eq!(accepted.actions, [action]);
        }
        ui.dispatch_event(UiEvent::NativeDrag(NativeDragEvent::Drop {
            id,
            drop: Some(NativeDrop {
                data: vec![DropData::Text("test".into())],
                action: Some(action),
            }),
        }))
        .unwrap();
    }
    assert_eq!(ui.view().0, ["copy", "move"]);
}

#[test]
fn native_completion_checks_the_actions_offered_at_start() {
    use DropAction::{Copy, Link, Move};
    for (offered, changed, selected, allowed) in [
        (vec![], vec![Move], Some(Move), false),
        (vec![Move], vec![Copy], Some(Move), true),
        (vec![Copy, Link], vec![], Some(Link), true),
        (vec![Copy], vec![], None, true),
    ] {
        let mut ui = Tester::new(
            NativeSource {
                actions: offered,
                ..Default::default()
            },
            200,
            120,
        )
        .unwrap();
        ui.press_at(20., 20.).unwrap();
        let start = move_pressed(&mut ui, 30.).start_native_drag.unwrap();
        ui.update_view(|source| source.actions = changed).unwrap();
        let finished = UiEvent::NativeDrag(NativeDragEvent::Finished {
            id: start.id,
            outcome: NativeDragOutcome::Dropped(selected),
        });
        ui.dispatch_event(finished.clone()).unwrap();
        ui.dispatch_event(finished).unwrap();
        if allowed {
            assert_eq!(ui.view().outcomes, [NativeDragOutcome::Dropped(selected)]);
        } else {
            assert!(matches!(
                &ui.view().outcomes[..],
                [NativeDragOutcome::Failed(_)]
            ));
        }
        assert!(!ui.view().active);
    }
}

#[test]
fn transfer_provider_runs_only_for_a_read_and_gets_a_fresh_cache_each_drag() {
    use plico::transfer::{Data, Item, Representation, TEXT};
    use std::sync::{
        Arc,
        atomic::{AtomicUsize, Ordering::Relaxed},
    };
    let calls = Arc::new(AtomicUsize::new(0));
    let count = calls.clone();
    let source = Data::new([Item::new([Representation::lazy(TEXT, move || {
        Ok(vec![count.fetch_add(1, Relaxed) as u8])
    })
    .unwrap()])
    .unwrap()]);
    let mut ui = Tester::new(
        NativeSource {
            transfer: Some(source),
            ..Default::default()
        },
        200,
        120,
    )
    .unwrap();
    for drag in 0..3 {
        ui.press_at(20., 20.).unwrap();
        let request = move_pressed(&mut ui, 30.).start_native_drag.unwrap();
        assert_eq!(request.data.formats(), [TEXT]);
        if drag > 0 {
            for _ in 0..2 {
                assert_eq!(request.data.read(TEXT).unwrap(), [drag - 1]);
            }
        }
        ui.dispatch_event(UiEvent::NativeDrag(NativeDragEvent::Finished {
            id: request.id,
            outcome: NativeDragOutcome::Canceled,
        }))
        .unwrap();
        ui.release_at(30., 20.).unwrap();
        assert_eq!(calls.load(Relaxed), drag as usize);
    }
}
