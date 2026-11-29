use plico::prelude::*;
use plico_renderer::SemanticRole;
use plico_runtime::{HostView, testing::Tester};

struct Settings {
    caption: &'static str,
    email: String,
    notifications: bool,
    disabled: bool,
    bad_email: bool,
    wide_label: bool,
    hide_notifications: bool,
    mode: usize,
    direction: Direction,
}

impl HostView for Settings {
    #[component]
    fn show(&mut self, cx: &mut UiContext) {
        column(cx)
            .direction(self.direction)
            .children(|cx| self.fields(cx));
    }
}

impl Settings {
    #[component]
    fn fields(&mut self, cx: &mut UiContext) {
        form(cx, |cx| {
            field(cx, self.caption)
                .description("Used for receipts")
                .error(if self.bad_email {
                    "Invalid email address"
                } else {
                    ""
                })
                .children(|cx| {
                    text_input_string(cx, "", &mut self.email).response();
                });
            fieldset_group(cx, "Preferences")
                .disabled(self.disabled)
                .children(|cx| {
                    cx.memo(
                        (
                            self.wide_label,
                            self.hide_notifications,
                            self.notifications,
                            self.disabled,
                        ),
                        |cx| {
                            column(cx)
                                .display(if self.hide_notifications {
                                    Display::None
                                } else {
                                    Display::Flex
                                })
                                .children(|cx| {
                                    field(
                                        cx,
                                        if self.wide_label {
                                            "Notification preferences"
                                        } else {
                                            "Sound"
                                        },
                                    )
                                    .children(|cx| {
                                        switch(cx, "Notify me", &mut self.notifications);
                                    });
                                });
                        },
                    );
                    field(cx, "Delivery").children(|cx| {
                        radio_group(cx, |cx| {
                            if radio(cx, "Daily", self.mode == 0).clicked() {
                                self.mode = 0;
                            }
                            if radio(cx, "Weekly", self.mode == 1).clicked() {
                                self.mode = 1;
                            }
                        });
                    });
                });
        });
    }
}

fn settings() -> Tester<Settings> {
    let mut ui = Tester::new(
        Settings {
            caption: "Email",
            email: String::new(),
            notifications: false,
            disabled: false,
            bad_email: true,
            wide_label: true,
            hide_notifications: false,
            mode: 1,
            direction: Direction::Ltr,
        },
        520,
        330,
    )
    .unwrap();
    ui.settle_for(5, std::time::Duration::ZERO).unwrap();
    ui
}

struct ValidationForm {
    amount: String,
    tax: String,
    invoice: String,
    notes: String,
    hide_tax: bool,
    invalid_only: bool,
}

impl HostView for ValidationForm {
    #[component]
    fn show(&mut self, cx: &mut UiContext<'_>) {
        form(cx, |cx| {
            field(cx, "Amount")
                .description("Before discounts")
                .children(|cx| {
                    decimal_input(cx, "", &mut self.amount, "0", "", "0.01");
                    cx.memo(self.hide_tax, |cx| {
                        column(cx)
                            .display(if self.hide_tax {
                                Display::None
                            } else {
                                Display::Flex
                            })
                            .children(|cx| {
                                text_input_string(cx, "Tax", &mut self.tax)
                                    .validation_error("Enter a tax code");
                            });
                    });
                    field(cx, "Invoice").children(|cx| {
                        text_input_string(cx, "", &mut self.invoice)
                            .validation_error("Invoice number is missing");
                    });
                });
            field(cx, "Notes").children(|cx| {
                text_input_string(cx, "", &mut self.notes).invalid(self.invalid_only);
            });
        });
    }
}

#[test]
fn fields_show_editor_validation_once_and_keep_it_bound_to_the_editor() {
    let mut ui = Tester::new(
        ValidationForm {
            amount: "1.00".into(),
            tax: String::new(),
            invoice: String::new(),
            notes: String::new(),
            hide_tax: false,
            invalid_only: true,
        },
        670,
        440,
    )
    .unwrap();
    ui.settle_for(6, std::time::Duration::ZERO).unwrap();
    ui.click("Amount").unwrap();
    ui.key("End").unwrap();
    ui.type_text("1").unwrap();

    let amount = ui.get_by_role(SemanticRole::TextInput, "Amount").unwrap();
    let fault = ui
        .get_by_role(SemanticRole::Label, "Use at most 2 decimal places")
        .unwrap();
    let hint = ui
        .get_by_role(SemanticRole::Label, "Before discounts")
        .unwrap();
    let tax = ui.get_by_role(SemanticRole::TextInput, "Tax").unwrap();
    let tax_fault = ui
        .get_by_role(SemanticRole::Label, "Enter a tax code")
        .unwrap();
    let invoice = ui.get_by_role(SemanticRole::TextInput, "Invoice").unwrap();
    let invoice_fault = ui
        .get_by_role(SemanticRole::Label, "Invoice number is missing")
        .unwrap();
    let notes = ui.get_by_role(SemanticRole::TextInput, "Notes").unwrap();
    assert_eq!(ui.view().amount, "1.00");
    assert!(amount.states.invalid && tax.states.invalid && invoice.states.invalid);
    assert!(notes.states.invalid && notes.described_by.is_empty());
    assert_eq!(amount.described_by, [fault.id, hint.id]);
    assert_eq!(tax.described_by, [tax_fault.id]);
    assert_eq!(invoice.described_by, [invoice_fault.id]);
    assert!(fault.bounds[1] >= tax.bounds[3]);
    assert!(fault.bounds[1] < hint.bounds[1]);
    assert!(invoice_fault.bounds[1] >= invoice.bounds[3]);
    assert!(invoice_fault.bounds[1] < fault.bounds[1]);

    ui.key("Backspace").unwrap();
    let amount = ui.get_by_role(SemanticRole::TextInput, "Amount").unwrap();
    assert!(!amount.states.invalid);
    assert_eq!(amount.described_by, [hint.id]);
    assert!(
        ui.get_by_role(SemanticRole::Label, "Use at most 2 decimal places")
            .is_err()
    );

    ui.update_view(|view| {
        view.hide_tax = true;
        view.invalid_only = false;
    })
    .unwrap();
    assert!(
        ui.get_by_role(SemanticRole::Label, "Enter a tax code")
            .is_err()
    );
    assert!(
        !ui.get_by_role(SemanticRole::TextInput, "Notes")
            .unwrap()
            .states
            .invalid
    );
}

fn click_label<V: HostView>(ui: &mut Tester<V>, label: &str) {
    let caption = ui.get_by_role(SemanticRole::Label, label).unwrap();
    let [left, top, right, bottom] = caption.bounds;
    let x = f64::from((left + right) / 2.);
    let y = f64::from((top + bottom) / 2.);
    ui.press_at(x, y).unwrap();
    ui.release_at(x, y).unwrap();
}

#[test]
fn captions_focus_editors_and_selected_radios_or_activate_a_toggle() {
    let mut ui = settings();
    let email = ui.get_by_role(SemanticRole::TextInput, "Email").unwrap();
    let error = ui
        .get_by_role(SemanticRole::Label, "Invalid email address")
        .unwrap();
    let hint = ui
        .get_by_role(SemanticRole::Label, "Used for receipts")
        .unwrap();
    assert!(email.states.invalid);
    assert_eq!(email.described_by, [error.id, hint.id]);

    click_label(&mut ui, "Email");
    assert_eq!(ui.snapshot().focus, Some(email.id));
    ui.type_text("a@example.test").unwrap();
    assert_eq!(ui.view().email, "a@example.test");

    click_label(&mut ui, "Notification preferences");
    let toggle = ui.get_by_role(SemanticRole::Switch, "Notify me").unwrap();
    assert_eq!(ui.snapshot().focus, Some(toggle.id));
    assert!(ui.view().notifications);

    click_label(&mut ui, "Delivery");
    let weekly = ui.get_by_role(SemanticRole::RadioButton, "Weekly").unwrap();
    assert_eq!(ui.snapshot().focus, Some(weekly.id));
    assert_eq!(ui.view().mode, 1);

    ui.update_view(|view| {
        view.caption = "Billing email";
        view.bad_email = false;
        view.disabled = true;
    })
    .unwrap();
    let editor = ui
        .get_by_role(SemanticRole::TextInput, "Billing email")
        .unwrap();
    assert_eq!(editor.id, email.id);
    assert!(!editor.states.invalid);
    assert_eq!(editor.described_by, [hint.id]);
    assert!(
        ui.get_by_role(SemanticRole::Group, "Preferences")
            .unwrap()
            .disabled
    );
    click_label(&mut ui, "Notification preferences");
    assert!(
        ui.view().notifications,
        "a disabled fieldset ignores the caption"
    );
}

#[test]
fn fieldset_labels_share_intrinsic_column_and_shrink_after_text_changes() {
    let mut ui = settings();
    let label_right =
        |ui: &Tester<Settings>, name| ui.get_by_role(SemanticRole::Label, name).unwrap().bounds[2];
    let right = label_right(&ui, "Email");
    assert_eq!(right, label_right(&ui, "Notification preferences"));
    assert_eq!(right, label_right(&ui, "Delivery"));
    let editor = ui.get_by_role(SemanticRole::TextInput, "Email").unwrap();
    let toggle = ui.get_by_role(SemanticRole::Switch, "Notify me").unwrap();
    assert_eq!(editor.bounds[0], toggle.bounds[0]);
    assert!(
        (editor.bounds[1] - ui.get_by_role(SemanticRole::Label, "Email").unwrap().bounds[1]).abs()
            < 12.
    );

    ui.update_view(|view| view.bad_email = false).unwrap();
    ui.settle_for(5, std::time::Duration::ZERO).unwrap();
    assert_eq!(label_right(&ui, "Email"), right);

    ui.update_view(|view| view.wide_label = false).unwrap();
    ui.settle_for(5, std::time::Duration::ZERO).unwrap();
    let narrow = label_right(&ui, "Email");
    assert!(narrow < right);
    assert_eq!(narrow, label_right(&ui, "Sound"));
    assert_eq!(narrow, label_right(&ui, "Delivery"));

    ui.update_view(|view| {
        view.wide_label = true;
        view.hide_notifications = true;
    })
    .unwrap();
    ui.settle_for(5, std::time::Duration::ZERO).unwrap();
    assert_eq!(label_right(&ui, "Email"), narrow);
}

#[test]
fn form_reverses_shared_label_columns_and_memoized_fields_with_direction() {
    let mut ui = settings();
    let label =
        |ui: &Tester<Settings>, name| ui.get_by_role(SemanticRole::Label, name).unwrap().bounds;
    let toggle = |ui: &Tester<Settings>| {
        ui.get_by_role(SemanticRole::Switch, "Notify me")
            .unwrap()
            .bounds
    };
    assert!(label(&ui, "Notification preferences")[2] < toggle(&ui)[0]);

    ui.update_view(|view| view.direction = Direction::Rtl)
        .unwrap();
    ui.settle_for(5, std::time::Duration::ZERO).unwrap();
    let email = ui.get_by_role(SemanticRole::TextInput, "Email").unwrap();
    let left = label(&ui, "Email")[0];
    assert!(left > email.bounds[2]);
    assert_eq!(left, label(&ui, "Notification preferences")[0]);
    assert_eq!(left, label(&ui, "Delivery")[0]);
    assert_eq!(email.bounds[2], toggle(&ui)[2]);
    click_label(&mut ui, "Email");
    assert_eq!(ui.snapshot().focus, Some(email.id));

    ui.update_view(|view| view.direction = Direction::Ltr)
        .unwrap();
    ui.settle_for(5, std::time::Duration::ZERO).unwrap();
    assert!(label(&ui, "Notification preferences")[2] < toggle(&ui)[0]);
}

#[test]
fn captions_focus_a_custom_text_client_and_toggle_a_persistent_button() {
    use plico::{TextClientEdit, TextInputClient, TextInputSnapshot};
    use std::sync::Arc;

    struct Document;
    impl TextInputClient for Document {
        fn snapshot(&self) -> TextInputSnapshot {
            TextInputSnapshot::default()
        }
        fn edit(&self, _: TextClientEdit) {}
    }
    struct Editor {
        document: Arc<Document>,
        bold: bool,
    }
    impl HostView for Editor {
        fn show(&mut self, cx: &mut UiContext) {
            field(cx, "Body")
                .description("Message text")
                .children(|cx| {
                    column(cx)
                        .height(40.)
                        .text_input_client("", self.document.clone())
                        .end();
                    button(cx).text("Preview");
                });
            field(cx, "Emphasis").children(|cx| {
                toggle_button(cx, "Bold", &mut self.bold).response();
            });
        }
    }

    let mut ui = Tester::new(
        Editor {
            document: Arc::new(Document),
            bold: false,
        },
        400,
        250,
    )
    .unwrap();
    click_label(&mut ui, "Emphasis");
    assert!(ui.view().bold);
    click_label(&mut ui, "Emphasis");
    assert!(!ui.view().bold);
    let editor = ui.get_by_role(SemanticRole::TextInput, "Body").unwrap();
    assert_eq!(editor.described_by, [ui.find("Message text").unwrap().id]);
    click_label(&mut ui, "Body");
    assert_eq!(ui.snapshot().focus, Some(editor.id));
}

#[test]
fn collection_caption_focuses_the_checked_child_without_changing_it() {
    struct Preferences {
        primary: bool,
        secondary: bool,
    }
    impl HostView for Preferences {
        fn show(&mut self, cx: &mut UiContext) {
            field(cx, "Channels").children(|cx| {
                column(cx).aria_list().children(|cx| {
                    checkbox(cx, "Email", &mut self.primary);
                    checkbox(cx, "Push", &mut self.secondary);
                });
            });
        }
    }
    let mut ui = Tester::new(
        Preferences {
            primary: false,
            secondary: true,
        },
        360,
        200,
    )
    .unwrap();
    click_label(&mut ui, "Channels");
    assert_eq!(ui.snapshot().focus, Some(ui.find("Push").unwrap().id));
    assert!(!ui.view().primary && ui.view().secondary);
    ui.update_view(|view| view.secondary = false).unwrap();
    click_label(&mut ui, "Channels");
    assert_eq!(ui.snapshot().focus, Some(ui.find("Email").unwrap().id));
    assert!(!ui.view().primary && !ui.view().secondary);
}
