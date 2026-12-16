//! Resolve a workspace's rustup proxy once, before starting formatter workers.
use std::{
    env,
    path::{Path, PathBuf},
    process::Command,
};

pub(super) struct Rustfmt {
    root: PathBuf,
    direct: Option<PathBuf>,
}

impl Rustfmt {
    pub(super) fn resolve(root: &Path, count: usize) -> Self {
        Self {
            root: root.to_owned(),
            // Probing costs three subprocesses. Skip it for short file lists.
            direct: if count > 3 && env::var_os("RUSTFMT").is_none() {
                resolve_proxy(root)
            } else {
                None
            },
        }
    }

    pub(super) fn direct_for(&self, file: &Path) -> Option<&Path> {
        let path = self.direct.as_deref()?;
        let relative = file.strip_prefix(&self.root).ok()?;
        for dir in relative
            .parent()?
            .ancestors()
            .filter(|d| !d.as_os_str().is_empty())
        {
            let dir = self.root.join(dir);
            if [
                "rust-toolchain",
                "rust-toolchain.toml",
                "mise.toml",
                ".mise.toml",
                ".tool-versions",
            ]
            .iter()
            .any(|name| dir.join(name).exists())
            {
                return None;
            }
        }
        Some(path)
    }
}

fn resolve_proxy(root: &Path) -> Option<PathBuf> {
    let name = format!("rustfmt{}", env::consts::EXE_SUFFIX);
    let proxy = env::split_paths(&env::var_os("PATH")?)
        .map(|dir| root.join(dir).join(&name))
        .find(|file| file.is_file())?;
    let target = proxy.canonicalize().ok()?;
    if !matches!(target.file_stem()?.to_str()?, "rustup" | "mise") {
        return None;
    }
    let output = Command::new("rustup")
        .args(["which", "rustfmt"])
        .current_dir(root)
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }
    let direct = PathBuf::from(std::str::from_utf8(&output.stdout).ok()?.trim());
    if !direct.is_absolute() || !direct.is_file() {
        return None;
    }
    // mise can select a different toolchain from the rustup default.
    let version = |path: &Path| {
        let output = Command::new(path)
            .arg("--version")
            .current_dir(root)
            .output()
            .ok()?;
        (output.status.success() && !output.stdout.is_empty()).then_some(output.stdout)
    };
    (version(&proxy)? == version(&direct)?).then_some(direct)
}
