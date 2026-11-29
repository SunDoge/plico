use crate::td::Client;
use plico_dev::services::{HostService, Wake};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{
    collections::BTreeMap,
    path::{Path, PathBuf},
    sync::{Arc, Mutex, mpsc},
    thread,
    time::{Duration, Instant},
};

#[derive(Clone, Serialize, Deserialize)]
pub struct Credentials {
    pub api_id: i32,
    pub api_hash: String,
}

impl Credentials {
    pub fn valid(&self) -> bool {
        self.api_id > 0
            && self.api_hash.len() == 32
            && self.api_hash.bytes().all(|b| b.is_ascii_hexdigit())
    }
}

#[derive(Clone, Default, PartialEq, Eq)]
pub enum Auth {
    #[default]
    Starting,
    Credentials,
    Phone,
    Code,
    Password,
    Email,
    EmailCode,
    Ready,
    Unavailable(String),
}

#[derive(Clone, Default)]
pub struct Chat {
    pub id: i64,
    pub title: String,
    pub order: i64,
    pub unread: i64,
    pub preview: String,
    pub date: i64,
    pub can_write: bool,
}

#[derive(Clone)]
pub struct Message {
    pub id: i64,
    pub author: String,
    pub text: String,
    pub date: i64,
    pub outgoing: bool,
    pub delivery: &'static str,
}

#[derive(Clone, Default)]
pub struct Snapshot {
    pub auth: Auth,
    pub auth_pending: bool,
    pub connection: &'static str,
    pub chats: BTreeMap<i64, Chat>,
    pub chats_done: bool,
    pub chat_loading: bool,
    pub selected: Option<i64>,
    pub messages: BTreeMap<i64, Message>,
    pub history_loading: bool,
    pub history_more: bool,
    pub error: Option<String>,
    pub failed_send: Option<(i64, String)>,
}

pub enum Command {
    Configure(Credentials),
    Authenticate(Auth, String),
    Open(Option<i64>),
    MoreChats,
    Older,
    Send(i64, String),
    Shutdown,
}

pub struct Service {
    snapshot: Arc<Snapshot>,
    commands: mpsc::Sender<Command>,
    events: mpsc::Receiver<Arc<Snapshot>>,
    wake: Arc<Mutex<Option<Wake>>>,
    worker: Option<thread::JoinHandle<()>>,
}

pub struct Config {
    pub library: Option<PathBuf>,
    pub data: PathBuf,
    pub credentials: PathBuf,
    pub demo: bool,
}

impl Service {
    pub fn new(config: Config) -> Self {
        let (commands, inbox) = mpsc::channel();
        let (outbox, events) = mpsc::channel();
        let wake = Arc::new(Mutex::new(None::<Wake>));
        let callback = wake.clone();
        let (worker, snapshot) =
            match thread::Builder::new()
                .name("plicogram-tdlib".into())
                .spawn(move || {
                    let publish = |state: &Snapshot| {
                        if outbox.send(Arc::new(state.clone())).is_ok()
                            && let Some(wake) = callback.lock().unwrap().as_ref().cloned()
                        {
                            wake();
                        }
                    };
                    if config.demo {
                        demo(inbox, publish);
                    } else {
                        run(config, inbox, publish);
                    }
                }) {
                Ok(worker) => (Some(worker), Snapshot::default()),
                Err(error) => (
                    None,
                    Snapshot {
                        auth: Auth::Unavailable(error.to_string()),
                        ..Snapshot::default()
                    },
                ),
            };
        Self {
            snapshot: Arc::new(snapshot),
            commands,
            events,
            wake,
            worker,
        }
    }
}

impl Drop for Service {
    fn drop(&mut self) {
        let _ = self.commands.send(Command::Shutdown);
        if let Some(worker) = self.worker.take() {
            let _ = worker.join();
        }
    }
}

impl HostService for Service {
    type Snapshot = Arc<Snapshot>;
    type Command = Command;

    fn snapshot(&self) -> Self::Snapshot {
        self.snapshot.clone()
    }

    fn send(&mut self, command: Command) {
        let _ = self.commands.send(command);
    }

    fn poll(&mut self) -> bool {
        if let Some(snapshot) = self.events.try_iter().last() {
            self.snapshot = snapshot;
            true
        } else {
            false
        }
    }

    fn set_wake_callback(&mut self, wake: Wake) {
        *self.wake.lock().unwrap() = Some(wake.clone());
        wake();
    }
}

fn load_credentials(path: &Path) -> Option<Credentials> {
    let from_env = || {
        Some(Credentials {
            api_id: std::env::var("PLICOGRAM_API_ID").ok()?.parse().ok()?,
            api_hash: std::env::var("PLICOGRAM_API_HASH").ok()?,
        })
    };
    from_env().filter(Credentials::valid).or_else(|| {
        let value: Credentials = serde_json::from_slice(&std::fs::read(path).ok()?).ok()?;
        value.valid().then_some(value)
    })
}

fn save_credentials(path: &Path, value: &Credentials) -> std::io::Result<()> {
    let dir = path.parent().expect("credentials have a parent directory");
    std::fs::create_dir_all(dir)?;
    let mut file = tempfile::NamedTempFile::new_in(dir)?;
    serde_json::to_writer(file.as_file_mut(), value)?;
    file.persist(path)?;
    Ok(())
}

fn kind(value: &Value) -> &str {
    value["@type"].as_str().unwrap_or_default()
}
fn integer(value: &Value) -> i64 {
    value
        .as_i64()
        .or_else(|| value.as_str()?.parse().ok())
        .unwrap_or_default()
}
fn string(value: &Value) -> &str {
    value.as_str().unwrap_or_default()
}
fn array(value: &Value) -> &[Value] {
    value.as_array().map(Vec::as_slice).unwrap_or_default()
}

fn content(value: &Value) -> String {
    if let Some(text) = value["text"]["text"]
        .as_str()
        .or_else(|| value["caption"]["text"].as_str())
        .filter(|text| !text.is_empty())
    {
        return text.into();
    }
    match kind(value) {
        "messagePhoto" => "Photo",
        "messageVideo" | "messageVideoNote" => "Video",
        "messageVoiceNote" => "Voice message",
        "messageAudio" => "Audio",
        "messageSticker" => "Sticker",
        "messageDocument" => "File",
        "messageAnimation" => "Animation",
        "messagePoll" => "Poll",
        "messageLocation" => "Location",
        "" => "",
        _ => "Telegram message",
    }
    .into()
}

fn order(positions: &Value) -> i64 {
    array(positions)
        .iter()
        .find(|position| kind(&position["list"]) == "chatListMain")
        .map(|position| integer(&position["order"]))
        .unwrap_or_default()
}

#[derive(Default)]
struct Session {
    state: Snapshot,
    users: BTreeMap<i64, String>,
    history_epoch: u64,
    history_from: i64,
    send_seq: u64,
    pending: BTreeMap<u64, (i64, String)>,
    save: Option<Credentials>,
}

impl Session {
    fn configure(&mut self, td: &Client, data: &Path, credentials: &Credentials) {
        self.state.auth_pending = true;
        self.state.error = None;
        td.send(json!({"@type":"setTdlibParameters", "@extra":{"op":"auth"},
            "database_directory": data, "files_directory": data.join("files"),
            "use_file_database":true,"use_chat_info_database":true,"use_message_database":true,
            "api_id":credentials.api_id,"api_hash":credentials.api_hash,
            "system_language_code":"en","device_model":"Plicogram Desktop",
            "application_version":env!("CARGO_PKG_VERSION")}));
    }

    fn load_chats(&mut self, td: &Client) {
        if !self.state.chat_loading && !self.state.chats_done {
            self.state.chat_loading = true;
            td.send(json!({"@type":"loadChats","chat_list":{"@type":"chatListMain"},"limit":100,"@extra":{"op":"chats"}}));
        }
    }

    fn history(&mut self, td: &Client) {
        if let Some(chat) = self
            .state
            .selected
            .filter(|_| !self.state.history_loading && self.state.history_more)
        {
            self.state.history_loading = true;
            td.send(json!({"@type":"getChatHistory","chat_id":chat,"from_message_id":self.history_from,
                "offset":0,"limit":50,"only_local":false,"@extra":{"op":"history","epoch":self.history_epoch}}));
        }
    }

    fn command(&mut self, td: &Client, config: &Config, command: Command) {
        match command {
            Command::Configure(credentials)
                if self.state.auth == Auth::Credentials
                    && !self.state.auth_pending
                    && credentials.valid() =>
            {
                self.configure(td, &config.data, &credentials);
                self.save = Some(credentials);
            }
            Command::Authenticate(stage, value)
                if stage == self.state.auth && !self.state.auth_pending && !value.is_empty() =>
            {
                let mut request = match stage {
                    Auth::Phone => {
                        json!({"@type":"setAuthenticationPhoneNumber","phone_number":value})
                    }
                    Auth::Code => json!({"@type":"checkAuthenticationCode","code":value}),
                    Auth::Password => {
                        json!({"@type":"checkAuthenticationPassword","password":value})
                    }
                    Auth::Email => {
                        json!({"@type":"setAuthenticationEmailAddress","email_address":value})
                    }
                    Auth::EmailCode => {
                        json!({"@type":"checkAuthenticationEmailCode","code":{"@type":"emailAddressAuthenticationCode","code":value}})
                    }
                    _ => return,
                };
                request["@extra"] = json!({"op":"auth"});
                self.state.auth_pending = true;
                self.state.error = None;
                td.send(request);
            }
            Command::Open(chat)
                if self.state.auth == Auth::Ready && self.state.selected != chat =>
            {
                if let Some(old) = self.state.selected {
                    td.send(json!({"@type":"closeChat","chat_id":old}));
                }
                self.state.selected = chat;
                self.state.messages.clear();
                self.state.history_loading = false;
                self.state.history_more = chat.is_some();
                self.state.error = None;
                self.history_epoch = self.history_epoch.wrapping_add(1);
                self.history_from = 0;
                if let Some(chat) = chat {
                    td.send(json!({"@type":"openChat","chat_id":chat}));
                    self.history(td);
                }
            }
            Command::MoreChats if self.state.auth == Auth::Ready => self.load_chats(td),
            Command::Older => self.history(td),
            Command::Send(chat, text)
                if self.state.auth == Auth::Ready
                    && self.state.selected == Some(chat)
                    && !text.trim().is_empty() =>
            {
                self.state.error = None;
                self.state.failed_send = None;
                self.send_seq = self.send_seq.wrapping_add(1);
                td.send(json!({"@type":"sendMessage","chat_id":chat,
                    "input_message_content":{"@type":"inputMessageText","text":{"@type":"formattedText","text":text,"entities":[]},"clear_draft":true},
                    "@extra":{"op":"send","id":self.send_seq}}));
                self.pending.insert(self.send_seq, (chat, text));
            }
            _ => {}
        }
    }

    fn message(&self, message: &Value) -> Message {
        let sender = &message["sender_id"];
        let author = match kind(sender) {
            "messageSenderUser" => self.users.get(&integer(&sender["user_id"])).cloned(),
            "messageSenderChat" => self
                .state
                .chats
                .get(&integer(&sender["chat_id"]))
                .map(|chat| chat.title.clone()),
            _ => None,
        }
        .unwrap_or_default();
        Message {
            id: integer(&message["id"]),
            author,
            text: content(&message["content"]),
            date: integer(&message["date"]),
            outgoing: message["is_outgoing"].as_bool().unwrap_or_default(),
            delivery: match kind(&message["sending_state"]) {
                "messageSendingStatePending" => "Sending",
                "messageSendingStateFailed" => "Failed",
                _ => "",
            },
        }
    }

    fn upsert(&mut self, value: &Value) {
        if self.state.selected == Some(integer(&value["chat_id"])) {
            let message = self.message(value);
            self.state.messages.insert(message.id, message);
        }
    }

    fn update(&mut self, td: &Client, config: &Config, value: &Value) -> bool {
        let extra = &value["@extra"];
        let chat_id = integer(&value["chat_id"]);
        match (kind(value), string(&extra["op"])) {
            ("updateAuthorizationState", _) => {
                let auth = &value["authorization_state"];
                self.state.auth_pending = false;
                self.state.error = None;
                self.state.auth = match kind(auth) {
                    "authorizationStateWaitTdlibParameters" => Auth::Credentials,
                    "authorizationStateWaitPhoneNumber" => Auth::Phone,
                    "authorizationStateWaitCode" => Auth::Code,
                    "authorizationStateWaitPassword" => Auth::Password,
                    "authorizationStateWaitEmailAddress" => Auth::Email,
                    "authorizationStateWaitEmailCode" => Auth::EmailCode,
                    "authorizationStateReady" => Auth::Ready,
                    "authorizationStateLoggingOut" | "authorizationStateClosing" => Auth::Starting,
                    "authorizationStateWaitRegistration" => Auth::Unavailable("Finish creating the Telegram account in an official client, then restart Plicogram.".into()),
                    state => Auth::Unavailable(format!("Telegram reported {state}. Restart Plicogram to try again.")),
                };
                if self.state.auth == Auth::Ready {
                    self.load_chats(td);
                }
            }
            ("ok", "auth") => {
                self.state.auth_pending = false;
                if let Some(credentials) = self.save.take()
                    && let Err(error) = save_credentials(&config.credentials, &credentials)
                {
                    self.state.error = Some(format!("Could not save API credentials: {error}"));
                }
            }
            ("error", "auth") => {
                self.state.auth_pending = false;
                self.save = None;
                self.state.error = Some(string(&value["message"]).into());
            }
            ("updateConnectionState", _) => {
                self.state.connection = match kind(&value["state"]) {
                    "connectionStateReady" => "Connected",
                    "connectionStateUpdating" => "Syncing",
                    "connectionStateWaitingForNetwork" => "Waiting for network",
                    _ => "Connecting",
                };
            }
            ("updateNewChat", _) => {
                let chat = &value["chat"];
                let id = integer(&chat["id"]);
                self.state.chats.insert(
                    id,
                    Chat {
                        id,
                        title: string(&chat["title"]).into(),
                        order: order(&chat["positions"]),
                        unread: integer(&chat["unread_count"]),
                        preview: content(&chat["last_message"]["content"]),
                        date: integer(&chat["last_message"]["date"]),
                        can_write: chat["permissions"]["can_send_basic_messages"]
                            .as_bool()
                            .unwrap_or(true)
                            || kind(&chat["type"]) == "chatTypePrivate",
                    },
                );
            }
            ("updateUser", _) => {
                let user = &value["user"];
                let name = format!(
                    "{} {}",
                    string(&user["first_name"]),
                    string(&user["last_name"])
                );
                self.users.insert(integer(&user["id"]), name.trim().into());
                return false;
            }
            (
                "updateChatTitle"
                | "updateChatLastMessage"
                | "updateChatPosition"
                | "updateChatDraftMessage"
                | "updateChatReadInbox"
                | "updateChatPermissions",
                _,
            ) => {
                if let Some(chat) = self.state.chats.get_mut(&chat_id) {
                    match kind(value) {
                        "updateChatTitle" => chat.title = string(&value["title"]).into(),
                        "updateChatLastMessage" => {
                            chat.order = order(&value["positions"]);
                            chat.preview = content(&value["last_message"]["content"]);
                            chat.date = integer(&value["last_message"]["date"]);
                        }
                        "updateChatDraftMessage" => chat.order = order(&value["positions"]),
                        "updateChatPosition"
                            if kind(&value["position"]["list"]) == "chatListMain" =>
                        {
                            chat.order = integer(&value["position"]["order"])
                        }
                        "updateChatReadInbox" => chat.unread = integer(&value["unread_count"]),
                        "updateChatPermissions" => {
                            chat.can_write = value["permissions"]["can_send_basic_messages"]
                                .as_bool()
                                .unwrap_or(true)
                        }
                        _ => return false,
                    }
                }
            }
            ("ok" | "error", "chats") => {
                self.state.chat_loading = false;
                self.state.chats_done = integer(&value["code"]) == 404;
                if kind(value) == "error" && !self.state.chats_done {
                    self.state.error = Some(string(&value["message"]).into());
                }
            }
            ("messages" | "error", "history")
                if extra["epoch"].as_u64() == Some(self.history_epoch) =>
            {
                self.state.history_loading = false;
                if kind(value) == "error" {
                    self.state.error = Some(string(&value["message"]).into());
                    return true;
                }
                let messages = array(&value["messages"]);
                let oldest = messages
                    .iter()
                    .map(|m| integer(&m["id"]))
                    .filter(|id| *id != 0)
                    .min();
                self.state.history_more =
                    oldest.is_some_and(|id| self.history_from == 0 || id < self.history_from);
                self.history_from = oldest.unwrap_or(self.history_from);
                for value in messages {
                    let message = self.message(value);
                    self.state.messages.entry(message.id).or_insert(message);
                }
            }
            ("message", "send") => {
                if let Some(id) = extra["id"].as_u64() {
                    self.pending.remove(&id);
                }
                self.upsert(value);
            }
            ("error", "send") => {
                self.state.error = Some(string(&value["message"]).into());
                self.state.failed_send =
                    extra["id"].as_u64().and_then(|id| self.pending.remove(&id));
            }
            ("updateNewMessage", _)
                if self.state.selected == Some(integer(&value["message"]["chat_id"])) =>
            {
                self.upsert(&value["message"])
            }
            ("updateMessageSendSucceeded" | "updateMessageSendFailed", _) => {
                if self.state.selected == Some(integer(&value["message"]["chat_id"])) {
                    self.state
                        .messages
                        .remove(&integer(&value["old_message_id"]));
                    self.upsert(&value["message"]);
                    if kind(value) == "updateMessageSendFailed" {
                        self.state.error = Some(string(&value["error"]["message"]).into());
                        self.state.failed_send = Some((
                            integer(&value["message"]["chat_id"]),
                            content(&value["message"]["content"]),
                        ));
                    }
                }
            }
            ("updateMessageContent", _) if self.state.selected == Some(chat_id) => {
                if let Some(message) = self.state.messages.get_mut(&integer(&value["message_id"])) {
                    message.text = content(&value["new_content"]);
                }
            }
            ("updateDeleteMessages", _)
                if self.state.selected == Some(chat_id)
                    && value["is_permanent"].as_bool() == Some(true) =>
            {
                for id in array(&value["message_ids"]) {
                    self.state.messages.remove(&integer(id));
                }
            }
            _ => return false,
        }
        true
    }
}

fn run(config: Config, inbox: mpsc::Receiver<Command>, publish: impl Fn(&Snapshot)) {
    let mut td = match Client::new(config.library.as_deref()) {
        Ok(client) => client,
        Err(error) => {
            publish(&Snapshot {
                auth: Auth::Unavailable(error.to_string()),
                ..Snapshot::default()
            });
            return;
        }
    };
    let mut session = Session::default();
    let mut saved = load_credentials(&config.credentials);
    td.send(json!({"@type":"getOption","name":"version"}));
    let mut shutdown = None;
    loop {
        let mut dirty = false;
        for command in inbox.try_iter() {
            if matches!(command, Command::Shutdown) {
                td.send(json!({"@type":"close"}));
                shutdown = Some(Instant::now() + Duration::from_secs(3));
                break;
            } else if shutdown.is_none() {
                session.command(&td, &config, command);
                dirty = true;
            }
        }
        if shutdown.is_some_and(|deadline| Instant::now() >= deadline) {
            return;
        }
        match td.receive() {
            Ok(Some(value)) => {
                if kind(&value["authorization_state"]) == "authorizationStateClosed" {
                    if shutdown.is_none() {
                        session.update(&td, &config, &value);
                        publish(&session.state);
                    }
                    return;
                }
                dirty |= session.update(&td, &config, &value);
                if session.state.auth == Auth::Credentials
                    && !session.state.auth_pending
                    && let Some(credentials) = saved.take()
                {
                    session.configure(&td, &config.data, &credentials);
                    dirty = true;
                }
            }
            Ok(None) => {}
            Err(error) => {
                session.state.error = Some(error.to_string());
                dirty = true;
            }
        }
        if dirty && shutdown.is_none() {
            publish(&session.state);
        }
    }
}

fn demo(inbox: mpsc::Receiver<Command>, publish: impl Fn(&Snapshot)) {
    let mut state = Snapshot {
        auth: Auth::Ready,
        chats_done: true,
        connection: "Local demo",
        ..Snapshot::default()
    };
    let threads = [
        ("Maya Chen", "The proof sheet is ready to review.", 2),
        ("Design Studio", "I left notes on the second pass.", 4),
        ("Nico Reyes", "Saturday at 10 works for me.", 0),
        ("Field Notes", "The coastal route is open again.", 0),
        ("Read Later", "A short history of the pocket notebook.", 0),
        ("Avery Park", "Can you send me the address?", 0),
    ];
    let now = chrono::Utc::now().timestamp();
    let mut histories = BTreeMap::<i64, BTreeMap<i64, Message>>::new();
    for (index, (title, preview, unread)) in threads.into_iter().enumerate() {
        let id = index as i64 + 1;
        state.chats.insert(
            id,
            Chat {
                id,
                title: title.into(),
                preview: preview.into(),
                unread,
                order: 100 - id,
                date: now - id * 432,
                can_write: true,
            },
        );
        let samples: &[(&str, bool)] = if id == 1 {
            &[
                (
                    "I’ve been working through the final edit this morning.",
                    false,
                ),
                ("Nice. How does the new order feel?", true),
                (
                    "It reads much more naturally. The first image has enough room now, and the sequence ends on a quieter frame.",
                    false,
                ),
                ("That sounds right. I’ll take a look before lunch.", true),
                (preview, false),
            ]
        } else {
            &[(preview, false)]
        };
        histories.insert(
            id,
            samples
                .iter()
                .enumerate()
                .map(|(i, &(text, outgoing))| {
                    let id = i as i64 + 1;
                    (
                        id,
                        Message {
                            id,
                            author: title.into(),
                            text: text.into(),
                            date: now
                                - 432 * (index as i64 + 1)
                                - 180 * (samples.len() as i64 - id),
                            outgoing,
                            delivery: "",
                        },
                    )
                })
                .collect(),
        );
    }
    let mut next = 100;
    state.selected = Some(1);
    state.messages = histories.get(&1).cloned().unwrap_or_default();
    publish(&state);
    while let Ok(command) = inbox.recv() {
        match command {
            Command::Open(chat) => {
                state.selected = chat;
                state.messages = chat
                    .and_then(|id| histories.get(&id).cloned())
                    .unwrap_or_default();
            }
            Command::Send(chat, text) if state.selected == Some(chat) => {
                next += 1;
                let date = chrono::Utc::now().timestamp();
                let message = Message {
                    id: next,
                    author: String::new(),
                    text,
                    date,
                    outgoing: true,
                    delivery: "",
                };
                if let Some(item) = state.chats.get_mut(&chat) {
                    item.preview.clone_from(&message.text);
                    item.date = date;
                    item.order = next;
                }
                histories
                    .entry(chat)
                    .or_default()
                    .insert(next, message.clone());
                state.messages.insert(next, message);
            }
            Command::Shutdown => return,
            _ => continue,
        }
        publish(&state);
    }
}
