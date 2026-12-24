use super::{Fixture as View, UI, mount};
use plico_tree::{Size, prelude::*};

#[derive(Debug)]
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
                                    badge(if id == "personal" { "7" } else { "12" }, Tone::Neutral)
                                        .show(ui);
                                });
                            *changes += u32::from(changed);
                        }
                    });
            }
        }
    }
}

#[tyle::export]
pub fn mount_mail_sidebar() {
    let view = View::Sidebar(Fixture::Mail {
        selected: "Inbox".into(),
        open: true,
        edit: String::new(),
    });
    mount(view, Size::new(340., 250.))
}

#[tyle::export]
pub fn mount_sidebar_choices() {
    let view = View::Sidebar(Fixture::Accounts {
        ids: vec!["personal".into(), "work".into()],
        selected: "personal".into(),
        changes: 0,
    });
    mount(view, Size::new(240., 180.))
}

#[derive(tyle::Tyle)]
pub struct MailSidebarState {
    pub selected: String,
    pub open: bool,
}

#[derive(tyle::Tyle)]
pub struct SidebarChoiceState {
    pub selected: String,
    pub changes: u32,
}

#[tyle::export]
pub fn mail_sidebar_state() -> MailSidebarState {
    UI.with_borrow(|ui| match ui.as_ref().unwrap().view() {
        View::Sidebar(Fixture::Mail { selected, open, .. }) => MailSidebarState {
            selected: selected.clone(),
            open: *open,
        },
        _ => panic!("mount mail sidebar first"),
    })
}

#[tyle::export]
pub fn sidebar_choice_state() -> SidebarChoiceState {
    UI.with_borrow(|ui| match ui.as_ref().unwrap().view() {
        View::Sidebar(Fixture::Accounts {
            selected, changes, ..
        }) => SidebarChoiceState {
            selected: selected.clone(),
            changes: *changes,
        },
        _ => panic!("mount sidebar choices first"),
    })
}

#[tyle::export]
pub fn reverse_sidebar_choices() {
    super::update(|view| match view {
        View::Sidebar(Fixture::Accounts { ids, .. }) => ids.reverse(),
        _ => panic!("mount sidebar choices first"),
    });
}
