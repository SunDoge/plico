use super::*;
use plico::widgets::{column, text};

#[test]
fn tracked_text_area_reports_scroll_and_restores_position_after_remount() {
    use plico_renderer::{GesturePhase, Point, WheelDeltaMode, WheelEvent};
    struct Area {
        text: plico::TextBuffer,
        scroll: plico::ScrollState,
        mounted: bool,
        displayed: plico::ScrollPosition,
    }
    impl HostView for Area {
        fn show(&mut self, cx: &mut plico::UiContext<'_>) {
            self.displayed = self.scroll.position();
            if self.mounted {
                plico::widgets::text_input(cx, "Notes", &self.text)
                    .key("notes")
                    .width(230.)
                    .height(115.)
                    .no_wrap()
                    .direction(plico::Direction::Rtl)
                    .track_scroll(&self.scroll);
            }
        }
    }

    let buffer = plico::TextBuffer::multiline();
    buffer.set(format!("{}\n", "שלום עולם ".repeat(50)).repeat(100).into());
    buffer.edit(plico::InputEdit::Home(false));
    let state = plico::ScrollState::default();
    state.scroll_to(45., 100.);
    let mut source = Source::new(Area {
        text: buffer.clone(),
        scroll: state.clone(),
        mounted: true,
        displayed: plico::ScrollPosition::default(),
    });
    let mut scene = Scene::new();
    let mut text = TextContext::new();
    let mut frame = |source: &mut Source<Area>| {
        source
            .render_frame(&mut scene, &mut text, (350, 210), 1.)
            .unwrap();
    };
    frame(&mut source);
    let first = state.position();
    assert!((first.offset[0] - 45.).abs() < 0.01);
    assert!((first.offset[1] - 100.).abs() < 1.);
    assert!(first.maximum[0] > 150. && first.maximum[1] > 250.);
    frame(&mut source);
    assert_eq!(source.view().displayed, first);
    let entity = source.engine.find(source.engine.root(), "notes").unwrap();
    let node = source.adapter.backend_id(entity).unwrap();
    let [left, top, _, _] = source.visual_bounds(node).unwrap();
    assert!(
        source
            .handle_event(UiEvent::Wheel(WheelEvent {
                position: Point {
                    x: f64::from(left + 30.),
                    y: f64::from(top + 36.)
                },
                delta_x: -35.,
                delta_y: 30.,
                delta_mode: WheelDeltaMode::Pixel,
                phase: GesturePhase::Changed,
                modifiers: plico::Modifiers::empty(),
            }))
            .handled
    );
    frame(&mut source);
    let after_wheel = state.position();
    assert!((after_wheel.offset[0] - 80.).abs() < 0.01);
    assert!((after_wheel.offset[1] - 130.).abs() < 1.);
    assert_eq!(buffer.selection_bytes(), (0, 0));
    frame(&mut source);
    assert_eq!(source.view().displayed, after_wheel);
    source.update(|view| view.mounted = false);
    frame(&mut source);
    assert_eq!(state.position(), after_wheel);
    source.update(|view| view.mounted = true);
    frame(&mut source);
    assert_eq!(state.position(), after_wheel);

    source.update(|view| view.scroll.scroll_to(f32::MAX, f32::MAX));
    frame(&mut source);
    let end = state.position();
    assert_eq!(end.offset, end.maximum);
    source.update(|view| view.scroll.scroll_to(f32::NAN, 0.));
    frame(&mut source);
    assert_eq!(state.position(), end);
    source.update(|view| view.scroll.scroll_to(0., 0.));
    frame(&mut source);
    assert_eq!(state.position().offset, [0.; 2]);

    source.update(|view| {
        view.text
            .set(format!("{}{}", "קצר\n".repeat(100), "שלום עולם ".repeat(75)).into());
        view.text.edit(plico::InputEdit::Home(false));
        view.scroll.scroll_to(0., 0.);
    });
    frame(&mut source);
    assert_eq!(state.position().maximum[0], 0.);
    source.update(|view| view.scroll.scroll_to(f32::MAX, f32::MAX));
    frame(&mut source);
    let end = state.position();
    assert!(end.maximum[0] > 100.);
    assert_eq!(end.offset, end.maximum);
}

#[test]
fn tracked_text_area_animates_retargets_and_yields_to_user_scroll() {
    use plico::{Animation, Easing, VirtualClock};
    use plico_renderer::{GesturePhase, Point, WheelDeltaMode, WheelEvent};
    use std::time::Duration;

    struct Area(plico::TextBuffer, plico::ScrollState);
    impl HostView for Area {
        fn show(&mut self, cx: &mut plico::UiContext<'_>) {
            plico::widgets::text_input(cx, "Notes", &self.0)
                .width(230.)
                .height(115.)
                .track_scroll(&self.1);
        }
    }

    let buffer = plico::TextBuffer::multiline();
    buffer.set("line\n".repeat(100).into());
    buffer.edit(plico::InputEdit::Home(false));
    let scroll = plico::ScrollState::default();
    let clock = VirtualClock::default();
    let mut source = Source::with_clock(Area(buffer, scroll.clone()), clock.clone());
    let mut text = TextContext::new();
    let mut scene = Scene::new();
    let mut frame = |source: &mut Source<Area>, ms| {
        clock.advance(Duration::from_millis(ms)).unwrap();
        source
            .render_frame(&mut scene, &mut text, (350, 210), 1.)
            .unwrap();
    };
    let check_y = |y: f32| {
        let actual = scroll.position().offset[1];
        assert!((actual - y).abs() < 0.01, "expected {y}, got {actual}");
    };
    frame(&mut source, 0);
    let linear = Animation::tween(Duration::from_millis(200), Easing::Linear);
    let delayed = Animation {
        delay: Duration::from_millis(50),
        ..linear
    };
    source.update(|view| view.1.animate_to(0., 200., delayed));
    frame(&mut source, 0);
    assert!(source.has_anim());
    frame(&mut source, 50);
    check_y(0.);
    frame(&mut source, 80);
    check_y(80.);
    source.update(|view| view.1.animate_to(0., 280., linear));
    frame(&mut source, 0);
    check_y(80.);
    frame(&mut source, 100);
    check_y(180.);

    assert!(
        source
            .handle_event(UiEvent::Wheel(WheelEvent {
                position: Point { x: 50., y: 50. },
                delta_x: 0.,
                delta_y: 20.,
                delta_mode: WheelDeltaMode::Pixel,
                phase: GesturePhase::Changed,
                modifiers: plico::Modifiers::empty(),
            }))
            .handled
    );
    frame(&mut source, 0);
    check_y(200.);
    frame(&mut source, 250);
    check_y(200.);

    source.update(|view| view.1.animate_to(0., 400., Animation::SMOOTH));
    frame(&mut source, 0);
    frame(&mut source, 60);
    assert!((200. ..400.).contains(&scroll.position().offset[1]));
    source.set_reduced_motion(true);
    frame(&mut source, 0);
    check_y(400.);
    source.update(|view| view.1.animate_to(0., f32::MAX, delayed));
    frame(&mut source, 0);
    assert_eq!(scroll.position().offset, scroll.position().maximum);
}

#[test]
fn animated_reveal_projects_the_inner_destination_into_its_outer_port() {
    use plico::{Animation, Easing, ScrollAlign, ScrollIntoViewOptions, VirtualClock};
    use plico_renderer::{GesturePhase, Point, WheelDeltaMode, WheelEvent};
    use std::time::Duration;

    #[derive(Default)]
    struct Nested(Option<ScrollIntoViewOptions>);
    impl HostView for Nested {
        fn show(&mut self, cx: &mut plico::UiContext<'_>) {
            let request = self.0.take();
            column(cx)
                .key("outer")
                .width(220.)
                .height(180.)
                .scroll_y(true)
                .children(|cx| {
                    column(cx).height(360.).shrink(0.).children(|_| {});
                    column(cx)
                        .key("inner")
                        .height(100.)
                        .shrink(0.)
                        .scroll_y(true)
                        .children(|cx| {
                            column(cx).height(260.).shrink(0.).children(|_| {});
                            column(cx)
                                .key("target")
                                .height(20.)
                                .shrink(0.)
                                .children(|cx| {
                                    if let Some(options) = request {
                                        cx.scroll_into_view_with(options);
                                        // A later default reveal cannot overwrite explicit options.
                                        cx.scroll_into_view();
                                    }
                                });
                            column(cx).height(220.).shrink(0.).children(|_| {});
                        });
                    column(cx).height(240.).shrink(0.).children(|_| {});
                });
        }
    }

    let clock = VirtualClock::default();
    let mut source = Source::with_clock(Nested::default(), clock.clone());
    let mut scene = Scene::new();
    let mut text = TextContext::new();
    let mut frame = |source: &mut Source<Nested>, ms| {
        clock.advance(Duration::from_millis(ms)).unwrap();
        source
            .render_frame(&mut scene, &mut text, (320, 240), 1.)
            .unwrap();
    };
    let offsets = |source: &Source<Nested>| {
        let outer = source.engine.find(source.engine.root(), "outer").unwrap();
        let inner = source.engine.find(outer, "inner").unwrap();
        [outer, inner].map(|entity| {
            let id = source.adapter.backend_id(entity).unwrap();
            source.adapter.placed[source.adapter.placed_indices[&id]]
                .scroll
                .offset[1]
        })
    };
    let center = ScrollIntoViewOptions {
        block: ScrollAlign::Center,
        animation: Some(Animation::tween(Duration::from_millis(200), Easing::Linear)),
        ..ScrollIntoViewOptions::default()
    };
    frame(&mut source, 0);
    assert_eq!(offsets(&source), [0., 0.]);
    source.update(|view| view.0 = Some(center));
    frame(&mut source, 0);
    assert!(source.has_anim());
    frame(&mut source, 100);
    assert_eq!(offsets(&source), [160., 110.]);
    // Asking for the same endpoint leaves the original clock running.
    source.update(|view| view.0 = Some(center));
    frame(&mut source, 0);
    frame(&mut source, 100);
    assert_eq!(offsets(&source), [320., 220.]);
    assert!(source.adapter.tracked_scroll_motions.is_empty());

    let end = ScrollIntoViewOptions {
        block: ScrollAlign::End,
        ..center
    };
    source.update(|view| view.0 = Some(end));
    frame(&mut source, 0);
    frame(&mut source, 100);
    assert_eq!(offsets(&source), [300., 200.]);
    // The inner port starts at 60. Scroll above it to take over the outer port.
    assert!(
        source
            .handle_event(UiEvent::Wheel(WheelEvent {
                position: Point { x: 50., y: 20. },
                delta_x: 0.,
                delta_y: 10.,
                delta_mode: WheelDeltaMode::Pixel,
                phase: GesturePhase::Changed,
                modifiers: plico::Modifiers::empty(),
            }))
            .handled
    );
    frame(&mut source, 100);
    assert_eq!(offsets(&source), [310., 180.]);

    source.set_reduced_motion(true);
    source.update(|view| view.0 = Some(end));
    frame(&mut source, 0);
    assert_eq!(offsets(&source), [280., 180.]);
    assert!(source.adapter.tracked_scroll_motions.is_empty());
}

#[test]
fn reveal_honors_logical_inline_alignment_and_keeps_independent_requests() {
    use plico::widgets::row;
    use plico::{Direction, ScrollAlign, ScrollIntoViewOptions};

    struct Ports(ScrollAlign);
    impl HostView for Ports {
        fn show(&mut self, cx: &mut plico::UiContext<'_>) {
            for (key, direction) in [("ltr", Direction::Ltr), ("rtl", Direction::Rtl)] {
                row(cx)
                    .key(key)
                    .width(200.)
                    .height(50.)
                    .shrink(0.)
                    .scroll_x(true)
                    .direction(direction)
                    .children(|cx| {
                        column(cx)
                            .width(230.)
                            .height(30.)
                            .shrink(0.)
                            .children(|_| {});
                        column(cx)
                            .key("target")
                            .width(40.)
                            .height(30.)
                            .shrink(0.)
                            .children(|cx| {
                                cx.scroll_into_view_with(ScrollIntoViewOptions {
                                    inline: self.0,
                                    ..ScrollIntoViewOptions::default()
                                });
                            });
                        column(cx)
                            .width(230.)
                            .height(30.)
                            .shrink(0.)
                            .children(|_| {});
                    });
            }
        }
    }

    let mut source = Source::new(Ports(ScrollAlign::Start));
    let mut text = TextContext::new();
    let boxes = |source: &Source<Ports>, key| {
        let port = source.engine.find(source.engine.root(), key).unwrap();
        let target = source.engine.find(port, "target").unwrap();
        [port, target].map(|entity| {
            source
                .visual_bounds(source.adapter.backend_id(entity).unwrap())
                .unwrap()
        })
    };
    source.prepare_layout(&mut text, (320, 240)).unwrap();
    let [port, target] = boxes(&source, "ltr");
    assert_eq!(target[0], port[0]);
    let [port, target] = boxes(&source, "rtl");
    assert_eq!(target[2], port[2]);

    source.update(|view| view.0 = ScrollAlign::End);
    source.prepare_layout(&mut text, (320, 240)).unwrap();
    let [port, target] = boxes(&source, "ltr");
    assert_eq!(target[2], port[2]);
    let [port, target] = boxes(&source, "rtl");
    assert_eq!(target[0], port[0]);
}

#[test]
fn tracked_layout_scrolls_in_logical_axes_and_restores_after_remount() {
    use plico::{Animation, Easing, ScrollState, VirtualClock};
    use plico_renderer::{GesturePhase, Point, WheelDeltaMode, WheelEvent};
    use std::time::Duration;

    struct Port {
        scroll: ScrollState,
        mounted: bool,
    }
    impl HostView for Port {
        fn show(&mut self, cx: &mut plico::UiContext<'_>) {
            if self.mounted {
                column(cx)
                    .width(220.)
                    .height(100.)
                    .direction(plico::Direction::Rtl)
                    .scroll_x(true)
                    .scroll_y(true)
                    .track_scroll(&self.scroll)
                    .children(|cx| {
                        column(cx)
                            .width(520.)
                            .height(620.)
                            .shrink(0.)
                            .children(|_| {});
                    });
            }
        }
    }

    let scroll = ScrollState::default();
    scroll.scroll_to(45., 80.);
    let clock = VirtualClock::default();
    let mut source = Source::with_clock(
        Port {
            scroll: scroll.clone(),
            mounted: true,
        },
        clock.clone(),
    );
    let mut scene = Scene::new();
    let mut text = TextContext::new();
    let mut frame = |source: &mut Source<Port>, ms| {
        clock.advance(Duration::from_millis(ms)).unwrap();
        source
            .render_frame(&mut scene, &mut text, (340, 210), 1.)
            .unwrap();
    };
    frame(&mut source, 0);
    assert_eq!(scroll.position().offset, [45., 80.]);
    assert_eq!(scroll.position().maximum, [300., 520.]);
    let linear = Animation::tween(Duration::from_millis(200), Easing::Linear);
    source.update(|view| view.scroll.animate_to(145., 240., linear));
    frame(&mut source, 0);
    assert!(source.has_anim());
    frame(&mut source, 100);
    assert_eq!(scroll.position().offset, [95., 160.]);
    assert!(
        source
            .handle_event(UiEvent::Wheel(WheelEvent {
                position: Point { x: 70., y: 50. },
                delta_x: 0.,
                delta_y: 20.,
                delta_mode: WheelDeltaMode::Pixel,
                phase: GesturePhase::Changed,
                modifiers: plico::Modifiers::empty(),
            }))
            .handled
    );
    frame(&mut source, 200);
    assert_eq!(scroll.position().offset, [95., 180.]);
    source.update(|view| view.mounted = false);
    frame(&mut source, 0);
    source.update(|view| view.mounted = true);
    frame(&mut source, 0);
    assert_eq!(scroll.position().offset, [95., 180.]);

    source.update(|view| view.scroll.animate_to(f32::MAX, f32::MAX, linear));
    frame(&mut source, 0);
    frame(&mut source, 80);
    source.set_reduced_motion(true);
    frame(&mut source, 0);
    assert_eq!(scroll.position().offset, scroll.position().maximum);
}

#[test]
fn tracked_virtual_lists_mount_destination_rows_in_the_same_frame() {
    use plico::widgets::{variable_virtual_list, virtual_list};
    use plico::{Animation, Easing, ScrollState, VirtualClock};
    use std::{ops::Range, time::Duration};

    struct List {
        scroll: ScrollState,
        variable: bool,
        rendered: Range<usize>,
    }
    impl HostView for List {
        fn show(&mut self, cx: &mut plico::UiContext<'_>) {
            let row = |cx: &mut plico::UiContext<'_>, _index: usize| {
                column(cx).height(20.).shrink(0.).children(|_| {});
            };
            self.rendered = if self.variable {
                variable_virtual_list(cx, 100, 20.)
                    .height(120.)
                    .track_scroll(&self.scroll)
                    .rows(|index| index as u64, row)
                    .rendered
            } else {
                virtual_list(cx, 100, 20.)
                    .height(120.)
                    .track_scroll(&self.scroll)
                    .rows(|index| index as u64, row)
                    .rendered
            };
        }
    }

    for variable in [false, true] {
        let scroll = ScrollState::default();
        scroll.scroll_to(0., 800.);
        let clock = VirtualClock::default();
        let mut source = Source::with_clock(
            List {
                scroll: scroll.clone(),
                variable,
                rendered: 0..0,
            },
            clock.clone(),
        );
        let mut scene = Scene::new();
        let mut text = TextContext::new();
        let mut frame = |source: &mut Source<List>| {
            source
                .render_frame(&mut scene, &mut text, (340, 210), 1.)
                .unwrap();
            assert!(source.view().rendered.len() < 20);
        };
        frame(&mut source);
        assert_eq!(scroll.position().offset[1], 800.);
        assert!(source.view().rendered.contains(&40));
        source.update(|view| {
            view.scroll.animate_to(
                0.,
                1600.,
                Animation::tween(Duration::from_millis(200), Easing::Linear),
            )
        });
        frame(&mut source);
        clock.advance(Duration::from_millis(100)).unwrap();
        frame(&mut source);
        assert_eq!(scroll.position().offset[1], 1200.);
        assert!(source.view().rendered.contains(&60));
        clock.advance(Duration::from_millis(100)).unwrap();
        frame(&mut source);
        assert_eq!(scroll.position().offset[1], 1600.);
        assert!(source.view().rendered.contains(&80));
        source.update(|view| view.scroll.scroll_to(0., f32::MAX));
        frame(&mut source);
        assert_eq!(scroll.position().offset[1], 1880.);
        assert!(source.view().rendered.contains(&99));
    }
}

#[test]
fn native_input_undo_uses_event_time_and_preserves_ime_and_paste_boundaries() {
    use plico_renderer::{ImeEvent, platform::EffectPayload};
    use std::time::Duration;

    struct Field(plico::TextBuffer);
    impl HostView for Field {
        fn show(&mut self, cx: &mut plico::UiContext<'_>) {
            plico::widgets::text_input(cx, "Notes", &self.0)
                .autofocus(true)
                .width(240.);
        }
    }
    let buffer = plico::TextBuffer::new();
    let clock = plico::VirtualClock::default();
    let mut source = Source::with_clock(Field(buffer.clone()), clock.clone());
    let mut text = TextContext::new();
    source.build_frame(&mut text, 320, 180);
    let primary = if cfg!(target_os = "macos") {
        plico::Modifiers::META
    } else {
        plico::Modifiers::CONTROL
    };
    let key = |key, modifiers| {
        UiEvent::Key(plico::KeyEvent::logical(
            plico::KeyPhase::Down,
            key,
            modifiers,
        ))
    };
    let read = || buffer.text().unwrap();
    source.handle_event(UiEvent::TextInput("a".into()));
    clock.advance(Duration::from_millis(120)).unwrap();
    source.handle_event(UiEvent::TextInput("b".into()));
    source.handle_event(UiEvent::Paste("X".into()));
    source.handle_event(UiEvent::Ime(ImeEvent::Preedit {
        text: "😀語".into(),
        cursor: Some((4, 7)),
    }));
    let composing = source.ime_state().unwrap();
    assert_eq!(composing.marked_range_utf16, Some(3..6));
    assert_eq!(composing.selection_utf16, 5..6);
    assert_eq!(composing.surrounding_text, "abX");
    assert_eq!(composing.surrounding_cursor, 3);
    source.handle_event(UiEvent::Ime(ImeEvent::Commit("語".into())));
    assert_eq!(source.ime_state().unwrap().marked_range_utf16, None);
    source.handle_event(UiEvent::Ime(ImeEvent::Preedit {
        text: "canceled".into(),
        cursor: None,
    }));
    source.handle_event(UiEvent::Ime(ImeEvent::Disabled));
    assert_eq!(read(), "abX語");
    for expected in ["abX", "ab", ""] {
        let response = source.handle_event(key("z", primary));
        assert!(response.handled && response.consume_key_text);
        assert_eq!(read(), expected);
    }
    assert!(!buffer.can_undo());
    source.handle_event(key("z", primary | plico::Modifiers::SHIFT));
    assert_eq!(read(), "ab");
    source.handle_event(key("y", primary));
    assert_eq!(read(), "abX");
    assert!(
        source
            .handle_event(key("F10", plico::Modifiers::SHIFT))
            .handled
    );
    let request = source.take_effect().unwrap();
    let EffectPayload::ContextMenuShow(menu) = &request.payload else {
        panic!("expected edit menu")
    };
    assert_eq!(
        menu.items.iter().any(|item| matches!(item, plico::ContextMenuItem::Item { id, enabled: true, .. } if id == "undo")),
        cfg!(target_os = "windows"),
    );
}

#[test]
fn read_only_text_input_preserves_selection_and_rejects_pending_edits() {
    use plico::widgets::text_input;
    use plico_renderer::{
        ImeEvent, SemanticAction, SemanticRole,
        platform::{ContextMenuItem, EffectCompletion, EffectPayload, EffectResult},
    };

    struct Field {
        buffer: plico::TextBuffer,
        read_only: bool,
    }
    impl HostView for Field {
        fn show(&mut self, cx: &mut plico::UiContext<'_>) {
            text_input(cx, "Contents", &self.buffer)
                .key("field")
                .width(240.)
                .height(64.)
                .read_only(self.read_only)
                .autofocus(true);
        }
    }

    let buffer = plico::TextBuffer::multiline();
    buffer.set("Alpha\nBeta".to_owned().into());
    buffer.edit(plico::InputEdit::SelectAll);
    let mut source = Source::new(Field {
        buffer: buffer.clone(),
        read_only: false,
    });
    let mut scene = Scene::new();
    let mut text = TextContext::new();
    let mut frame = |source: &mut Source<Field>| {
        source
            .render_frame(&mut scene, &mut text, (320, 180), 1.)
            .unwrap();
    };
    let key = |key, mods| UiEvent::Key(plico::KeyEvent::logical(plico::KeyPhase::Down, key, mods));
    let primary = if cfg!(target_os = "macos") {
        plico::Modifiers::META
    } else {
        plico::Modifiers::CONTROL
    };
    let menu_key = || key("F10", plico::Modifiers::SHIFT);
    let select =
        |source: &mut Source<Field>, request: plico_renderer::EffectRequest, command: &str| {
            source.complete_effect(EffectCompletion {
                id: request.id,
                op: request.payload.op(),
                result: EffectResult::ContextMenuSelection(Some(command.into())),
            });
        };

    frame(&mut source);
    let entity = source.focused().unwrap();
    assert!(source.ime_state().is_some());
    assert!(source.handle_event(menu_key()).handled);
    let editable_menu = source.take_effect().unwrap();
    select(&mut source, editable_menu, "paste");
    let pending_paste = source.take_effect().unwrap();
    assert_eq!(pending_paste.payload, EffectPayload::ClipboardRead);
    source.handle_event(UiEvent::Ime(ImeEvent::Preedit {
        text: "marked".into(),
        cursor: None,
    }));
    assert!(buffer.is_composing());

    source.update(|field| field.read_only = true);
    frame(&mut source);
    assert_eq!(source.focused(), Some(entity));
    assert!(!buffer.is_composing());
    assert!(source.ime_state().is_none() && source.input_anchor().is_none());
    let semantics = source.semantics();
    let field = semantics
        .node_by_role(SemanticRole::TextInput, "Contents", None)
        .unwrap();
    assert!(field.states.read_only && field.states.multiline && !field.disabled);
    assert!(!source.handle_semantic_action(SemanticAction::Increment { target: field.id }));
    source.complete_effect(EffectCompletion {
        id: pending_paste.id,
        op: pending_paste.payload.op(),
        result: EffectResult::ClipboardText(Some("late paste".into())),
    });
    for event in [
        key("x", primary),
        key("v", primary),
        key("Delete", plico::Modifiers::empty()),
        key("Backspace", plico::Modifiers::empty()),
        key("Enter", plico::Modifiers::empty()),
        UiEvent::TextInput("typed".into()),
        UiEvent::Paste("pasted".into()),
        UiEvent::Ime(ImeEvent::Commit("committed".into())),
        UiEvent::Ime(ImeEvent::Preedit {
            text: "marked".into(),
            cursor: None,
        }),
        UiEvent::Ime(ImeEvent::DeleteSurrounding {
            before_bytes: 1,
            after_bytes: 1,
        }),
    ] {
        assert!(source.handle_event(event).clipboard.is_none());
    }
    assert_eq!(buffer.text().as_deref(), Some("Alpha\nBeta"));
    assert!(!buffer.is_composing());
    assert_eq!(buffer.submitted_count(), 0);
    assert!(source.handle_event(menu_key()).handled);
    let request = source.take_effect().unwrap();
    let EffectPayload::ContextMenuShow(menu) = &request.payload else {
        panic!("expected an edit menu")
    };
    let commands = menu
        .items
        .iter()
        .filter_map(|item| match item {
            ContextMenuItem::Item { id, .. } => Some(id.as_str()),
            _ => None,
        })
        .collect::<Vec<_>>();
    assert_eq!(commands, ["copy", "selectAll"]);
    select(&mut source, request, "cut");
    assert!(source.take_effect().is_none());
    buffer.edit(plico::InputEdit::End(false));
    assert!(
        source
            .handle_event(key("ArrowLeft", plico::Modifiers::SHIFT))
            .handled
    );
    let copy = source.handle_event(key("c", primary)).clipboard;
    assert_eq!(
        copy,
        Some(plico_renderer::ClipboardRequest::Write("a".into()))
    );

    buffer.set("Updated by app".to_owned().into());
    frame(&mut source);
    assert_eq!(buffer.text().as_deref(), Some("Updated by app"));
    source.update(|field| field.read_only = false);
    frame(&mut source);
    assert_eq!(source.focused(), Some(entity));
    assert!(source.ime_state().is_some());
    assert!(source.handle_event(UiEvent::TextInput("!".into())).handled);
    assert_eq!(buffer.text().as_deref(), Some("Updated by app!"));
}

#[test]
fn text_input_context_menu_preserves_selection_and_scopes_paste_to_the_original_field() {
    use plico::widgets::text_input;
    use plico_renderer::{
        Point, PointerButton, PointerEvent, PointerPhase,
        platform::{ContextMenuItem, EffectCompletion, EffectPayload, EffectResult},
    };

    struct Inputs {
        plain: plico::TextBuffer,
        password: plico::TextBuffer,
    }
    impl HostView for Inputs {
        fn show(&mut self, cx: &mut plico::UiContext<'_>) {
            column(cx)
                .key("fields")
                .gap(12.)
                .padding(8.)
                .children(|cx| {
                    text_input(cx, "Plain", &self.plain)
                        .key("plain")
                        .width(220.)
                        .placeholder("Plain");
                    text_input(cx, "Secret", &self.password)
                        .key("secret")
                        .width(220.)
                        .placeholder("Secret");
                });
        }
    }

    let plain = plico::TextBuffer::new();
    plain.set(zeroize::Zeroizing::new("abcdef".into()));
    plain.edit(plico::InputEdit::SelectAll);
    let password = plico::TextBuffer::secret();
    password.set(zeroize::Zeroizing::new("sëcret".into()));
    password.edit(plico::InputEdit::SelectAll);
    let mut source = Source::new(Inputs {
        plain: plain.clone(),
        password: password.clone(),
    });
    let mut text = TextContext::new();
    let mut scene = Scene::new();
    source
        .render_frame(&mut scene, &mut text, (320, 160), 1.)
        .unwrap();

    let field_position = |name: &'static str| {
        let fields = source.engine.find(source.engine.root(), "fields").unwrap();
        let entity = source.engine.find(fields, name).unwrap();
        let [left, top, _, bottom] = source
            .adapter
            .visual_bounds(source.adapter.backend_id(entity).unwrap())
            .unwrap();
        Point {
            x: f64::from(left) + 16.,
            y: f64::from(top + bottom) / 2.,
        }
    };
    let (plain_position, secret_position) = (field_position("plain"), field_position("secret"));
    let pointer = |position, button| {
        UiEvent::Pointer(PointerEvent {
            phase: PointerPhase::Down,
            position,
            button: Some(button),
            buttons: if button == PointerButton::Primary {
                1
            } else {
                2
            },
            modifiers: plico::Modifiers::empty(),
            properties: Default::default(),
        })
    };
    let selected = |request: plico_renderer::EffectRequest, command: &str| EffectCompletion {
        id: request.id,
        op: request.payload.op(),
        result: EffectResult::ContextMenuSelection(Some(command.into())),
    };
    let enabled = |items: &[ContextMenuItem], command: &str| {
        items.iter().find_map(|item| match item {
            ContextMenuItem::Item { id, enabled, .. } if id == command => Some(*enabled),
            _ => None,
        })
    };

    assert!(
        source
            .handle_event(pointer(plain_position, PointerButton::Secondary))
            .handled
    );
    assert_eq!(plain.selection_bytes(), (6, 0));
    let request = source.take_effect().unwrap();
    let EffectPayload::ContextMenuShow(menu) = &request.payload else {
        panic!("expected edit menu")
    };
    assert_eq!(enabled(&menu.items, "cut"), Some(true));
    source.handle_event(UiEvent::Focus(false));
    source.complete_effect(selected(request, "cut"));
    assert_eq!(plain.text().as_deref(), Some(""));
    assert_eq!(
        source.take_effect().unwrap().payload,
        EffectPayload::ClipboardWrite {
            text: "abcdef".into()
        }
    );
    source.handle_event(UiEvent::Focus(true));
    source
        .render_frame(&mut scene, &mut text, (320, 160), 1.)
        .unwrap();

    let menu_key = || {
        UiEvent::Key(plico::KeyEvent::logical(
            plico::KeyPhase::Down,
            "F10",
            plico::Modifiers::SHIFT,
        ))
    };
    assert!(source.handle_event(menu_key()).handled);
    let menu = source.take_effect().unwrap();
    source.complete_effect(selected(menu, "paste"));
    let request = source.take_effect().unwrap();
    assert_eq!(request.payload, EffectPayload::ClipboardRead);
    assert!(
        source
            .handle_event(pointer(secret_position, PointerButton::Primary))
            .handled
    );
    source.complete_effect(EffectCompletion {
        id: request.id,
        op: request.payload.op(),
        result: EffectResult::ClipboardText(Some("unrelated paste".into())),
    });
    assert_eq!(plain.text().as_deref(), Some(""));
    assert!(password.with_value(|value| value == "sëcret"));

    password.edit(plico::InputEdit::SelectAll);
    assert!(
        source
            .handle_event(pointer(secret_position, PointerButton::Secondary))
            .handled
    );
    let request = source.take_effect().unwrap();
    let EffectPayload::ContextMenuShow(menu) = &request.payload else {
        panic!("expected password menu")
    };
    assert_eq!(enabled(&menu.items, "copy"), Some(false));
    assert_eq!(enabled(&menu.items, "cut"), Some(false));
    assert_eq!(enabled(&menu.items, "paste"), Some(true));
    source.complete_effect(selected(request, "copy"));
    assert!(source.take_effect().is_none());
    assert!(password.with_value(|value| value == "sëcret"));
}

#[test]
fn retained_scene_rerasterizes_at_exact_scale_when_motion_stops() {
    use plico_renderer::paragraph::{
        NativeParagraph, ParagraphEngine, ParagraphError, ParagraphMetrics, ParagraphRequest,
    };
    use std::rc::Rc;
    struct NativeText;
    impl NativeParagraph for NativeText {
        fn metrics(&self) -> ParagraphMetrics {
            ParagraphMetrics {
                width: 80.,
                height: 20.,
                ..Default::default()
            }
        }
        fn hit_test(&self, _: f32, _: f32) -> usize {
            0
        }
        fn selection_rects(&self, _: std::ops::Range<usize>) -> Vec<[f32; 4]> {
            Vec::new()
        }
    }
    impl ParagraphEngine for NativeText {
        fn name(&self) -> &'static str {
            "Test text"
        }
        fn layout(
            &mut self,
            _: Arc<ParagraphRequest>,
        ) -> Result<Rc<dyn NativeParagraph>, ParagraphError> {
            Ok(Rc::new(NativeText))
        }
        fn register_font(&mut self, _: &FontAsset) {}
        fn clear(&mut self) {}
    }
    struct Scaled(f32);
    impl HostView for Scaled {
        fn show(&mut self, ui: &mut plico::UiContext<'_>) {
            column(ui).scale(self.0, self.0).children(|ui| {
                text(ui, "Scale watch");
            });
        }
    }
    let mut source = Source::new(Scaled(1.));
    let mut text = TextContext::new();
    text.set_paragraph_engine(Box::new(NativeText));
    let mut scene = Scene::new();
    let mut paint = |source: &mut Source<Scaled>| {
        source
            .render_frame(&mut scene, &mut text, (320, 200), 1.)
            .unwrap();
        scene
            .commands
            .iter()
            .find_map(|command| match command {
                plico_renderer::PaintCommand::Paragraph { request, transform } => {
                    Some((request.raster_scale_hint, *transform))
                }
                _ => None,
            })
            .unwrap()
    };
    assert!(paint(&mut source).0.is_none());
    source.update(|view| view.0 = 1.14);
    let (motion, transform) = paint(&mut source);
    assert!(motion.unwrap() >= 1.14);
    assert!(source.has_anim());
    let (rest, settled_transform) = paint(&mut source);
    assert_eq!(rest, None);
    assert_eq!(transform, settled_transform);
    assert!(!source.has_anim());

    let mut parts = plico_renderer::scene::SceneParts::default();
    let mut scratch = plico_renderer::scene::SceneScratch::default();
    let mut paint_fragments = |source: &mut Source<Scaled>, dirty| {
        source.prepare_layout(&mut text, (320, 200)).unwrap();
        plico_renderer::scene::patch_presented_scene(
            &mut scene,
            &source.adapter.placed,
            &[],
            &mut text,
            (320, 200),
            peniko::Color::TRANSPARENT,
            1.,
            &mut parts,
            &mut scratch,
            dirty,
            &[],
        );
        let bucketed = scene.flattened().commands.iter().any(|command| {
            matches!(
                command,
                plico_renderer::PaintCommand::Paragraph { request, .. }
                    if request.raster_scale_hint.is_some()
            )
        });
        (bucketed, scratch.text_raster_needs_frame())
    };
    assert_eq!(paint_fragments(&mut source, None), (false, false));
    source.update(|view| view.0 = 1.22);
    assert_eq!(paint_fragments(&mut source, None), (true, true));
    let unchanged = HashSet::new();
    assert_eq!(
        paint_fragments(&mut source, Some(&unchanged)),
        (false, false)
    );
}

#[test]
fn checked_frames_return_declaration_errors_without_side_channels() {
    struct DuplicateKeys;

    impl HostView for DuplicateKeys {
        fn show(&mut self, ui: &mut plico::UiContext<'_>) {
            text(ui, "First").key("duplicate");
            text(ui, "Second").key("duplicate");
        }
    }

    let mut source = Source::new(DuplicateKeys);
    let mut text = TextContext::new();
    assert!(source.try_build_frame(&mut text, 320, 200).is_err());

    source.request_rebuild();
    let error = source.try_prepare_for_event(&mut text).unwrap_err();
    assert!(error.to_string().contains("duplicate UI key"));

    let mut scene = Scene::new();
    let error =
        FrameSource::render_frame(&mut source, &mut scene, &mut text, (320, 200), 1.).unwrap_err();
    assert!(error.to_string().contains("duplicate UI key"));
}

#[test]
fn public_frame_stats_correlate_runtime_work_and_clear_it_on_retained_frames() {
    struct Label;

    impl HostView for Label {
        fn show(&mut self, ui: &mut plico::UiContext<'_>) {
            text(ui, "Frame diagnostics");
        }
    }

    let mut source = Source::new(Label);
    let mut text = TextContext::new();
    let mut scene = Scene::new();
    source
        .render_frame(&mut scene, &mut text, (320, 200), 1.0)
        .unwrap();

    let mut stats = plico_renderer::FrameStats::default();
    source.augment_frame_stats(&mut stats);
    assert!(stats.declaration_passes > 0);
    assert!(stats.layout_runs > 0);
    assert!(stats.flatten_visits > 0);
    assert_eq!(stats.scene_commands, scene.commands.len() as u64);
    assert!(!stats.scene_reused);

    source
        .render_frame(&mut scene, &mut text, (320, 200), 1.0)
        .unwrap();
    source.augment_frame_stats(&mut stats);
    assert_eq!(stats.sample_declaration_ms, 0.0);
    assert_eq!(stats.sample_sync_ms, 0.0);
    assert_eq!(stats.sample_backend_ms, 0.0);
    assert_eq!(stats.declaration_passes, 0);
    assert_eq!(stats.layout_runs, 0);
    assert_eq!(stats.flatten_visits, 0);
    assert_eq!(stats.scene_commands, scene.commands.len() as u64);
    assert!(stats.scene_reused);
}

#[test]
fn paint_animation_reuses_large_static_subtree() {
    use plico::prelude::*;

    struct Animated;
    impl HostView for Animated {
        #[component]
        fn show(&mut self, cx: &mut UiContext<'_>) {
            column(cx)
                .width_percent(100.)
                .height_percent(100.)
                .children(|cx| {
                    column(cx)
                        .absolute(0., 0.)
                        .width(64.)
                        .height(180.)
                        .children(|cx| {
                            for index in 0usize..160 {
                                cx.keyed(index, |cx| {
                                    column(cx)
                                        .absolute(0., index as f32)
                                        .width(8.)
                                        .height(1.)
                                        .background(Color::Literal(0xffffff))
                                        .children(|_| {});
                                });
                            }
                        });
                    column(cx)
                        .absolute(20., 0.)
                        .width(24.)
                        .height(16.)
                        .children(|cx| {
                            cx.draw_animated(|time| {
                                let mut drawing = plico::drawing::Drawing::default();
                                let x = time.as_secs_f64() * 8.;
                                drawing.fill_rounded_rect(
                                    plico::drawing::Rect::new(x, 0., x + 8., 8.)
                                        .to_rounded_rect(1.),
                                    Color::Literal(0x000000),
                                );
                                drawing
                            });
                        });
                });
        }
    }

    let clock = plico::VirtualClock::default();
    let mut source = Source::with_clock(Animated, clock.clone());
    let mut text = TextContext::new();
    let mut scene = Scene::new();
    for _ in 0..4 {
        source
            .render_frame(&mut scene, &mut text, (320, 200), 1.)
            .unwrap();
        clock.advance(std::time::Duration::from_millis(16)).unwrap();
    }
    let previous = scene.flattened();
    clock
        .advance(std::time::Duration::from_millis(500))
        .unwrap();
    source
        .render_frame(&mut scene, &mut text, (320, 200), 1.)
        .unwrap();
    let current = scene.flattened();
    let stats = source.frame_diagnostics().backend;
    assert_eq!(stats.layout_runs, 0);
    assert_eq!(stats.paint_patches, 1);
    assert!(
        stats.scene_parts_reused > 0,
        "placed={}, redeclared={}, revision={}, rebuilt={}, previous_commands={}, commands={}",
        source.adapter.placed.len(),
        !source.declarations_reused,
        source.revision,
        stats.scene_parts_rebuilt,
        previous.commands.len(),
        current.commands.len()
    );
    assert!(stats.scene_parts_rebuilt < 10);
    assert_ne!(previous.commands, current.commands);
}

#[test]
fn loading_indicator_updates_paint_without_redeclaring_or_relaying_out() {
    struct Loading(bool);

    impl HostView for Loading {
        fn show(&mut self, ui: &mut plico::UiContext<'_>) {
            plico::widgets::loading_indicator(
                ui,
                plico::widgets::LoadingKind::Morph,
                "Working",
                plico::widgets::LoadingOptions {
                    paused: self.0,
                    duration: std::time::Duration::from_secs(1),
                    ..Default::default()
                },
            );
        }
    }

    let clock = plico::VirtualClock::default();
    let mut source = Source::with_clock(Loading(false), clock.clone());
    let mut text = TextContext::new();
    let mut scene = Scene::new();
    let sample = |source: &mut Source<Loading>, scene: &mut Scene, text: &mut TextContext| {
        source.render_frame(scene, text, (320, 200), 1.).unwrap();
        scene.commands.clone()
    };
    sample(&mut source, &mut scene, &mut text);
    let start = sample(&mut source, &mut scene, &mut text);
    assert!(source.has_anim());
    clock
        .advance(std::time::Duration::from_millis(250))
        .unwrap();
    let moving = sample(&mut source, &mut scene, &mut text);
    assert_ne!(start, moving);
    let mut stats = plico_renderer::FrameStats::default();
    source.augment_frame_stats(&mut stats);
    assert_eq!(stats.declaration_passes, 0);
    assert_eq!(stats.layout_runs, 0);
    assert_eq!(stats.flatten_visits, 0);
    let diagnostics = source.frame_diagnostics();
    assert_eq!(diagnostics.backend.sync_visits, 0);
    assert_eq!(diagnostics.backend.paint_patches, 1);

    source.update(|view| view.0 = true);
    assert_eq!(moving, sample(&mut source, &mut scene, &mut text));
    assert!(!source.has_anim());
    clock
        .advance(std::time::Duration::from_millis(200))
        .unwrap();
    assert_eq!(moving, sample(&mut source, &mut scene, &mut text));

    source.update(|view| view.0 = false);
    assert_eq!(moving, sample(&mut source, &mut scene, &mut text));
    assert!(source.has_anim());
    clock
        .advance(std::time::Duration::from_millis(250))
        .unwrap();
    assert_ne!(moving, sample(&mut source, &mut scene, &mut text));

    source.set_display_preferences(plico::DisplayPreferences {
        reduce_motion: true,
        ..Default::default()
    });
    let reduced = sample(&mut source, &mut scene, &mut text);
    assert!(!source.has_anim());
    clock
        .advance(std::time::Duration::from_millis(250))
        .unwrap();
    assert_eq!(reduced, sample(&mut source, &mut scene, &mut text));
}

#[test]
fn measured_layout_schedules_one_followup_frame() {
    #[derive(Default)]
    struct Measured(Option<[f32; 2]>);
    impl HostView for Measured {
        fn show(&mut self, ui: &mut plico::UiContext<'_>) {
            column(ui).width(80.).height(40.).children(|ui| {
                self.0 = ui.layout_size();
            });
        }
    }
    let mut source = Source::new(Measured::default());
    let mut text = TextContext::new();
    let mut scene = Scene::new();
    source
        .render_frame(&mut scene, &mut text, (320, 200), 1.)
        .unwrap();
    assert!(source.has_anim());
    source
        .render_frame(&mut scene, &mut text, (320, 200), 1.)
        .unwrap();
    assert_eq!(source.view().0, Some([80., 40.]));
    assert!(!source.has_anim());
}

#[test]
fn scale_changes_refresh_memoized_pixel_observers_and_keep_idle_frames_retained() {
    struct PixelProbe {
        scales: Vec<f64>,
        observe: bool,
    }
    impl HostView for PixelProbe {
        fn show(&mut self, cx: &mut plico::UiContext<'_>) {
            cx.memo((), |cx| {
                if self.observe {
                    self.scales.push(cx.device_scale());
                }
                text(cx, "Pixels");
            });
        }
    }
    let mut scene = Scene::new();
    let mut text = TextContext::new();
    for observe in [false, true] {
        let mut source = Source::new(PixelProbe {
            scales: Vec::new(),
            observe,
        });
        let mut render = |scale| {
            source
                .render_frame(&mut scene, &mut text, (160, 80), scale)
                .unwrap();
            source.batch_stats().declaration_batches
        };
        let first = render(1.);
        assert_eq!(render(1.), first);
        let next = render(1.75);
        assert_eq!(next, first + usize::from(observe));
        assert_eq!(render(1.75), next);
        if observe {
            assert_eq!(source.view().scales, [1., 1.75]);
        }
    }
}

#[test]
fn ime_opt_out_ignores_composition_and_preserves_typing_and_paste() {
    use plico_renderer::{ImeEvent, WidgetImePurpose};

    struct Password {
        buffer: plico::TextBuffer,
        ime_enabled: bool,
        visible: bool,
    }

    impl HostView for Password {
        fn show(&mut self, cx: &mut plico::UiContext<'_>) {
            plico::widgets::text_input(cx, "Password", &self.buffer)
                .autofocus(true)
                .ime_enabled(self.ime_enabled)
                .password_visible(self.visible);
        }
    }

    let buffer = plico::TextBuffer::secret();
    let mut source = Source::new(Password {
        buffer: buffer.clone(),
        ime_enabled: true,
        visible: false,
    });
    let mut scene = Scene::new();
    let mut text = TextContext::new();
    let mut frame = |source: &mut Source<Password>| {
        source
            .render_frame(&mut scene, &mut text, (320, 180), 1.)
            .unwrap();
    };
    frame(&mut source);
    assert_eq!(
        source.ime_state().unwrap().purpose,
        WidgetImePurpose::Password
    );
    source.handle_event(UiEvent::Ime(ImeEvent::Preedit {
        text: "候補".into(),
        cursor: None,
    }));
    assert!(buffer.is_composing());
    source.update(|view| view.ime_enabled = false);
    frame(&mut source);
    assert!(!buffer.is_composing());

    for visible in [false, true] {
        source.update(|view| view.visible = visible);
        frame(&mut source);
        assert!(source.ime_state().is_none());
        assert!(source.input_anchor().is_none());
        assert!(source.has_focused_text_input());
        let response = source.handle_event(UiEvent::Ime(ImeEvent::Commit("discarded".into())));
        assert!(response.handled);
        assert_eq!(response.text_input, Some(false));
        let response = source.handle_event(UiEvent::TextInput("direct".into()));
        assert!(response.handled);
        assert_eq!(response.text_input, Some(false));
        source.handle_event(UiEvent::Paste("貼".into()));
    }
    assert!(buffer.with_value(|value| value == "direct貼direct貼"));
}
