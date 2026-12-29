# Nex for Plico

A native terminal workspace inspired by [Nex at ed71107](https://github.com/huacnlee/nex/tree/ed711073f2519c978b4262e4f90973fad1ec697e).
The interface uses Plico Tree, with Rio terminals supplied by `plico-terminal`.
This independent implementation targets the grouped sidebar, pane layout and
terminal workflow. It does not implement Ghostty integration, agent detection
or the upstream theme editor.

Run from the Plico workspace root.

```sh
cargo run --locked -p nex
cargo run --locked -p nex -- --light
cargo run --locked -p nex -- --workspace work
```

The default mode starts a real shell per pane. Switching tabs and zooming keep
those shells running. Closing the window ends the default workspace.

On Unix with `tmux` installed, `--workspace work` uses a separate tmux server
named `plico-nex-work`. Close the window normally to save the tab layout and
preferences under the PlicoNex local data directory. Reopen with the same
name to reconnect. Closing a pane explicitly ends its tmux session. Shell
processes do not survive reboots. Only one window can open a given name at a time.

## Window material

Glass is enabled by default. In Settings, **Window opacity** (65%) controls
the window tint. **Terminal opacity** (45%) adds a second tint over the window
inside each pane. Neither slider changes text opacity. Turn off **Glass
background** for opaque surfaces without resetting the sliders.

On normal exit, Nex saves these settings in the PlicoNex config directory
as `glass.json`. Named workspaces save their own settings with the layout.
Demo and capture modes leave saved settings untouched.

The system reduce-transparency preference takes
precedence. Desktop blur depends on the compositor (KWin on Wayland, AppKit
on macOS or DWM on Windows). Without blur support the tint may still be
transparent. PNG captures use Classic because there is no desktop behind them.

## Controls

Drag dividers to resize panes. Hide the sidebar to switch to a horizontal tab bar.
Use Ctrl+Shift on Linux or Command+Shift on macOS with the following keys.

| Key | Action |
| --- | --- |
| T / N | New tab / new session |
| D / E | Split right / down |
| Z / W | Toggle pane zoom / close pane |
| P / K | Command palette / switch tab |
| B | Toggle sidebar |
| F | Find in the active terminal |

Find searches literal text regardless of case, starting at the newest match.
Enter moves toward older output, Shift+Enter toward newer output, and Escape
returns focus to the shell. The find bar leaves the PTY dimensions unchanged.

F11 switches theme. In the command palette, type to filter, use the arrow
keys to select and Enter to run.

## Preview and tests

The demo has three panes with synthetic terminal output. It starts no shell.
Capture mode renders the same fixture and exits.

```sh
cargo run --locked -p nex -- --demo
cargo run --locked -p nex -- --capture /tmp/nex.png
cargo run --locked -p nex -- --light --capture /tmp/nex-light.png
mise run test:rust -- -p nex -p plico-terminal -p terminal -p plico-tree --lib --bins
```

The Linux restore test requires Xvfb, xdotool, tmux and an available GPU or
software Vulkan driver. It uses an isolated tmux socket directory.

```sh
cargo build --locked -p nex
xvfb-run -a -s '-screen 0 1440x950x24' bash apps/nex/tests/restore.sh
```
