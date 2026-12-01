use napi::bindgen_prelude::Result;
use napi_derive::napi;
use plico::{Display, prelude::*};
use plico_runtime::HostView;

use crate::session::Session;

struct Checkout {
    card: String,
    search: String,
    consent: bool,
    disabled: bool,
    linked: bool,
    invalid: bool,
    caption: String,
}

impl HostView for Checkout {
    #[component]
    fn show(&mut self, cx: &mut UiContext) {
        column(cx).gap(8).children(|cx| {
            let (caption, _) = cx.capture_element(|cx| {
                text(cx, &self.caption);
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

#[napi]
pub fn mount_checkout() -> Result<Session> {
    Session::mount_component(
        Checkout {
            card: String::new(),
            search: String::new(),
            consent: false,
            disabled: false,
            linked: true,
            invalid: true,
            caption: "Card number".into(),
        },
        500,
        620,
    )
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
impl Session {
    #[napi]
    pub fn checkout_state(&self) -> Result<CheckoutState> {
        let view = self.component::<Checkout>()?;
        Ok(CheckoutState {
            card: view.card.clone(),
            search: view.search.clone(),
            consent: view.consent,
        })
    }

    #[napi]
    pub fn update_checkout(&mut self, update: CheckoutUpdate) -> Result<()> {
        self.update_component(|view: &mut Checkout| {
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
        })
    }
}
