use plico::{KeyEvent, KeyPhase, Modifiers};
use plico_tree::widgets::column;
use plico_tui::TerminalUi;
use ratatui::{Terminal, backend::TestBackend, widgets::Paragraph};

type Observation = (&'static str, bool, Vec<String>);

fn draw(
    ui: &mut TerminalUi,
    terminal: &mut Terminal<TestBackend>,
    second: bool,
) -> Vec<Observation> {
    let mut observations = Vec::new();
    terminal
        .draw(|frame| {
            ui.draw(frame, |ui, widgets| {
                column().show(ui, |ui| {
                    for (name, shown, disabled, height) in [
                        ("First", true, false, 1),
                        ("Disabled", true, true, 1),
                        ("Hidden", true, false, 0),
                        ("Second", second, false, 1),
                    ] {
                        if shown {
                            let slot = widgets.focusable(
                                ui,
                                column()
                                    .key(name)
                                    .height(height as f32)
                                    .shrink(0.)
                                    .disabled(disabled),
                            );
                            observations.push((
                                name,
                                slot.focused(),
                                slot.keys().iter().map(|key| key.key.clone()).collect(),
                            ));
                            slot.render(Paragraph::new(name));
                        }
                    }
                });
            })
            .unwrap();
        })
        .unwrap();
    observations
}

fn press(ui: &mut TerminalUi, key: &str, modifiers: Modifiers) -> bool {
    ui.dispatch_key(KeyEvent::logical(KeyPhase::Down, key, modifiers))
}

#[test]
fn tab_order_wraps_and_keys_reach_only_their_focused_widget() {
    let mut terminal = Terminal::new(TestBackend::new(32, 8)).unwrap();
    let mut ui = TerminalUi::default();
    assert!(!press(&mut ui, "ArrowDown", Modifiers::empty()));
    assert!(
        draw(&mut ui, &mut terminal, true)
            .iter()
            .all(|(_, focused, _)| !focused)
    );

    assert!(press(&mut ui, "Tab", Modifiers::SHIFT));
    let observed = draw(&mut ui, &mut terminal, true);
    assert_eq!(observed[3], ("Second", true, vec![]));

    assert!(press(&mut ui, "Tab", Modifiers::empty()));
    assert!(press(&mut ui, "ArrowDown", Modifiers::empty()));
    assert!(press(&mut ui, "ArrowUp", Modifiers::empty()));
    let observed = draw(&mut ui, &mut terminal, true);
    assert_eq!(
        observed[0],
        ("First", true, vec!["ArrowDown".into(), "ArrowUp".into()])
    );
    assert!(
        observed[1..]
            .iter()
            .all(|(_, focused, keys)| !focused && keys.is_empty())
    );
    assert!(draw(&mut ui, &mut terminal, true)[0].2.is_empty());

    assert!(press(&mut ui, "Tab", Modifiers::empty()));
    let observed = draw(&mut ui, &mut terminal, true);
    assert_eq!(observed[3], ("Second", true, vec![]));

    assert!(press(&mut ui, "Enter", Modifiers::empty()));
    let observed = draw(&mut ui, &mut terminal, false);
    assert!(
        observed
            .iter()
            .all(|(_, focused, keys)| !focused && keys.is_empty())
    );
    assert!(!press(&mut ui, "Enter", Modifiers::empty()));
    assert!(press(&mut ui, "Tab", Modifiers::empty()));
    assert!(draw(&mut ui, &mut terminal, false)[0].1);
}

#[cfg(feature = "crossterm")]
#[test]
fn backtab_and_key_repeat_are_normalized() {
    use crossterm::event::{KeyCode, KeyEventKind, KeyModifiers};
    use plico_tui::crossterm::key_event;

    let key = key_event(crossterm::event::KeyEvent::new(
        KeyCode::BackTab,
        KeyModifiers::NONE,
    ))
    .unwrap();
    assert_eq!(key.key, "Tab");
    assert_eq!(key.modifiers, Modifiers::SHIFT);
    let repeated = key_event(crossterm::event::KeyEvent::new_with_kind(
        KeyCode::Down,
        KeyModifiers::NONE,
        KeyEventKind::Repeat,
    ))
    .unwrap();
    assert_eq!(repeated.key, "ArrowDown");
    assert_eq!(repeated.phase, KeyPhase::Down);
    assert!(repeated.repeat);
}
