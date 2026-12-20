#[cfg(not(target_arch = "wasm32"))]
pub mod icons;
#[cfg(not(target_arch = "wasm32"))]
mod native {
    use std::cell::RefCell;
    use std::rc::Rc;

    use plico_desktop::{WakeCallback, WindowOptions};
    use plico_terminal::{TerminalEvent, TerminalWidget};
    use plico_tree::prelude::*;
    use snafu::{ResultExt, Snafu};

    #[derive(usage_rs::Cli)]
    #[usage(bin = "terminal", about = "Plico native terminal", version)]
    struct Args {
        #[usage(long)]
        command: Option<String>,
        /// JSON array passed directly to the command; never interpreted by a shell.
        #[usage(long)]
        command_args: Option<String>,
        #[usage(long)]
        cwd: Option<String>,
    }

    #[derive(Debug, Snafu)]
    pub enum Error {
        #[snafu(display("invalid command argument JSON: {source}"))]
        Arguments { source: serde_json::Error },
        #[snafu(display("terminal window failed: {source}"))]
        Window { source: plico_desktop::DesktopError },
    }

    struct TerminalApp {
        terminal: Rc<RefCell<TerminalWidget>>,
        terminal_rev: u64,
        title: String,
        exited: bool,
        compact: bool,
    }

    impl TreeView for TerminalApp {
        fn set_wake_callback(&mut self, wake: WakeCallback) {
            self.terminal.borrow_mut().install_native_wake(wake);
        }

        fn poll_updates(&mut self) -> bool {
            let mut terminal = self.terminal.borrow_mut();
            let mut changed = terminal.poll_native_events();
            while let Some(event) = terminal.take_event() {
                match event {
                    TerminalEvent::TitleChange { title, .. } => {
                        self.title = title.unwrap_or_else(|| "Shell".into());
                        changed = true;
                    }
                    TerminalEvent::Exit => {
                        self.exited = true;
                        changed = true;
                    }
                    _ => {}
                }
            }
            if changed {
                self.terminal_rev = self.terminal_rev.wrapping_add(1);
            }
            changed
        }

        #[rustfmt::skip]
        fn show(&mut self, ui: &mut Ui<'_>) {
            column().size_full().gap(8.).padding(12.).background(Color::Literal(0x10141c)).show(ui, |ui| {
                row().width_full().height(if self.compact { 26. } else { 36. }).gap(12.)
                    .align(Align::Center).show(ui, |ui| {
                        svg(&crate::icons::TERMINAL).size(20., 20.).color(Color::Literal(0x8aaaff)).show(ui);
                        text("Plico Terminal").font_size(16.).weight(650).color(Color::Literal(0xe6eaf2)).show(ui);
                        text(&self.title).grow(1.).color(Color::Literal(0x98a2b3)).show(ui);
                        if button("Compact chrome").show(ui).clicked() {
                            self.compact = !self.compact;
                        }
                        if self.exited {
                            text("Process exited").color(Color::Literal(0xf6c177)).show(ui);
                        }
                    });
                hosted(&self.terminal).key("terminal").revision(self.terminal_rev).width_full().grow(1.).clip(true)
                    .radius(8.).background(Color::Literal(0x171b24)).show(ui);
            });
        }
    }

    impl Args {
        fn into_terminal(self) -> Result<TerminalWidget, Error> {
            let args = self
                .command_args
                .map(|json| serde_json::from_str(&json))
                .transpose()
                .context(ArgumentsSnafu)?
                .unwrap_or_default();
            let mut terminal = TerminalWidget::default();
            terminal.configure_launch(
                self.command.filter(|value| !value.is_empty()),
                args,
                self.cwd.filter(|value| !value.is_empty()),
            );
            Ok(terminal)
        }
    }

    pub fn run() -> Result<(), Error> {
        let terminal = Args::parse().into_terminal()?;
        plico_desktop::run_tree_with_services(
            TerminalApp {
                terminal: Rc::new(RefCell::new(terminal)),
                terminal_rev: 0,
                title: "Shell".into(),
                exited: false,
                compact: false,
            },
            WindowOptions::new()
                .title("Plico Terminal")
                .initial_inner_size(1000, 680)
                .min_inner_size(640, 400),
            plico_desktop::DesktopServices::interactive()
                .clipboard()
                .open_url(),
        )
        .context(WindowSnafu)
    }

    #[cfg(test)]
    #[test]
    fn invalid_launch_arguments_are_rejected_by_the_cli() {
        let args = Args {
            command: None,
            command_args: Some("not-json".into()),
            cwd: None,
        };
        assert!(matches!(args.into_terminal(), Err(Error::Arguments { .. })));
    }
}

#[cfg(not(target_arch = "wasm32"))]
fn main() -> Result<(), native::Error> {
    native::run()
}

#[cfg(target_arch = "wasm32")]
fn main() {}
