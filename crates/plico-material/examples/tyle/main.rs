mod demo;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let page = demo::page(plico_material::MaterialTheme::default().light)?;
    plico_desktop::run_source(
        plico_tree::TreeSource::new(page),
        plico_desktop::WindowOptions::new()
            .title("Material 3 · Tyle")
            .initial_inner_size(400, 480),
    )?;
    Ok(())
}
