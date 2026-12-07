//! Native attributed text editing in a retained Gallery example.
#[cfg(not(target_arch = "wasm32"))]
mod desktop {
    use plico_desktop::WindowOptions;
    use plico_editor::richtext::{
        Attributes, Document, FormatState, InlineFormat, ListKind, Paragraph, ParagraphStyle,
        RichTextEditor, Run, Text,
    };
    use plico_tree::prelude::*;
    use std::{
        cell::{Cell, RefCell},
        rc::Rc,
    };

    struct Notes {
        document: Document,
        editor: Rc<RefCell<RichTextEditor>>,
        edit_link: Rc<Cell<bool>>,
        link_open: bool,
        link_url: String,
        focus_editor: bool,
    }

    impl Notes {
        fn new(document: Document) -> Self {
            let edit_link = Rc::new(Cell::new(false));
            let mut editor = RichTextEditor::new(document.clone());
            let request = edit_link.clone();
            editor.on_link_command(move || request.set(true));
            Self {
                document,
                editor: Rc::new(RefCell::new(editor)),
                edit_link,
                link_open: false,
                link_url: String::new(),
                focus_editor: false,
            }
        }

        #[rustfmt::skip]
        fn toolbar(&mut self, ui: &mut Ui<'_>) {
            let before = self.document.revision();
            let formats = self.document.formatting();
            for (label, name, format) in [
                ("B", "Bold", InlineFormat::Bold),
                ("I", "Italic", InlineFormat::Italic),
                ("U", "Underline", InlineFormat::Underline),
                ("S", "Strikethrough", InlineFormat::Strikethrough),
                ("</>", "Inline code", InlineFormat::Code),
            ] {
                ui.keyed(name, |ui| {
                    if command(ui, label, name, formats.inline(format) == FormatState::On, false) {
                        self.document.toggle(format);
                    }
                });
            }
            separator(ui);
            for (level, name) in [(0, "Body"), (1, "H1"), (2, "H2"), (3, "H3")] {
                ui.keyed(name, |ui| {
                    let active = !formats.paragraphs_mixed && formats.paragraph.heading == level;
                    if command(ui, name, name, active, false) {
                        self.document.set_heading(level);
                    }
                });
            }
            separator(ui);
            for (label, name, kind) in [
                ("• List", "Bulleted list", ListKind::Bullets),
                ("1. List", "Numbered list", ListKind::Numbers),
                ("☑ Tasks", "Task list", ListKind::Tasks),
            ] {
                ui.keyed(name, |ui| {
                    if command(ui, label, name, formats.paragraph.list == kind, false) {
                        self.document.toggle_list(kind);
                    }
                });
            }
            if command(ui, "❝", "Quote", formats.paragraph.quote, false) {
                self.document.toggle_quote();
            }
            if command(ui, "{ }", "Code block", formats.paragraph.code_block, false) {
                self.document.toggle_code_block();
            }
            separator(ui);
            for (name, align) in [
                ("Left", Align::Start),
                ("Center", Align::Center),
                ("Right", Align::End),
            ] {
                ui.keyed(name, |ui| {
                    if command(ui, name, name, formats.paragraph.align == align, false) {
                        self.document.set_align(align);
                    }
                });
            }
            self.link_panel(ui, &formats.link);
            separator(ui);
            if command(ui, "Undo", "Undo", false, !self.document.can_undo()) {
                self.document.undo();
            }
            if command(ui, "Redo", "Redo", false, !self.document.can_redo()) {
                self.document.redo();
            }
            if self.document.revision() != before || self.document.formatting() != formats {
                ui.request_rebuild();
            }
        }

        fn link_panel(&mut self, ui: &mut Ui<'_>, current: &str) {
            let requested = self.edit_link.replace(false);
            if requested || !self.link_open {
                self.link_url = current.to_owned();
            }
            self.link_open |= requested;
            let was_open = self.link_open;
            let close = anchored_popover("Link", &mut self.link_open)
                .trigger(button("Link").keep_pointer_focus())
                .width(280.)
                .show(ui, |ui| {
                    let input = text_input("URL", &mut self.link_url)
                        .placeholder("https://")
                        .autofocus(true)
                        .width_full()
                        .show(ui);
                    let (apply, remove) = row()
                        .gap(4.)
                        .show(ui, |ui| {
                            let apply = button("Apply link").show(ui).clicked();
                            let remove =
                                !current.is_empty() && button("Remove link").show(ui).clicked();
                            (apply, remove)
                        })
                        .inner;
                    if remove {
                        self.document.set_link("");
                    } else if apply || input.submitted {
                        self.document.set_link(self.link_url.trim());
                    }
                    remove || apply || input.submitted
                })
                .unwrap_or(false);
            if close || (was_open && !self.link_open) {
                self.link_open = false;
                self.focus_editor = true;
                ui.request_rebuild();
            }
        }
    }

    impl TreeView for Notes {
        fn show(&mut self, ui: &mut Ui<'_>) {
            let metrics = ui.theme().metrics;
            column()
                .size_full()
                .padding(f32::from(metrics.space(4)))
                .gap(f32::from(metrics.space(3)))
                .show(ui, |ui| {
                    row()
                        .gap(4.)
                        .align(Align::Center)
                        .wrap(true)
                        .show(ui, |ui| self.toolbar(ui));
                    hosted(&self.editor)
                        .aria_label("Note")
                        .request_focus(std::mem::take(&mut self.focus_editor))
                        .revision(self.document.revision())
                        .width_full()
                        .height(0.)
                        .min_height(0.)
                        .grow(1.)
                        .radius(f32::from(metrics.radius))
                        .border(1., Color::Border)
                        .clip(true)
                        .show(ui);
                });
        }
    }

    fn command(ui: &mut Ui<'_>, label: &str, name: &str, active: bool, disabled: bool) -> bool {
        button(label)
            .aria_label(name)
            .keep_pointer_focus()
            .disabled(disabled)
            .background(if active {
                Color::Selection
            } else {
                Color::Control
            })
            .padding_x(9.)
            .padding_y(4.)
            .min_width(30.)
            .show(ui)
            .clicked()
    }

    fn separator(ui: &mut Ui<'_>) {
        box_().size(1., 20.).background(Color::Border).show(ui);
    }

    #[cfg(test)]
    mod tests {
        use super::*;
        use plico::{KeyEvent, KeyPhase, Modifiers};
        use plico_renderer::{
            EffectCompletion, FrameSource, Point, PointerButton, PointerEvent, PointerPhase,
            SemanticAction, UiEvent,
            platform::{ClipboardContent, EffectPayload, EffectResult, EffectScope},
        };
        use plico_tree::{Size, testing::TreeTester};

        #[test]
        fn formatting_and_link_edit_keep_the_document_selection() {
            let document = sample_document();
            let mut ui =
                TreeTester::with_viewport(Notes::new(document.clone()), Size::new(720., 520.));
            let note = ui.find("Note").expect("hosted rich-text editor");
            let [x0, y0, x1, y1] = note.bounds;
            ui.click_point((x0 + x1) / 2., (y0 + y1) / 2.);
            assert_eq!(ui.semantics().focus, Some(note.id));
            let semantics = ui.semantics();
            let revision = semantics.input_text[&note.id].revision;
            assert!(
                ui.source
                    .handle_semantic_action(SemanticAction::SetTextSelection {
                        target: note.id,
                        revision,
                        selection: [0, 5],
                    })
            );
            ui.frame();

            ui.click_button("B");
            assert_eq!(ui.semantics().focus, Some(note.id));
            assert_eq!(document.selection(), [0, 5]);
            assert_eq!(document.formatting().bold, FormatState::On);

            let primary = if cfg!(target_os = "macos") {
                Modifiers::META
            } else {
                Modifiers::CONTROL
            };
            ui.source.dispatch(
                &mut ui.text,
                UiEvent::Key(KeyEvent::logical(KeyPhase::Down, "k", primary)),
            );
            ui.frame();
            let url = ui.find("URL").expect("open link popover");
            assert_eq!(ui.semantics().focus, Some(url.id));
            ui.type_text("https://example.test/");
            ui.press_key("Enter");

            assert!(ui.find("URL").is_none());
            assert_eq!(ui.semantics().focus, Some(note.id));
            assert_eq!(document.selection(), [0, 5]);
            assert_eq!(document.formatting().link, "https://example.test/");

            let revision = ui.semantics().input_text[&note.id].revision;
            assert!(
                ui.source
                    .handle_semantic_action(SemanticAction::ActivateTextLink {
                        target: note.id,
                        revision,
                        start: 0,
                    })
            );
            assert!(matches!(
                ui.source.take_effect().unwrap().payload,
                EffectPayload::OpenUrl { url } if url == "https://example.test/"
            ));
        }

        #[test]
        fn native_menu_uses_window_coordinates_and_routes_paste_to_the_editor() {
            let document = sample_document();
            let mut ui =
                TreeTester::with_viewport(Notes::new(document.clone()), Size::new(720., 520.));
            let [x0, y0, _, _] = ui.find("Note").unwrap().bounds;
            ui.source.dispatch(
                &mut ui.text,
                UiEvent::Pointer(PointerEvent {
                    phase: PointerPhase::Down,
                    position: Point {
                        x: f64::from(x0) + 16.,
                        y: f64::from(y0) + 16.,
                    },
                    button: Some(PointerButton::Secondary),
                    buttons: 2,
                    modifiers: Modifiers::empty(),
                    properties: Default::default(),
                }),
            );
            let menu = ui
                .source
                .take_effect()
                .expect("native context-menu request");
            let EffectPayload::ContextMenuShow(request) = &menu.payload else {
                panic!("expected context menu");
            };
            assert_eq!(menu.scope, EffectScope::Window(request.window_id));
            let position = request.position.as_ref().expect("pointer position");
            assert_eq!(
                [position.x, position.y],
                [x0.round() as i32 + 16, y0.round() as i32 + 16]
            );
            ui.source.complete_effect(EffectCompletion {
                id: menu.id,
                op: menu.payload.op(),
                result: EffectResult::ContextMenuSelection(Some("paste".into())),
            });
            let paste = ui.source.take_effect().expect("clipboard read request");
            assert!(matches!(
                paste.payload,
                EffectPayload::ClipboardReadFormats { .. }
            ));
            assert_ne!(paste.id, menu.id);
            ui.source.complete_effect(EffectCompletion {
                id: paste.id,
                op: paste.payload.op(),
                result: EffectResult::ClipboardContent(ClipboardContent {
                    text: Some("Pasted from menu".into()),
                    ..ClipboardContent::default()
                }),
            });
            ui.frame();
            assert!(document.text().plain_text().contains("Pasted from menu"));
        }
    }

    pub fn run() -> Result<(), plico_desktop::DesktopError> {
        plico_desktop::run_source(
            TreeSource::with_clock(Notes::new(sample_document()), plico::SystemClock::default()),
            WindowOptions::new()
                .title("Plico · Rich text")
                .initial_inner_size(720, 520),
        )
    }
    fn paragraph(style: ParagraphStyle, runs: Vec<Run>) -> Paragraph {
        Paragraph {
            style,
            runs,
            end_attributes: None,
        }
    }

    fn sample_document() -> Document {
        Document::new(Text::from_paragraphs([
            paragraph(
                ParagraphStyle {
                    heading: 1,
                    ..ParagraphStyle::default()
                },
                vec![Run::new("Field notes", Attributes::default())],
            ),
            paragraph(
                ParagraphStyle::default(),
                vec![
                    Run::new("Keep short observations together, ", Attributes::default()),
                    Run::new(
                        "mark what matters",
                        Attributes {
                            weight: 700,
                            ..Attributes::default()
                        },
                    ),
                    Run::new(
                        ", and use a task list for the next visit.",
                        Attributes::default(),
                    ),
                ],
            ),
            paragraph(
                ParagraphStyle {
                    list: ListKind::Tasks,
                    checked: true,
                    ..ParagraphStyle::default()
                },
                vec![Run::new(
                    "Record the morning temperature",
                    Attributes::default(),
                )],
            ),
            paragraph(
                ParagraphStyle {
                    list: ListKind::Tasks,
                    ..ParagraphStyle::default()
                },
                vec![Run::new(
                    "Compare readings after sunset",
                    Attributes::default(),
                )],
            ),
            paragraph(
                ParagraphStyle {
                    quote: true,
                    ..ParagraphStyle::default()
                },
                vec![Run::new(
                    "北面有雾，能见度约二百米。",
                    Attributes::default(),
                )],
            ),
        ]))
    }
}

#[cfg(not(target_arch = "wasm32"))]
fn main() -> Result<(), plico_desktop::DesktopError> {
    desktop::run()
}

#[cfg(target_arch = "wasm32")]
fn main() {}
