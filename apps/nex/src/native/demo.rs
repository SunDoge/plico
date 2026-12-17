//! Synthetic ANSI output for the screenshot and demo. Never sent to a PTY.
use super::*;

impl Workspace {
    pub(super) fn populate(&mut self) {
        for (group, name, status) in [
            ("plico", "agent", Some("Reading the code")),
            ("plico", "ios", None),
            ("plico", "package", Some("Ready")),
            ("plico", "git", None),
            ("atlas-api", "migration", Some("Bell")),
            ("infra", "deploy", Some("Ready")),
        ] {
            self.add_tab(self.tabs.last().is_none_or(|tab| tab.session != group));
            let tab = &mut self.tabs[self.current];
            tab.session = group.into();
            tab.name = Some(name.into());
            let pane = self.panes.get_mut(&tab.active).unwrap();
            pane.title = name.into();
            pane.status = status.map(String::from);
            if self.current != 0 {
                feed(
                    pane,
                    &format!("\n  @/work/{group}~ on ^main~\n  +❯~ {name}"),
                );
            }
        }
        self.current = 0;
        let left = self.tabs[0].active;
        let top = self.pane(None);
        let bottom = self.pane(None);
        self.tabs[0].layout = Layout::pair(
            Layout::Leaf(left),
            Layout::pair(Layout::Leaf(top), Layout::Leaf(bottom), true, 50.),
            false,
            56.,
        );
        feed(self.panes.get_mut(&left).unwrap(), AGENT);
        let info = self.panes.get_mut(&top).unwrap();
        info.title = "plico".into();
        feed(info, INFO);
        let log = self.panes.get_mut(&bottom).unwrap();
        log.title = "cargo run".into();
        feed(log, LOG);
    }
}
fn feed(pane: &Pane, script: &str) {
    let text = script
        .replace('+', "\x1b[32m")
        .replace('~', "\x1b[0m")
        .replace('@', "\x1b[34;1m")
        .replace('^', "\x1b[35;1m")
        .replace('#', "\x1b[90m")
        .replace('!', "\x1b[33m")
        .replace('\n', "\r\n");
    pane.terminal.borrow_mut().feed(text.as_bytes());
}
const AGENT: &str = "+●~ Write(src/settings.rs)
  #└ Wrote 38 lines~
\x20\x20
  #11~ +│~ pub struct Settings {
  #12~ +│~     pub theme: Theme,
  #13~ +│~     pub font_size: f32,
  #14~ +│~ }
\x20\x20
+●~ Bash(cargo check && cargo test)
  #└ ✓ 24 tests passed, 0 failed (6.8s)~

+✓~ Settings now opens in a separate window on
  macOS, Windows and Linux.

#❯~ Run it on iOS and Android too

+●~ Read(Cargo.toml)
  #└ Read 18 lines~

● Plico uses one UI tree across platforms.
  I’ll check the mobile entry points next.

+●~ Bash(cargo run -p gallery)
  #└ ✓ Gallery running on the simulator~

+●~ Update(src/settings.rs)
  #└ Added 3 lines~
\x20\x20
  #21~ +│~ row().gap(8.).show(ui, |ui| {
  #22~ +│~     text(\"Appearance\").show(ui);
  #23~ +│~ });

+✓~ The same view now runs on all three targets.

#❯~ Add a theme switch to the toolbar

+●~ Read(src/main.rs)
  #└ Read 96 lines~

+●~ Search(pattern: \"Theme::dark\")
  #└ Found 2 files~

!✳ Reading the code…~  #(0s · esc to interrupt)~ ";
const INFO: &str = "  +████▄  ██    ███  ▄███▄  ▄███▄
  ██  ██ ██     █   ██     ██  ██
  ████▀  ██     █   ██     ██  ██
  @██     ██     █   ██     ██  ██
  ██     ████  ███  ▀███▀  ▀███▀~

  Plico   +Native UI in Rust.~
  #Retained rendering, real terminals,
  and a single tree for every platform.~

  @github.com/SunDoge/plico~

  !Nex · Powered by Plico and Rio.~";
const LOG: &str = "
@/work/plico~ on ^main~
+❯~ cargo run -p nex
+✓~ Compiled plico-tree #(1.1s)~
+✓~ Compiled plico-terminal #(2.9s)~
+✓~ Finished dev profile #(3.7s)~
@▸~ Running target/debug/nex

#21:44:44~  @↻~ src/main.rs         #34 ms~
#21:44:48~  @↻~ src/view.rs         #50 ms~
#21:44:56~  @↻~ src/sidebar.rs      #43 ms~
#21:45:03~  @↻~ src/settings.rs     #19 ms~
#21:45:06~  @↻~ src/view.rs         #35 ms~
#21:45:11~  @↻~ src/terminal.rs     #41 ms~
#21:45:18~  @↻~ src/theme.rs        #16 ms~
#21:45:24~  ^log~ theme changed

+❯~ ";
