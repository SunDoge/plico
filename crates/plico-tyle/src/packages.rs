//! Compile locked Tyle packages with the same UI types as single-file scripts.
use std::path::Path;

use tyle::{Loader, Module, Project, Sources, Tyle};
use tyle_build::package::Packages;

use crate::{
    NativeComponents, ScriptError, UiAlign, UiBuilder, UiColor, UiJustify, UiKind, UiProperty,
};

struct UiPackages {
    packages: Packages,
    entry: String,
    sdk: String,
    api: String,
}

const UI: &str = "plico";

impl Loader for UiPackages {
    fn resolve(&mut self, from: &str, specifier: &str) -> Result<String, String> {
        if specifier == UI {
            return Ok(UI.into());
        }
        self.packages.resolve(from, specifier)
    }

    fn load(&mut self, id: &str) -> Result<Sources, String> {
        if id == UI {
            let api = [
                UiColor::public_declaration(),
                UiAlign::public_declaration(),
                UiJustify::public_declaration(),
                UiKind::public_declaration(),
                UiProperty::public_declaration(),
                UiBuilder::public_declaration(),
                include_str!("ui.tyl").into(),
                self.api.clone(),
            ]
            .join("\n");
            return Ok(vec![("plico.tyl".into(), api.into_bytes())]);
        }
        let mut files = self.packages.load(id)?;
        if id == self.entry {
            files.push(("scopes.tyl".into(), include_bytes!("scopes.tyl").to_vec()));
            files.push(("host.sdk.tyl".into(), self.sdk.as_bytes().to_vec()));
        }
        Ok(files)
    }
}

impl NativeComponents {
    /// Compile a directory relative to the module root. Only reads local files
    /// and verified snapshots populated by an explicit `tyle fetch`.
    pub fn compile_package<S: Tyle>(&self, root: &Path, path: &str) -> Result<Module, ScriptError> {
        self.compile_verified::<S>(root, path)
            .map(Module::from_verified)
    }

    pub(crate) fn compile_verified<S: Tyle>(
        &self,
        root: &Path,
        path: &str,
    ) -> Result<tyle::vm::VerifiedModule, ScriptError> {
        let mut packages = Packages::open(root).map_err(|e| ScriptError::invalid(&e))?;
        let mut entry = packages.entry.clone();
        if !path.is_empty() {
            entry = packages
                .resolve(&entry, &format!("local/{path}"))
                .map_err(|e| ScriptError::invalid(&e))?;
        }
        let mut api = String::new();
        let mut sdk = S::public_declaration();
        self.package_sdk(&mut api, &mut sdk);
        let mut loader = UiPackages {
            packages,
            entry: entry.clone(),
            sdk,
            api,
        };
        let mut project = Project::default();
        project
            .compile_with_prelude(&entry, &mut loader, false, UI)
            .map_err(|source| {
                if let Some((file, bytes, span)) = project.locate(source.span) {
                    let line = 1 + bytes[..span.start].iter().filter(|&&b| b == b'\n').count();
                    return ScriptError::invalid(&format!("{file}:{line}: {source}"));
                }
                ScriptError::Compile { source }
            })
    }
}
