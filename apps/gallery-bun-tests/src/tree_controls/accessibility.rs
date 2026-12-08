use napi::bindgen_prelude::{Error, Result};
use napi_derive::napi;
use plico_tree::{Size, TreeTester, prelude::*};

use super::{Controls, TreeSession};

pub(super) struct Checkout {
    card: String,
    search: String,
    consent: bool,
    disabled: bool,
    linked: bool,
    invalid: bool,
    caption: String,
}

impl Checkout {
    pub(super) fn show(&mut self, ui: &mut Ui<'_>) {
        column().gap(8.).show(ui, |ui| {
            let caption = text(&self.caption).show_id(ui);
            let (card, _) = text_input("Number", &mut self.card).show_id(ui);
            let (hint, _) = row().gap(4.).group("").show_id(ui, |ui| {
                text("Digits only.").show(ui);
                text("Keep the card nearby.").show(ui);
            });
            let error = text("Check the card number.").show_id(ui);
            if self.linked {
                ui.labelled_by(card, caption);
                ui.described_by(card, hint);
                ui.described_by(card, "Used for verification.");
                ui.described_by(card, hint);
                ui.error_message(card, "The card number is required.");
                ui.error_message(card, error);
                ui.set_invalid(card, self.invalid);
            }
            let (query, _) = text_input("Query", &mut self.search)
                .search(true)
                .show_id(ui);
            let query_label = text("Find a receipt").show_id(ui);
            ui.labelled_by(query, query_label);

            let (consent, _) = checkbox("", &mut self.consent)
                .disabled(self.disabled)
                .show_id(ui);
            ui.memo(consent, |ui| {
                let caption = text("Save payment method").show_id(ui);
                ui.labelled_by(consent, caption);
            });
        });
    }
}

#[napi]
pub fn mount_checkout() -> TreeSession {
    let checkout = Checkout {
        card: String::new(),
        search: String::new(),
        consent: false,
        disabled: false,
        linked: true,
        invalid: true,
        caption: "Card number".into(),
    };
    TreeSession::mount(TreeTester::with_viewport(
        Controls::Checkout(checkout),
        Size::new(500., 620.),
    ))
}

#[napi(object)]
pub struct CheckoutUpdate {
    pub caption: Option<String>,
    pub disabled: Option<bool>,
    pub linked: Option<bool>,
    pub invalid: Option<bool>,
}

#[napi(object, object_from_js = false)]
pub struct CheckoutState {
    pub card: String,
    pub search: String,
    pub consent: bool,
}

#[napi]
impl TreeSession {
    #[napi]
    pub fn checkout_state(&self) -> Result<CheckoutState> {
        let Controls::Checkout(view) = self.tester.view() else {
            return Err(Error::from_reason(
                "session does not contain a checkout form",
            ));
        };
        Ok(CheckoutState {
            card: view.card.clone(),
            search: view.search.clone(),
            consent: view.consent,
        })
    }

    #[napi]
    pub fn update_checkout(&mut self, update: CheckoutUpdate) -> Result<()> {
        let Controls::Checkout(view) = self.tester.view_mut() else {
            return Err(Error::from_reason(
                "session does not contain a checkout form",
            ));
        };
        if let Some(value) = update.caption {
            view.caption = value;
        }
        if let Some(value) = update.disabled {
            view.disabled = value;
        }
        if let Some(value) = update.linked {
            view.linked = value;
        }
        if let Some(value) = update.invalid {
            view.invalid = value;
        }
        self.tester.source.request_rebuild();
        self.tester.frame();
        Ok(())
    }
}
