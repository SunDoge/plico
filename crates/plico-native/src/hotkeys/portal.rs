use super::*;
use ashpd::desktop::global_shortcuts::{GlobalShortcuts as Proxy, Shortcut};
use tokio::sync::mpsc as channel;

mod identity;
mod kde;
mod session;

enum Command {
    Register(Action, Option<PortalParent>),
    Unregister(String),
}

pub(super) struct Portal {
    commands: channel::UnboundedSender<Command>,
    sender: Sender,
}

impl Portal {
    pub fn new(sender: Sender, app_id: Option<&str>) -> Result<Self, Error> {
        let (commands, receiver) = channel::unbounded_channel();
        let app_id = app_id.map(str::to_owned);
        // Construct the runtime before spawning so construction failures are synchronous.
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .map_err(Error::new)?;
        let events = sender.clone();
        std::thread::Builder::new()
            .name("plico-hotkeys".into())
            .spawn(move || runtime.block_on(worker(receiver, events, app_id.as_deref())))
            .map_err(Error::new)?;
        Ok(Self { commands, sender })
    }

    pub fn register(
        &mut self,
        binding: Binding,
        generation: u64,
        parent: Option<PortalParent>,
    ) -> Result<(), Error> {
        // Keep a platform-specific mapping error local to this ID. An
        // unsupported chord must not abort the extension or reset its siblings.
        let trigger = match preferred(binding.hotkey) {
            Ok(trigger) => trigger,
            Err(error) => {
                self.sender.send(
                    generation,
                    HotkeyEvent::Failed {
                        id: binding.id,
                        message: error.to_string(),
                    },
                );
                return Ok(());
            }
        };
        let action = Action {
            id: binding.id,
            description: binding.description,
            trigger,
            generation,
            pressed: false,
        };
        self.commands
            .send(Command::Register(action, parent))
            .map_err(|_| Error::new("portal worker stopped"))
    }

    pub fn unregister(&mut self, id: &str) -> Result<(), Error> {
        self.commands
            .send(Command::Unregister(id.into()))
            .map_err(|_| Error::new("portal worker stopped"))
    }
}

fn preferred(hotkey: HotKey) -> Result<String, Error> {
    use global_hotkey::hotkey::Modifiers;
    let mut trigger = String::new();
    for (modifier, name) in [
        (Modifiers::CONTROL, "CTRL+"),
        (Modifiers::ALT, "ALT+"),
        (Modifiers::SHIFT, "SHIFT+"),
        (Modifiers::META, "LOGO+"),
    ] {
        if hotkey.mods.contains(modifier) {
            trigger.push_str(name);
        }
    }
    if let Some((_, name)) = linux_key::symbol(hotkey.key) {
        trigger.push_str(name);
    } else {
        // Keep the portal's prefix handling for extended keyboard codes.
        let code = hotkey.key.to_string();
        let name = code
            .strip_prefix("Key")
            .or_else(|| code.strip_prefix("Digit"))
            .ok_or_else(|| Error::new(format_args!("no portal trigger mapping for {code}")))?;
        trigger.push_str(name);
    }
    Ok(trigger)
}

struct Action {
    id: String,
    description: String,
    trigger: String,
    generation: u64,
    pressed: bool,
}

impl Action {
    fn failed(&self, sender: &Sender, message: &str) {
        sender.send(
            self.generation,
            HotkeyEvent::Failed {
                id: self.id.clone(),
                message: message.into(),
            },
        );
    }

    fn set_pressed(&mut self, sender: &Sender, pressed: bool, token: Option<String>) {
        if self.pressed == pressed {
            return;
        }
        self.pressed = pressed;
        let id = self.id.clone();
        let event = if pressed {
            HotkeyEvent::Pressed {
                id,
                activation_token: token,
            }
        } else {
            HotkeyEvent::Released { id }
        };
        sender.send(self.generation, event);
    }
}

#[derive(Default)]
struct Group {
    actions: Vec<Action>,
    parent: Option<PortalParent>,
}

impl Group {
    fn apply(&mut self, command: Command) {
        match command {
            Command::Register(action, parent) => {
                self.actions.push(action);
                if parent.is_some() {
                    self.parent = parent;
                }
            }
            Command::Unregister(id) => {
                self.actions.retain(|action| action.id != id);
                if self.actions.is_empty() {
                    self.parent = None;
                }
            }
        }
    }

    fn drain(&mut self, commands: &mut channel::UnboundedReceiver<Command>) {
        while let Ok(command) = commands.try_recv() {
            self.apply(command);
        }
    }

    fn action_mut(&mut self, id: &str) -> Option<&mut Action> {
        self.actions.iter_mut().find(|a| a.id == id)
    }

    fn matches(&self, saved: &[Shortcut]) -> bool {
        saved.len() == self.actions.len()
            && self.actions.iter().all(|action| {
                saved
                    .iter()
                    .any(|s| s.id() == action.id && s.description() == action.description)
            })
    }

    /// A bind result is authoritative and may be a subset of our request.
    fn bound(&mut self, sender: &Sender, shortcuts: &[Shortcut], unassigned: &[String]) {
        self.actions.retain(|action| {
            let reason = if unassigned.contains(&action.id) {
                "KDE assigned no key. Check for disabled or conflicting shortcuts in System Settings."
            } else if !shortcuts.iter().any(|s| s.id() == action.id) {
                "desktop did not bind the requested action"
            } else {
                return true;
            };
            action.failed(sender, reason);
            false
        });
        self.changed(sender, shortcuts);
    }

    /// ShortcutsChanged may contain only the edited actions.
    fn changed(&self, sender: &Sender, shortcuts: &[Shortcut]) {
        for action in &self.actions {
            if let Some(s) = shortcuts.iter().find(|s| s.id() == action.id) {
                sender.send(
                    action.generation,
                    HotkeyEvent::Registered {
                        id: action.id.clone(),
                        trigger: s.trigger_description().into(),
                    },
                );
            }
        }
    }
}

async fn worker(
    mut commands: channel::UnboundedReceiver<Command>,
    sender: Sender,
    app_id: Option<&str>,
) {
    let mut group = Group::default();
    let mut next = commands.recv().await;
    while let Some(command) = next {
        group.apply(command);
        group.drain(&mut commands);
        if !group.actions.is_empty() {
            match session::run(&mut group, &mut commands, &sender, app_id).await {
                Ok(Some(command)) => {
                    next = Some(command);
                    continue;
                }
                Ok(None) => {}
                Err(message) => {
                    for action in group.actions.drain(..) {
                        action.failed(&sender, &message);
                    }
                    group.parent = None;
                }
            }
        }
        next = commands.recv().await;
    }
}

#[cfg(test)]
mod tests;
