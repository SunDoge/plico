mod card;
mod panel;
mod windows;

use super::{Cancellation, Error, Permission, Status, check, open_settings};
use crate::GuideOptions;
use objc2::{MainThreadMarker, rc::autoreleasepool};
use objc2_foundation::NSBundle;
use panel::Panel;
use std::cell::RefCell;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};

static GENERATION: AtomicU64 = AtomicU64::new(0);
thread_local! { static PANEL: RefCell<Option<(u64,Panel)>> = const { RefCell::new(None) }; }

fn main_thread<R: Send>(run: impl FnOnce(MainThreadMarker) -> R + Send) -> R {
    if let Some(mtm) = MainThreadMarker::new() {
        return autoreleasepool(|_| run(mtm));
    }
    let mut result = None;
    dispatch2::DispatchQueue::main().exec_sync(|| {
        result = Some(autoreleasepool(|_| {
            run(MainThreadMarker::new().expect("main queue"))
        }));
    });
    result.unwrap()
}

struct Active(u64);
impl Drop for Active {
    fn drop(&mut self) {
        let id = self.0;
        main_thread(move |_| {
            PANEL.with_borrow_mut(|slot| {
                if slot.as_ref().is_some_and(|(owner, _)| *owner == id) {
                    slot.take();
                }
            })
        });
    }
}

pub(crate) fn run(
    p: Permission,
    cancel: &Cancellation,
    options: &GuideOptions,
) -> Result<Status, Error> {
    let active = Active(GENERATION.fetch_add(1, Ordering::AcqRel) + 1);
    let id = active.0;
    main_thread(|_| {
        PANEL.with_borrow_mut(|slot| {
            if GENERATION.load(Ordering::Acquire) == id {
                slot.take();
            }
        })
    });
    open_settings(p)?;
    let path = options.app.clone().unwrap_or_else(|| {
        let bundle = std::path::PathBuf::from(NSBundle::mainBundle().bundlePath().to_string());
        if bundle.extension().is_some_and(|ext| ext == "app") {
            bundle
        } else {
            std::env::current_exe().unwrap_or(bundle)
        }
    });
    let name = options.name.clone().unwrap_or_else(|| {
        path.file_stem()
            .unwrap_or_default()
            .to_string_lossy()
            .into_owned()
    });
    let locale = options.locale.clone().unwrap_or_else(|| {
        objc2_foundation::NSLocale::preferredLanguages()
            .firstObject()
            .map(|s| s.to_string())
            .unwrap_or_default()
    });
    let draggable = !matches!(
        p,
        Permission::Camera | Permission::Microphone | Permission::Calendars | Permission::Reminders
    );
    let start = Instant::now();
    let mut seen = false;
    let mut misses = 0;
    let mut due = start;
    let mut observed = Status::Unknown;
    loop {
        if GENERATION.load(Ordering::Acquire) != id {
            return check(p);
        }
        if Instant::now() >= due {
            let status = check(p)?;
            observed = status;
            if status == Status::Granted {
                return Ok(status);
            }
            due = Instant::now() + Duration::from_millis(250);
        }
        let (running, closed) = main_thread(|mtm| {
            let process = windows::process();
            let closed = PANEL.with_borrow_mut(|slot| {
                if GENERATION.load(Ordering::Acquire) != id {
                    return true;
                }
                if let Some((_, panel)) = slot.as_ref()
                    && panel.closed()
                {
                    return true;
                }
                if draggable {
                    if let Some((pid, front)) = process
                        && (front || slot.as_ref().is_some_and(|(_, p)| p.dragging()))
                        && let Some((window, screen)) = windows::frame(pid, mtm)
                    {
                        let (_, panel) = slot.get_or_insert_with(|| {
                            (
                                id,
                                Panel::new(
                                    &path.to_string_lossy(),
                                    &name,
                                    p.title_in(&locale),
                                    &locale,
                                    mtm,
                                ),
                            )
                        });
                        panel.place(window, screen);
                    } else if let Some((_, panel)) = slot {
                        panel.hide();
                    }
                }
                false
            });
            (process.is_some(), closed)
        });
        if running {
            seen = true;
            misses = 0;
        } else {
            misses += 1;
        }
        if closed || (seen && misses >= 12) || (!seen && start.elapsed() > Duration::from_secs(10))
        {
            return check(p);
        }
        cancel.pause(Duration::from_millis(1000 / 30), observed)?;
    }
}
