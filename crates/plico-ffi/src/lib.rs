//! C ABI prototype for submitting view declarations to Plico.
use serde::de::DeserializeOwned;

#[cfg(feature = "desktop")]
mod desktop;
mod offscreen;
mod shaders;
mod view;

/// The caller must keep the input readable for the lifetime of the borrow.
unsafe fn input_bytes<'a>(data: *const u8, len: usize) -> Option<&'a [u8]> {
    if data.is_null() || !(1..=65536).contains(&len) {
        return None;
    }
    Some(unsafe { std::slice::from_raw_parts(data, len) })
}

/// The caller must provide a readable buffer or a null pointer.
unsafe fn decode<T: DeserializeOwned>(data: *const u8, len: usize) -> Option<T> {
    // Foreign memory is borrowed only for synchronous decoding.
    serde_json::from_slice(unsafe { input_bytes(data, len) }?).ok()
}

#[unsafe(no_mangle)]
pub extern "C" fn plico_abi_version() -> usize {
    3
}
