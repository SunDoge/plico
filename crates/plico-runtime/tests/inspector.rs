use plico::{prelude::*, widgets::inspector};
use plico_renderer::SemanticRole;
use plico_runtime::{HostView, testing::Tester};

#[derive(Default)]
struct Inspected {
    open: bool,
    count: usize,
}

impl HostView for Inspected {
    fn show(&mut self, cx: &mut UiContext<'_>) {
        inspector(cx, self.open, |cx| {
            if button(cx).text("Increment").clicked() {
                self.count += 1;
            }
            if self.count == 0 {
                text(cx, "Before");
            } else {
                text(cx, "After");
            }
        });
    }
}

#[test]
fn dock_inspects_the_same_content_across_toggles_and_updates_on_input() {
    let mut ui = Tester::new(Inspected::default(), 700, 350).unwrap();
    let id = ui
        .get_by_role(SemanticRole::Button, "Increment")
        .unwrap()
        .id;
    assert!(!ui.has_text("Elements"));
    ui.update_view(|view| view.open = true).unwrap();
    let row = ui
        .get_by_role(SemanticRole::TreeItem, "<Text>Before</Text>")
        .unwrap();
    assert_eq!(row.bounds[3] - row.bounds[1], 20.);
    let heading = ui.get_by_role(SemanticRole::Tab, "Elements").unwrap();
    assert!((heading.bounds[1] - 8.).abs() <= 1., "{:?}", heading.bounds);
    assert!(row.bounds[0] >= 280., "{:?}", row.bounds);
    let tree = ui.get_by_role(SemanticRole::Tree, "Elements").unwrap();
    assert!((tree.bounds[0] - 288.).abs() <= 1., "{:?}", tree.bounds);
    ui.click("<Text>Before</Text>").unwrap();
    ui.click("Properties").unwrap();
    assert!(ui.has_text("direction: Ltr"));
    ui.click("Increment").unwrap();
    assert_eq!(ui.view().count, 1);
    assert!(
        ui.get_by_role(SemanticRole::TreeItem, "<Text>After</Text>")
            .is_ok()
    );
    assert!(
        ui.get_by_role(SemanticRole::TreeItem, "<Text>Before</Text>")
            .is_err()
    );
    ui.update_view(|view| view.open = false).unwrap();
    assert!(!ui.has_text("Elements"));
    assert_eq!(
        ui.get_by_role(SemanticRole::Button, "Increment")
            .unwrap()
            .id,
        id
    );
}

#[test]
fn path_selects_the_exact_ancestor_and_reopens_the_tree_to_it() {
    use plico_runtime::testing::Command;
    struct Nested;
    impl HostView for Nested {
        fn show(&mut self, cx: &mut UiContext<'_>) {
            inspector(cx, true, |cx| {
                row(cx).key("outer").children(|cx| {
                    row(cx).key("inner").children(|cx| {
                        text(cx, "Leaf");
                    });
                });
            });
        }
    }
    let mut ui = Tester::new(Nested, 300, 460).unwrap();
    ui.click("</Root>").unwrap();
    assert_eq!(
        ui.get_by_role(SemanticRole::TreeItem, "<Root>")
            .unwrap()
            .states
            .selected,
        Some(true)
    );
    ui.click("<Text>Leaf</Text>").unwrap();
    let path = ui
        .get_by_role(SemanticRole::Navigation, "Element path")
        .unwrap();
    let path_labels = |ui: &Tester<Nested>| {
        ui.snapshot()
            .nodes
            .into_iter()
            .filter(|node| node.role == SemanticRole::Button)
            .filter_map(|node| node.label)
            .filter(|label| matches!(label.as_str(), "Root" | "Row" | "Text"))
            .collect::<Vec<_>>()
    };
    assert_eq!(path_labels(&ui), ["Root", "Row", "Row", "Text"]);
    // The full path is wider than the dock. Its selected end is visible.
    let current = ui.get_by_role(SemanticRole::Button, "Text").unwrap();
    assert!(current.bounds[2] <= path.bounds[2] + 1.);
    assert!(ui.layout_snapshot().iter().any(|n| n.scroll.offset[0] > 0.));
    ui.execute(Command::SetExpanded {
        label: "<Row key=\"inner\">".into(),
        expanded: false,
    })
    .unwrap();
    ui.execute(Command::SetExpanded {
        label: "<Root>".into(),
        expanded: false,
    })
    .unwrap();
    assert!(
        ui.get_by_role(SemanticRole::TreeItem, "<Text>Leaf</Text>")
            .is_err()
    );
    ui.execute(Command::Click {
        role: "button".into(),
        label: "Row".into(),
        occurrence: Some(1),
    })
    .unwrap();
    let inner = ui
        .get_by_role(SemanticRole::TreeItem, "<Row key=\"inner\">…</Row>")
        .unwrap();
    assert_eq!(inner.states.selected, Some(true));
    assert_eq!(
        inner.states.expanded,
        Some(false),
        "revealing an ancestor preserves its own disclosure state"
    );
    assert_eq!(path_labels(&ui), ["Root", "Row", "Row"]);
    ui.execute(Command::Click {
        role: "button".into(),
        label: "Root".into(),
        occurrence: None,
    })
    .unwrap();
    assert_eq!(
        ui.get_by_role(SemanticRole::TreeItem, "<Root>")
            .unwrap()
            .states
            .selected,
        Some(true)
    );
    assert_eq!(path_labels(&ui), ["Root"]);
}

#[test]
fn find_searches_collapsed_descendants_and_cycles_in_document_order() {
    use plico::{KeyEvent, KeyPhase, Modifiers};
    use plico_runtime::testing::Command;

    struct Document;
    impl HostView for Document {
        fn show(&mut self, cx: &mut UiContext<'_>) {
            inspector(cx, true, |cx| {
                button(cx).text("Outside action");
                column(cx).children(|cx| {
                    row(cx).children(|cx| {
                        column(cx).children(|cx| {
                            text(cx, "First Needle");
                            row(cx).key("needle-key").aria_label("Middle row").end();
                            column(cx).aria_label("A needle label").end();
                        });
                    })
                });
            });
        }
    }

    let mut ui = Tester::new(Document, 920, 620).unwrap();
    let find = || Command::KeyEvent {
        event: KeyEvent::logical(
            KeyPhase::Down,
            "f",
            if cfg!(target_os = "macos") {
                Modifiers::META
            } else {
                Modifiers::CONTROL
            },
        ),
    };
    ui.click("Outside action").unwrap();
    ui.execute(find()).unwrap();
    assert!(ui.get_by_role(SemanticRole::Toolbar, "Find").is_err());
    ui.click("<Root>").unwrap();
    ui.execute(find()).unwrap();
    ui.get_by_role(SemanticRole::Toolbar, "Find").unwrap();
    ui.type_text("nEEdLe").unwrap();
    let hits = [
        "<Text>First Needle</Text>",
        "<Row key=\"needle-key\" label=\"Middle row\"></Row>",
        "<Column label=\"A needle label\"></Column>",
    ];
    for (index, title) in hits.into_iter().enumerate() {
        ui.get_by_role(SemanticRole::Status, &format!("{} of 3", index + 1))
            .unwrap();
        assert_eq!(
            ui.get_by_role(SemanticRole::TreeItem, title)
                .unwrap()
                .states
                .selected,
            Some(true)
        );
        ui.key("Enter").unwrap();
    }
    ui.get_by_role(SemanticRole::Status, "1 of 3").unwrap();
    ui.execute(Command::KeyEvent {
        event: KeyEvent::logical(KeyPhase::Down, "Enter", Modifiers::SHIFT),
    })
    .unwrap();
    ui.get_by_role(SemanticRole::Status, "3 of 3").unwrap();
    ui.type_text("missing").unwrap();
    ui.get_by_role(SemanticRole::Status, "No matches").unwrap();
    ui.key("Escape").unwrap();
    assert!(ui.get_by_role(SemanticRole::Toolbar, "Find").is_err());
    ui.click("Find elements").unwrap();
    ui.type_text("root").unwrap();
    ui.get_by_role(SemanticRole::Status, "1 of 1").unwrap();
    assert_eq!(
        ui.get_by_role(SemanticRole::TreeItem, "<Root>")
            .unwrap()
            .states
            .selected,
        Some(true)
    );
}

#[test]
fn copy_exports_the_whole_selected_subtree_from_the_tree_shortcut_and_row_menu() {
    use plico::{KeyEvent, KeyPhase, Modifiers};
    use plico_renderer::platform::{EffectCompletion, EffectPayload, EffectResult};
    use plico_runtime::testing::Command;

    struct Document;
    impl HostView for Document {
        fn show(&mut self, cx: &mut UiContext<'_>) {
            inspector(cx, true, |cx| {
                button(cx).text("Outside");
                column(cx).key("target").aria_label("Group").children(|cx| {
                    text(cx, "日本語\nsecond line");
                    text(cx, "last");
                });
            });
        }
    }
    let mut ui = Tester::new(Document, 920, 640).unwrap();
    let shortcut = || Command::KeyEvent {
        event: KeyEvent::logical(
            KeyPhase::Down,
            "c",
            if cfg!(target_os = "macos") {
                Modifiers::META
            } else {
                Modifiers::CONTROL
            },
        ),
    };
    let opening = "<Column key=\"target\" label=\"Group\">";
    let folded = format!("{opening}…</Column>");
    let expected =
        format!("{opening}\n  <Text>日本語\nsecond line</Text>\n  <Text>last</Text>\n</Column>");
    ui.execute(Command::SetExpanded {
        label: opening.into(),
        expanded: false,
    })
    .unwrap();
    ui.click(&folded).unwrap();
    ui.execute(shortcut()).unwrap();
    let assert_write = |ui: &mut Tester<Document>| {
        assert!(
            matches!(ui.take_effect().map(|effect| effect.payload), Some(EffectPayload::ClipboardWrite { text }) if text == expected)
        );
        assert!(ui.take_effect().is_none());
    };
    assert_write(&mut ui);
    ui.click("Outside").unwrap();
    ui.execute(shortcut()).unwrap();
    assert!(ui.take_effect().is_none());

    ui.click("<Root>").unwrap();
    ui.execute(Command::SecondaryClick {
        role: "treeitem".into(),
        label: folded.clone(),
        occurrence: None,
    })
    .unwrap();
    assert_eq!(
        ui.get_by_role(SemanticRole::TreeItem, &folded)
            .unwrap()
            .states
            .selected,
        Some(true)
    );
    let menu = ui.take_effect().unwrap();
    assert!(
        matches!(&menu.payload, EffectPayload::ContextMenuShow(request)
        if request.items[0].as_command().unwrap().label == "Copy element")
    );
    ui.complete_effect(EffectCompletion {
        id: menu.id,
        op: menu.payload.op(),
        result: EffectResult::ContextMenuSelection(Some("copy-element".into())),
    })
    .unwrap();
    assert_write(&mut ui);

    ui.execute(Command::SecondaryClick {
        role: "treeitem".into(),
        label: folded,
        occurrence: None,
    })
    .unwrap();
    let menu = ui.take_effect().unwrap();
    assert!(
        matches!(&menu.payload, EffectPayload::ContextMenuShow(request)
        if request.items.iter().any(|i| i.as_command().is_some_and(|cmd| cmd.label == "Copy properties")))
    );
    ui.complete_effect(EffectCompletion {
        id: menu.id,
        op: menu.payload.op(),
        result: EffectResult::ContextMenuSelection(Some("copy-properties".into())),
    })
    .unwrap();
    let EffectPayload::ClipboardWrite { text } = ui.take_effect().unwrap().payload else {
        panic!("expected copied properties");
    };
    assert!(text.starts_with("Element\n  type: Column\n  id: "));
    assert!(text.contains("\n  key: \"target\"\n"));
    assert!(text.contains("\nState\n  focused: false\n"));
    assert!(text.contains("\nAccessibility\n  name: \"Group\"\n"));
    ui.click("Properties").unwrap();
    for line in text.lines() {
        assert!(ui.has_text(line.trim_start()), "{line}");
    }
}

#[test]
fn flex_badge_toggles_overlay_without_intercepting_content_clicks() {
    use plico_runtime::testing::Command;
    #[derive(Default)]
    struct Layout {
        clicks: usize,
    }
    impl HostView for Layout {
        fn show(&mut self, cx: &mut UiContext<'_>) {
            inspector(cx, true, |cx| {
                row(cx).gap(16.).padding(8.).children(|cx| {
                    if button(cx).text("First").clicked() {
                        self.clicks += 1;
                    }
                    button(cx).text("Second");
                    column(cx).absolute(10., 70.).end();
                });
            });
        }
    }
    let mut ui = Tester::new(Layout::default(), 900, 600).unwrap();
    let count = ui.layout_snapshot().len();
    let toggle = || Command::PointerClick {
        role: "button".into(),
        label: "flex".into(),
        occurrence: None,
    };
    ui.execute(toggle()).unwrap();
    ui.settle().unwrap();
    assert!(ui.layout_snapshot().len() >= count + 2);
    ui.execute(Command::PointerClick {
        role: "button".into(),
        label: "First".into(),
        occurrence: None,
    })
    .unwrap();
    assert_eq!(ui.view().clicks, 1);
    ui.execute(toggle()).unwrap();
    ui.settle().unwrap();
    assert_eq!(ui.layout_snapshot().len(), count);
}

#[test]
fn grid_badge_uses_resolved_tracks_including_unoccupied_columns() {
    use plico_runtime::testing::Command;
    #[derive(Default)]
    struct Layout {
        tracks: Option<plico::ResolvedGridTracks>,
        expanded: bool,
        rtl: bool,
    }
    impl HostView for Layout {
        fn show(&mut self, cx: &mut UiContext<'_>) {
            inspector(cx, true, |cx| {
                grid(cx)
                    .direction(if self.rtl {
                        Direction::Rtl
                    } else {
                        Direction::Ltr
                    })
                    .width(250.)
                    .height(66.)
                    .padding(5.)
                    .column_gap(10.)
                    .grid_columns([
                        Track::Px(30.),
                        Track::Px(if self.expanded { 60. } else { 40. }),
                        fr(1.),
                    ])
                    .grid_rows([fr(1.)])
                    .children(|cx| {
                        self.tracks = cx.resolved_grid_tracks().cloned();
                        row(cx)
                            .grid_column(GridLine::Line(1), GridLine::Span(2))
                            .children(|cx| {
                                if button(cx).text("Resize tracks").clicked() {
                                    self.expanded = true;
                                }
                            });
                    });
            });
        }
    }
    let mut ui = Tester::new(Layout::default(), 900, 620).unwrap();
    ui.settle().unwrap();
    let tracks = ui.view().tracks.as_ref().unwrap();
    assert_eq!(tracks.columns, [[5., 35.], [45., 85.], [95., 245.]]);
    assert_eq!(tracks.rows, [[5., 61.]]);
    let count = ui.layout_snapshot().len();
    let click = |label: &str| Command::PointerClick {
        role: "button".into(),
        label: label.into(),
        occurrence: None,
    };
    ui.execute(click("grid")).unwrap();
    ui.settle().unwrap();
    assert!(ui.layout_snapshot().len() > count);
    ui.execute(click("Resize tracks")).unwrap();
    ui.settle().unwrap();
    assert_eq!(
        ui.view().tracks.as_ref().unwrap().columns,
        [[5., 35.], [45., 105.], [115., 245.]]
    );
    ui.execute(click("grid")).unwrap();
    ui.settle().unwrap();
    assert_eq!(ui.layout_snapshot().len(), count);
    ui.update_view(|view| view.rtl = true).unwrap();
    ui.settle().unwrap();
    assert_eq!(
        ui.view().tracks.as_ref().unwrap().columns,
        [[215., 245.], [145., 205.], [5., 135.]]
    );
}

#[test]
fn computed_box_tracks_percentage_padding_and_copies_the_same_sides() {
    use plico_renderer::platform::{EffectCompletion, EffectPayload, EffectResult};
    use plico_runtime::testing::Command;
    struct Layout {
        width: f32,
    }
    impl HostView for Layout {
        fn show(&mut self, cx: &mut UiContext<'_>) {
            inspector(cx, true, |cx| {
                column(cx).width(self.width).children(|cx| {
                    row(cx)
                        .key("target")
                        .width(150.)
                        .height(80.)
                        .margin_edges(Edges::new(px(1.), px(2.), px(3.), AUTO))
                        .padding_edges(Edges::new(px(5.), percent(10.), px(7.), px(3.)))
                        .border(2., Color::Border)
                        .end();
                });
            });
        }
    }
    let mut ui = Tester::new(Layout { width: 200. }, 960, 600).unwrap();
    let target = "<Row key=\"target\"></Row>";
    ui.click(target).unwrap();
    ui.click("Computed").unwrap();
    ui.settle().unwrap();
    assert!(ui.has_text("123 × 64"));
    assert!(ui.has_text("width: 150px"));
    ui.update_view(|view| view.width = 240.).unwrap();
    ui.settle().unwrap();
    assert!(ui.has_text("119 × 64"));
    ui.execute(Command::SecondaryClick {
        role: "treeitem".into(),
        label: target.into(),
        occurrence: None,
    })
    .unwrap();
    let menu = ui.take_effect().unwrap();
    ui.complete_effect(EffectCompletion {
        id: menu.id,
        op: menu.payload.op(),
        result: EffectResult::ContextMenuSelection(Some("copy-computed".into())),
    })
    .unwrap();
    let EffectPayload::ClipboardWrite { text } = ui.take_effect().unwrap().payload else {
        panic!("expected computed CSS");
    };
    assert!(text.starts_with("Row#target {\n"));
    for expected in [
        "margin: 1px 2px 3px auto;",
        "padding: 5px 24px 7px 3px;",
        "border-width: 2px 2px 2px 2px;",
        "width: 150px;",
    ] {
        assert!(text.contains(expected), "{text}");
    }
}

#[test]
fn tree_hover_previews_a_box_without_selecting_it_and_focus_restores_selection() {
    use plico_runtime::testing::Command;
    struct Page {
        clicks: usize,
    }
    impl HostView for Page {
        fn show(&mut self, cx: &mut UiContext<'_>) {
            inspector(cx, true, |cx| {
                row(cx)
                    .key("box")
                    .width(180.)
                    .height(55.)
                    .padding(5.)
                    .border(2., Color::Border)
                    .margin(3.)
                    .children(|cx| {
                        if button(cx).text("Activate").clicked() {
                            self.clicks += 1;
                        }
                    });
                column(cx).key("other").width(42.).height(15.).end();
            });
        }
    }
    let mut ui = Tester::new(Page { clicks: 0 }, 920, 610).unwrap();
    let preview = |ui: &Tester<Page>| {
        ui.placed_nodes().iter().find_map(|n| {
            let c = n.paint.background?.to_rgba8();
            (c.r == 111 && c.g == 168 && c.b == 220 && c.a == 168).then_some(n.rect)
        })
    };
    let target = "<Row key=\"box\">";
    let hover = |ui: &mut Tester<Page>, name: &str| {
        let [x, y, r, b] = ui.get_by_role(SemanticRole::TreeItem, name).unwrap().bounds;
        ui.move_pointer(((x + r) * 0.5).into(), ((y + b) * 0.5).into())
            .unwrap();
        ui.settle().unwrap();
    };
    hover(&mut ui, target);
    let rect = preview(&ui).expect("content overlay while hovering");
    assert_eq!([rect[2] - rect[0], rect[3] - rect[1]], [166., 41.]);
    assert_eq!(
        ui.get_by_role(SemanticRole::TreeItem, target)
            .unwrap()
            .states
            .selected,
        Some(false)
    );
    ui.click(target).unwrap();
    hover(&mut ui, "<Column key=\"other\"></Column>");
    let other = preview(&ui).unwrap();
    assert_eq!(other[2] - other[0], 42.);
    ui.move_pointer(2., 2.).unwrap();
    ui.settle().unwrap();
    assert_eq!(preview(&ui), Some(rect));
    ui.execute(Command::PointerClick {
        role: "button".into(),
        label: "Activate".into(),
        occurrence: None,
    })
    .unwrap();
    ui.settle().unwrap();
    assert_eq!(ui.view().clicks, 1);
    assert!(preview(&ui).is_none());
}

#[test]
fn picker_reveals_the_deepest_leaf_and_consumes_its_press_and_release() {
    struct Page {
        clicks: usize,
    }
    impl HostView for Page {
        fn show(&mut self, cx: &mut UiContext<'_>) {
            inspector(cx, true, |cx| {
                column(cx).children(|cx| {
                    row(cx).children(|cx| {
                        column(cx).children(|cx| {
                            if button_base(cx, "Run action")
                                .children(|cx| {
                                    text(cx, "Pick this label");
                                })
                                .response
                                .clicked()
                            {
                                self.clicks += 1;
                            }
                        });
                    });
                });
            });
        }
    }
    let mut ui = Tester::new(Page { clicks: 0 }, 900, 600).unwrap();
    let leaf = "<Text>Pick this label</Text>";
    assert!(ui.get_by_role(SemanticRole::TreeItem, leaf).is_err());
    ui.click("Performance").unwrap();
    ui.click("Pick element").unwrap();
    let [x, y, r, b] = ui
        .get_by_role(SemanticRole::Button, "Run action")
        .unwrap()
        .bounds;
    let (x, y) = (f64::from((x + r) * 0.5), f64::from((y + b) * 0.5));
    ui.move_pointer(x, y).unwrap();
    ui.settle().unwrap();
    assert!(
        ui.placed_nodes()
            .iter()
            .any(|n| n.paint.background.is_some_and(|c| {
                let c = c.to_rgba8();
                (c.r, c.g, c.b, c.a) == (111, 168, 220, 168)
            }))
    );
    ui.press_at(x, y).unwrap();
    assert_eq!(
        ui.get_by_role(SemanticRole::TreeItem, leaf)
            .unwrap()
            .states
            .selected,
        Some(true)
    );
    ui.release_at(x, y).unwrap();
    assert_eq!(ui.view().clicks, 0);
    ui.click("Issues").unwrap();
    ui.click("Pick element").unwrap();
    ui.key("Escape").unwrap();
    ui.click("Run action").unwrap();
    assert_eq!(ui.view().clicks, 1);
}

#[test]
fn styles_preserve_declared_units_and_copy_the_updated_rule() {
    use plico_renderer::platform::{EffectCompletion, EffectPayload, EffectResult};
    use plico_runtime::testing::Command;
    struct Sample(f32);
    impl HostView for Sample {
        fn show(&mut self, cx: &mut UiContext<'_>) {
            inspector(cx, true, |cx| {
                row(cx)
                    .key("card")
                    .width_percent(self.0)
                    .padding_edges(Edges::new(px(4.), percent(5.), px(4.), percent(5.)))
                    .margin_left(AUTO)
                    .background(Color::Literal(0x123456))
                    .border(1., Color::Rgba(0xabcdef80))
                    .end();
            });
        }
    }
    let mut ui = Tester::new(Sample(40.), 960, 680).unwrap();
    let label = "<Row key=\"card\"></Row>";
    ui.click(label).unwrap();
    assert!(ui.has_text("width: 40%;"));
    ui.update_view(|view| view.0 = 55.).unwrap();
    assert!(ui.has_text("width: 55%;"));
    ui.execute(Command::SecondaryClick {
        role: "treeitem".into(),
        label: label.into(),
        occurrence: None,
    })
    .unwrap();
    let menu = ui.take_effect().unwrap();
    let EffectPayload::ContextMenuShow(request) = &menu.payload else {
        panic!("expected context menu");
    };
    assert!(
        request
            .items
            .iter()
            .filter_map(|item| item.as_command())
            .any(|command| command.label == "Copy styles")
    );
    ui.complete_effect(EffectCompletion {
        id: menu.id,
        op: menu.payload.op(),
        result: EffectResult::ContextMenuSelection(Some("copy-styles".into())),
    })
    .unwrap();
    let EffectPayload::ClipboardWrite { text } = ui.take_effect().unwrap().payload else {
        panic!("expected CSS");
    };
    assert!(text.starts_with("Row#card {\n"));
    for declaration in [
        "width: 55%;",
        "padding: 4px 5%;",
        "margin: 0 0 0 auto;",
        "background-color: #123456;",
        "border: 1px solid #abcdef80;",
    ] {
        assert!(ui.has_text(declaration), "{declaration}");
        assert!(
            text.lines().any(|line| line.trim() == declaration),
            "{text}"
        );
    }
}

#[test]
fn styles_trace_each_text_property_to_its_nearest_declaration_even_if_values_match() {
    use plico_renderer::platform::{EffectCompletion, EffectPayload, EffectResult};
    use plico_runtime::testing::Command;
    struct Page {
        local: bool,
    }
    impl HostView for Page {
        fn show(&mut self, cx: &mut UiContext<'_>) {
            inspector(cx, true, |cx| {
                column(cx)
                    .font_family(plico::FontFamily::Serif)
                    .font_size(24)
                    .font_weight(700)
                    .children(|cx| {
                        row(cx).font_size(24).children(|cx| {
                            let label = text(cx, "Sample").color(Color::Literal(0xaabbcc));
                            if self.local {
                                label.weight(700);
                            }
                        });
                    });
            });
        }
    }
    let mut ui = Tester::new(Page { local: true }, 960, 720).unwrap();
    let label = "<Text>Sample</Text>";
    ui.click(label).unwrap();
    let export = |ui: &mut Tester<Page>| {
        ui.execute(Command::SecondaryClick {
            role: "treeitem".into(),
            label: label.into(),
            occurrence: None,
        })
        .unwrap();
        let menu = ui.take_effect().unwrap();
        ui.complete_effect(EffectCompletion {
            id: menu.id,
            op: menu.payload.op(),
            result: EffectResult::ContextMenuSelection(Some("copy-styles".into())),
        })
        .unwrap();
        let EffectPayload::ClipboardWrite { text } = ui.take_effect().unwrap().payload else {
            panic!("expected CSS");
        };
        text
    };
    assert!(ui.has_text("Inherited from Row"));
    assert!(ui.has_text("Inherited from Column"));
    let css = export(&mut ui);
    let (own, rest) = css.split_once("/* Inherited from Row */").unwrap();
    let (row, column) = rest.split_once("/* Inherited from Column */").unwrap();
    assert!(
        own.contains("font-weight: 700;") && own.contains("color: #aabbcc;"),
        "{css}"
    );
    assert!(row.contains("font-size: 24px;"), "{css}");
    assert!(column.contains("font-family: serif;"), "{css}");
    assert_eq!(css.matches("font-size:").count(), 1);
    assert_eq!(css.matches("font-weight:").count(), 1);
    ui.update_view(|view| view.local = false).unwrap();
    let css = export(&mut ui);
    let (before, column) = css.split_once("/* Inherited from Column */").unwrap();
    assert!(
        !before.contains("font-weight:") && column.contains("font-weight: 700;"),
        "{css}"
    );
}

#[test]
fn performance_uses_host_samples_and_releases_history_when_closed() {
    use plico_renderer::FrameStats;
    let mut ui = Tester::new(
        Inspected {
            open: true,
            count: 0,
        },
        900,
        600,
    )
    .unwrap();
    ui.click("Performance").unwrap();
    assert!(ui.has_text("Waiting for frame samples"));
    ui.with_capture_source(|source, _| {
        assert!(source.wants_display_refresh_rate());
        for i in 0..121 {
            source.push_frame_stats(&FrameStats {
                sample_build_frame_ms: match i {
                    0 => 500.,
                    1 => 124.,
                    _ => 4.,
                },
                sample_backend_ms: 1.5,
                sample_scene_ms: 0.75,
                sample_present_ms: 0.25,
                display_refresh_hz: Some(120.),
                ..Default::default()
            });
        }
    });
    ui.click("Increment").unwrap();
    for label in [
        "Build 2.50 ms",
        "Layout 1.50 ms",
        "Paint 1.00 ms",
        "120.0 Hz",
        "Frame budget 8.33 ms",
        "5.00 ms",
        "6.00 ms",
        "125.00 ms",
    ] {
        assert!(ui.has_text(label), "{label}");
    }
    assert!(!ui.has_text("501.00 ms"));
    ui.update_view(|view| view.open = false).unwrap();
    ui.with_capture_source(|source, _| assert!(!source.wants_display_refresh_rate()));
    ui.update_view(|view| view.open = true).unwrap();
    ui.click("Performance").unwrap();
    assert!(ui.has_text("Waiting for frame samples"));
}

#[test]
fn issues_survive_a_rejected_frame_and_repeated_keys_are_counted_once() {
    #[derive(Default)]
    struct Failure {
        key: Option<u64>,
        inspect: bool,
    }
    impl HostView for Failure {
        fn show(&mut self, cx: &mut UiContext) {
            inspector(cx, self.inspect, |cx| {
                if let Some(key) = self.key {
                    for _ in 0..2 {
                        column(cx).key(key).end();
                    }
                }
            });
        }
    }
    let mut ui = Tester::new(Failure::default(), 800, 450).unwrap();
    for key in [7, 7, 8] {
        assert!(ui.update_view(|v| v.key = Some(key)).is_err());
    }
    ui.update_view(|v| {
        v.key = None;
        v.inspect = true;
    })
    .unwrap();
    ui.click("Issues 2").unwrap();
    assert!(ui.has_text("duplicate UI key Number(7)"));
    assert!(ui.has_text("duplicate UI key Number(8)"));
    for key in 9..=57 {
        assert!(ui.update_view(|v| v.key = Some(key)).is_err());
    }
    ui.update_view(|v| v.key = None).unwrap();
    assert!(
        ui.get_by_role(SemanticRole::Tab, "Issues 50")
            .unwrap()
            .states
            .selected
            == Some(true)
    );
    assert!(!ui.has_text("duplicate UI key Number(7)"));
    assert!(ui.has_text("duplicate UI key Number(57)"));
}

#[test]
fn inspector_direction_override_mirrors_content_and_survives_closing_the_dock() {
    struct DirectionDemo {
        open: bool,
        inherited: Direction,
    }
    impl HostView for DirectionDemo {
        fn show(&mut self, cx: &mut UiContext) {
            column(cx)
                .width_percent(100.)
                .direction(self.inherited)
                .children(|cx| {
                    inspector(cx, self.open, |cx| {
                        row(cx).children(|cx| {
                            button(cx).text("First");
                            button(cx).text("Second");
                        });
                    });
                });
        }
    }
    for inherited in [Direction::Ltr, Direction::Rtl] {
        let mut ui = Tester::new(
            DirectionDemo {
                open: true,
                inherited,
            },
            800,
            480,
        )
        .unwrap();
        let mirrored = |ui: &Tester<DirectionDemo>| {
            ui.find("First").unwrap().bounds[0] > ui.find("Second").unwrap().bounds[0]
        };
        let initially_rtl = inherited == Direction::Rtl;
        assert_eq!(mirrored(&ui), initially_rtl);
        let first = ui.find("First").unwrap().id;
        ui.click("RTL").unwrap();
        assert_eq!(mirrored(&ui), !initially_rtl);
        ui.update_view(|v| v.open = false).unwrap();
        assert_eq!(mirrored(&ui), !initially_rtl);
        ui.update_view(|v| v.open = true).unwrap();
        ui.click("RTL").unwrap();
        assert_eq!(mirrored(&ui), initially_rtl);
        assert_eq!(ui.find("First").unwrap().id, first);
    }
}
