use super::*;

const SOURCE: &str = r###"use plico::prelude::*;
fn ordinary( ){let n=1;}
#[component]
#[rustfmt::skip]
fn screen(cx: &mut UiContext) {
    column(cx)
        .padding(20)
        .gap(8) + |cx| {
            // Keep ;; { in comments and raw strings.
            text(cx, r#"literal ;; { .children( }"#);
            row(cx)
                .gap(8) + |cx| /* marker comment */  {
                    button(cx).text("Save").primary();
                };
            match true { true => {text(cx,"yes");} false => {} }
        };
}
#[rustfmt::skip]
fn unrelated( ) { let n= 2; }
"###;

#[test]
fn nested_operator_children_with_callback_arguments_are_stable() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("nested.rs");
    let input = br#"#[component]
#[rustfmt::skip]
fn screen(cx: &mut UiContext) {
    column(cx).grow(1.).min_height(0.).padding_x(28).padding_y(8).gap(16).scroll_y(true) + |cx| {
        match page {
            0 => virtual_list(cx, items.len(), 94.).height(430.).rows(
                |index| items[index].id,
                |cx, index| {
                    row(cx).height(94.).gap(14).padding(10).align(Align::Center) + |cx| {
                        column(cx).gap(5).grow(1.) + |cx| {
                            heading(cx, &items[index].title, "A long description for nested content");
                            text(cx, &items[index].destination).font_size(14).weight(650);
                        };
                    };
                },
            ),
            _ => {
                column(cx).max_width(920.).padding(22).gap(14).radius(18.).background(Color::Panel).border(1., Color::Border) + |cx| {
                    heading(cx, "Appearance and network", "Your local port and display preferences.");
                };
            }
        }
    };
}
"#;
    for width in [60, 80, 120] {
        let mut formatter = Formatter::new(&path, "2024", width).unwrap();
        let once = formatter.format(input).unwrap();
        assert_eq!(formatter.format(&once).unwrap(), once);
    }
}

#[test]
fn argument_lists_pack_to_one_line_or_wrap_within_the_width() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("arguments.rs");
    let input = br#"#[component]
#[rustfmt::skip]
fn screen(cx: &mut UiContext) {
    if icon_button(
        cx,
        "Restore projects",
        &crate::icons::ARCHIVE_RESTORE,
        true,
        false,
    )
    .clicked()
    {
        work();
    }
}
"#;
    let mut formatter = Formatter::new(&path, "2024", 120).unwrap();
    let once = formatter.format(input).unwrap();
    let output = String::from_utf8_lossy(&once);
    assert!(
            output.contains(
                "if icon_button(cx, \"Restore projects\", &crate::icons::ARCHIVE_RESTORE, true, false).clicked()"
            ),
            "{output}"
        );
    assert_eq!(formatter.format(&once).unwrap(), once);

    // Below the width the same call wraps greedily instead of stacking
    // one argument per line.
    let mut narrow = Formatter::new(&path, "2024", 72).unwrap();
    let wrapped = narrow.format(input).unwrap();
    let output = String::from_utf8_lossy(&wrapped);
    assert!(
            output.contains("if icon_button(cx, \"Restore projects\",\n        &crate::icons::ARCHIVE_RESTORE, true, false).clicked()"),
            "{output}"
        );
    assert_eq!(narrow.format(&wrapped).unwrap(), wrapped);

    // A single argument that cannot fit a line keeps the vertical layout.
    let long = br#"#[component]
#[rustfmt::skip]
fn screen(cx: &mut UiContext) {
    if icon_button(
        cx,
        "Restore every archived project including the ones hidden by the filter pane",
        &crate::icons::ARCHIVE_RESTORE,
        true,
        false,
    )
    .clicked()
    {
        work();
    }
}
"#;
    let mut tiny = Formatter::new(&path, "2024", 60).unwrap();
    let kept = tiny.format(long).unwrap();
    assert_eq!(tiny.format(&kept).unwrap(), kept);
}

#[test]
fn packed_if_conditions_keep_their_brace_on_the_same_line() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("counter.rs");
    let input = r#"#[component]
#[rustfmt::skip]
fn counter(cx: &mut UiContext, count: &mut i32) {
    if button(cx).text("-").aria_label("Decrement").ghost().clicked()
    {
        *count -= 1;
    }
    if button(cx).text("+").aria_label("Increment").primary().clicked()
    {
        *count += 1;
    }
    if ready // keep this comment
    {
        work();
    }
}
"#;
    for width in [60, 120] {
        let mut formatter = Formatter::new(&path, "2024", width).unwrap();
        let once = formatter.format(input.as_bytes()).unwrap();
        let output = String::from_utf8_lossy(&once);
        if width == 120 {
            assert!(output.contains(".ghost().clicked() {"), "{output}");
            assert!(output.contains(".primary().clicked() {"), "{output}");
        }
        assert!(
            output.contains("// keep this comment\n") && !output.contains("if ready {"),
            "{output}"
        );
        assert_eq!(formatter.format(&once).unwrap(), once);
    }
}

#[test]
fn simple_conditionals_pack_only_when_the_line_fits() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("conditional.rs");
    let input = b"#[component]\n#[rustfmt::skip]\nfn screen(cx: &mut UiContext) {\n    text(cx, if self.over { 0xeee4da } else { 0xedcf72 });\n    text(cx, if flag { work(); 1 } else { 2 });\n}\n";
    for width in [60, 80, 120] {
        let mut formatter = Formatter::new(&path, "2024", width).unwrap();
        let once = formatter.format(input).unwrap();
        let output = String::from_utf8_lossy(&once);
        if width >= 80 {
            assert!(
                output.contains("if self.over { 0xeee4da } else { 0xedcf72 }"),
                "{output}"
            );
        }
        assert_eq!(formatter.format(&once).unwrap(), once);
    }
}

#[test]
fn owned_children_format_idempotently() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("owned_children.rs");
    let mut formatter = Formatter::new(&path, "2024", 120).unwrap();
    let input = include_bytes!("../../../plico-tree/examples/owned_children.rs");
    let once = formatter.format(input).unwrap();
    assert_eq!(formatter.format(&once).unwrap(), once);
}

#[test]
fn native_operator_children_are_flat_and_idempotent() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("operator.rs");
    let source = br###"#[component]
#[rustfmt::skip]
fn screen(cx: &mut UiContext) {
    let bits = 1 << 3;
    let padding = 16 + 4;
    column(cx).padding(20).gap(8) + |cx| {
        text(cx, "literal + |cx| { stays intact");
        row(cx).width(200.).height(100.).padding(16).gap(12).radius(8.).grow(1.).shrink(0.) + |cx| {
            text(cx, r#"raw
   unchanged
string"#);
        };
        row(cx) /* retain comment */ + |cx| { text(cx, "comment"); };
    };
}
"###;
    for width in [60, 80, 120] {
        let mut formatter = Formatter::new(&path, "2024", width).unwrap();
        let formatted = formatter.format(source).unwrap();
        assert_eq!(formatter.format(&formatted).unwrap(), formatted);
        let text = String::from_utf8(formatted).unwrap();
        assert!(
            text.contains("column(cx).padding(20).gap(8) + |cx| {"),
            "{text}"
        );
        assert!(text.contains("        text(cx, \"literal"), "{text}");
        assert!(text.contains("raw\n   unchanged\nstring"), "{text}");
        assert!(text.contains("/* retain comment */"));
        assert!(text.contains("let bits = 1 << 3;"));
        assert!(text.contains("let padding = 16 + 4;"));
    }
}

#[test]
fn component_operators_comments_and_rustfmt_compose_at_multiple_widths() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("sample.rs");
    for width in [60, 80, 120] {
        let mut formatter = Formatter::new(&path, "2024", width).unwrap();
        let formatted = formatter.format(SOURCE.as_bytes()).unwrap();
        assert_eq!(formatter.format(&formatted).unwrap(), formatted);
        let text = String::from_utf8(formatted.clone()).unwrap();
        assert!(text.contains("fn ordinary() {\n    let n = 1;\n}"));
        assert!(text.contains("column(cx).padding(20).gap(8) + |cx| {"));
        assert!(text.contains("/* marker comment */"));
        assert!(text.contains(r##"r#"literal ;; { .children( }"#"##));
        assert!(text.contains("fn unrelated( ) { let n= 2; }"));
        assert!(!text.contains("__plico_double_semi_marker"));
        let tree = formatter.parse(&formatted).unwrap();
        assert!(!operator_children::uses_retired_children(&tree, &formatted));
        assert_eq!(formatter.rustfmt(&formatted).unwrap(), formatted);
    }
}

#[test]
fn native_children_and_namespaced_components_work_inside_impls() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("sample.rs");
    let source = br#"struct Demo;
impl Demo {
#[plico::component]
#[rustfmt::skip]
fn screen(cx: &mut UiContext) {
    column(cx).padding(20).gap(8).children(|inner| {
        text(inner, "hello");
    });
}
}"#;
    let mut formatter = Formatter::new(&path, "2024", 120).unwrap();
    let formatted = formatter.format(source).unwrap();
    assert_eq!(formatter.format(&formatted).unwrap(), formatted);
    assert!(
        String::from_utf8_lossy(&formatted)
            .contains("column(cx).padding(20).gap(8).children(|inner| {")
    );
    let canonical = String::from_utf8_lossy(source).replace("plico::component", "component");
    let formatted = formatter.format(canonical.as_bytes()).unwrap();
    assert_eq!(formatter.format(&formatted).unwrap(), formatted);
    assert!(
        String::from_utf8_lossy(&formatted)
            .contains("column(cx).padding(20).gap(8).children(|inner| {")
    );
}

#[test]
fn long_chains_pack_multiple_methods_on_every_line() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("sample.rs");
    let source = br#"#[component]
#[rustfmt::skip]
fn screen(cx: &mut UiContext) {
    column(cx).padding(16).gap(8).width(320.).background(Color::Panel).radius(12.).border(1., Color::Border).height(100.).grow(1.) + |cx| {
        text(cx, "hello");
    };
}"#;
    for width in [60, 80, 120] {
        let mut formatter = Formatter::new(&path, "2024", width).unwrap();
        let formatted = formatter.format(source).unwrap();
        assert_eq!(formatter.format(&formatted).unwrap(), formatted);
        let text = String::from_utf8_lossy(&formatted);
        let continuation: Vec<_> = text
            .lines()
            .filter(|line| line.trim_start().starts_with('.'))
            .collect();
        assert!(!continuation.is_empty(), "{text}");
        assert!(
            continuation.iter().any(|line| line.contains(").")),
            "continuations must remain packed: {text}"
        );
        assert!(
            text.lines().all(|line| line.chars().count() <= width),
            "width {width}: {text}"
        );
    }
}

#[test]
fn moving_multiline_methods_aligns_contents_without_changing_raw_strings() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("sample.rs");
    let source = br###"#[component]
#[rustfmt::skip]
fn screen(cx: &mut UiContext) {
    column(cx).padding(20).children(|inner| {
        let raw = r#"literal
      keep these spaces
"#;

        row(inner).gap(8).children(|inner| {
            text(inner, "nested");
        });
    });
}"###;
    let mut formatter = Formatter::new(&path, "2024", 120).unwrap();
    let formatted = formatter.format(source).unwrap();
    assert_eq!(formatter.format(&formatted).unwrap(), formatted);
    let text = String::from_utf8_lossy(&formatted);
    assert!(
        text.contains("    column(cx).padding(20).children(|inner| {\n        let raw"),
        "{text}"
    );
    assert!(
        text.contains("            text(inner, \"nested\");"),
        "{text}"
    );
    assert!(text.contains("literal\n      keep these spaces\n"));
}

#[test]
fn multiline_operator_headers_keep_nested_blocks_aligned() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("sample.rs");
    let source = br#"#[component]
#[rustfmt::skip]
fn screen(cx: &mut UiContext) {
    column(cx).width_percent(100.).height(0.).grow(1.).align(Align::Center).scroll_y(true).padding(18).gap(16).background(PAPER).radius(10.) + |cx| {
        column(cx).width(320.).gap(14) + |cx| {
            text(cx, "content");
        };
    };
}"#;
    for width in [60, 80, 120] {
        let mut formatter = Formatter::new(&path, "2024", width).unwrap();
        let formatted = formatter.format(source).unwrap();
        let text = String::from_utf8_lossy(&formatted);
        assert!(text.contains("+ |cx|\n    {"), "{text}");
        assert!(
            text.contains("column(cx).width(320.).gap(14) + |cx| {"),
            "{text}"
        );
        assert_eq!(formatter.format(&formatted).unwrap(), formatted);
        assert_eq!(formatter.rustfmt(&formatted).unwrap(), formatted);
    }
}

#[test]
fn invalid_source_and_nested_marked_functions_are_rejected() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("sample.rs");
    let mut formatter = Formatter::new(&path, "2024", 120).unwrap();
    assert!(formatter.format(b"fn broken( {").is_err());
    let error = formatter
        .format(b"#[component] fn screen(cx: &mut UiContext) { column(cx);; {} }")
        .unwrap_err();
    assert!(error.to_string().contains("layout;; children was removed"));

    assert!(
        formatter
            .format(
                br#"#[component] #[rustfmt::skip] fn outer(cx: &mut UiContext) {
            #[component] #[rustfmt::skip] fn inner(cx: &mut UiContext) {}
        }"#
            )
            .is_err()
    );
}

#[test]
fn owned_declaration_selection_uses_the_parameter_type() {
    let source = br#"
#[rustfmt :: skip]
fn qualify<'t>(ui: &'t mut plico_tree::Ui<'t>) {
  column().gap(12.).show(ui, |ui| { text("Hello").show(ui); });
}

#[rustfmt::skip]
fn unrelated(f: fn(&mut Ui<'_>), x: &mut CustomUi) {
  ordinary(  x  );
}
"#;
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("owned.rs");
    let mut formatter = Formatter::new(&path, "2024", 76).unwrap();
    let output = formatter.format(source).unwrap();
    let text = std::str::from_utf8(&output).unwrap();
    assert!(
        text.contains("    column().gap(12.).show(ui, |ui| {\n        text(\"Hello\").show(ui);"),
        "{text}"
    );
    assert!(text.contains("  ordinary(  x  );"), "{text}");
    assert_eq!(formatter.format(&output).unwrap(), output);
    assert_eq!(formatter.rustfmt(&output).unwrap(), output);
}

#[test]
fn owned_children_align_to_wrapped_terminal_methods() {
    let source = br##"
#[rustfmt::skip]
fn show(ui: &mut Ui<'_>) {
    column().width_full().min_width(0.).padding(24.).gap(18.).background(Color::Surface).show(ui, |ui| {
        if button_base("An extended accessibility label").key("details").selected(selected).width_full().padding(8.).show_children(ui, |ui| {
            row().gap(8.).show(ui, |ui| {
                icon(&icons::CHEVRON_RIGHT).size(18., 18.).show(ui);
                // A literal keeps its interior whitespace.
                text(r#"one
  two"#).show(ui);
            });
        }).clicked() { update_model(); }
    });
}
"##;
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("owned.rs");
    for width in [72, 88, 120] {
        let mut formatter = Formatter::new(&path, "2024", width).unwrap();
        let output = formatter.format(source).unwrap();
        let text = std::str::from_utf8(&output).unwrap();
        assert!(text.contains("r#\"one\n  two\"#"), "{text}");
        assert!(text.contains("// A literal"));
        if width == 72 {
            assert!(
                text.contains("        .background(Color::Surface).show(ui, |ui| {\n            if button_base"),
                "{text}"
            );
            assert!(
                text.contains("                .padding(8.).show_children(ui, |ui| {\n                    row().gap(8.)"),
                "{text}"
            );
            assert!(text.contains("                }).clicked()"), "{text}");
        }
        assert_eq!(formatter.format(&output).unwrap(), output);
        assert_eq!(formatter.rustfmt(&output).unwrap(), output);
    }
}

#[test]
fn owned_children_follow_the_opening_line_with_generic_and_wrapped_calls() {
    let source = br#"
#[rustfmt::skip]
fn draw(ui: &mut Ui<'_>) {
    column().width_full().min_width(0.).padding(24.).gap(18.).background(Color::Surface).show::<()>(ui, |ui| {
        text("Inline arguments").show(ui);
    });
    column()
        .show(
            ui,
            |very_long_name_for_the_context: &mut plico_tree::Ui<'_>| {
                text("Wrapped arguments").show(very_long_name_for_the_context);
            },
        );
}
"#;
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("owned.rs");
    let mut formatter = Formatter::new(&path, "2024", 72).unwrap();
    let once = formatter.format(source).unwrap();
    let text = std::str::from_utf8(&once).unwrap();
    assert!(
        text.contains(
            ".show::<()>(ui, |ui| {\n            text(\"Inline arguments\").show(ui);\n        });"
        ),
        "{text}"
    );
    assert_eq!(formatter.format(&once).unwrap(), once);
    assert_eq!(formatter.rustfmt(&once).unwrap(), once);

    // Verify the post-pass directly, since rustfmt can choose a different
    // argument layout depending on local configuration.
    let vertical = br#"
fn draw(ui: &mut Ui<'_>) {
    column()
        .show(
            ui,
            |ui| {
                text("Wrapped arguments").show(ui);
            },
        );
}
"#;
    assert_eq!(
        formatter.align_owned_children(vertical.to_vec()).unwrap(),
        vertical
    );
}

#[test]
fn owned_children_collect_nested_indentation_without_moving_opaque_lines() {
    let source = br##"fn draw(ui: &mut Ui<'_>) {
    column()
        .show(ui, |ui| {
        row()
            .show(ui, |ui| {
            consume! {
  format-sensitive tokens
            }
            /* Intentionally aligned
  in the comment */
            text(r#"first
  second"#).show(ui);
        });
    });
}
"##;
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("owned.rs");
    let mut formatter = Formatter::new(&path, "2024", 88).unwrap();
    let output = formatter.align_owned_children(source.to_vec()).unwrap();
    let text = std::str::from_utf8(&output).unwrap();
    assert!(
        text.contains("            row()\n                .show(ui, |ui| {"),
        "{text}"
    );
    assert!(
        text.contains("                    consume! {\n  format-sensitive tokens\n            }"),
        "{text}"
    );
    assert!(
        text.contains("                    /* Intentionally aligned\n  in the comment */"),
        "{text}"
    );
    assert!(
        text.contains("                    text(r#\"first\n  second\"#).show(ui);"),
        "{text}"
    );
    assert!(
        text.ends_with("                });\n        });\n}\n"),
        "{text}"
    );
    assert_eq!(
        formatter.align_owned_children(output.clone()).unwrap(),
        output
    );
}

#[test]
fn owned_children_leave_single_argument_callbacks_to_rustfmt() {
    let source = br#"fn draw(ui: &mut Ui<'_>) {
    service()
        .show(|| {
        callback();
    });
}
"#;
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("owned.rs");
    let mut formatter = Formatter::new(&path, "2024", 88).unwrap();
    assert_eq!(
        formatter.align_owned_children(source.to_vec()).unwrap(),
        source
    );
}

#[test]
fn argument_alignment_preserves_multiline_macro_contents() {
    let source = br#"fn draw(ui: &mut Ui<'_>) {
    column()
        .show(
            ui,
            |ui| {
                consume! {
  keep this source column
                }
                text("Sibling").show(ui);
            },
        );
}
"#;
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("owned.rs");
    let mut formatter = Formatter::new(&path, "2024", 88).unwrap();
    let output = formatter.align_arguments(source.to_vec()).unwrap();
    let text = std::str::from_utf8(&output).unwrap();
    assert!(
        text.contains("            consume! {\n  keep this source column\n                }"),
        "{text}"
    );
    assert!(
        text.contains("            text(\"Sibling\").show(ui);"),
        "{text}"
    );
    assert_eq!(formatter.align_arguments(output.clone()).unwrap(), output);
}

#[test]
fn marker_spelling_in_a_raw_string_does_not_block_formatting() {
    let source = br##"#[rustfmt::skip]
fn draw(ui: &mut Ui<'_>) {
    column()
        .gap(8.)
        .show(ui, |ui| {
            text(r#"#[doc = "__plico_component_format_skip__"]"#).show(ui);
        });
}
"##;
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("owned.rs");
    let mut formatter = Formatter::new(&path, "2024", 100).unwrap();
    let output = formatter.format(source).unwrap();
    let text = std::str::from_utf8(&output).unwrap();
    assert!(text.contains("column().gap(8.).show(ui, |ui| {"), "{text}");
    assert!(output.windows(MARKER.len()).any(|window| window == MARKER));
    assert_eq!(formatter.format(&output).unwrap(), output);
}

#[test]
fn owned_children_follow_ui_closure_bindings_but_ignore_unrelated_callbacks() {
    let source = br#"fn draw(cx: &mut plico_tree::Ui<'_>, data: &Data) {
    service()
        .show(data, |value| {
        log(value);
    });
    cx.local(|| false, |state, screen| {
        column()
            .show(screen, |child| {
            row()
                .show(child, |contents| {
                checkbox("Select", state).show(contents);
            });
        });
    });
}
"#;
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("owned.rs");
    let mut formatter = Formatter::new(&path, "2024", 96).unwrap();
    let output = formatter.align_owned_children(source.to_vec()).unwrap();
    let text = std::str::from_utf8(&output).unwrap();
    assert!(
        text.contains(".show(data, |value| {\n        log(value);\n    });"),
        "{text}"
    );
    assert!(
        text.contains(
            "                    .show(child, |contents| {\n                        checkbox("
        ),
        "{text}"
    );
    assert_eq!(
        formatter.align_owned_children(output.clone()).unwrap(),
        output
    );
}

#[test]
fn packed_arguments_reserve_room_for_indent_and_the_following_chain() {
    let source = br#"fn draw(ui: &mut Ui<'_>) {
    let _ = create(
        first_long_argument,
        second_long_argument,
        third_long_argument,
    ).into_result()?;
}
"#;
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("width.rs");
    for (width, fits) in [(40, false), (48, true)] {
        let mut formatter = Formatter::new(&path, "2024", width).unwrap();
        let tree = formatter.parse(source).unwrap();
        let args = nodes(tree.root_node())
            .into_iter()
            .find(|node| node.kind() == "arguments")
            .unwrap();
        assert_eq!(formatter.packed_arguments(source, args).is_some(), fits);
    }
}

#[test]
fn owned_children_keep_the_closure_base_when_it_cannot_move_deeper() {
    let source = br#"fn draw(ui: &mut Ui<'_>) {
    column()
        .show(ui, |ui| {
        text("A long label that cannot be split").show(ui);
    });
}
"#;
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("width.rs");
    let mut formatter = Formatter::new(&path, "2024", 54).unwrap();
    assert_eq!(
        formatter.align_owned_children(source.to_vec()).unwrap(),
        source
    );
}

#[test]
fn owned_children_respect_local_and_destructured_context_bindings() {
    let source = br#"fn draw(ui: &mut Ui<'_>, service: Service) {
    let render = ui;
    {
        let (ui, _) = service.parts();
        service
            .show(ui, |value| {
            inspect(value);
        });
    }
    column()
        .show(render, |child| {
        text("Nested UI").show(child);
    });
}
"#;
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("owned.rs");
    let mut formatter = Formatter::new(&path, "2024", 92).unwrap();
    let output = formatter.align_owned_children(source.to_vec()).unwrap();
    let text = std::str::from_utf8(&output).unwrap();
    assert!(
        text.contains(".show(ui, |value| {\n            inspect(value);\n        });"),
        "{text}"
    );
    assert!(
        text.contains(".show(render, |child| {\n            text("),
        "{text}"
    );
    assert_eq!(
        formatter.align_owned_children(output.clone()).unwrap(),
        output
    );
}

#[test]
fn owned_children_follow_widget_callbacks_with_extra_parameters() {
    let input = br#"fn draw(ui: &mut Ui<'_>, service: Service) {
    plot(axes)
        .show(ui, |child, area| {
        area
            .with(child, |ui| {
            sidebar_item("Home")
                .show_with(ui, |ui| {
                text("Trailing").show(ui);
            });
        });
    });
    segmented(labels, value)
        .show_custom(ui, row(), style_item, |ui, label, selected| {
        text(label).bold(selected).show(ui);
    });
    service
        .with(service.context(), |value| {
        inspect(value);
    });
}
"#;
    let expected = br#"fn draw(ui: &mut Ui<'_>, service: Service) {
    plot(axes)
        .show(ui, |child, area| {
            area
                .with(child, |ui| {
                    sidebar_item("Home")
                        .show_with(ui, |ui| {
                            text("Trailing").show(ui);
                        });
                });
        });
    segmented(labels, value)
        .show_custom(ui, row(), style_item, |ui, label, selected| {
            text(label).bold(selected).show(ui);
        });
    service
        .with(service.context(), |value| {
        inspect(value);
    });
}
"#;
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("owned.rs");
    let mut formatter = Formatter::new(&path, "2024", 100).unwrap();
    let output = formatter.align_owned_children(input.to_vec()).unwrap();
    assert_eq!(std::str::from_utf8(&output), std::str::from_utf8(expected));
    assert_eq!(
        formatter.align_owned_children(output.clone()).unwrap(),
        output
    );
}

#[test]
fn owned_children_respect_conditional_bindings_and_the_else_scope() {
    let input = br#"fn draw(ui: &mut Ui<'_>, service: Service) {
    if let Some(ui) = service.context()
        && service
            .show(ui, |value| {
            inspect(value);
        })
    {
        service
            .with(ui, |value| {
            inspect(value);
        });
    } else {
        column()
            .show(ui, |ui| {
            text("Outer context").show(ui);
        });
    }
    while let Some(ui) = service.context() {
        service
            .show(ui, |value| {
            inspect(value);
        });
    }
}
"#;
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("owned.rs");
    let mut formatter = Formatter::new(&path, "2024", 92).unwrap();
    let output = formatter.align_owned_children(input.to_vec()).unwrap();
    let expected = std::str::from_utf8(input).unwrap().replace(
        ".show(ui, |ui| {\n            text(\"Outer context\").show(ui);\n        });",
        ".show(ui, |ui| {\n                text(\"Outer context\").show(ui);\n            });",
    );
    assert_eq!(std::str::from_utf8(&output).unwrap(), expected);
}

#[test]
fn owned_children_in_each_split_pane_keep_their_context() {
    let input = br#"#[rustfmt::skip]
fn draw(ui: &mut Ui<'_>, size: &mut f32) {
    split_pane(size).show(
        ui,
        |first| {
            first.container(spec(), |contents| {
                row().aria_label("A container inside the first pane").show(contents, |ui| {
                    text("Files").show(ui);
                });
            });
        },
        |second| {
            row().aria_label("A container inside the second pane").show(second, |ui| {
                text("Editor").show(ui);
            });
        },
    );
}
"#;
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("owned.rs");
    let mut formatter = Formatter::new(&path, "2024", 65).unwrap();
    let output = formatter.format(input).unwrap();
    let formatted = std::str::from_utf8(&output).unwrap();
    assert!(
        formatted.contains(".show(contents, |ui| {\n                        text(\"Files\").show(ui);\n                    });"),
        "{formatted}"
    );
    assert!(
        formatted.contains(".show(second, |ui| {\n                    text(\"Editor\").show(ui);\n                });"),
        "{formatted}"
    );
    assert_eq!(formatter.format(&output).unwrap(), output);
    assert_eq!(formatter.rustfmt(&output).unwrap(), output);
}

#[test]
fn keep_last_setter_with_children_without_splitting_nested_arguments() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("pair.rs");
    let source = br#"#[rustfmt::skip]
#[component]
fn card(ui: &mut Ui<'_>) {
    column().position(Position::Relative).width_full().height(260.).clip(true).radius(18.).background(Color::Panel).show(ui, |ui| {
        button("Go").width_full().height(42.).padding(8.).align(Align::Center).justify(Justify::Center).disabled(!deck.can_add()).show_children(ui, |ui| {
            text("Title").show(ui);
        });
    });
    column().position(Position::Relative).width_full().height(260.).clip(true).radius(18.).background(Color::Panel)
        // Keep the boundary.
        .show(ui, |ui| {
            text("Comment").show(ui);
        });
}
"#;
    let mut formatter = Formatter::new(&path, "2024", 120).unwrap();
    let output = formatter.format(source).unwrap();
    let text = String::from_utf8_lossy(&output);
    assert!(
        text.contains("\n        .background(Color::Panel).show(ui, |ui| {"),
        "{text}"
    );
    assert!(
        text.contains(".disabled(!deck.can_add()).show_children(ui, |ui| {"),
        "{text}"
    );
    assert!(
        text.contains(".background(Color::Panel)\n        // Keep the boundary.\n        .show("),
        "{text}"
    );
    assert_eq!(formatter.format(&output).unwrap(), output);
    assert_eq!(formatter.rustfmt(&output).unwrap(), output);
}
