//! Lifecycle of a system video shown as a retained Plico image.
use super::{BrowserVideoPlayer, VideoElement};
use plico::{Bitmap, Image, RebuildHandle, UiContext, widgets::bitmap};
use std::{
    cell::RefCell,
    rc::{Rc, Weak},
    sync::OnceLock,
};

#[derive(Default)]
pub(super) struct Binding {
    current: RefCell<Option<(Rc<()>, RebuildHandle)>>,
}

impl Binding {
    pub fn notify(&self) {
        if let Some((_, wake)) = self.current.borrow().as_ref() {
            wake.request();
        }
    }
}

struct Mount {
    binding: Weak<Binding>,
    tag: Rc<()>,
    element: VideoElement,
}

impl Drop for Mount {
    fn drop(&mut self) {
        if let Some(binding) = self.binding.upgrade() {
            let mut current = binding.current.borrow_mut();
            if current
                .as_ref()
                .is_some_and(|(tag, _)| Rc::ptr_eq(tag, &self.tag))
            {
                current.take();
                drop(current);
                self.element.presentation(false, false);
            }
        }
    }
}

/// Mount an HTML-decoded video in the retained scene. The control wakes its
/// owning component for new pictures and releases its binding on unmount.
#[track_caller]
pub fn browser_video<'u, 'e>(
    cx: &'u mut UiContext<'e>,
    player: &BrowserVideoPlayer,
) -> Image<'u, 'e> {
    let wake = cx.rebuild_handle();
    let slot = cx.state(|| RefCell::new(None::<Mount>));
    let slot = slot.read();
    let mut mount = slot.borrow_mut();
    let owner = Rc::downgrade(&player.binding);
    if mount
        .as_ref()
        .is_none_or(|mounted| !mounted.binding.ptr_eq(&owner))
    {
        let tag = Rc::new(());
        *mount = Some(Mount {
            binding: owner,
            tag: tag.clone(),
            element: player.element.clone(),
        });
        player.binding.current.replace(Some((tag, wake)));
    }
    player.set_presentation(
        !cx.window_occluded(),
        cx.display_preferences().reduce_motion,
    );
    if player.autoplay.replace(false) {
        player.play();
    }
    match player.take_frame() {
        Ok(Some(frame)) => {
            player.picture.replace(Some(frame));
        }
        Ok(None) => {}
        Err(error) => {
            player.frame_error.replace(Some(error.to_string()));
        }
    }
    let picture = player.picture.borrow();
    static POSTER: OnceLock<Bitmap> = OnceLock::new();
    bitmap(
        cx,
        picture.as_ref().unwrap_or_else(|| {
            POSTER
                .get_or_init(|| Bitmap::from_rgba(1, 1, vec![0, 0, 0, 255]).expect("valid poster"))
        }),
    )
}
