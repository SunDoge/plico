use crossterm::event::{self, Event};
use plico::{Color, KeyPhase};
use plico_tree::prelude::{Ui, column, component};
use plico_tui::{TerminalUi, Widgets, crossterm::key_event, text};
use ratatui::{
    DefaultTerminal,
    layout::Constraint,
    style::{Color as Ink, Modifier, Style},
    widgets::{Block, Gauge, Row, Table, TableState, Tabs},
};
use std::io;

const JOBS: &[(&str, &str)] = &[
    ("索引重建", "Running"),
    ("备份校验", "Ready"),
    ("Report export", "Ready"),
    ("Asset sync", "Paused"),
];

struct Queue {
    tab: usize,
    table: TableState,
}

impl Default for Queue {
    fn default() -> Self {
        Self {
            tab: 0,
            table: TableState::default().with_selected(0),
        }
    }
}

#[component]
#[rustfmt::skip]
fn queue<'frame>(ui: &mut Ui<'_>, widgets: &mut Widgets<'frame>, app: &'frame mut Queue) {
    let label = JOBS[app.table.selected().unwrap_or(0)].0;
    let gap = if ui.viewport_size()[1] < 16. { 0 } else { 1 };
    column().height_full().padding(1.).gap(gap as f32).show(ui, |ui| {
        text("Job queue").weight(700).show(ui);
        let tabs = widgets.focusable(ui, column().height(3.).shrink(0.));
        for key in tabs.keys().iter().filter(|key| key.phase == KeyPhase::Down && key.modifiers.is_empty())
        {
            if matches!(key.key.as_str(), "ArrowLeft" | "ArrowRight") {
                app.tab = 1 - app.tab;
            }
        }
        let frame = focus_border(tabs.focused());
        tabs.render(
            Tabs::new(["Jobs", "Progress"]).select(app.tab).block(frame)
                .highlight_style(Style::default().fg(Ink::Cyan)),
        );
        if app.tab == 0 {
            let slot = widgets.focusable(ui, column().grow(1.).min_height(0.));
            for key in slot.keys().iter().filter(|key| key.phase == KeyPhase::Down && key.modifiers.is_empty())
            {
                let selected = app.table.selected().unwrap_or(0);
                match key.key.as_str() {
                    "ArrowUp" => app.table.select(Some(selected.saturating_sub(1))),
                    "ArrowDown" => app.table.select(Some((selected + 1).min(JOBS.len() - 1))),
                    _ => {}
                }
            }
            let rows = JOBS.iter().map(|&(name, status)| Row::new([name, status]));
            let table = Table::new(rows, [Constraint::Percentage(66), Constraint::Fill(1)]).header(
                Row::new(["Job", "State"]).style(Style::default().add_modifier(Modifier::BOLD)),
            ).block(focus_border(slot.focused())).row_highlight_style(
                    Style::default().fg(Ink::Cyan).add_modifier(Modifier::REVERSED)).highlight_symbol("› ");
            slot.render_stateful(table, &mut app.table);
        } else {
            let gauge = Gauge::default().block(Block::bordered().title(label)).percent(65)
                .gauge_style(Style::default().fg(Ink::Cyan));
            widgets.widget(ui, column().height(3.).shrink(0.), gauge);
            column().grow(1.).show(ui, |_| {});
        }
        text("Tab focus  ←→ views  ↑↓ rows  Esc quit").color(Color::Muted).show(ui);
    });
}

fn focus_border(focused: bool) -> Block<'static> {
    let block = Block::bordered();
    if focused {
        block.border_style(Style::default().fg(Ink::Cyan))
    } else {
        block
    }
}

fn run(terminal: &mut DefaultTerminal) -> io::Result<()> {
    let mut ui = TerminalUi::default();
    let mut app = Queue::default();
    loop {
        terminal.try_draw(|frame| {
            ui.draw(frame, |cx, widgets| queue(cx, widgets, &mut app))
                .map_err(io::Error::other)
        })?;
        match event::read()? {
            Event::Key(raw) => {
                let Some(key) = key_event(raw) else { continue };
                if key.phase == KeyPhase::Down
                    && key.modifiers.is_empty()
                    && matches!(key.key.as_str(), "Escape" | "q")
                {
                    return Ok(());
                }
                if !ui.dispatch_key(key) {
                    continue;
                }
            }
            Event::Resize(_, _) => {}
            _ => continue,
        }
    }
}

fn main() -> io::Result<()> {
    ratatui::run(run)
}
