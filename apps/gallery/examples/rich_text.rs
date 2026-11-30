//! Native attributed text editor hosted in an ordinary Plico layout slot.
#[cfg(not(target_arch = "wasm32"))]
fn main() -> Result<(), plico_desktop::DesktopError> {
    use plico::prelude::*;
    use plico::{Align, PopoverState, TextBuffer};
    use plico_desktop::{HostView, SurfaceSource, WindowOptions};
    use plico_editor::richtext::{
        Attributes, Document, FormatState, InlineFormat, ListKind, Paragraph, ParagraphStyle,
        RichTextEditor, Run, Text,
    };
    use std::{cell::Cell, rc::Rc};

    const SLOT: &str = "editor";
    struct Notes {
        document: Document,
        edit_link: Rc<Cell<bool>>,
        link_open: PopoverState,
        link_url: TextBuffer,
    }
    impl HostView for Notes {
        #[component]
        fn show(&mut self, cx: &mut UiContext<'_>) {
            let theme = cx.theme();
            let metrics = theme.metrics;
            column(cx)
                .width_percent(100.)
                .height_percent(100.)
                .padding(metrics.space(4))
                .gap(metrics.space(3))
                .children(|cx| {
                    row(cx)
                        .gap(4.)
                        .align(Align::Center)
                        .wrap(true)
                        .children(|cx| {
                            let formats = self.document.formatting();
                            for (label, name, format) in [
                                ("B", "Bold", InlineFormat::Bold),
                                ("I", "Italic", InlineFormat::Italic),
                                ("U", "Underline", InlineFormat::Underline),
                                ("S", "Strikethrough", InlineFormat::Strikethrough),
                                ("</>", "Inline code", InlineFormat::Code),
                            ] {
                                cx.keyed(plico::Key::Static(name), |cx| {
                                    let active = formats.inline(format) == FormatState::On;
                                    if command(cx, label, name, active, false) {
                                        self.document.toggle(format);
                                    }
                                });
                            }

                            divider(cx);
                            for (level, name) in [(0, "Body"), (1, "H1"), (2, "H2"), (3, "H3")] {
                                cx.keyed(plico::Key::Static(name), |cx| {
                                    let active = !formats.paragraphs_mixed
                                        && formats.paragraph.heading == level;
                                    if command(cx, name, name, active, false) {
                                        self.document.set_heading(level);
                                    }
                                });
                            }

                            divider(cx);
                            for (label, name, kind) in [
                                ("• List", "Bulleted list", ListKind::Bullets),
                                ("1. List", "Numbered list", ListKind::Numbers),
                                ("☑ Tasks", "Task list", ListKind::Tasks),
                            ] {
                                cx.keyed(plico::Key::Static(name), |cx| {
                                    if command(
                                        cx,
                                        label,
                                        name,
                                        formats.paragraph.list == kind,
                                        false,
                                    ) {
                                        self.document.toggle_list(kind);
                                    }
                                });
                            }
                            if command(cx, "❝", "Quote", formats.paragraph.quote, false) {
                                self.document.toggle_quote();
                            }
                            if command(cx, "{ }", "Code block", formats.paragraph.code_block, false)
                            {
                                self.document.toggle_code_block();
                            }

                            divider(cx);
                            for (name, align) in [
                                ("Left", Align::Start),
                                ("Center", Align::Center),
                                ("Right", Align::End),
                            ] {
                                cx.keyed(plico::Key::Static(name), |cx| {
                                    if command(
                                        cx,
                                        name,
                                        name,
                                        formats.paragraph.align == align,
                                        false,
                                    ) {
                                        self.document.set_align(align);
                                    }
                                });
                            }
                            link_panel(cx, self, &formats.link);

                            divider(cx);
                            if command(cx, "Undo", "Undo", false, !self.document.can_undo()) {
                                self.document.undo();
                            }
                            if command(cx, "Redo", "Redo", false, !self.document.can_redo()) {
                                self.document.redo();
                            }
                        });
                    column(cx)
                        .key(SLOT)
                        .aria_label("Note")
                        .grow(1.)
                        .min_height(0.)
                        .radius(f32::from(metrics.radius))
                        .border(1., Color::Border)
                        .clip(true)
                        .end();
                });
        }
    }

    #[component]
    fn command(
        cx: &mut UiContext<'_>,
        label: &str,
        name: &str,
        active: bool,
        disabled: bool,
    ) -> bool {
        let background = if active {
            Color::Selection
        } else {
            Color::Control
        };
        let metrics = cx.theme().metrics;
        button_base(cx, name)
            .keep_pointer_focus()
            .disabled(disabled)
            .background(background)
            .radius(f32::from(metrics.radius))
            .padding_x(9)
            .padding_y(4)
            .min_width(30.)
            .children(|cx| {
                text(cx, label).weight(550);
            })
            .response
            .clicked()
    }

    #[component]
    fn divider(cx: &mut UiContext<'_>) {
        column(cx)
            .width(1.)
            .height(20.)
            .background(Color::Border)
            .end();
    }

    #[component]
    fn link_panel(cx: &mut UiContext<'_>, notes: &mut Notes, current: &str) {
        let requested = notes.edit_link.replace(false);
        if requested || !notes.link_open.is_open() {
            notes.link_url.set(current.to_owned().into());
        }
        if requested {
            notes.link_open.open();
        }
        popover(cx, &mut notes.link_open, "Link")
            .keep_pointer_focus()
            .width(280.)
            .children(|cx| {
                let input = text_input(cx, "URL", &notes.link_url)
                    .placeholder("https://")
                    .width_percent(100.)
                    .response();
                row(cx).gap(4.).children(|cx| {
                    let apply = button(cx).text("Apply link").clicked();
                    let remove = !current.is_empty() && button(cx).text("Remove link").clicked();
                    if apply || input.submitted() || remove {
                        if remove {
                            notes.document.set_link("");
                        } else if let Some(url) = notes.link_url.text() {
                            notes.document.set_link(url.trim());
                        }
                        cx.close_popover();
                    }
                });
            });
    }

    fn paragraph(style: ParagraphStyle, runs: Vec<Run>) -> Paragraph {
        Paragraph {
            style,
            runs,
            end_attributes: None,
        }
    }

    let document = Document::new(Text::from_paragraphs([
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
    ]));
    let edit_link = Rc::new(Cell::new(false));
    let mut editor = RichTextEditor::new(document.clone());
    let link_request = edit_link.clone();
    editor.on_link_command(move || link_request.set(true));
    let source = SurfaceSource::new(
        Notes {
            document,
            edit_link,
            link_open: PopoverState::default(),
            link_url: TextBuffer::new(),
        },
        editor,
        SLOT,
    );
    plico_desktop::run_source(
        source,
        WindowOptions::new()
            .title("Plico · Rich text")
            .initial_inner_size(720, 520),
    )
}

#[cfg(target_arch = "wasm32")]
fn main() {}
