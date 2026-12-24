//! Exercise durable values through the same FrameSource hooks as the desktop host.
#![cfg(all(not(target_arch = "wasm32"), feature = "wgpu"))]

use plico_renderer::{FrameSource, TextContext};
use plico_tree::{Size, Tree, TreeTester, prelude::*};

#[test]
fn rejected_restore_keeps_live_values() {
    let mut first = Tree::new();
    first.declare(|ui| ui.persisted_state("remembered", || 0u64).set(41));
    let bytes = first.dump_persisted().unwrap();

    let mut second = Tree::new();
    second.load_persisted(&bytes).unwrap();
    second.declare(|ui| {
        let value = ui.persisted_state("remembered", || 0u64);
        assert_eq!(*value.read(), 41);
        value.set(9);
    });
    assert!(second.load_persisted(b"not msgpack").is_err());
    second.declare(|ui| {
        assert_eq!(*ui.persisted_state("remembered", || 0u64).read(), 9);
    });
}

struct Args {
    write: bool,
    reversed: bool,
    show: bool,
}

impl TreeView for Args {
    fn show(&mut self, ui: &mut Ui<'_>) {
        column().show(ui, |ui| {
            if self.show {
                let slots = if self.reversed {
                    ["second", "first"]
                } else {
                    ["first", "second"]
                };
                for name in slots {
                    // Equal value names in separate keyed components cannot alias.
                    ui.keyed(name, |ui| {
                        ui.memo((), |ui| {
                            let value = ui.persisted_state("same name", || 0u64);
                            if self.write {
                                value.set(if name == "first" { 1234 } else { 5678 });
                            }
                            text_fmt(format_args!("{name} {}", *value.read())).show(ui);
                        });
                    });
                }
            }
        });
    }
}

#[test]
fn source_restores_a_checkpoint_into_a_fresh_or_already_mounted_tree() {
    let mut writer = TreeSource::new(Args {
        write: true,
        reversed: false,
        show: true,
    });
    writer
        .prepare_layout(&mut TextContext::new(), 400, 300)
        .unwrap();
    let bytes = writer
        .persisted_snapshot()
        .expect("writer has durable values");

    for mount_first in [false, true] {
        let mut reader = TreeTester::with_viewport(
            Args {
                write: false,
                reversed: mount_first,
                show: mount_first,
            },
            Size::new(400., 300.),
        );
        if mount_first {
            assert!(reader.has_text("first 0"));
            assert!(reader.has_text("second 0"));
        } else {
            assert!(reader.source.persisted_snapshot().is_none());
        }
        reader.source.restore_persisted(&bytes);
        reader.source.update(|view| {
            view.show = true;
            view.reversed = !view.reversed;
        });
        reader.frame();
        assert!(reader.has_text("first 1234"));
        assert!(reader.has_text("second 5678"));

        reader.source.update(|view| view.show = false);
        reader.frame();
        assert!(!reader.has_text("first 1234"));
        reader.source.update(|view| view.show = true);
        reader.frame();
        assert!(reader.has_text("first 1234"));
        assert!(reader.has_text("second 5678"));
    }
}

#[test]
fn a_failed_value_encoder_rejects_the_whole_checkpoint() {
    #[derive(serde::Deserialize)]
    struct Unserializable;

    impl serde::Serialize for Unserializable {
        fn serialize<S: serde::Serializer>(&self, _: S) -> Result<S::Ok, S::Error> {
            Err(serde::ser::Error::custom("simulated encoding failure"))
        }
    }

    let mut tree = Tree::new();
    tree.declare(|ui| {
        ui.persisted_state("valid", || 73u64);
        ui.persisted_state("invalid", || Unserializable);
    });
    assert!(matches!(
        tree.dump_persisted(),
        Err(plico_tree::StorageError::Encode { .. })
    ));
    tree.declare(|ui| {
        assert!(ui.remove_persisted_state("invalid"));
        assert_eq!(*ui.persisted_state("valid", || 0u64).read(), 73);
    });
    assert!(tree.dump_persisted().is_ok());
}

#[test]
fn scope_cleanup_and_type_reset_leave_other_values_intact() {
    let mut tree = Tree::new();
    tree.declare(|ui| {
        ui.keyed("first", |ui| ui.persisted_state("field", || 5u32));
        ui.keyed("second", |ui| ui.persisted_state("field", || 12u32));
    });
    let bytes = tree.dump_persisted().unwrap();
    tree.load_persisted(&bytes).unwrap();
    tree.declare(|ui| {
        ui.keyed("first", |ui| {
            assert_eq!(
                *ui.persisted_state("field", || String::from("reset")).read(),
                "reset"
            );
            ui.clear_persisted_scope();
        });
    });
    assert_eq!(tree.take_persisted_resets().len(), 1);
    tree.declare(|ui| {
        ui.keyed("first", |ui| {
            assert_eq!(*ui.persisted_state("field", || 7u32).read(), 7)
        });
        ui.keyed("second", |ui| {
            assert_eq!(*ui.persisted_state("field", || 7u32).read(), 12)
        });
    });
    tree.clear_persisted();
    tree.declare(|ui| {
        ui.keyed("second", |ui| {
            assert_eq!(*ui.persisted_state("field", || 7u32).read(), 7)
        });
    });
}

#[test]
fn extension_free_hosts_keep_named_values_in_memory_without_checkpoint_hooks() {
    let mut source = TreeSource::transient_with_clock(
        Args {
            write: false,
            reversed: false,
            show: false,
        },
        plico::VirtualClock::default(),
    );
    source
        .tree
        .declare(|ui| ui.persisted_state("value", || 0u64).set(42));
    source.tree.declare(|_| {});
    let source_ref: &mut dyn FrameSource = &mut source;
    assert!(source_ref.persisted_snapshot().is_none());
    source_ref.restore_persisted(&Tree::new().dump_persisted().unwrap());
    source.tree.declare(|ui| {
        assert_eq!(*ui.persisted_state("value", || 0u64).read(), 42);
    });
}
