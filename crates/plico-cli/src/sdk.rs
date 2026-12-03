use crate::{Error, IoSnafu, Result};
use directories::BaseDirs;
use semver::Version;
use serde::Deserialize;
use snafu::ResultExt;
use std::{
    ffi::OsString,
    fs,
    io::BufReader,
    path::{Path, PathBuf},
    process::Command,
    time::Duration,
};

mod archive;

const TARGET: &str = "x86_64-unknown-linux-gnu";
const REPOSITORY: &str = "https://github.com/SunDoge/plico";
const MANIFEST: &str = "sdk.json";

#[derive(usage_rs::Subcommands)]
pub enum Action {
    /// Download and verify a versioned SDK, or install a local archive with its .sha256 file.
    Install {
        /// SDK version; defaults to this CLI's version.
        #[usage(long)]
        version: Option<String>,
        /// Local .tar.zst archive instead of a GitHub Release download.
        #[usage(long)]
        archive: Option<PathBuf>,
    },
    /// Print the installed SDK directory.
    Path {
        /// SDK version; defaults to this CLI's version.
        #[usage(long)]
        version: Option<String>,
    },
    /// Run a command with PLICO_SDK_DIR set to an installed SDK.
    Exec {
        /// SDK version; defaults to this CLI's version.
        #[usage(long)]
        version: Option<String>,
        #[usage(double_dash = "required")]
        command: Vec<OsString>,
    },
}

#[derive(Deserialize)]
struct Manifest {
    format: u32,
    version: String,
    target: String,
    abi: u32,
}

fn error(message: impl Into<String>) -> Error {
    Error::Sdk {
        message: message.into(),
    }
}

pub fn run(directory: &Path, action: Action) -> Result<u8> {
    if !cfg!(all(
        target_os = "linux",
        target_arch = "x86_64",
        target_env = "gnu"
    )) {
        return Err(error(
            "precompiled SDKs are currently available for Linux x86-64 (GNU)",
        ));
    }
    let base = BaseDirs::new().ok_or_else(|| error("could not find the user cache directory"))?;
    let cache = base.cache_dir().join("plico/sdk").join(TARGET);
    match action {
        Action::Install { version, archive } => {
            let version = parse_version(version.as_deref())?;
            let source = archive.map(|path| directory.join(path));
            let path = install(&cache, &version, source.as_deref())?;
            println!("{}", path.display());
            Ok(0)
        }
        Action::Path { version } => {
            let version = parse_version(version.as_deref())?;
            println!("{}", installed(&cache, &version)?.display());
            Ok(0)
        }
        Action::Exec { version, command } => {
            let (program, arguments) = command
                .split_first()
                .ok_or_else(|| error("pass a command after --"))?;
            let version = parse_version(version.as_deref())?;
            let status = Command::new(program)
                .args(arguments)
                .env("PLICO_SDK_DIR", installed(&cache, &version)?)
                .current_dir(directory)
                .status()
                .context(IoSnafu)?;
            Ok(status
                .code()
                .and_then(|code| u8::try_from(code).ok())
                .unwrap_or(1))
        }
    }
}

fn parse_version(value: Option<&str>) -> Result<Version> {
    let value = value.unwrap_or(env!("CARGO_PKG_VERSION"));
    Version::parse(value.strip_prefix('v').unwrap_or(value)).map_err(|_| {
        error(format!(
            "invalid version {value:?}; expected a version like 0.7.0"
        ))
    })
}

fn bundle_name(version: &Version) -> String {
    format!("plico-sdk-{version}-{TARGET}")
}

fn installed(cache: &Path, version: &Version) -> Result<PathBuf> {
    let path = cache.join(version.to_string());
    if !path.exists() {
        return Err(error(format!(
            "version {version} is not installed; run plico sdk install --version {version}"
        )));
    }
    validate(&path, version)?;
    Ok(path)
}

fn validate(path: &Path, version: &Version) -> Result<()> {
    for file in archive::FILES {
        if !path.join(file).is_file() {
            return Err(error(format!("{} is missing {file}", path.display())));
        }
    }
    let manifest = fs::File::open(path.join(MANIFEST)).context(IoSnafu)?;
    let manifest: Manifest =
        serde_json::from_reader(BufReader::new(manifest)).map_err(|source| {
            error(format!(
                "could not read {}: {source}",
                path.join(MANIFEST).display()
            ))
        })?;
    if manifest.format != 1
        || manifest.version != version.to_string()
        || manifest.target != TARGET
        || manifest.abi == 0
    {
        return Err(error(format!(
            "{} does not contain an SDK for version {version} and target {TARGET}",
            path.display()
        )));
    }
    Ok(())
}

fn install(cache: &Path, version: &Version, source: Option<&Path>) -> Result<PathBuf> {
    let destination = cache.join(version.to_string());
    if destination.exists() {
        return installed(cache, version);
    }
    fs::create_dir_all(cache).context(IoSnafu)?;
    let staging = tempfile::tempdir_in(cache).context(IoSnafu)?;
    let input = staging.path().join("download.tar.zst");
    let bundle = bundle_name(version);
    let archive_name = format!("{bundle}.tar.zst");
    let checksum = if let Some(source) = source {
        archive::copy_local(source, &input, &archive_name)?
    } else {
        let url = format!("{REPOSITORY}/releases/download/v{version}/{archive_name}");
        let agent: ureq::Agent = ureq::Agent::config_builder()
            .timeout_global(Some(Duration::from_secs(180)))
            .build()
            .into();
        archive::download(&agent, &url, &input, &archive_name)?
    };

    let unpacked = staging.path().join("sdk");
    archive::unpack(&input, &checksum, &bundle, &unpacked)?;
    validate(&unpacked, version)?;
    // Another invocation may have published the same version while we downloaded it.
    match fs::rename(&unpacked, &destination) {
        Ok(()) => Ok(destination),
        Err(_) if destination.exists() => installed(cache, version),
        Err(source) => Err(Error::Io { source }),
    }
}
