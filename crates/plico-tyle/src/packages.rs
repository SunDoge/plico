//! Compile locked Tyle packages with the same UI types as single-file scripts.
use std::{collections::HashSet, path::Path};

use tyle::{Loader, Module, Project, Sources, Tyle};
use tyle_build::package::Packages;

use crate::{
    NativeComponents, ScriptError, UiAlign, UiBuilder, UiColor, UiJustify, UiKind, UiProperty,
};

struct UiPackages<'a, 'p> {
    packages: Packages,
    entry: String,
    sdk: &'a str,
    sources: std::collections::HashMap<String, Sources>,
    capture: bool,
    prelude: Option<&'p Sources>,
}

const UI: &str = "plico";

impl Loader for UiPackages<'_, '_> {
    fn resolve(&mut self, from: &str, specifier: &str) -> Result<String, String> {
        if specifier == UI {
            return Ok(UI.into());
        }
        self.packages.resolve(from, specifier)
    }

    fn load(&mut self, id: &str) -> Result<Sources, String> {
        if id == UI {
            return Ok(self
                .prelude
                .cloned()
                .unwrap_or_else(|| vec![("plico.tyl".into(), Vec::new())]));
        }
        let mut files = if self.capture {
            let files = self.packages.load(id)?;
            self.sources.insert(id.into(), files.clone());
            files
        } else {
            match self.sources.remove(id) {
                Some(files) => files,
                // Discovery may have stopped at a missing file. Let the full
                // compiler report the original loader diagnostic and location.
                None => self.packages.load(id)?,
            }
        };
        if self.prelude.is_some() && id == self.entry {
            files.push(("scopes.tyl".into(), include_bytes!("scopes.tyl").to_vec()));
            files.push(("host.sdk.tyl".into(), self.sdk.as_bytes().to_vec()));
        }
        Ok(files)
    }
}

impl UiPackages<'_, '_> {
    fn methods(&self) -> HashSet<&'static str> {
        let used = crate::content::identifiers(
            self.sources
                .values()
                .flatten()
                .filter_map(|(_, bytes)| std::str::from_utf8(bytes).ok()),
        );
        UiProperty::METHOD_NAMES
            .iter()
            .copied()
            .filter(|name| used(name))
            .collect()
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
        PackageCompiler::new::<S>(self, Project::default()).compile(root, path)
    }
}

/// A session belongs to one model and one fixed set of native registrations.
/// Reopen manifests and resolve imports on every edit, including after errors.
pub(crate) struct PackageCompiler {
    project: Project,
    sdk: String,
    prelude: Sources,
    fixed_files: usize,
    methods: Option<HashSet<&'static str>>,
}

impl PackageCompiler {
    pub(crate) fn new<S: Tyle>(components: &NativeComponents, project: Project) -> Self {
        let mut api = String::new();
        let mut sdk = S::public_declaration();
        components.package_sdk(&mut api, &mut sdk);
        let types = [
            crate::content::value_types(true),
            crate::host::UiCommand::public_declaration(),
            UiColor::public_declaration(),
            UiAlign::public_declaration(),
            UiJustify::public_declaration(),
            UiKind::public_declaration(),
            UiBuilder::public_declaration(),
        ]
        .join("\n");
        let prelude = vec![
            ("types.tyl".into(), types.into_bytes()),
            (
                "properties.tyl".into(),
                UiProperty::public_declaration().into_bytes(),
            ),
            ("native.tyl".into(), api.into_bytes()),
        ];
        Self {
            project,
            sdk,
            fixed_files: prelude.len(),
            prelude,
            methods: None,
        }
    }

    #[cfg(feature = "watch")]
    pub(crate) fn syntax_cache_hits(&self) -> usize {
        self.project.syntax_cache_hits()
    }

    pub(crate) fn compile(
        &mut self,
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
        let mut loader = UiPackages {
            packages,
            entry: entry.clone(),
            sdk: &self.sdk,
            sources: Default::default(),
            capture: true,
            prelude: None,
        };
        // Try the previous SDK against the current graph. Only accept it if
        // the new sources would select exactly the same overloads.
        if let Some(previous) = &self.methods {
            loader.prelude = Some(&self.prelude);
            if let Ok(module) = self
                .project
                .compile_with_prelude(&entry, &mut loader, false, UI)
                && &loader.methods() == previous
            {
                return Ok(module);
            }
            loader.prelude = None;
            loader.sources.clear();
        }

        // Tyle limits functions before IR pruning. Discover the import graph with
        // Tyle's own loader, then typecheck the same source snapshot with only
        // the referenced setter names (overloads still resolve in Tyle).
        // Qualification can fail without the prelude. Only the actual compile
        // below is authoritative for name resolution and diagnostics.
        let _ = tyle_compiler::PackagePlan::load(
            &mut self.project,
            &bumpalo::Bump::new(),
            &entry,
            &mut loader,
        );
        let methods = loader.methods();
        let mut loader = UiPackages {
            prelude: None,
            capture: false,
            ..loader
        };
        if self.methods.as_ref() != Some(&methods) {
            // Small, independently cacheable virtual files. A new setter changes
            // only the builders that implement it. Keep the types and grants.
            self.prelude.truncate(self.fixed_files);
            crate::content::emit_builders(
                |name| methods.contains(name),
                |name, part| {
                    self.prelude
                        .push((format!("{name}.tyl"), part.into_bytes()));
                },
            );
            self.methods = Some(methods);
        }
        loader.prelude = Some(&self.prelude);
        self.project
            .compile_with_prelude(&entry, &mut loader, false, UI)
            .map_err(|source| {
                if let Some((file, bytes, span)) = self.project.locate(source.span) {
                    let line = 1 + bytes[..span.start].iter().filter(|&&b| b == b'\n').count();
                    return ScriptError::invalid(&format!("{file}:{line}: {source}"));
                }
                ScriptError::Compile { source }
            })
    }
}
