use plico_tyle::{FrameScript, desktop};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let view = FrameScript::compile(include_str!("animation.tyl"))?;
    desktop::run_tree(
        view,
        desktop::WindowOptions::titled("Tyle animation", 360, 180),
    )?;
    Ok(())
}
