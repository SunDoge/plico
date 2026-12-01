use std::collections::VecDeque;

use plico::prelude::*;
use plico_renderer::platform::{
    ContextMenuRequest, EffectCompletion, EffectId, EffectPayload, EffectRequest, EffectResult,
    EffectScope, initial_window_resource_key,
};
use plico_runtime::{HostView, testing::Tester};

#[derive(Default)]
struct MenuHost {
    requests: VecDeque<EffectRequest>,
    completed: Vec<(EffectId, EffectResult)>,
}

impl HostView for MenuHost {
    fn show(&mut self, _cx: &mut UiContext<'_>) {}
    fn take_effect(&mut self) -> Option<EffectRequest> {
        self.requests.pop_front()
    }
    fn complete_effect(&mut self, completion: EffectCompletion) -> bool {
        self.completed.push((completion.id, completion.result));
        true
    }
}

fn menu(label: &str) -> EffectPayload {
    EffectPayload::ContextMenuShow(ContextMenuRequest {
        window_id: initial_window_resource_key(0),
        position: None,
        right_to_left: false,
        keyboard_focus: None,
        items: vec![ContextMenuCommand::new(label, label).into()],
    })
}

#[test]
fn native_menu_replacement_cancels_once_and_preserves_other_effect_order() {
    for tester in [
        Tester::new(MenuHost::default(), 240, 100),
        Tester::with_clipboard(MenuHost::default(), 240, 100),
    ] {
        check_replacement(tester.unwrap());
    }
}

fn check_replacement(mut tester: Tester<MenuHost>) {
    let queue = |view: &mut MenuHost, id, payload| {
        view.requests.push_back(EffectRequest {
            id: EffectId(id),
            scope: EffectScope::Runtime,
            payload,
        })
    };
    let other = |s: &str| EffectPayload::OpenUrl { url: s.to_owned() };
    tester
        .update_view(|view| {
            queue(view, 1, other("before"));
            queue(view, 2, menu("First"));
        })
        .unwrap();
    assert_eq!(tester.menu().unwrap(), Some(vec!["First".into()]));
    tester
        .update_view(|view| {
            queue(view, 3, other("between"));
            queue(view, 4, menu("Second"));
            queue(view, 5, other("after"));
        })
        .unwrap();
    assert!(tester.choose_menu_item(&["First"]).is_err());
    assert_eq!(tester.menu().unwrap(), Some(vec!["Second".into()]));
    tester.choose_menu_item(&["Second"]).unwrap();
    tester.close_menu().unwrap();
    assert_eq!(
        tester.view().completed,
        [
            (EffectId(2), EffectResult::ContextMenuSelection(None)),
            (
                EffectId(4),
                EffectResult::ContextMenuSelection(Some("Second".into()))
            ),
        ]
    );
    for text in ["before", "between", "after"] {
        assert_eq!(tester.take_effect().unwrap().payload, other(text));
    }
    assert!(tester.take_effect().is_none());
}

#[test]
fn clipboard_host_reads_only_requested_custom_formats_and_replaces_old_content() {
    use plico_renderer::transfer::{HTML, TEXT};
    let mut tester = Tester::with_clipboard(MenuHost::default(), 240, 100).unwrap();
    let data = plico::ClipboardContent {
        text: Some("字".into()),
        html: Some("<b>字</b>".into()),
        formats: [
            ("application/a".into(), vec![0, 255]),
            ("application/b".into(), vec![1]),
        ]
        .into(),
        ..Default::default()
    };
    tester
        .update_view(|view| {
            for (id, payload) in [
                EffectPayload::ClipboardWriteContent(data.clone()),
                EffectPayload::ClipboardListFormats,
                EffectPayload::ClipboardReadContent,
                EffectPayload::ClipboardReadFormats {
                    formats: vec!["application/a".into(), "application/missing".into()],
                },
                EffectPayload::ClipboardWrite { text: "new".into() },
                EffectPayload::ClipboardRead,
            ]
            .into_iter()
            .enumerate()
            {
                view.requests.push_back(EffectRequest {
                    id: EffectId(id as u32 + 1),
                    scope: EffectScope::Runtime,
                    payload,
                });
            }
        })
        .unwrap();
    let standard = plico::ClipboardContent {
        formats: Default::default(),
        ..data
    };
    let requested = plico::ClipboardContent {
        formats: [("application/a".into(), vec![0, 255])].into(),
        ..standard.clone()
    };
    assert_eq!(
        tester.view().completed,
        [
            (EffectId(1), EffectResult::Unit),
            (
                EffectId(2),
                EffectResult::ClipboardFormats(
                    [TEXT, HTML, "application/a", "application/b"]
                        .map(str::to_owned)
                        .to_vec()
                )
            ),
            (EffectId(3), EffectResult::ClipboardContent(standard)),
            (EffectId(4), EffectResult::ClipboardContent(requested)),
            (EffectId(5), EffectResult::Unit),
            (EffectId(6), EffectResult::ClipboardText(Some("new".into()))),
        ]
    );
    assert_eq!(tester.clipboard().unwrap().formats.len(), 0);
    assert!(tester.take_effect().is_none());
}

#[test]
fn document_copy_keeps_the_authored_html_for_keyboard_and_menu() {
    use plico_renderer::{KeyEvent, KeyPhase, Modifiers, UiEvent};
    struct Document;
    impl HostView for Document {
        #[component]
        fn show(&mut self, cx: &mut UiContext) {
            column(cx)
                .copy_selection(|parts, _| {
                    let text = parts
                        .iter()
                        .map(|part| &part.text[part.range.clone()])
                        .collect::<String>();
                    Some(plico::ClipboardContent {
                        html: Some(format!("<b>{text}</b>")),
                        text: Some(text),
                        ..Default::default()
                    })
                })
                .children(|cx| {
                    text(cx, "Dinner");
                });
        }
    }

    let mut ui = Tester::with_clipboard(Document, 320, 140).unwrap();
    let [x, y, right, bottom] = ui.find("Dinner").unwrap().bounds;
    let (x, y) = (f64::from((x + right) * 0.5), f64::from((y + bottom) * 0.5));
    ui.press_at(x, y).unwrap();
    ui.release_at(x, y).unwrap();
    let primary = if cfg!(target_os = "macos") {
        Modifiers::META
    } else {
        Modifiers::CONTROL
    };
    for key in ["a", "c"] {
        ui.dispatch_event(UiEvent::Key(KeyEvent::logical(
            KeyPhase::Down,
            key,
            primary,
        )))
        .unwrap();
    }
    let expected = plico::ClipboardContent {
        text: Some("Dinner".into()),
        html: Some("<b>Dinner</b>".into()),
        ..Default::default()
    };
    assert_eq!(ui.clipboard(), Some(&expected));
    ui.set_clipboard(Default::default());
    ui.key("ContextMenu").unwrap();
    ui.choose_menu_item(&["Copy"]).unwrap();
    assert_eq!(ui.clipboard(), Some(&expected));
}

#[test]
fn conditional_clipboard_clear_rechecks_ownership_after_external_replacement() {
    let mut tester = Tester::with_clipboard(MenuHost::default(), 240, 100).unwrap();
    let request = |ui: &mut Tester<MenuHost>, id, payload| {
        ui.update_view(|view| {
            view.requests.push_back(EffectRequest {
                id: EffectId(id),
                scope: EffectScope::Runtime,
                payload,
            })
        })
        .unwrap();
        assert_eq!(
            ui.view().completed.last(),
            Some(&(EffectId(id), EffectResult::Unit))
        );
    };
    request(
        &mut tester,
        1,
        EffectPayload::ClipboardWrite {
            text: "same".into(),
        },
    );
    tester.set_clipboard(plico::ClipboardContent {
        text: Some("same".into()),
        ..Default::default()
    });
    request(&mut tester, 2, EffectPayload::ClipboardClearIfOwned);
    assert_eq!(tester.clipboard().unwrap().text.as_deref(), Some("same"));
    request(
        &mut tester,
        3,
        EffectPayload::ClipboardWriteContent(Default::default()),
    );
    assert_eq!(tester.clipboard().unwrap().text.as_deref(), Some("same"));
    request(
        &mut tester,
        4,
        EffectPayload::ClipboardWrite {
            text: String::new(),
        },
    );
    assert_eq!(tester.clipboard().unwrap().text.as_deref(), Some(""));
    request(&mut tester, 5, EffectPayload::ClipboardClearIfOwned);
    assert!(tester.clipboard().unwrap().is_empty());
}
