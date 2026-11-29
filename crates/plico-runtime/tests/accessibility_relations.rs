use plico::{Display, prelude::*};
use plico_renderer::{SemanticNode, SemanticRole};
use plico_runtime::{HostView, testing::Tester};

struct Checkout {
    card: String,
    search: String,
    consent: bool,
    disabled: bool,
    linked: bool,
    invalid: bool,
    caption: &'static str,
}

impl HostView for Checkout {
    #[component]
    fn show(&mut self, cx: &mut UiContext) {
        column(cx).gap(8).children(|cx| {
            let (caption, _) = cx.capture_element(|cx| {
                text(cx, self.caption);
            });
            let (card, _) = cx.capture_control(|cx| {
                text_input_string(cx, "Number", &mut self.card).response();
            });
            let (hint, _) = cx.capture_element(|cx| {
                row(cx).gap(4).children(|cx| {
                    text(cx, "Digits only.");
                    text(cx, "Keep the card nearby.");
                });
            });
            let (hidden, _) = cx.capture_element(|cx| {
                column(cx).display(Display::None).children(|cx| {
                    text(cx, "Used for verification.");
                });
            });
            let (error, _) = cx.capture_element(|cx| {
                text(cx, "Check the card number.");
            });
            let (hidden_error, _) = cx.capture_element(|cx| {
                column(cx).display(Display::None).children(|cx| {
                    text(cx, "The card number is required.");
                });
            });
            if self.linked {
                cx.labelled_by(card, caption);
                cx.described_by(card, hint);
                cx.described_by(card, hidden);
                cx.described_by(card, hint);
                cx.error_message(card, hidden_error);
                cx.error_message(card, error);
                cx.set_invalid(card, self.invalid);
            }
            let (query, _) = cx.capture_control(|cx| {
                search_box(cx, "Query", &mut self.search).response();
            });
            let (query_label, _) = cx.capture_element(|cx| {
                text(cx, "Find a receipt");
            });
            cx.labelled_by(query, query_label);

            // The control, caption and relationship are all replayed by memo.
            cx.memo((self.consent, self.disabled), |cx| {
                let (consent, _) = cx.capture_control(|cx| {
                    checkbox(cx, "", &mut self.consent).disabled(self.disabled);
                });
                let (caption, _) = cx.capture_element(|cx| {
                    text(cx, "Save payment method");
                });
                cx.labelled_by(consent, caption);
            });
        });
    }
}

fn checkout() -> Tester<Checkout> {
    Tester::new(
        Checkout {
            card: String::new(),
            search: String::new(),
            consent: false,
            disabled: false,
            linked: true,
            invalid: true,
            caption: "Card number",
        },
        500,
        620,
    )
    .unwrap()
}

fn node(ui: &Tester<Checkout>, role: SemanticRole, label: &str) -> SemanticNode {
    ui.get_by_role(role, label).unwrap()
}

fn click_caption(ui: &mut Tester<Checkout>, label: &str) {
    let [left, top, right, bottom] = node(ui, SemanticRole::Label, label).bounds;
    let x = f64::from((left + right) / 2.);
    let y = f64::from((top + bottom) / 2.);
    ui.press_at(x, y).unwrap();
    ui.release_at(x, y).unwrap();
}

#[test]
fn captions_rename_focus_and_activate_declared_controls() {
    let mut ui = checkout();
    let card = node(&ui, SemanticRole::TextInput, "Card number");
    let caption = node(&ui, SemanticRole::Label, "Card number");
    assert_eq!(
        card.relations.as_ref().unwrap().labelled_by,
        Some(caption.id)
    );
    click_caption(&mut ui, "Card number");
    assert_eq!(ui.snapshot().focus, Some(card.id));
    ui.type_text("4242").unwrap();
    assert_eq!(ui.view().card, "4242");

    // The caption was declared after the composite editor.
    click_caption(&mut ui, "Find a receipt");
    assert!(
        node(&ui, SemanticRole::TextInput, "Find a receipt")
            .states
            .search
    );
    ui.type_text("gift").unwrap();
    assert_eq!(ui.view().search, "gift");

    ui.update_view(|view| view.caption = "Billing card")
        .unwrap();
    assert_eq!(
        node(&ui, SemanticRole::TextInput, "Billing card").id,
        card.id
    );
    click_caption(&mut ui, "Save payment method");
    assert!(ui.view().consent);
    click_caption(&mut ui, "Save payment method");
    assert!(!ui.view().consent);
    ui.update_view(|view| view.disabled = true).unwrap();
    assert!(node(&ui, SemanticRole::CheckBox, "Save payment method").disabled);
    click_caption(&mut ui, "Save payment method");
    assert!(!ui.view().consent);
}

#[test]
fn linked_descriptions_include_hidden_text_errors_and_memoized_relationships() {
    let mut ui = checkout();
    let card = node(&ui, SemanticRole::TextInput, "Card number");
    let error = node(&ui, SemanticRole::Label, "Check the card number.");
    let relations = card.relations.as_ref().unwrap();
    assert!(card.states.invalid);
    assert_eq!(relations.error_messages, [error.id]);
    assert_eq!(
        card.described_by.len(),
        2,
        "hidden help has no native relation ID and duplicates collapse"
    );
    assert_eq!(
        relations.description.as_deref(),
        Some(
            "The card number is required.\nCheck the card number.\nDigits only. Keep the card nearby.\nUsed for verification."
        )
    );
    ui.update_view(|view| view.invalid = false).unwrap();
    let card = node(&ui, SemanticRole::TextInput, "Card number");
    assert!(!card.states.invalid);
    assert!(card.relations.as_ref().unwrap().error_messages.is_empty());
    assert_eq!(
        card.relations.as_ref().unwrap().description.as_deref(),
        Some("Digits only. Keep the card nearby.\nUsed for verification.")
    );
    assert_eq!(card.described_by.len(), 1);
    assert!(
        ui.get_by_role(SemanticRole::CheckBox, "Save payment method")
            .is_ok()
    );

    ui.update_view(|view| view.linked = false).unwrap();
    let card = node(&ui, SemanticRole::TextInput, "Number");
    assert!(card.relations.is_none());
    assert!(card.described_by.is_empty());
    click_caption(&mut ui, "Card number");
    assert_ne!(ui.snapshot().focus, Some(card.id));
}
