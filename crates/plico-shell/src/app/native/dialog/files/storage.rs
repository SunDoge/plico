use std::{
    ffi::OsStr,
    fs, io,
    path::{Component, Path, PathBuf},
};

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Mode {
    Open { multiple: bool },
    Save,
    Directory,
}

pub(super) struct Entry {
    pub path: PathBuf,
    pub name: String,
    pub directory: bool,
    pub hidden: bool,
}

pub(super) enum Job {
    Visit { path: PathBuf, allow_file: bool },
    Open(Vec<PathBuf>),
    Directory(PathBuf),
    Save { path: PathBuf, approved: bool },
}

pub(super) enum Output {
    Listing(PathBuf, Vec<Entry>),
    Chosen(Vec<String>),
    Overwrite(PathBuf),
}

impl Job {
    pub(super) fn run(self) -> io::Result<Output> {
        match self {
            Self::Visit { path, allow_file } => {
                let path = std::path::absolute(path)?;
                let metadata = fs::metadata(&path)?;
                if metadata.is_file() && allow_file {
                    return chosen([path]);
                }
                if !metadata.is_dir() {
                    return Err(invalid("Enter an existing folder"));
                }
                let path = fs::canonicalize(path)?;
                let mut entries = Vec::new();
                for entry in fs::read_dir(&path)? {
                    let entry = entry?;
                    let kind = entry.file_type()?;
                    let (directory, regular_file) = if kind.is_symlink() {
                        let Ok(target) = fs::metadata(entry.path()) else {
                            continue;
                        };
                        (target.is_dir(), target.is_file())
                    } else {
                        (kind.is_dir(), kind.is_file())
                    };
                    if !directory && !regular_file {
                        continue;
                    }
                    let name = entry.file_name().to_string_lossy().into_owned();
                    entries.push(Entry {
                        path: entry.path(),
                        hidden: name.starts_with('.'),
                        name,
                        directory,
                    });
                }
                entries.sort_unstable_by(|left, right| {
                    right
                        .directory
                        .cmp(&left.directory)
                        .then_with(|| left.name.cmp(&right.name))
                });
                Ok(Output::Listing(path, entries))
            }
            Self::Open(paths) => {
                for path in &paths {
                    if !fs::metadata(path)?.is_file() {
                        return Err(invalid("Select existing files"));
                    }
                }
                chosen(paths)
            }
            Self::Directory(path) => {
                if !fs::metadata(&path)?.is_dir() {
                    return Err(invalid("Select an existing folder"));
                }
                chosen([path])
            }
            Self::Save { path, approved } => {
                if !path.parent().is_some_and(Path::is_dir) {
                    return Err(invalid("Select an existing destination folder"));
                }
                match fs::symlink_metadata(&path) {
                    Ok(_) if !fs::metadata(&path)?.is_file() => {
                        return Err(invalid("The destination is not a regular file"));
                    }
                    Ok(_) if !approved => return Ok(Output::Overwrite(path)),
                    Ok(_) => {}
                    Err(error) if error.kind() == io::ErrorKind::NotFound => {}
                    Err(error) => return Err(error),
                }
                chosen([path])
            }
        }
    }
}

fn chosen(paths: impl IntoIterator<Item = PathBuf>) -> io::Result<Output> {
    let paths = paths
        .into_iter()
        .map(|path| {
            path.into_os_string()
                .into_string()
                .map_err(|_| invalid("This path cannot be represented as UTF-8"))
        })
        .collect::<io::Result<Vec<_>>>()?;
    Ok(Output::Chosen(paths))
}

pub(super) fn save_name(name: &str) -> Option<&OsStr> {
    let mut parts = Path::new(name).components();
    if let Some(Component::Normal(leaf)) = parts.next()
        && leaf == OsStr::new(name)
        && !name.contains('\0')
    {
        Some(leaf)
    } else {
        None
    }
}

fn invalid(message: &'static str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidInput, message)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn picker_validates_save_path_and_requires_overwrite_confirmation() {
        let dir = tempfile::tempdir().unwrap();
        let existing = dir.path().join("data.txt");
        fs::write(&existing, b"data").unwrap();
        for name in ["", ".", "..", "/", "folder/file", "file/", "x\0y"] {
            assert!(save_name(name).is_none(), "{name:?}");
        }
        assert_eq!(save_name(" report.txt "), Some(OsStr::new(" report.txt ")));
        assert!(matches!(
            Job::Save { path: existing.clone(), approved: false }.run().unwrap(),
            Output::Overwrite(path) if path == existing
        ));
        assert!(matches!(
            Job::Save { path: existing.clone(), approved: true }.run().unwrap(),
            Output::Chosen(paths) if paths == [existing.to_str().unwrap()]
        ));
        assert_eq!(fs::read(&existing).unwrap(), b"data");
        assert!(
            Job::Save {
                path: dir.path().to_owned(),
                approved: true
            }
            .run()
            .is_err()
        );
    }
}
