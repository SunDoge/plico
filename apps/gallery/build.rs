use std::{env, fmt::Write as _, fs, path::PathBuf};

fn main() {
    let root = PathBuf::from(env::var_os("CARGO_MANIFEST_DIR").unwrap());
    let directory = root.join("src/component_preview");
    println!("cargo:rerun-if-changed={}", directory.display());

    let mut sources: Vec<_> = fs::read_dir(directory)
        .expect("read Gallery preview directory")
        .map(|entry| entry.expect("read Gallery preview entry"))
        .filter(|entry| {
            entry
                .file_type()
                .expect("read Gallery preview type")
                .is_file()
        })
        .map(|entry| entry.path())
        .filter(|path| path.extension().is_some_and(|ext| ext == "rs"))
        .collect();
    sources.sort();
    let mut modules = String::new();
    let mut entries = String::new();
    for path in sources {
        let stem = path
            .file_stem()
            .and_then(|stem| stem.to_str())
            .expect("Gallery preview filenames must be UTF-8");
        assert!(
            !stem.is_empty()
                && stem.split('_').all(|word| {
                    word.starts_with(|c: char| c.is_ascii_lowercase())
                        && word
                            .bytes()
                            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit())
                }),
            "Gallery preview filename must use snake_case: {stem}"
        );
        let slug = stem.replace('_', "-");
        writeln!(modules, "#[path = {path:?}] mod preview_{stem};").unwrap();
        writeln!(entries, "    ({slug:?}, preview_{stem}::preview),").unwrap();
    }

    let output = PathBuf::from(env::var_os("OUT_DIR").unwrap()).join("component_previews.rs");
    fs::write(
        output,
        format!("{modules}\nconst PREVIEWS: &[(&str, PreviewFn)] = &[\n{entries}];\n"),
    )
    .expect("write Gallery preview registry");
}
