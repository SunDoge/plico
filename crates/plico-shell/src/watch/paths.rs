use std::fs::{self, File};
use std::path::{Component, Path, PathBuf};

use super::{Ignore, Request, Root, WatchError};
use cap_primitives::fs::{FollowSymlinks, Metadata, open_ambient_dir, open_dir_nofollow, stat};

pub(super) type Id = (u64, u64);

pub(super) fn identity(info: &Metadata) -> Result<Id, WatchError> {
    #[cfg(unix)]
    {
        use cap_primitives::fs::MetadataExt;
        Ok((info.dev(), info.ino()))
    }
    #[cfg(windows)]
    {
        use cap_primitives::fs::_WindowsByHandle;
        Ok((
            info.volume_serial_number().ok_or(WatchError::Io)? as u64,
            info.file_index().ok_or(WatchError::Io)?,
        ))
    }
}

pub(super) fn alias(name: &str) -> Result<(), WatchError> {
    let bytes = name.as_bytes();
    if (1..=64).contains(&bytes.len())
        && bytes[0].is_ascii_lowercase()
        && bytes
            .iter()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || *b == b'-')
    {
        Ok(())
    } else {
        Err(WatchError::Denied)
    }
}

pub(super) fn relative(path: &str) -> Result<(), WatchError> {
    if path == "." {
        return Ok(());
    }
    for part in path.split('/') {
        if part.is_empty() || part == "." || part == ".." || part.contains(['\\', '\0']) {
            return Err(WatchError::Denied);
        }
        #[cfg(windows)]
        {
            let stem = part
                .split('.')
                .next()
                .unwrap()
                .trim_end_matches(' ')
                .to_ascii_uppercase();
            let device = ["CON", "PRN", "AUX", "NUL", "CONIN$", "CONOUT$"].contains(&stem.as_str())
                || ["COM", "LPT"].iter().any(|prefix| {
                    stem.strip_prefix(prefix).is_some_and(|n| {
                        ["1", "2", "3", "4", "5", "6", "7", "8", "9", "¹", "²", "³"].contains(&n)
                    })
                });
            if device || part.contains(':') || part.ends_with(['.', ' ']) {
                return Err(WatchError::Denied);
            }
        }
    }
    Ok(())
}

pub(super) fn ordinary(info: &Metadata) -> bool {
    #[cfg(windows)]
    {
        use cap_primitives::fs::MetadataExt;
        if info.file_attributes() & 0x400 != 0 {
            return false;
        }
    }
    info.is_dir() || info.is_file()
}

// Traverse one component per handle, never following a substituted symlink.
pub(super) fn directory(path: &Path) -> Result<File, WatchError> {
    let mut root = PathBuf::new();
    let mut parts = path.components().peekable();
    while matches!(
        parts.peek(),
        Some(Component::Prefix(_) | Component::RootDir)
    ) {
        root.push(parts.next().unwrap());
    }
    let mut dir = open_ambient_dir(&root, cap_primitives::ambient_authority())?;
    for part in parts {
        if !matches!(part, Component::Normal(_)) {
            return Err(WatchError::Denied);
        }
        let name = Path::new(part.as_os_str());
        let metadata = stat(&dir, name, FollowSymlinks::No)?;
        if !ordinary(&metadata) || !metadata.is_dir() {
            return Err(WatchError::Denied);
        }
        dir = open_dir_nofollow(&dir, name)?;
    }
    Ok(dir)
}

fn info(path: &Path) -> Result<Metadata, WatchError> {
    if let (Some(parent), Some(name)) = (path.parent(), path.file_name()) {
        Ok(stat(
            &directory(parent)?,
            Path::new(name),
            FollowSymlinks::No,
        )?)
    } else {
        Ok(Metadata::from_file(&directory(path)?)?)
    }
}

pub(super) struct Grant {
    root: Root,
    directory_id: Option<Id>,
    _pin: Option<File>,
}
impl Grant {
    pub(super) fn new(mut root: Root) -> Result<Self, WatchError> {
        if !root.path.is_absolute() {
            return Err(WatchError::Denied);
        }
        root.path = fs::canonicalize(&root.path)?;
        let metadata = info(&root.path)?;
        if !ordinary(&metadata) {
            return Err(WatchError::Denied);
        }
        let pin = metadata
            .is_dir()
            .then(|| directory(&root.path))
            .transpose()?;
        let directory_id = pin
            .as_ref()
            .map(|f| identity(&Metadata::from_file(f)?))
            .transpose()?;
        Ok(Self {
            root,
            directory_id,
            _pin: pin,
        })
    }

    pub(super) fn target(&self, request: &Request) -> Result<Target, WatchError> {
        let metadata = info(&self.root.path)?;
        if !ordinary(&metadata)
            || self.directory_id.is_some() != metadata.is_dir()
            || self
                .directory_id
                .is_some_and(|id| identity(&metadata) != Ok(id))
        {
            return Err(WatchError::Io);
        }
        let path = if request.path == "." {
            self.root.path.clone()
        } else {
            self.root.path.join(&request.path)
        };
        let target_info = info(&path)?;
        let is_dir = target_info.is_dir();
        if !ordinary(&target_info)
            || !self.root.recursive
                && (request.recursive
                    || request.path != "." && (is_dir || request.path.contains('/')))
        {
            return Err(WatchError::Denied);
        }
        let base = if is_dir {
            &path
        } else {
            path.parent().ok_or(WatchError::Denied)?
        };
        let dir = directory(base)?;
        let id = identity(&Metadata::from_file(&dir)?)?;
        if is_dir && id != identity(&target_info)? {
            return Err(WatchError::Io);
        }
        // Validate the configured identity again after opening the target.
        if let Some(expected) = self.directory_id
            && identity(&info(&self.root.path)?)? != expected
        {
            return Err(WatchError::Io);
        }
        Ok(Target {
            dir,
            id,
            base: base.to_owned(),
            file: (!is_dir).then(|| path.file_name().unwrap().to_owned()),
            prefix: request.path.clone(),
            recursive: request.recursive,
            ignore: self.root.ignore.clone(),
        })
    }
}

pub(super) struct Target {
    pub dir: File,
    pub id: Id,
    pub base: PathBuf,
    pub file: Option<std::ffi::OsString>,
    pub prefix: String,
    pub recursive: bool,
    pub ignore: Option<Ignore>,
}
