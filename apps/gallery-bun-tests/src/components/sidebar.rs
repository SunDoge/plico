use napi::bindgen_prelude::Result;
use napi_derive::napi;
use plico::{prelude::*, widgets::sidebar_entry};
use plico_runtime::HostView;

use crate::session::Session;

struct Mail {
    selected: &'static str,
    open: bool,
    edit: String,
}

impl HostView for Mail {
    #[component]
    fn show(&mut self, cx: &mut UiContext<'_>) {
        button(cx).text("Before");
        let selected = self.selected;
        sidebar(cx)
            .aria_label("Mail")
            .width(220.)
            .height(155.)
            .children(|cx| {
                sidebar_section(cx, "Mailboxes", Some(&mut self.open), |cx| {
                    for label in ["Inbox", "Archive", "Activity"] {
                        cx.keyed(label, |cx| {
                            if sidebar_item(cx, label, selected == label, None).clicked() {
                                self.selected = label;
                            }
                        });
                    }
                    sidebar_entry(cx, "Unavailable account", false)
                        .disabled(true)
                        .children(|cx| {
                            text(cx, "Unavailable account");
                        });
                });
                sidebar_section(cx, "Labels", None, |cx| {
                    if sidebar_item(cx, "Invoices", selected == "Invoices", None).clicked() {
                        self.selected = "Invoices";
                    }
                });
            });
        button(cx).text("After");
        if self.selected == "Invoices" {
            plico::widgets::text_input_string(cx, "Invoice search", &mut self.edit)
                .autofocus(true)
                .response();
        }
    }
}

struct Accounts {
    ids: Vec<String>,
    selected: String,
    changes: usize,
}
impl HostView for Accounts {
    #[component]
    fn show(&mut self, cx: &mut UiContext) {
        sidebar(cx)
            .aria_label("Accounts")
            .width(200.)
            .height(150.)
            .children(|cx| {
                for id in &self.ids {
                    let changed =
                        sidebar_choice_with(cx, id, &mut self.selected, "Inbox", None, |cx| {
                            badge(cx, if id == "personal" { "7" } else { "12" });
                        });
                    self.changes += usize::from(changed);
                }
            });
    }
}

#[napi]
pub fn mount_mail_sidebar() -> Result<Session> {
    Session::mount_component(
        Mail {
            selected: "Inbox",
            open: true,
            edit: String::new(),
        },
        340,
        250,
    )
}

#[napi]
pub fn mount_sidebar_choices() -> Result<Session> {
    Session::mount_component(
        Accounts {
            ids: vec!["personal".into(), "work".into()],
            selected: "personal".into(),
            changes: 0,
        },
        240,
        180,
    )
}

#[napi(object, object_from_js = false)]
pub struct MailSidebarState {
    pub selected: String,
    pub open: bool,
}

#[napi(object, object_from_js = false)]
pub struct SidebarChoiceState {
    pub selected: String,
    pub changes: u32,
}

#[napi]
impl Session {
    #[napi]
    pub fn mail_sidebar_state(&self) -> Result<MailSidebarState> {
        let view = self.component::<Mail>()?;
        Ok(MailSidebarState {
            selected: view.selected.into(),
            open: view.open,
        })
    }

    #[napi]
    pub fn sidebar_choice_state(&self) -> Result<SidebarChoiceState> {
        let view = self.component::<Accounts>()?;
        Ok(SidebarChoiceState {
            selected: view.selected.clone(),
            changes: view.changes as u32,
        })
    }

    #[napi]
    pub fn reverse_sidebar_choices(&mut self) -> Result<()> {
        self.update_component(|view: &mut Accounts| view.ids.reverse())
    }
}
