use plico_tree::prelude::*;
use plico_tyle::{FrameScript, desktop};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let view = FrameScript::compile(include_str!("animation.tyl"))?;
    desktop::run_source(
        TreeSource::new(view),
        desktop::WindowOptions::new()
            .title("Tyle animation")
            .initial_inner_size(360, 180),
    )?;
    Ok(())
}
