use crossterm::event::{self, Event, KeyCode, KeyEventKind};
use plico::prelude::*;
use plico_tui::{TerminalUi, Widgets};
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
fn queue<'frame>(cx: &mut UiContext, widgets: &mut Widgets<'frame>, app: &'frame mut Queue) {
    let label = JOBS[app.table.selected().unwrap_or(0)].0;
    let gap = if cx.viewport_size()[1] < 16. { 0 } else { 1 };
    column(cx).height_percent(100.).padding(1).gap(gap) + |cx| {
        text(cx, "Job queue").weight(700);
        widgets.widget(
            column(cx).height(3),
            Tabs::new(["Jobs", "Progress"]).select(app.tab).block(Block::bordered())
                .highlight_style(Style::default().fg(Ink::Cyan)),
        );
        if app.tab == 0 {
            let rows = JOBS.iter().map(|&(name, status)| Row::new([name, status]));
            let table = Table::new(rows, [Constraint::Percentage(66), Constraint::Fill(1)]).header(
                Row::new(["Job", "State"]).style(Style::default().add_modifier(Modifier::BOLD)),
            ).block(Block::bordered()).row_highlight_style(
                    Style::default().fg(Ink::Cyan).add_modifier(Modifier::REVERSED)).highlight_symbol("› ");
            widgets.stateful(column(cx).grow(1.).min_height(0), table, &mut app.table);
        } else {
            let gauge = Gauge::default().block(Block::bordered().title(label)).percent(65)
                .gauge_style(Style::default().fg(Ink::Cyan));
            widgets.widget(column(cx).height(3).shrink(0.), gauge);
            column(cx).grow(1.).end();
        }
        text(cx, "Tab views  ↑↓ select  Esc quit").color(Color::Muted);
    };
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
            Event::Key(key) if matches!(key.kind, KeyEventKind::Press | KeyEventKind::Repeat) => {
                let selected = app.table.selected().unwrap_or(0);
                match key.code {
                    KeyCode::Esc | KeyCode::Char('q') => return Ok(()),
                    KeyCode::Tab => app.tab = 1 - app.tab,
                    KeyCode::Up => app.table.select(Some(selected.saturating_sub(1))),
                    KeyCode::Down => app.table.select(Some((selected + 1).min(JOBS.len() - 1))),
                    _ => continue,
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
