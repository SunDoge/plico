#![cfg(feature = "compiler")]

use plico::{Bitmap, ImageAsset};
use plico_tree::{TreeTester, prelude::*};
use plico_tyle::{NativeComponents, ScriptPanel, tyle_widget};
use plico_video::{FramePlayer, VideoFrame, video};
use std::{cell::RefCell, rc::Rc, time::Duration};

#[derive(tyle::Tyle)]
struct Model {
    visible: bool,
}

#[derive(tyle::Tyle)]
enum Cover {
    Shore,
    Ridge,
}

// The VM sees only a typed resource selector and display labels.
const VIEW: &str = r#"
fn mediaCard(cover: Cover) -> void {
    row().gap(8.0).show() {
        image(cover, "Cover").show();
        video("Preview").show();
    }
}
pub fn view(state: Model) -> void {
    if state.visible { mediaCard(.Shore); }
}
"#;

struct Media(ScriptPanel<Model>);

impl TreeView for Media {
    #[component]
    fn show(&mut self, ui: &mut Ui) {
        self.0.component().show(ui);
    }
}

#[tyle_widget(name = "image")]
fn cover_image(ui: &mut Ui, asset: &Cover, label: &str) {
    static SHORE: ImageAsset =
        ImageAsset::new(include_bytes!("../../../apps/framebank/assets/shore.jpg"));
    static RIDGE: ImageAsset =
        ImageAsset::new(include_bytes!("../../../apps/framebank/assets/ridge.jpg"));
    let asset = match asset {
        Cover::Shore => &SHORE,
        Cover::Ridge => &RIDGE,
    };
    image(asset).size(64., 64.).aria_label(label).show(ui);
}

#[tyle_widget(name = "video")]
fn preview_video(ui: &mut Ui, #[host] player: &Rc<RefCell<FramePlayer<Bitmap>>>, label: &str) {
    let mut player = player.borrow_mut();
    video(ui, &mut player).aria_label(label).show(ui);
}

#[test]
fn native_media_replays_without_sending_frames_to_the_vm() {
    let duration = Duration::from_millis(100);
    let frames = (0..3)
        .map(|v| VideoFrame {
            image: Bitmap::from_rgba(1, 1, vec![v, 0, 0, 255]).unwrap(),
            duration,
        })
        .collect();
    let player = Rc::new(RefCell::new(FramePlayer::from_frames(frames).unwrap()));
    let first = player.borrow().image().clone();
    let mut native = NativeComponents::default();
    cover_image::register(&mut native).unwrap();
    preview_video::register(&mut native, player.clone()).unwrap();
    let sdk = native.sdk::<Model>().unwrap();
    assert!(sdk.contains("fn video(label: str)"));
    assert!(!sdk.contains("FramePlayer"));
    assert!(
        native
            .compile_module::<Model>(&VIEW.replace(".Shore", ".Unknown"))
            .is_err()
    );
    let panel = native.panel(VIEW, Model { visible: true }).unwrap();
    let mut ui = TreeTester::new(Media(panel));
    assert!(ui.find("Cover").is_some());
    assert!(ui.find("Preview").is_some());
    assert_eq!(ui.source.tree.rebuild_at(), Some(duration));
    ui.advance(Duration::from_millis(125));
    assert_ne!(player.borrow().image(), &first);
    ui.source
        .update(|view| view.0.set_snapshot(Model { visible: false }).unwrap());
    ui.frame();
    assert!(ui.find("Preview").is_none());
    assert_eq!(ui.source.tree.rebuild_at(), None);
}
