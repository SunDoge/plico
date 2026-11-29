mod icons;
mod service;
mod td;

use chrono::{DateTime, Local};
use directories::ProjectDirs;
use plico::prelude::*;
use plico_dev::services::{ServiceApp, Services};
use service::{Auth, Chat, Command, Config, Credentials, Message, Service, Snapshot};
use snafu::{ResultExt, Snafu};
use std::{collections::BTreeMap, path::PathBuf, sync::Arc};

const RADIUS: f32 = 10.;
type Outbox = Services<Arc<Snapshot>, Command>;

struct App {
    dark: bool,
    demo: bool,
    auth_stage: Auth,
    api_id: TextBuffer,
    api_hash: TextBuffer,
    login: TextBuffer,
    search: TextBuffer,
    drafts: BTreeMap<i64, TextBuffer>,
    followed_chat: Option<i64>,
    jump_latest: bool,
    last_message: Option<i64>,
}

impl App {
    fn new(demo: bool) -> Self {
        Self {
            dark: false,
            demo,
            auth_stage: Auth::Starting,
            api_id: TextBuffer::new(),
            api_hash: TextBuffer::secret(),
            login: TextBuffer::secret(),
            search: TextBuffer::new(),
            drafts: BTreeMap::new(),
            followed_chat: None,
            jump_latest: false,
            last_message: None,
        }
    }
}

impl ServiceApp for App {
    type Snapshot = Arc<Snapshot>;
    type Command = Command;

    fn show(&mut self, cx: &mut UiContext<'_>, services: &mut Outbox) {
        let snapshot = services.snapshot().clone();
        if self.auth_stage != snapshot.auth {
            self.login.clear();
            if snapshot.auth != Auth::Credentials {
                self.api_hash.clear();
            }
            self.auth_stage = snapshot.auth.clone();
        }
        if snapshot.auth == Auth::Ready {
            self.workspace(cx, &snapshot, services);
        } else {
            self.login_view(cx, &snapshot, services);
        }
    }

    fn theme(&self) -> Theme {
        let metrics = Metrics {
            radius: RADIUS as u16,
            control_height: 36,
            ..Metrics::compact()
        };
        if self.dark {
            Theme {
                metrics,
                surface: 0x191d26,
                panel: 0x222833,
                border: 0x343d4c,
                foreground: 0xf1efe9,
                muted: 0xa9b4c3,
                control: 0x282f3d,
                control_hover: 0x343e4e,
                control_pressed: 0x414e63,
                accent: 0xb5cbed,
                accent_hover: 0xd0dff7,
                accent_pressed: 0x99b6e1,
                on_accent: 0x142440,
                focus: 0xb5cbed,
                selection: 0x394963,
                ..Theme::dark()
            }
        } else {
            Theme {
                metrics,
                surface: 0xf5f3ee,
                panel: 0xfdfbf7,
                border: 0xe0ded8,
                foreground: 0x202735,
                muted: 0x626c78,
                control: 0xeeece7,
                control_hover: 0xe8e6e0,
                control_pressed: 0xe0e3e9,
                accent: 0x344e77,
                accent_hover: 0x284265,
                accent_pressed: 0x213654,
                on_accent: 0xffffff,
                focus: 0x526b91,
                selection: 0xe1e7f1,
                ..Theme::light()
            }
        }
    }
}

impl App {
    #[component]
    #[rustfmt::skip]
    fn login_view(&mut self, cx: &mut UiContext<'_>, state: &Snapshot, services: &mut Outbox) {
        column(cx).width_percent(100.).height_percent(100.).background(Color::Surface) + |cx| {
            row(cx).height(63.).shrink(0.).padding_x(22).align(Align::Center).gap(8).background(Color::Panel)
                .border(1., Color::Border) + |cx|
            {
                brand(cx);
                column(cx).grow(1.).children(|_| {});
                theme_switch(cx, &mut self.dark);
            };
            column(cx).width_percent(100.).height(0.).grow(1.).padding(24).scroll_y(true).align(Align::Center)
                .justify(Justify::Center) + |cx|
            {
                column(cx).width_percent(100.).max_width(440.).padding(28).gap(16).background(Color::Panel)
                    .border(1., Color::Border).radius(18.) + |cx|
                {
                    icon_tile(cx, &icons::LOCK_KEYHOLE, 40.);
                    let (title, description, placeholder) = match &state.auth {
                        Auth::Starting => (
                            "Opening Plicogram",
                            "Starting your local Telegram session.",
                            "",
                        ),
                        Auth::Credentials => (
                            "Connect to Telegram",
                            "Use the API ID and API hash from my.telegram.org under API development tools.",
                            "",
                        ),
                        Auth::Phone => (
                            "Sign in to Telegram",
                            "Enter your phone number with the country code.",
                            "+852 1234 5678",
                        ),
                        Auth::Code => (
                            "Enter your login code",
                            "Check Telegram or SMS for a new code.",
                            "Login code",
                        ),
                        Auth::Password => (
                            "Two-step verification",
                            "Enter the Telegram password for this account.",
                            "Password",
                        ),
                        Auth::Email => (
                            "Verify your email",
                            "Enter the email address Telegram should use for verification.",
                            "Email address",
                        ),
                        Auth::EmailCode => (
                            "Enter your email code",
                            "Check your inbox for the Telegram verification code.",
                            "Email code",
                        ),
                        Auth::Unavailable(_) => (
                            "Telegram is unavailable",
                            "Check your TDLib installation and restart Plicogram.",
                            "",
                        ),
                        Auth::Ready => unreachable!(),
                    };
                    column(cx).gap(4) + |cx| {
                        text(cx, title).font_size(25).weight(700);
                        text(cx, description).font_size(13).color(Color::Muted);
                    };
                    if let Auth::Unavailable(detail) = &state.auth {
                        text(cx, detail).font_size(12).color(Color::Danger);
                        text(cx, "Use --tdlib /path/to/tdjson or launch with --demo to preview the interface.")
                            .font_size(12).color(Color::Muted);
                    }
                    if let Some(error) = &state.error {
                        text(cx, error).font_size(12).color(Color::Danger);
                    }
                    if state.auth == Auth::Credentials {
                        column(cx).gap(5) + |cx| {
                            text(cx, "API ID").font_size(12).weight(650);
                            text_input(cx, "API ID", &self.api_id).placeholder("12345678")
                                .width_percent(100.).disabled(state.auth_pending);
                        };
                        let mut submitted = false;
                        column(cx).gap(5) + |cx| {
                            text(cx, "API hash").font_size(12).weight(650);
                            submitted = text_input(cx, "API hash", &self.api_hash)
                                .placeholder("32-character API hash").width_percent(100.)
                                .disabled(state.auth_pending).submitted();
                        };
                        let credentials = Credentials {
                            api_id: self.api_id.with_value(|value| value.trim().parse().unwrap_or(0)),
                            api_hash: self.api_hash.with_value(|value| value.trim().to_owned()),
                        };
                        let valid = credentials.valid() && !state.auth_pending;
                        if (button(cx).text(if state.auth_pending { "Connecting…" } else { "Continue" })
                            .width_percent(100.).primary().disabled(!valid).clicked()
                            || submitted)
                            && valid
                        {
                            services.send(Command::Configure(credentials));
                        }
                    } else if !placeholder.is_empty() {
                        self.login.set_secret(matches!(
                            state.auth,
                            Auth::Password | Auth::Code | Auth::EmailCode
                        ));
                        let submitted = text_input(cx, title, &self.login).placeholder(placeholder)
                            .width_percent(100.).disabled(state.auth_pending).submitted();
                        let valid = !state.auth_pending
                            && self.login.with_value(|value| !value.trim().is_empty());
                        if (button(cx).text(if state.auth_pending { "Verifying…" } else { "Continue" })
                            .width_percent(100.).primary().disabled(!valid).clicked()
                            || submitted)
                            && valid
                        {
                            let value = self.login.take();
                            services.send(Command::Authenticate(
                                state.auth.clone(),
                                if state.auth == Auth::Password {
                                    value.to_string()
                                } else {
                                    value.trim().into()
                                },
                            ));
                        }
                    }
                };
            };
        };
    }

    #[component]
    #[rustfmt::skip]
    fn workspace(&mut self, cx: &mut UiContext<'_>, state: &Snapshot, services: &mut Outbox) {
        let wide = cx.viewport_width() >= 760.;
        if self.followed_chat != state.selected {
            self.followed_chat = state.selected;
            self.last_message = None;
            self.jump_latest = true;
        }
        row(cx).width_percent(100.).height_percent(100.).align(Align::Stretch).background(Color::Surface) + |cx| {
            if wide || state.selected.is_none() {
                column(cx).width(if wide { Length::Px(284.) } else { Length::Percent(100.) }).shrink(0.)
                    .background(Color::Panel) + |cx|
                {
                    self.chat_list(cx, state, services);
                };
            }
            if wide {
                column(cx).width(1.).shrink(0.).background(Color::Border).children(|_| {});
            }
            if wide || state.selected.is_some() {
                column(cx).width(0.).min_width(0.).grow(1.) + |cx| {
                    if let Some(chat) = state.selected.and_then(|id| state.chats.get(&id)) {
                        self.conversation(cx, state, chat, !wide, services);
                    } else {
                        column(cx).height_percent(100.).align(Align::Center).justify(Justify::Center).gap(12) + |cx| {
                            icon_tile(cx, &icons::MESSAGES_SQUARE, 52.);
                            text(cx, "Choose a conversation").font_size(22).weight(690);
                            text(cx, "Your Telegram messages will appear here.").font_size(13)
                                .color(Color::Muted);
                        };
                    }
                };
            }
        };
    }

    #[component]
    #[rustfmt::skip]
    fn chat_list(&mut self, cx: &mut UiContext<'_>, state: &Snapshot, services: &mut Outbox) {
        row(cx).height(68.).shrink(0.).padding_x(16).gap(8).align(Align::Center) + |cx| {
            brand(cx);
            column(cx).grow(1.).children(|_| {});
            theme_switch(cx, &mut self.dark);
        };
        column(cx).padding_x(12).padding_bottom(8).gap(10) + |cx| {
            row(cx).border(1., Color::Border).background(Color::Control).radius(RADIUS).padding_x(10).gap(8)
                .height(36.).align(Align::Center) + |cx|
            {
                svg(cx, &icons::SEARCH).size(15., 15.);
                text_input(cx, "Search chats", &self.search).unstyled().placeholder("Search chats").width(0.)
                    .grow(1.);
            };
            row(cx).padding_x(4).align(Align::Center).justify(Justify::SpaceBetween) + |cx| {
                text(cx, "Chats").font_size(12).weight(690);
                text(cx, if self.demo { "Local demo" } else { state.connection }).font_size(11).color(Color::Muted);
            };
        };
        let query = self.search.with_value(|text| text.trim().to_lowercase());
        let mut chats: Vec<_> = state.chats.values().filter(|chat| {
            chat.order != 0 && (query.is_empty() || chat.title.to_lowercase().contains(&query))
        }).collect();
        chats.sort_unstable_by_key(|chat| (std::cmp::Reverse(chat.order), chat.id));
        column(cx).height(0.).grow(1.).min_height(0.).scroll_y(true).padding_x(8).padding_bottom(10).gap(3) + |cx| {
            if chats.is_empty() {
                let hint = if state.chat_loading {
                    "Loading chats…"
                } else if query.is_empty() { "No chats yet." } else { "No matching chats." };
                text(cx, hint).padding(12).font_size(13).color(Color::Muted);
            }
            for chat in chats {
                cx.keyed(chat.id as u64, |cx| {
                    if chat_row(cx, chat, state.selected == Some(chat.id)) {
                        services.send(Command::Open(Some(chat.id)));
                    }
                });
            }
            if !state.chats_done
                && button(cx).text(if state.chat_loading { "Loading…" } else { "Load more chats" }).ghost()
                    .disabled(state.chat_loading).clicked()
            {
                services.send(Command::MoreChats);
            }
            if state.selected.is_none()
                && let Some(error) = &state.error
            {
                text(cx, error).padding(10).font_size(12).color(Color::Danger);
            }
        };
    }

    #[component]
    #[rustfmt::skip]
    fn conversation(
        &mut self,
        cx: &mut UiContext<'_>,
        state: &Snapshot,
        chat: &Chat,
        narrow: bool,
        services: &mut Outbox,
    ) {
        row(cx).height(68.).shrink(0.).padding_x(20).gap(10).align(Align::Center).background(Color::Panel)
            .border(1., Color::Border) + |cx|
        {
            if narrow && icon_button(cx, &icons::ARROW_LEFT, "Back to chats") {
                services.send(Command::Open(None));
            }
            chat_avatar(cx, chat, 36.);
            column(cx).width(0.).min_width(0.).grow(1.).gap(1) + |cx| {
                text(cx, &chat.title).font_size(16).weight(700).ellipsis(true);
                text(cx, if chat.can_write { "Telegram conversation" } else { "Read-only conversation" }).font_size(11).color(Color::Muted);
            };
        };
        let latest = state.messages.values().next_back();
        if let Some(message) = latest
            && message.outgoing
            && self.last_message != Some(message.id)
        {
            self.jump_latest = true;
        }
        self.last_message = latest.map(|message| message.id);
        let available = cx.viewport_width() - if narrow { 56. } else { 340. };
        let bubble_width = (available * 0.78).clamp(220., 590.);
        column(cx).height(0.).min_height(0.).grow(1.).width_percent(100.).scroll_y(true).padding(20).gap(7) + |cx| {
            if self.jump_latest && !state.messages.is_empty() {
                cx.scroll_to_y(f32::MAX);
                self.jump_latest = false;
            }
            if state.history_more
                && button(cx).text(if state.history_loading { "Loading messages…" } else { "Load older messages" })
                    .ghost().disabled(state.history_loading).clicked()
            {
                services.send(Command::Older);
            }
            if state.messages.is_empty() && !state.history_loading {
                text(cx, "No messages yet.").font_size(13).color(Color::Muted);
            }
            let mut day = None;
            let mut sender = None::<(&str, bool)>;
            for message in state.messages.values() {
                cx.keyed(message.id as u64, |cx| {
                    let date = local_time(message.date).map(|time| time.date_naive());
                    if day != date {
                        day = date;
                        sender = None;
                        if let Some(day) = day {
                            row(cx).justify(Justify::Center).padding_y(5) + |cx| {
                                text(cx, day.format("%d %B %Y").to_string()).font_size(11).weight(620)
                                    .padding_x(10).padding_y(4).radius(10.).background(Color::Control)
                                    .color(Color::Muted);
                            };
                        }
                    }
                    let current = (message.author.as_str(), message.outgoing);
                    message_row(cx, message, bubble_width, sender != Some(current));
                    sender = Some(current);
                });
            }
        };
        if let Some(error) = &state.error {
            text(cx, error).padding_x(20).padding_y(4).font_size(12).color(Color::Danger);
        }
        if chat.can_write {
            let draft = self.drafts.entry(chat.id).or_default();
            row(cx).shrink(0.).padding_x(20).padding_y(12).gap(8).align(Align::Center).background(Color::Panel)
                .border(1., Color::Border) + |cx|
            {
                let submitted = text_input(cx, "Message", draft).key(chat.id as u64).placeholder("Write a message…")
                    .width(0.).min_width(0.).grow(1.).height(40.).submitted();
                let nonempty = draft.with_value(|value| !value.trim().is_empty());
                let clicked = button(cx).aria_label("Send message").primary().disabled(!nonempty).height(40.)
                    .padding_x(12).children(|cx| {
                    row(cx).gap(7).align(Align::Center) + |cx| {
                        svg(cx, &icons::SEND).size(15., 15.).color(Color::OnAccent);
                        text(cx, "Send").weight(650).color(Color::OnAccent);
                    };
                }).response.clicked();
                if (clicked || submitted) && nonempty {
                    services.send(Command::Send(chat.id, draft.take().to_string()));
                    self.jump_latest = true;
                }
            };
            if let Some((id, value)) = &state.failed_send
                && *id == chat.id
                && button(cx).text("Restore unsent text").ghost().clicked()
            {
                draft.set(value.clone().into());
            }
        }
    }
}

fn local_time(value: i64) -> Option<DateTime<Local>> {
    DateTime::from_timestamp(value, 0)
        .filter(|_| value > 0)
        .map(|time| time.with_timezone(&Local))
}

#[component]
#[rustfmt::skip]
fn brand(cx: &mut UiContext<'_>) {
    row(cx).align(Align::Center).gap(9) + |cx| {
        icon_tile(cx, &icons::MESSAGES_SQUARE, 30.);
        text(cx, "Plicogram").font_size(17).weight(720);
    };
}

#[component]
#[rustfmt::skip]
fn icon_tile(cx: &mut UiContext<'_>, icon: &'static plico::SvgAsset, size: f32) {
    column(cx).width(size).height(size).shrink(0.).align(Align::Center).justify(Justify::Center).radius(RADIUS)
        .background(Color::Accent) + |cx|
    {
        svg(cx, icon).size(size * 0.52, size * 0.52).color(Color::OnAccent);
    };
}

#[component]
#[rustfmt::skip]
fn icon_button(
    cx: &mut UiContext<'_>,
    icon: &'static plico::SvgAsset,
    label: &'static str,
) -> bool {
    button(cx).aria_label(label).ghost().width(34.).height(34.).padding(0).justify(Justify::Center).children(|cx| {
        svg(cx, icon).size(16., 16.);
    }).response.clicked()
}

#[component]
#[rustfmt::skip]
fn theme_switch(cx: &mut UiContext<'_>, dark: &mut bool) {
    let (icon, label) = if *dark { (&icons::SUN, "Use light theme") } else { (&icons::MOON, "Use dark theme") };
    if icon_button(cx, icon, label) {
        *dark = !*dark;
    }
}

#[component]
#[rustfmt::skip]
fn chat_avatar(cx: &mut UiContext<'_>, chat: &Chat, size: f32) {
    let colors = if cx.theme().is_dark() {
        [0x3e4c65, 0x59483e, 0x554762, 0x3e5261]
    } else {
        [0xe2e8f3, 0xeee1d3, 0xebe1ed, 0xdce8ec]
    };
    let initials: String = chat.title.split_whitespace().take(2).filter_map(|word| word.chars().next())
        .flat_map(char::to_uppercase).collect();
    column(cx).width(size).height(size).shrink(0.).radius(12.).align(Align::Center).justify(Justify::Center)
        .background(Color::Literal(colors[chat.id.unsigned_abs() as usize % colors.len()])) + |cx|
    {
        text(cx, if initials.is_empty() { "?" } else { &initials }).font_size(12).weight(700);
    };
}

#[component]
#[rustfmt::skip]
fn chat_row(cx: &mut UiContext<'_>, chat: &Chat, selected: bool) -> bool {
    button_base(cx, &chat.title).selected(selected).background_alpha(if selected { 1. } else { 0. })
        .background(Color::Selection).hover_background(if selected { Color::Selection } else { Color::ControlHover })
        .width_percent(100.).height(63.).padding_x(8).padding_y(6).radius(RADIUS).align(Align::Center).children(|cx| {
        row(cx).width_percent(100.).align(Align::Center).gap(9) + |cx| {
            chat_avatar(cx, chat, 38.);
            column(cx).width(0.).min_width(0.).grow(1.).gap(4) + |cx| {
                row(cx).align(Align::Center).gap(6) + |cx| {
                    text(cx, &chat.title).width(0.).min_width(0.).grow(1.).font_size(13).weight(690)
                        .ellipsis(true);
                    if let Some(time) = local_time(chat.date) {
                        text(cx, time.format("%H:%M").to_string()).font_size(10).color(Color::Muted)
                            .shrink(0.);
                    }
                };
                row(cx).align(Align::Center).gap(5) + |cx| {
                    text(cx, chat.preview.lines().next().unwrap_or_default()).width(0.).min_width(0.)
                        .grow(1.).font_size(12).color(Color::Muted).ellipsis(true);
                    if chat.unread > 0 {
                        text(cx, chat.unread.min(999).to_string()).font_size(10).weight(700).shrink(0.)
                            .padding_x(6).padding_y(2).radius(8.).background(Color::Accent)
                            .color(Color::OnAccent);
                    }
                };
            };
        };
    }).response.clicked()
}

#[component]
#[rustfmt::skip]
fn message_row(cx: &mut UiContext<'_>, message: &Message, max_width: f32, show_sender: bool) {
    row(cx).width_percent(100.).justify(if message.outgoing { Justify::End } else { Justify::Start }) + |cx| {
        column(cx).max_width(max_width).min_width(82.).padding_x(12).padding_y(8).gap(3).radius(13.)
            .background(if message.outgoing { Color::Selection } else { Color::Panel }).border(1., Color::Border)
        + |cx|
        {
            if show_sender && !message.outgoing && !message.author.is_empty() {
                text(cx, &message.author).font_size(11).weight(690).color(Color::Accent);
            }
            text(cx, &message.text).font_size(14);
            row(cx).gap(6).justify(Justify::End) + |cx| {
                if !message.delivery.is_empty() {
                    text(cx, message.delivery).font_size(10).color(
                        if message.delivery == "Failed" { Color::Danger } else { Color::Muted });
                }
                if let Some(time) = local_time(message.date) {
                    text(cx, time.format("%H:%M").to_string()).font_size(10).color(Color::Muted);
                }
            };
        };
    };
}

#[derive(usage_rs::Cli)]
#[usage(
    bin = "plicogram",
    version,
    about = "Telegram desktop client built with Plico"
)]
struct Cli {
    /// Absolute or relative path to the native tdjson library.
    #[usage(long = "tdlib")]
    tdlib: Option<PathBuf>,
    /// Preview the client with local sample conversations.
    #[usage(long = "demo")]
    demo: bool,
}

#[derive(Debug, Snafu)]
enum Error {
    #[snafu(display("Could not find the application data directory"))]
    AppDirectory,
    #[snafu(display("Could not locate {}: {source}", path.display()))]
    LibraryPath {
        path: PathBuf,
        source: std::io::Error,
    },
    #[snafu(display("Could not create the Telegram data directory: {source}"))]
    DataDirectory { source: std::io::Error },
    #[snafu(display("Could not open the Plicogram window: {source}"))]
    Desktop { source: plico_desktop::DesktopError },
}

fn main() -> Result<(), Error> {
    let cli = Cli::parse();
    let dirs = ProjectDirs::from("dev", "Plico", "Plicogram").ok_or(Error::AppDirectory)?;
    let library = cli
        .tdlib
        .map(|path| path.canonicalize().context(LibraryPathSnafu { path }))
        .transpose()?;
    let data = dirs.data_local_dir().join("telegram");
    if !cli.demo {
        let mut directory = std::fs::DirBuilder::new();
        directory.recursive(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::DirBuilderExt;
            directory.mode(0o700);
        }
        directory.create(&data).context(DataDirectorySnafu)?;
    }
    plico_desktop::run_source(
        plico_desktop::Source::new(plico_desktop::ServiceView::new(
            App::new(cli.demo),
            Service::new(Config {
                library,
                data,
                credentials: dirs.config_dir().join("api.json"),
                demo: cli.demo,
            }),
        )),
        plico_desktop::WindowOptions::new()
            .title("Plicogram")
            .initial_inner_size(1020, 720)
            .min_inner_size(520, 480),
    )
    .context(DesktopSnafu)
}
