use plico::prelude::*;
use plico_renderer::SemanticRole;
use plico_runtime::{HostView, testing::Tester};

#[derive(Clone, Copy)]
enum Field {
    Choice,
    Completion,
    Tokens,
}

struct Dialog {
    field: Field,
    modal: ModalState,
    query: String,
    tags: Vec<String>,
}

impl HostView for Dialog {
    fn show(&mut self, cx: &mut UiContext) {
        modal(cx, &mut self.modal)
            .motion(Motion::None)
            .children(|cx| match self.field {
                Field::Choice => {
                    combobox(cx, "Field", &mut self.query, &[]);
                }
                Field::Completion => {
                    autocomplete(cx, "Field", &mut self.query, &[]);
                }
                Field::Tokens => {
                    token_field(cx, "Field", &mut self.tags, &[])
                        .query(&mut self.query)
                        .response();
                }
            });
    }
}

fn dialog(field: Field) -> Tester<Dialog> {
    let mut modal = ModalState::default();
    modal.open();
    Tester::new(
        Dialog {
            field,
            modal,
            query: String::new(),
            tags: Vec::new(),
        },
        400,
        300,
    )
    .unwrap()
}

#[test]
fn arrows_open_an_empty_suggestion_session_and_escape_closes_it_before_the_dialog() {
    for field in [Field::Choice, Field::Completion, Field::Tokens] {
        for arrow in ["ArrowDown", "ArrowUp"] {
            let mut ui = dialog(field);
            ui.key(arrow).unwrap();
            assert!(ui.all_by_role(SemanticRole::ListBox).is_empty());
            ui.key("Escape").unwrap();
            assert!(
                ui.view().modal.is_open(),
                "{arrow} opens the suggestion session"
            );
            ui.key("Escape").unwrap();
            assert!(!ui.view().modal.is_open());
        }
    }
}

#[test]
fn escape_after_an_unmatched_token_query_keeps_the_draft() {
    let mut ui = dialog(Field::Tokens);
    ui.type_text("unknown").unwrap();
    ui.key("Escape").unwrap();
    assert!(ui.view().modal.is_open());
    assert_eq!(ui.view().query, "unknown");
    ui.key("Enter").unwrap();
    assert_eq!(ui.view().tags, ["unknown"]);
    assert!(ui.view().query.is_empty());
}
