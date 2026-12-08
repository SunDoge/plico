use napi::bindgen_prelude::{Error, Result};
use napi_derive::napi;
use plico_tree::{Size, TreeTester, prelude::*};

use super::{Controls, TreeSession};

pub(super) enum Fixture {
    Mail {
        selected: String,
        open: bool,
        edit: String,
    },
    Accounts {
        ids: Vec<String>,
        selected: String,
        changes: u32,
    },
}

impl Fixture {
    pub(super) fn show(&mut self, ui: &mut Ui<'_>) {
        match self {
            Self::Mail {
                selected,
                open,
                edit,
            } => {
                button("Before").show(ui);
                sidebar()
                    .aria_label("Mail")
                    .width(220.)
                    .height(155.)
                    .show(ui, |ui| {
                        sidebar_section("Mailboxes")
                            .disclosure(open)
                            .show(ui, |ui| {
                                for label in ["Inbox", "Archive", "Activity"] {
                                    sidebar_choice(label, selected, label).show(ui);
                                }
                                sidebar_entry("Unavailable account", false)
                                    .disabled(true)
                                    .show(ui);
                            });
                        sidebar_section("Labels").show(ui, |ui| {
                            sidebar_choice("Invoices", selected, "Invoices").show(ui);
                        });
                    });
                button("After").show(ui);
                if selected == "Invoices" {
                    text_input("Invoice search", edit).show(ui);
                }
            }
            Self::Accounts {
                ids,
                selected,
                changes,
            } => {
                sidebar()
                    .aria_label("Accounts")
                    .width(200.)
                    .height(150.)
                    .show(ui, |ui| {
                        for id in ids {
                            let changed =
                                sidebar_choice(id, selected, "Inbox").show_with(ui, |ui| {
                                    badge(
                                        ui,
                                        if id == "personal" { "7" } else { "12" },
                                        Tone::Neutral,
                                    );
                                });
                            *changes += u32::from(changed);
                        }
                    });
            }
        }
    }
}

#[napi]
pub fn mount_mail_sidebar() -> TreeSession {
    let view = Controls::Sidebar(Fixture::Mail {
        selected: "Inbox".into(),
        open: true,
        edit: String::new(),
    });
    TreeSession::mount(TreeTester::with_viewport(view, Size::new(340., 250.)))
}

#[napi]
pub fn mount_sidebar_choices() -> TreeSession {
    let view = Controls::Sidebar(Fixture::Accounts {
        ids: vec!["personal".into(), "work".into()],
        selected: "personal".into(),
        changes: 0,
    });
    TreeSession::mount(TreeTester::with_viewport(view, Size::new(240., 180.)))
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
impl TreeSession {
    #[napi]
    pub fn mail_sidebar_state(&self) -> Result<MailSidebarState> {
        match self.tester.view() {
            Controls::Sidebar(Fixture::Mail { selected, open, .. }) => Ok(MailSidebarState {
                selected: selected.clone(),
                open: *open,
            }),
            _ => Err(Error::from_reason("session does not contain mailboxes")),
        }
    }

    #[napi]
    pub fn sidebar_choice_state(&self) -> Result<SidebarChoiceState> {
        match self.tester.view() {
            Controls::Sidebar(Fixture::Accounts {
                selected, changes, ..
            }) => Ok(SidebarChoiceState {
                selected: selected.clone(),
                changes: *changes,
            }),
            _ => Err(Error::from_reason("session does not contain accounts")),
        }
    }

    #[napi]
    pub fn reverse_sidebar_choices(&mut self) -> Result<()> {
        if !matches!(
            self.tester.view(),
            Controls::Sidebar(Fixture::Accounts { .. })
        ) {
            return Err(Error::from_reason("session does not contain accounts"));
        }
        self.tester.source.update(|view| {
            if let Controls::Sidebar(Fixture::Accounts { ids, .. }) = view {
                ids.reverse();
            }
        });
        self.tester.frame();
        Ok(())
    }
}
