//! The caller owns input and output buffers. Only integer IDs survive a call.
use crate::error::{Error, Result, argument};
use std::{
    cell::RefCell,
    collections::HashMap,
    ptr::NonNull,
    rc::Rc,
    sync::atomic::{AtomicU64, Ordering},
};

pub fn next_id() -> Result<u64> {
    static NEXT: AtomicU64 = AtomicU64::new(1);
    NEXT.try_update(Ordering::Relaxed, Ordering::Relaxed, |id| id.checked_add(1))
        .map_err(|_| argument("handle space exhausted"))
}

// Look up once per batch. A callback may use a different context on this thread.
// A live borrow or an active window prevents destruction of the underlying object.
pub struct Handles<T>(RefCell<HashMap<u64, Rc<RefCell<T>>>>);

impl<T> Default for Handles<T> {
    fn default() -> Self {
        Self(RefCell::default())
    }
}

impl<T> Handles<T> {
    pub fn insert(&self, value: T) -> Result<u64> {
        let id = next_id()?;
        self.0.borrow_mut().insert(id, Rc::new(RefCell::new(value)));
        Ok(id)
    }

    pub fn get(&self, id: u64) -> Result<Rc<RefCell<T>>> {
        self.0.borrow().get(&id).cloned().ok_or(Error::Closed)
    }

    pub fn remove(&self, id: u64) -> Result<()> {
        let mut map = self.0.borrow_mut();
        if Rc::strong_count(map.get(&id).ok_or(Error::Closed)?) != 1 {
            return Err(Error::Busy);
        }
        let old = map.remove(&id);
        drop(map);
        drop(old);
        Ok(())
    }
}

#[repr(C)]
#[derive(Clone, Copy, Default, Debug, PartialEq)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
}

impl Rect {
    pub fn valid(self) -> bool {
        self.x.is_finite()
            && self.y.is_finite()
            && self.width >= 0.
            && self.height >= 0.
            && (self.x + self.width).is_finite()
            && (self.y + self.height).is_finite()
    }
}

#[repr(C)]
#[derive(Clone, Copy, Default, Debug)]
pub struct Size {
    pub width: f32,
    pub height: f32,
}

#[cfg(any(target_os = "linux", target_os = "macos", target_os = "windows"))]
pub use strings::{Bytes, utf8};

#[cfg(any(target_os = "linux", target_os = "macos", target_os = "windows"))]
mod strings {
    use super::{Result, argument, input};

    #[repr(C)]
    #[derive(Clone, Copy, Default, Debug)]
    pub struct Bytes {
        pub data: *const u8,
        pub len: usize,
    }

    impl Bytes {
        pub fn borrowed(text: &str) -> Self {
            Self {
                data: text.as_ptr(),
                len: text.len(),
            }
        }

        /// Caller guarantees readable UTF-8 storage until the borrowed result is dropped.
        pub unsafe fn utf8(&self) -> Result<&str> {
            unsafe { utf8(self.data, self.len) }
        }
    }

    /// Same lifetime and allocation contract as input.
    pub unsafe fn utf8<'a>(ptr: *const u8, len: usize) -> Result<&'a str> {
        let bytes = unsafe { input(ptr, len)? };
        std::str::from_utf8(bytes).map_err(|_| argument("invalid UTF-8"))
    }
}

pub fn output<T>(ptr: *mut T) -> Result<NonNull<T>> {
    NonNull::new(ptr)
        .filter(|p| p.is_aligned())
        .ok_or(argument("missing or misaligned output pointer"))
}

/// The caller guarantees a live, initialized, immutable allocation of `len` elements.
pub unsafe fn input<'a, T>(ptr: *const T, len: usize) -> Result<&'a [T]> {
    if len == 0 {
        return Ok(&[]);
    }
    if ptr.is_null() || !ptr.is_aligned() || len > isize::MAX as usize / size_of::<T>() {
        return Err(argument("invalid input buffer"));
    }
    Ok(unsafe { std::slice::from_raw_parts(ptr, len) })
}
