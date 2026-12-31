//! Batch-oriented native ABI. See `include/plico.h` for the C contract.

mod abi;
mod error;
#[cfg(any(target_os = "linux", target_os = "macos", target_os = "windows"))]
mod gpu;
mod layout;
#[cfg(any(target_os = "linux", target_os = "macos", target_os = "windows"))]
mod window;

/// Highest supported C interface version, independent of the Cargo version.
#[unsafe(no_mangle)]
pub extern "C" fn plico_abi_version() -> u32 {
    1
}
