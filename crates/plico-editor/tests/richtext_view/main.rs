mod clipboard;
mod editing;
mod hosted_editor;
mod ime_geometry;
mod layout;
mod menu;
mod selection;
use plico::{KeyEvent, KeyPhase, Modifiers, Theme};
use plico_editor::richtext::{
    Attachment, Attributes, Document, InlineFormat, ListKind, Paragraph, ParagraphStyle,
    RichTextEditor, Run, Text,
};
use plico_renderer::testing::draw_frame;
use plico_renderer::{
    FrameSource, ImeEvent, PaintCommand, Scene, SemanticAction, SemanticRole, TextContext, UiEvent,
    Widget, WidgetGeometry, WidgetHarness, WidgetRasterImage,
};
use plico_tree::{
    TreeSource, TreeView, Ui,
    widgets::{button_base, column, hosted},
};
use std::{cell::RefCell, rc::Rc};

fn key(key: &str, modifiers: Modifiers) -> UiEvent {
    UiEvent::key_down(key, modifiers)
}

fn harness(document: Document, size: [f32; 2]) -> WidgetHarness<RichTextEditor> {
    let mut harness = WidgetHarness::new(RichTextEditor::new(document));
    harness.layout(WidgetGeometry {
        content_size: size,
        ..WidgetGeometry::default()
    });
    harness.widget_mut().focus_changed(true);
    harness
}

struct EditorFrames {
    scene: Scene,
    text: TextContext,
    height: u32,
}

impl EditorFrames {
    fn new(host: &mut dyn FrameSource, height: u32) -> Self {
        host.set_semantics_enabled(true);
        Self {
            scene: Scene::new(),
            text: TextContext::new(),
            height,
        }
    }

    fn draw(&mut self, host: &mut dyn FrameSource) {
        draw_frame(
            host,
            &mut self.scene,
            &mut self.text,
            (400, self.height),
            1.,
        );
    }
}

#[track_caller]
fn focus_note(host: &mut dyn FrameSource) -> u64 {
    let snapshot = host.semantic_snapshot().unwrap();
    let target = snapshot.expect_node(SemanticRole::TextInput, "Note").id;
    assert!(host.handle_semantic_action(SemanticAction::Focus { target }));
    target
}

struct Host {
    editor: Rc<RefCell<RichTextEditor>>,
    revision: u64,
}

impl TreeView for Host {
    fn show(&mut self, ui: &mut Ui<'_>) {
        column().size_full().show(ui, |ui| {
            button_base("Format")
                .width(84.)
                .height(32.)
                .keep_pointer_focus()
                .show(ui);
            hosted(&self.editor)
                .aria_label("Note")
                .width(360.)
                .height(160.)
                .revision(self.revision)
                .show(ui);
            button_base("After").width(84.).height(32.).show(ui);
        });
    }
}

fn host(editor: RichTextEditor) -> TreeSource<Host> {
    TreeSource::new(Host {
        editor: Rc::new(RefCell::new(editor)),
        revision: 0,
    })
}
