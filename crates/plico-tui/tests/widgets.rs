use plico_tree::widgets::{column, row};
use plico_tui::TerminalUi;
use plico_tui::text;
use ratatui::{
    Terminal,
    backend::TestBackend,
    layout::Constraint,
    widgets::{Gauge, Row, Table, TableState, Tabs},
};

#[test]
fn original_widgets_share_a_cell_layout() {
    let mut terminal = Terminal::new(TestBackend::new(48, 12)).unwrap();
    let mut ui = TerminalUi::default();
    let mut table = TableState::default().with_selected(1);

    let frame = terminal
        .draw(|frame| {
            ui.draw(frame, |ui, widgets| {
                column().height_full().padding(1.).show(ui, |ui| {
                    row().gap(1.).show(ui, |ui| {
                        text("队列").key("label").show(ui);
                        text("ready").key("status").show(ui);
                    });
                    widgets.widget(
                        ui,
                        column().key("tabs").height(1.),
                        Tabs::new(["Jobs", "Progress"]),
                    );
                    widgets.stateful(
                        ui,
                        column().key("table").height(4.),
                        Table::new(
                            [Row::new(["索引", "Running"]), Row::new(["备份", "Ready"])],
                            [Constraint::Length(10), Constraint::Length(10)],
                        )
                        .highlight_symbol("> "),
                        &mut table,
                    );
                    widgets.widget(
                        ui,
                        column().key("gauge").height(1.),
                        Gauge::default().percent(65),
                    );
                });
            })
            .unwrap();
        })
        .unwrap();
    let buf = frame.buffer;
    assert_eq!(buf[(1, 1)].symbol(), "队");
    assert_eq!(buf[(6, 1)].symbol(), "r");
    assert_eq!(buf[(2, 2)].symbol(), "J");
    assert_eq!(buf[(1, 4)].symbol(), ">");
    assert_eq!(buf[(3, 4)].symbol(), "备");
    assert_eq!(buf[(14, 4)].symbol(), "R");
    assert!(buf.content.iter().any(|cell| cell.symbol() == "%"));
    assert_eq!(table.selected(), Some(1));
}

#[test]
fn a_borrowed_third_party_widget_gets_the_resized_cell_region() {
    use ratatui::{buffer::Buffer, layout::Rect, widgets::Widget};
    use std::cell::Cell;

    struct Probe<'a>(&'a Cell<Rect>);

    impl Widget for Probe<'_> {
        fn render(self, area: Rect, _buffer: &mut Buffer) {
            self.0.set(area);
        }
    }

    let mut terminal = Terminal::new(TestBackend::new(20, 6)).unwrap();
    let mut ui = TerminalUi::default();
    let region = Cell::new(Rect::ZERO);
    for width in [20, 32] {
        terminal.backend_mut().resize(width, 6);
        terminal
            .draw(|frame| {
                ui.draw(frame, |ui, widgets| {
                    row().padding(1.).gap(1.).show(ui, |ui| {
                        text("状态").shrink(0.).show(ui);
                        widgets.widget(ui, column().height(2.).grow(1.), Probe(&region));
                    });
                })
                .unwrap();
            })
            .unwrap();
        assert_eq!(region.get(), Rect::new(6, 1, width - 7, 2));
    }
}

#[test]
fn borrowed_widget_receives_the_visible_part_of_its_region() {
    use ratatui::{buffer::Buffer, layout::Rect, widgets::Widget};
    use std::cell::Cell;

    let mut terminal = Terminal::new(TestBackend::new(20, 6)).unwrap();
    let mut ui = TerminalUi::default();
    let seen = Cell::new(Rect::ZERO);
    struct Region<'a>(&'a Cell<Rect>);
    impl Widget for Region<'_> {
        fn render(self, area: Rect, _: &mut Buffer) {
            self.0.set(area);
        }
    }
    terminal
        .draw(|frame| {
            ui.draw(frame, |ui, widgets| {
                column().size(8., 2.).shrink(0.).clip(true).show(ui, |ui| {
                    widgets.widget(ui, column().absolute(4., 1.).size(10., 3.), Region(&seen));
                });
            })
            .unwrap();
        })
        .unwrap();
    assert_eq!(seen.get(), Rect::new(4, 1, 4, 1));
}
