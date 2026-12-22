mod demo;
use plico_tyle::desktop;
fn main() -> Result<(), Box<dyn std::error::Error>> {
    desktop::run_tree(
        demo::view()?,
        desktop::WindowOptions::new()
            .title("Radix · Plico + Tyle")
            .initial_inner_size(620, 670),
    )?;
    Ok(())
}
