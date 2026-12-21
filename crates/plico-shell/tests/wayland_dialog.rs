//! Checks default dialog linkage and exercises dialogs against a private compositor and portal.
#![cfg(all(target_os = "linux", feature = "wgpu", feature = "dialogs"))]

use plico_renderer::{FrameSource, WakeCallback, WindowOptions};
use plico_shell::{
    EffectCompletion, EffectPayload, EffectQueue, EffectRequest, EffectResult, EventLoopOptions,
    ExtensionContext, ShellExtension, initial_window_resource_key,
};
use std::{
    path::PathBuf,
    time::{Duration, Instant},
};

#[cfg(not(any(feature = "linux-webview", feature = "x11-clipboard")))]
#[test]
fn default_wayland_dialog_binary_has_no_gtk_dependency() {
    // The ignored tests in this executable retain the actual shell and dialog code.
    // Inspect startup mappings before any test can open a GTK dialog.
    let maps = std::fs::read_to_string("/proc/self/maps").unwrap();
    for library in ["libgtk-3.so", "libgtk-4.so", "libgdk-3.so", "libgdk-4.so"] {
        assert!(
            !maps.contains(&format!("/{library}")),
            "default Wayland dialog binary loaded {library} at startup"
        );
    }
}

#[derive(PartialEq, Eq)]
enum Step {
    Confirm,
    Dismiss,
    ReleaseParent,
    Finished,
}

struct Probe {
    queue: EffectQueue,
    step: Step,
    portal_cancelled: bool,
    pending_messages: usize,
    fallback: bool,
}

impl Probe {
    fn finish_release(&mut self) {
        if self.portal_cancelled && self.pending_messages == 0 {
            self.step = Step::Finished;
            self.queue.push(EffectPayload::ApplicationExit);
        }
    }
}

impl FrameSource for Probe {
    fn base_color(&self) -> peniko::Color {
        peniko::Color::WHITE
    }

    fn take_effect(&mut self) -> Option<EffectRequest> {
        self.queue.pop()
    }

    fn complete_effect(&mut self, completion: EffectCompletion) {
        match completion.result {
            EffectResult::DialogPaths(paths) => {
                let payload = match completion.op {
                    plico_shell::effect::builtin::DIALOG_OPEN
                        if self.step == Step::ReleaseParent =>
                    {
                        assert_eq!(paths, None);
                        let disconnected =
                            PathBuf::from(std::env::var_os("XDG_RUNTIME_DIR").unwrap())
                                .join("portal-disconnected");
                        let deadline = Instant::now() + Duration::from_secs(3);
                        while !disconnected.is_file() && Instant::now() < deadline {
                            std::thread::sleep(Duration::from_millis(10));
                        }
                        assert!(
                            disconnected.is_file(),
                            "portal request survived window release"
                        );
                        self.portal_cancelled = true;
                        self.finish_release();
                        return;
                    }
                    plico_shell::effect::builtin::DIALOG_OPEN => {
                        assert_eq!(paths, Some(vec!["/tmp/plico dialog #1.txt".into()]));
                        EffectPayload::DialogSave(plico_shell::SaveDialogRequest {
                            title: Some("Plico save probe".into()),
                            default_name: Some("example.txt".into()),
                            ..Default::default()
                        })
                    }
                    plico_shell::effect::builtin::DIALOG_SAVE => {
                        assert_eq!(paths, Some(vec!["/tmp/example.txt".into()]));
                        EffectPayload::DialogPickDirectory(plico_shell::PickDirectoryRequest {
                            title: Some("Plico directory probe".into()),
                            ..Default::default()
                        })
                    }
                    plico_shell::effect::builtin::DIALOG_PICK_DIRECTORY => {
                        assert_eq!(paths, None);
                        EffectPayload::DialogMessage(plico_shell::MessageDialogRequest {
                            title: Some("Plico modal probe".into()),
                            message: "Confirm Wayland parent".into(),
                            level: plico_shell::MessageDialogLevel::Info,
                            buttons: plico_shell::MessageDialogButtons::YesNoCancel,
                        })
                    }
                    op => panic!("unexpected dialog operation {op:?}"),
                };
                self.queue.push(payload);
            }
            EffectResult::DialogMessage(answer) => match self.step {
                Step::Confirm => {
                    assert_eq!(answer, "yes");
                    self.step = Step::Dismiss;
                    self.queue.push(EffectPayload::DialogMessage(
                        plico_shell::MessageDialogRequest {
                            title: Some("Plico cancel probe".into()),
                            message: "Dismiss Wayland dialog".into(),
                            level: plico_shell::MessageDialogLevel::Warning,
                            buttons: plico_shell::MessageDialogButtons::OkCancel,
                        },
                    ));
                }
                Step::Dismiss => {
                    assert_eq!(answer, "cancel");
                    self.step = Step::ReleaseParent;
                    if self.fallback {
                        for title in ["Plico active probe", "Plico queued probe"] {
                            self.queue.push(EffectPayload::DialogMessage(
                                plico_shell::MessageDialogRequest {
                                    title: Some(title.into()),
                                    message: "Cancel when the parent hides".into(),
                                    level: plico_shell::MessageDialogLevel::Info,
                                    buttons: plico_shell::MessageDialogButtons::OkCancel,
                                },
                            ));
                        }
                        self.pending_messages = 2;
                    }
                    self.queue
                        .push(EffectPayload::DialogOpen(plico_shell::OpenDialogRequest {
                            title: Some("Plico pending probe".into()),
                            ..Default::default()
                        }));
                }
                Step::ReleaseParent if self.pending_messages != 0 => {
                    assert_eq!(answer, "cancel");
                    self.pending_messages -= 1;
                    self.finish_release();
                }
                _ => panic!("unexpected message dialog completion"),
            },
            EffectResult::Unit => {}
            other => panic!("unexpected dialog result {other:?}"),
        }
    }
}

struct ReleaseParent {
    pending: PathBuf,
    hidden: bool,
}

impl ShellExtension for ReleaseParent {
    fn initialize(&mut self, wake: WakeCallback) -> Result<(), String> {
        let pending = self.pending.clone();
        std::thread::spawn(move || {
            let deadline = Instant::now() + Duration::from_secs(60);
            while !pending.is_file() && Instant::now() < deadline {
                std::thread::sleep(Duration::from_millis(10));
            }
            wake();
        });
        Ok(())
    }

    fn poll(&mut self, cx: &mut ExtensionContext<'_>) {
        if !self.hidden && self.pending.is_file() {
            self.hidden = true;
            assert!(cx.hide_window(initial_window_resource_key(0)));
        }
    }
}

#[test]
#[ignore = "run with scripts/wayland-dialog-smoke.sh"]
fn dialogs_use_their_wayland_parent() {
    let mut queue = EffectQueue::default();
    queue.push(EffectPayload::DialogOpen(plico_shell::OpenDialogRequest {
        title: Some("Plico chooser probe".into()),
        multiple: true,
        ..Default::default()
    }));
    let runtime = PathBuf::from(std::env::var_os("XDG_RUNTIME_DIR").unwrap());
    let fallback = std::env::var("WAYLAND_DIALOG_EXPECT_GTK").as_deref() == Ok("none");
    let services = plico_shell::DesktopServices::new().dialogs();
    let outcome = services.run_windows(
        vec![(
            Box::new(Probe {
                queue,
                step: Step::Confirm,
                portal_cancelled: false,
                pending_messages: 0,
                fallback,
            }),
            WindowOptions::new().title("Plico parent probe"),
        )],
        EventLoopOptions {
            extensions: vec![Box::new(ReleaseParent {
                pending: runtime.join(if fallback {
                    "hide-parent"
                } else {
                    "portal-pending"
                }),
                hidden: false,
            })],
            ..Default::default()
        },
    );
    outcome.unwrap();
    if let Ok(expected) = std::env::var("WAYLAND_DIALOG_EXPECT_GTK") {
        let maps = std::fs::read_to_string("/proc/self/maps").unwrap();
        if expected == "none" {
            assert!(!maps.contains("/libgtk-3.so."));
            assert!(!maps.contains("/libgtk-4.so."));
            return;
        }
        let other = match expected.as_str() {
            "3" => "4",
            "4" => "3",
            _ => panic!("expected a GTK major version of 3 or 4"),
        };
        assert!(maps.contains(&format!("/libgtk-{expected}.so.")));
        assert!(!maps.contains(&format!("/libgtk-{other}.so.")));
    }
}

struct FileFallback {
    queue: EffectQueue,
    directory: String,
    completed: usize,
    builtin: bool,
}

impl FrameSource for FileFallback {
    fn base_color(&self) -> peniko::Color {
        peniko::Color::WHITE
    }

    fn take_effect(&mut self) -> Option<EffectRequest> {
        self.queue.pop()
    }

    fn complete_effect(&mut self, completion: EffectCompletion) {
        let EffectResult::DialogPaths(paths) = completion.result else {
            assert!(
                matches!(completion.result, EffectResult::Unit),
                "{:?}",
                completion.result
            );
            return;
        };
        self.completed += 1;
        let request = match self.completed {
            1 => {
                assert_eq!(
                    paths,
                    Some(vec![format!("{}/selected #1.txt", self.directory)])
                );
                EffectPayload::DialogSave(plico_shell::SaveDialogRequest {
                    title: Some("Plico fallback save".into()),
                    directory: Some(self.directory.clone()),
                    default_name: Some("saved.txt".into()),
                    ..Default::default()
                })
            }
            2 => {
                assert_eq!(paths, Some(vec![format!("{}/saved.txt", self.directory)]));
                EffectPayload::DialogPickDirectory(plico_shell::PickDirectoryRequest {
                    title: Some("Plico fallback directory".into()),
                    directory: Some(self.directory.clone()),
                })
            }
            3 => {
                if self.builtin {
                    assert_eq!(paths, Some(vec![self.directory.clone()]));
                } else {
                    assert_eq!(paths, None);
                }
                EffectPayload::DialogOpen(plico_shell::OpenDialogRequest {
                    title: Some("Plico fallback pending".into()),
                    directory: Some(self.directory.clone()),
                    ..Default::default()
                })
            }
            4 => {
                assert_eq!(paths, None);
                EffectPayload::ApplicationExit
            }
            _ => panic!("duplicate file chooser completion"),
        };
        self.queue.push(request);
    }
}

#[test]
#[ignore = "run with scripts/wayland-dialog-smoke.sh --without-file-portal"]
fn file_chooser_falls_back_without_portal() {
    let runtime = PathBuf::from(std::env::var_os("XDG_RUNTIME_DIR").unwrap());
    let directory = runtime.join("picker").to_string_lossy().into_owned();
    let builtin = std::env::var("WAYLAND_DIALOG_EXPECT_GTK").as_deref() == Ok("none");
    let mut queue = EffectQueue::default();
    queue.push(EffectPayload::DialogOpen(plico_shell::OpenDialogRequest {
        title: Some("Plico fallback open".into()),
        directory: Some(directory.clone()),
        filters: vec![plico_shell::DialogFilter {
            name: "Text".into(),
            extensions: vec!["txt".into()],
        }],
        multiple: true,
    }));
    let services = plico_shell::DesktopServices::new().dialogs();
    let outcome = services.run_windows(
        vec![(
            Box::new(FileFallback {
                queue,
                directory,
                completed: 0,
                builtin,
            }),
            WindowOptions::new().title("Plico file parent"),
        )],
        EventLoopOptions {
            extensions: vec![Box::new(ReleaseParent {
                pending: runtime.join("hide-parent"),
                hidden: false,
            })],
            ..Default::default()
        },
    );
    outcome.unwrap();
    if builtin {
        let maps = std::fs::read_to_string("/proc/self/maps").unwrap();
        assert!(!maps.contains("/libgtk-3.so."));
        assert!(!maps.contains("/libgtk-4.so."));
    }
}
