use plico::prelude::*;
use plico::{EmbeddedViewKey, UiContext};
use plico_renderer::{FrameSource, TextContext};
use plico_runtime::{HostView, Source};

fn page() -> EmbeddedViewKey {
    EmbeddedViewKey::from_parts(1, 1).unwrap()
}

#[derive(Default)]
struct Preview {
    hide: bool,
    disabled_copy: bool,
    clip: bool,
    dialog: ModalState,
}

impl HostView for Preview {
    fn show(&mut self, cx: &mut UiContext<'_>) {
        if self.hide {
            return;
        }
        if self.disabled_copy {
            column(cx)
                .absolute(2., 2.)
                .width(28.)
                .height(28.)
                .disabled(true)
                .embed_native_view(page())
                .end();
        }
        column(cx)
            .absolute(20., 30.)
            .width(200.)
            .height(110.)
            .clip(self.clip)
            .children(|cx| {
                column(cx)
                    .absolute(10., 10.)
                    .width(160.)
                    .height(100.)
                    .padding(8.)
                    .radius(16.)
                    .scale(1.25, 1.25)
                    .opacity(0.8)
                    .embed_native_view(page())
                    .children(|cx| {
                        button_base(cx, "Native button")
                            .absolute(20., 16.)
                            .width(36.)
                            .height(20.)
                            .children(|_| {});
                        text(cx, "Badge").absolute(100., 16.);
                    });
            });
        modal(cx, &mut self.dialog).title("Modal").children(|cx| {
            text(cx, "Dialog content");
        });
    }
}

#[test]
fn embedded_view_preserves_layout_viewport_and_projects_rounded_content_and_clipping() {
    let mut source = Source::new(Preview {
        clip: true,
        ..Default::default()
    });
    let mut text = TextContext::new();
    source.try_build_frame(&mut text, 320, 240).unwrap();
    let placements = source.embedded_view_placements(2.);
    assert_eq!(placements.len(), 1);
    let placement = &placements[0];
    assert_eq!(placement.key, page());
    assert_eq!(placement.layout_size, [144., 84.]);
    assert_eq!(placement.frame, [20., 37.5, 200., 142.5]);
    assert_eq!(placement.clip, [20., 37.5, 200., 140.]);
    assert_eq!(placement.radii, [8.; 4]);
    assert_eq!(placement.opacity, 0.8);
    assert!(placement.interactive);
    assert_eq!(placement.covers.len(), 2);
    let [left, top, right, bottom] = placement.covers[0];
    assert!((right - left - 45.).abs() < 0.01 && (bottom - top - 25.).abs() < 0.01);
}

#[test]
fn active_copy_wins_over_exit_and_omission_hides_the_page() {
    let mut source = Source::new(Preview {
        disabled_copy: true,
        ..Default::default()
    });
    let mut text = TextContext::new();
    source.try_build_frame(&mut text, 320, 240).unwrap();
    let placements = source.embedded_view_placements(1.);
    assert_eq!(placements.len(), 1);
    assert_eq!(placements[0].layout_size, [144., 84.]);
    assert!(placements[0].interactive);

    source.update(|view| view.hide = true);
    source.try_build_frame(&mut text, 320, 240).unwrap();
    assert!(source.embedded_view_placements(1.).is_empty());
}

#[test]
fn modal_keeps_the_page_visible_but_blocks_its_pointer_region() {
    let mut source = Source::new(Preview::default());
    let mut text = TextContext::new();
    source.try_build_frame(&mut text, 320, 240).unwrap();
    source.set_embedded_view_tab_stops(&[page()]);
    source.update(|view| view.dialog.open());
    source.try_build_frame(&mut text, 320, 240).unwrap();
    let placements = source.embedded_view_placements(1.);
    assert_eq!(placements.len(), 1);
    assert!(!placements[0].interactive);
    assert_eq!(placements[0].covers, vec![placements[0].clip]);
    assert!(
        source
            .semantics()
            .exposed_nodes()
            .iter()
            .all(|node| node.states.embedded_view.is_none())
    );
    // Until this frame is presented, the host may still report the previous
    // frame's tab stops. Modal routing must already block the browser.
    assert!(
        source
            .handle_event(tab(false))
            .embedded_view_focus
            .is_none()
    );
    assert!(
        source
            .handle_event(plico_renderer::UiEvent::EmbeddedViewTabExit(
                plico_renderer::platform::EmbeddedViewFocus {
                    key: page(),
                    backwards: false
                },
            ))
            .embedded_view_focus
            .is_none()
    );
}

#[test]
fn scrolled_out_platform_view_has_no_placement() {
    struct ScrollPreview(f32);
    impl HostView for ScrollPreview {
        fn show(&mut self, cx: &mut UiContext<'_>) {
            column(cx)
                .width(200.)
                .height(120.)
                .align(Align::Stretch)
                .scroll_y(true)
                .children(|cx| {
                    cx.scroll_to_y(self.0);
                    column(cx)
                        .height(160.)
                        .shrink(0.)
                        .embed_native_view(page())
                        .end();
                    column(cx).height(300.).shrink(0.).end();
                });
        }
    }

    let mut source = Source::new(ScrollPreview(0.));
    let mut text = TextContext::new();
    source.try_build_frame(&mut text, 320, 240).unwrap();
    assert_eq!(
        source.embedded_view_placements(1.)[0].clip,
        [0., 0., 200., 120.]
    );
    source.update(|view| view.0 = 300.);
    source.try_build_frame(&mut text, 320, 240).unwrap();
    assert!(source.embedded_view_placements(1.).is_empty());
}

#[test]
fn window_zoom_scales_placement_and_occlusions_but_keeps_page_viewport() {
    use plico_renderer::zoom::ZoomSource;

    let mut text = TextContext::new();
    let mut source = ZoomSource::new(Box::new(Source::new(Preview::default())));
    source.try_build_frame(&mut text, 400, 300).unwrap();
    let baseline = source.embedded_view_placements(2.).pop().unwrap();
    assert!(source.controller().set(2.));
    source.try_build_frame(&mut text, 400, 300).unwrap();
    let zoomed = source.embedded_view_placements(1.).pop().unwrap();
    assert_eq!(zoomed.frame, baseline.frame.map(|v| v * 2.));
    assert_eq!(zoomed.clip, baseline.clip.map(|v| v * 2.));
    assert_eq!(
        zoomed.covers,
        baseline
            .covers
            .iter()
            .map(|cover| cover.map(|v| v * 2.))
            .collect::<Vec<_>>()
    );
    assert_eq!(zoomed.layout_size, baseline.layout_size);
    assert_eq!(zoomed.radii, baseline.radii);
}

#[test]
fn host_opt_in_pairs_painted_openings_with_mounted_placements() {
    use plico_renderer::{PaintCommand, Scene};

    struct Mounted {
        key: EmbeddedViewKey,
        isolated: bool,
    }
    impl HostView for Mounted {
        fn show(&mut self, cx: &mut UiContext<'_>) {
            column(cx)
                .opacity(if self.isolated { 0.5 } else { 1. })
                .children(|cx| {
                    column(cx)
                        .key("view")
                        .width(100.)
                        .height(60.)
                        .embed_native_view(self.key)
                        .end();
                });
        }
    }

    let mut source = Source::new(Mounted {
        key: page(),
        isolated: false,
    });
    let mut text = TextContext::new();
    let mut scene = Scene::new();
    let frame = |source: &mut Source<Mounted>, text: &mut TextContext, scene: &mut Scene| {
        source.render_frame(scene, text, (160, 100), 1.).unwrap();
        scene
            .flattened()
            .commands
            .iter()
            .filter(|command| matches!(command, PaintCommand::Erase { .. }))
            .count()
    };
    assert_eq!(frame(&mut source, &mut text, &mut scene), 0);
    assert_eq!(source.embedded_view_placements(1.).len(), 1);
    assert!(source.composited_embedded_views().is_empty());

    source.set_embedded_view_underlays(&[page()]);
    assert_eq!(frame(&mut source, &mut text, &mut scene), 1);
    assert_eq!(source.composited_embedded_views()[0].key, page());
    assert_eq!(frame(&mut source, &mut text, &mut scene), 1);

    source.update(|view| view.isolated = true);
    assert_eq!(frame(&mut source, &mut text, &mut scene), 0);
    assert!(source.composited_embedded_views().is_empty());

    source.update(|view| {
        view.key = EmbeddedViewKey::from_parts(2, 1).unwrap();
        view.isolated = false;
    });
    assert_eq!(frame(&mut source, &mut text, &mut scene), 0);
    assert!(source.composited_embedded_views().is_empty());

    let key = source.view().key;
    source.set_embedded_view_underlays(&[key]);
    assert_eq!(frame(&mut source, &mut text, &mut scene), 1);
    assert_eq!(source.composited_embedded_views()[0].key, key);

    source.set_embedded_view_underlays(&[]);
    assert_eq!(frame(&mut source, &mut text, &mut scene), 0);
    assert!(source.composited_embedded_views().is_empty());
}

#[derive(Default)]
struct KeyboardPage {
    before_focused: bool,
    after_focused: bool,
    disabled: bool,
}

impl HostView for KeyboardPage {
    fn show(&mut self, cx: &mut UiContext<'_>) {
        self.before_focused = button(cx).text("Before").response().focused();
        web_view(cx, page())
            .aria_label("Browser fixture")
            .height(64.)
            .disabled(self.disabled)
            .end();
        self.after_focused = button(cx).text("After").response().focused();
    }
}

fn tab(backwards: bool) -> plico_renderer::UiEvent {
    let mut key = plico_renderer::KeyEvent::logical(
        plico_renderer::KeyPhase::Down,
        "Tab",
        plico_renderer::Modifiers::empty(),
    );
    key.modifiers
        .set(plico_renderer::Modifiers::SHIFT, backwards);
    plico_renderer::UiEvent::Key(key)
}

#[test]
fn browser_and_plico_controls_share_forward_and_backward_tab_order() {
    use plico_renderer::{UiEvent, platform::EmbeddedViewFocus};

    let mut source = Source::new(KeyboardPage::default());
    let mut text = TextContext::new();
    source.try_build_frame(&mut text, 320, 240).unwrap();
    source.set_embedded_view_tab_stops(&[page()]);
    for backwards in [false, true] {
        let focus = EmbeddedViewFocus {
            key: page(),
            backwards,
        };
        assert!(
            source
                .handle_event(tab(backwards))
                .embedded_view_focus
                .is_none()
        );
        source.try_build_frame(&mut text, 320, 240).unwrap();
        assert_eq!(source.view().before_focused, !backwards);
        assert_eq!(source.view().after_focused, backwards);
        assert_eq!(
            source.handle_event(tab(backwards)).embedded_view_focus,
            Some(focus)
        );
        // A composition controller can have the OS focus while the parent
        // receives a focus loss. The returned traversal still starts at the page.
        source.handle_event(UiEvent::Focus(false));
        let exit = source.handle_event(UiEvent::EmbeddedViewTabExit(focus));
        assert!(exit.handled);
        assert!(exit.embedded_view_focus.is_none());
        let UiEvent::Key(mut held_tab) = tab(backwards) else {
            unreachable!()
        };
        held_tab.synthetic = true;
        assert!(!source.handle_event(UiEvent::Key(held_tab)).handled);
        source.try_build_frame(&mut text, 320, 240).unwrap();
        assert_eq!(source.view().before_focused, backwards);
        assert_eq!(source.view().after_focused, !backwards);
        source.handle_event(UiEvent::Focus(false));
    }
}

#[test]
fn inaccessible_or_unsubmitted_browser_slot_cannot_take_or_return_focus() {
    use plico_renderer::{UiEvent, platform::EmbeddedViewFocus};

    let mut source = Source::new(KeyboardPage::default());
    let mut text = TextContext::new();
    source.try_build_frame(&mut text, 320, 240).unwrap();
    let exit = UiEvent::EmbeddedViewTabExit(EmbeddedViewFocus {
        key: page(),
        backwards: false,
    });
    assert!(!source.handle_event(exit.clone()).handled);
    source.handle_event(tab(false));
    assert!(
        source
            .handle_event(tab(false))
            .embedded_view_focus
            .is_none()
    );

    source.set_embedded_view_tab_stops(&[page()]);
    source.update(|view| view.disabled = true);
    source.try_build_frame(&mut text, 320, 240).unwrap();
    assert!(!source.handle_event(exit).handled);
    assert!(source.handle_event(tab(true)).embedded_view_focus.is_none());
}

#[test]
fn only_submitted_interactive_browser_is_an_accessible_web_view() {
    use plico_renderer::{SemanticAction, SemanticRole};

    let mut source = Source::new(KeyboardPage::default());
    let mut text = TextContext::new();
    source.try_build_frame(&mut text, 320, 240).unwrap();
    let role = SemanticRole::WebView;
    assert!(
        source
            .semantics()
            .node_by_role(role, "Browser fixture", None)
            .is_none()
    );
    source.set_embedded_view_tab_stops(&[page()]);

    let snapshot = source.semantics();
    let node = snapshot
        .node_by_role(role, "Browser fixture", None)
        .unwrap();
    assert_eq!(node.states.embedded_view, Some(page()));
    assert_eq!(
        node.bounds,
        source.embedded_view_placements(1.)[0]
            .clip
            .map(|x| x as f32)
    );
    let target = node.id;
    assert!(source.semantic_snapshot().is_none());
    assert_eq!(
        source.embedded_view_for_semantic_focus(target),
        Some(page())
    );
    assert!(source.handle_semantic_action(SemanticAction::Focus { target }));
    assert_eq!(source.semantics().focus, Some(target));

    source.set_embedded_view_tab_stops(&[]);
    assert!(
        source
            .semantics()
            .node_by_role(role, "Browser fixture", None)
            .is_none()
    );
    assert!(!source.handle_semantic_action(SemanticAction::Focus { target }));

    source.set_embedded_view_tab_stops(&[page()]);
    source.update(|view| view.disabled = true);
    source.try_build_frame(&mut text, 320, 240).unwrap();
    assert!(
        source
            .semantics()
            .node_by_role(role, "Browser fixture", None)
            .is_none()
    );
}
