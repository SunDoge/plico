//! Print the same UI prelude used during compilation for `tyle bindgen sdk`.
#[derive(tyle::Tyle)]
struct Model {
    enabled: bool,
}

fn main() -> Result<(), plico_tyle::ScriptError> {
    print!("{}", plico_tyle::builtin_sdk::<Model>()?);
    Ok(())
}
