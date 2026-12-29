use super::*;

#[test]
fn maps_native_codes_to_portal_triggers() {
    assert_eq!(
        preferred("Ctrl+Shift+K".parse().unwrap()).unwrap(),
        "CTRL+SHIFT+K"
    );
    assert_eq!(
        preferred("Alt+Space".parse().unwrap()).unwrap(),
        "ALT+space"
    );
}

fn shortcut(id: &str, trigger: &str) -> Shortcut {
    use ashpd::{zbus::Message, zvariant::Value};
    let fields = std::collections::HashMap::from([
        ("description", Value::from(id)),
        ("trigger_description", Value::from(trigger)),
    ]);
    Message::signal("/test", "dev.plico.Test", "Shortcut")
        .unwrap()
        .build(&(id, fields))
        .unwrap()
        .body()
        .deserialize()
        .unwrap()
}

fn register(portal: &mut Portal, id: &str, key: &str, generation: u64) {
    let binding = Binding {
        id: id.into(),
        description: id.into(),
        hotkey: key.parse().unwrap(),
    };
    portal.register(binding, generation, None).unwrap();
}

fn deliveries() -> (Sender, mpsc::Receiver<Delivery>) {
    let (tx, rx) = mpsc::channel();
    (
        Sender {
            tx,
            wake: Arc::new(|| {}),
        },
        rx,
    )
}

#[test]
fn batch_preserves_distinct_actions_and_desktop_trigger_overrides() {
    let (commands, mut rx) = channel::unbounded_channel();
    let (sender, events) = deliveries();
    let mut portal = Portal {
        commands,
        sender: sender.clone(),
    };
    register(&mut portal, "search", "Ctrl+K", 1);
    register(&mut portal, "lock", "Ctrl+L", 2);
    let mut group = Group::default();
    group.drain(&mut rx);
    let saved = [shortcut("lock", "Alt+L"), shortcut("search", "Alt+K")];
    assert!(group.matches(&saved));
    assert!(!group.matches(&saved[..1]));
    group.bound(&sender, &saved, &[]);
    let search = events.try_recv().unwrap();
    assert_eq!(search.generation, 1);
    assert_eq!(
        search.event,
        HotkeyEvent::Registered {
            id: "search".into(),
            trigger: "Alt+K".into()
        }
    );
    assert_eq!(events.try_recv().unwrap().generation, 2);

    // A change to one action must not fail or release its sibling.
    group.changed(&sender, &[shortcut("lock", "Alt+O")]);
    assert_eq!(
        events.try_recv().unwrap().event,
        HotkeyEvent::Registered {
            id: "lock".into(),
            trigger: "Alt+O".into()
        }
    );
    for (id, down) in [
        ("search", true),
        ("search", true),
        ("lock", true),
        ("search", false),
        ("lock", false),
    ] {
        group
            .action_mut(id)
            .unwrap()
            .set_pressed(&sender, down, None);
    }
    assert_eq!(
        events.try_iter().map(|e| e.generation).collect::<Vec<_>>(),
        [1, 2, 1, 2]
    );
    portal.unregister("lock").unwrap();
    register(&mut portal, "lock", "Ctrl+L", 3);
    group.drain(&mut rx);
    assert_eq!(group.actions.len(), 2);
    assert_eq!(group.action_mut("lock").unwrap().generation, 3);
    portal.unregister("lock").unwrap();
    portal.unregister("search").unwrap();
    group.drain(&mut rx);
    assert!(group.actions.is_empty());
}

#[test]
fn partial_approval_and_unassigned_keys_fail_only_the_affected_actions() {
    let (commands, mut rx) = channel::unbounded_channel();
    let (sender, events) = deliveries();
    let mut portal = Portal {
        commands,
        sender: sender.clone(),
    };
    register(&mut portal, "accepted", "Ctrl+K", 1);
    register(&mut portal, "rejected", "Ctrl+L", 2);
    register(&mut portal, "conflict", "Ctrl+M", 3);
    register(&mut portal, "unsupported", "Ctrl+PrintScreen", 4);
    let mut group = Group::default();
    group.drain(&mut rx);
    assert_eq!(group.actions.len(), 3);
    let bound = [
        shortcut("accepted", "Ctrl+K"),
        shortcut("conflict", "Ctrl+M"),
    ];
    group.bound(&sender, &bound, &["conflict".into()]);
    let events = events
        .try_iter()
        .map(|event| event.event)
        .collect::<Vec<_>>();
    assert_eq!(events.len(), 4);
    for id in ["unsupported", "rejected", "conflict"] {
        assert!(
            events
                .iter()
                .any(|event| event.id() == id && matches!(event, HotkeyEvent::Failed { .. }))
        );
        assert!(group.action_mut(id).is_none());
    }
    assert!(group.action_mut("accepted").is_some());
}
