//! Native editing and intrinsic size for MyGO TextInputBase and TextAreaBase.
use plico::prelude::*;
use plico_renderer::{ImeEvent, SemanticRole, UiEvent};
use plico_runtime::{HostView, testing::Tester};

#[derive(Default)]
struct Form {
    name: String,
    draft: String,
    paragraphs: String,
    themed: String,
    changes: usize,
    submissions: usize,
    no_wrap: bool,
    read_only: bool,
}

impl HostView for Form {
    #[component]
    fn show(&mut self, cx: &mut UiContext<'_>) {
        column(cx)
            .align(Align::Start)
            .gap(8.)
            .padding(12.)
            .children(|cx| {
                let response = text_input_base(cx, "Name", &mut self.name)
                    .placeholder("Name here")
                    .response();
                self.submissions += usize::from(response.submitted());
                let draft = text_area_base(cx, "Draft", &mut self.draft)
                    .width(160.)
                    .lines(1, 4)
                    .fixed_line_height(19.)
                    .placeholder("Draft here")
                    .read_only(self.read_only);
                if if self.no_wrap { draft.no_wrap() } else { draft }.changed() {
                    self.changes += 1;
                }
                text_area_base(cx, "Paragraphs", &mut self.paragraphs)
                    .width(160.)
                    .fixed_line_height(19.);
                text_area(cx, "Themed area", &mut self.themed)
                    .width(160.)
                    .height(95.)
                    .response();
            });
    }
}

fn tester() -> Tester<Form> {
    Tester::new(Form::default(), 500, 400).unwrap()
}

fn height(ui: &Tester<Form>, name: &str) -> f32 {
    let [_, top, _, bottom] = ui
        .get_by_role(SemanticRole::TextInput, name)
        .unwrap()
        .bounds;
    bottom - top
}

#[test]
fn text_area_grows_by_wrapped_lines_and_then_scrolls() {
    let mut ui = tester();
    let line = height(&ui, "Draft");
    assert_eq!(line, 19.);
    let hard = height(&ui, "Paragraphs");
    assert!((hard - line * 3.).abs() < 1., "hard={hard} line={line}");
    assert_eq!(height(&ui, "Themed area"), 95.);
    ui.update_view(|view| view.draft = "one line".into())
        .unwrap();
    assert!((height(&ui, "Draft") - line).abs() < 1.);
    ui.update_view(|view| view.draft = "word ".repeat(12))
        .unwrap();
    assert!(height(&ui, "Draft") > line * 1.5);
    ui.update_view(|view| view.draft = "word ".repeat(400))
        .unwrap();
    assert!((height(&ui, "Draft") - line * 4.).abs() < 1.);
    let bounds = ui.find("Draft").unwrap().bounds;
    assert!(
        ui.placed_nodes()
            .iter()
            .any(|node| node.rect == bounds && node.scroll.range[1] > line)
    );
    assert_eq!(ui.view().changes, 0);

    ui.update_view(|view| view.no_wrap = true).unwrap();
    assert!((height(&ui, "Draft") - line).abs() < 1.);
    assert!(
        ui.placed_nodes().iter().any(
            |node| node.rect == ui.find("Draft").unwrap().bounds && node.scroll.range[0] > 160.
        )
    );
    ui.update_view(|view| view.paragraphs = "1\n2\n3\n4\n".into())
        .unwrap();
    assert!((height(&ui, "Paragraphs") - line * 5.).abs() < 1.);
}

#[test]
fn base_fields_keep_native_editing_and_leave_the_frame_to_the_application() {
    let mut ui = tester();
    let name = ui.get_by_role(SemanticRole::TextInput, "Name").unwrap();
    let draft = ui.get_by_role(SemanticRole::TextInput, "Draft").unwrap();
    assert!(!name.states.multiline);
    assert!(draft.states.multiline);
    assert!((name.bounds[2] - name.bounds[0] - 200.).abs() < 1.);
    assert!(ui.placed_nodes().iter().any(|node| node.rect == name.bounds
        && node.paint.background.is_none()
        && node.paint.border.is_none()
        && node.paint.border_radii.max() == 0.
        && node.content_origin == [name.bounds[0], name.bounds[1]]));

    ui.key("Tab").unwrap();
    ui.type_text("林").unwrap();
    ui.key("Enter").unwrap();
    assert_eq!(ui.view().name, "林");
    assert_eq!(ui.view().submissions, 1);
    ui.key("Tab").unwrap();
    ui.type_text("第一行").unwrap();
    ui.key("Enter").unwrap();
    ui.type_text("第二行").unwrap();
    assert_eq!(ui.view().draft, "第一行\n第二行");
    assert_eq!(ui.view().submissions, 1);
    assert_eq!(ui.view().changes, 3);

    ui.update_view(|state| state.read_only = true).unwrap();
    ui.type_text("不可写").unwrap();
    assert_eq!(ui.view().draft, "第一行\n第二行");
    assert_eq!(ui.snapshot().focus, Some(draft.id));
    assert!(ui.find("Draft").unwrap().states.read_only);
}

#[test]
fn composition_can_grow_the_area_without_changing_its_value() {
    let mut ui = tester();
    ui.click("Draft").unwrap();
    let line = height(&ui, "Draft");
    ui.dispatch_event(UiEvent::Ime(ImeEvent::Preedit {
        text: "word ".repeat(17),
        cursor: None,
    }))
    .unwrap();
    assert!(height(&ui, "Draft") > line * 1.5);
    assert!(ui.view().draft.is_empty());
    assert_eq!(ui.view().changes, 0);
    ui.dispatch_event(UiEvent::Ime(ImeEvent::Preedit {
        text: String::new(),
        cursor: None,
    }))
    .unwrap();
    assert!((height(&ui, "Draft") - line).abs() < 1.);
}

#[test]
fn custom_caret_paints_without_affecting_ime_geometry_or_layout() {
    use plico_renderer::{FrameSource, PaintCommand, PrimitiveShape, SemanticAction, TextContext};
    use plico_runtime::Source;

    struct CaretDemo {
        text: String,
        width: f32,
        ink: Color,
    }

    impl HostView for CaretDemo {
        fn show(&mut self, cx: &mut UiContext<'_>) {
            text_input_base(cx, "Caret demo", &mut self.text)
                .width(140.)
                .caret_width(self.width)
                .placeholder("Empty")
                .placeholder_color(self.ink);
        }
    }

    let mut source = Source::new(CaretDemo {
        text: String::new(),
        width: 4.,
        ink: Color::Danger,
    });
    let mut text = TextContext::new();
    source.build_frame(&mut text, 320, 120);
    let target = source
        .semantics()
        .node_by_role(SemanticRole::TextInput, "Caret demo", None)
        .unwrap()
        .id;
    assert!(source.handle_semantic_action(SemanticAction::Focus { target }));
    source.build_frame(&mut text, 320, 120);
    let caret = |source: &Source<CaretDemo>| {
        source
            .placed_nodes()
            .iter()
            .filter_map(|node| node.paint.widget.as_ref())
            .flat_map(|scene| scene.commands.iter())
            .find_map(|command| {
                let PaintCommand::Fill { shape, .. } = command else {
                    return None;
                };
                let PrimitiveShape::Rect(rect) = shape.primitive()? else {
                    return None;
                };
                Some(rect.width())
            })
    };
    assert_eq!(caret(&source), Some(4.));
    let area = source.ime_state().unwrap().cursor_area;
    source.update(|view| {
        view.width = 0.;
        view.ink = Color::Accent;
    });
    source.build_frame(&mut text, 320, 120);
    assert_eq!(caret(&source), None);
    assert_eq!(source.ime_state().unwrap().cursor_area, area);
    assert_eq!(source.frame_diagnostics().backend.layout_runs, 0);
}
