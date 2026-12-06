use std::{env, fmt::Write as _, fs, path::PathBuf};

fn main() {
    let root = PathBuf::from(env::var_os("CARGO_MANIFEST_DIR").unwrap());
    let directory = root.join("src/component_preview");
    let legacy = root.join("src/component_preview_legacy");
    println!("cargo:rerun-if-changed={}", directory.display());
    println!("cargo:rerun-if-changed={}", legacy.display());

    let mut sources: Vec<_> = fs::read_dir(&directory)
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
    let mut labels = Vec::new();
    for path in sources {
        let stem = path
            .file_stem()
            .and_then(|stem| stem.to_str())
            .expect("Gallery preview filenames must be UTF-8");
        let (component, variant) = stem
            .split_once("__")
            .map_or((stem, None), |(component, variant)| {
                (component, Some(variant))
            });
        assert!(
            valid_name(component) && variant.is_none_or(valid_name),
            "Gallery preview must use component.rs or component__variant.rs: {stem}"
        );
        let mut slug = component.replace('_', "-");
        let module = if let Some(variant) = variant {
            assert!(
                directory.join(format!("{component}.rs")).is_file(),
                "Gallery variant {stem} has no default preview"
            );
            write!(slug, "--{}", variant.replace('_', "-")).unwrap();
            format!("variant_{}_{component}_{variant}", component.len())
        } else {
            format!("preview_{component}")
        };
        let mut label = slug.replace("--", " / ").replace('-', " ");
        label[..1].make_ascii_uppercase();
        labels.push(label);
        let old_file = legacy.join(path.file_name().unwrap());
        let retained = if old_file.is_file() {
            // The in-window Gallery still uses the old shell during migration.
            let retained_module = format!("tree_{module}");
            writeln!(modules, "#[path = {path:?}] mod {retained_module};").unwrap();
            writeln!(modules, "#[path = {old_file:?}] mod {module};").unwrap();
            format!("Some({retained_module}::preview)")
        } else {
            writeln!(modules, "#[path = {path:?}] mod {module};").unwrap();
            "None".to_owned()
        };
        writeln!(entries, "    ({slug:?}, {module}::preview, {retained}),").unwrap();
    }

    let output = PathBuf::from(env::var_os("OUT_DIR").unwrap()).join("component_previews.rs");
    fs::write(
        output,
        format!("{modules}\nconst PREVIEWS: &[(&str, PreviewFn, Option<TreePreviewFn>)] = &[\n{entries}];\nconst LABELS: &[&str] = &{labels:?};\n"),
    )
    .expect("write Gallery preview registry");
}

fn valid_name(name: &str) -> bool {
    name.split('_').all(|word| {
        word.starts_with(|c: char| c.is_ascii_lowercase())
            && word
                .bytes()
                .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit())
    })
}
