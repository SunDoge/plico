mod demo;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let page = demo::page(plico_material::MaterialTheme::default().light)?;
    plico_desktop::run_tree(
        page,
        plico_desktop::WindowOptions::titled("Material 3 · Tyle", 400, 480),
    )?;
    Ok(())
}
