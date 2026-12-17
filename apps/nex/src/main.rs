#[cfg(not(target_arch = "wasm32"))]
mod icons;
#[cfg(not(target_arch = "wasm32"))]
mod native;
#[cfg(not(target_arch = "wasm32"))]
fn main() -> Result<(), native::Error> {
    native::run()
}
#[cfg(target_arch = "wasm32")]
fn main() {}
