use snafu::{ResultExt, Snafu};
use std::{
    env,
    ffi::OsString,
    path::{Path, PathBuf},
    process::{Command, ExitCode},
};
mod development;
mod formatting;
mod icons;
#[derive(Debug, Snafu)]
pub enum Error {
    #[snafu(display("icons: {message}"))]
    Icons { message: String },
    #[snafu(display("command IO failed: {source}"))]
    Io { source: std::io::Error },
    #[snafu(display("cannot locate Plico workspace: {message}"))]
    Workspace { message: String },
    #[snafu(display("invalid Cargo output: {source}"))]
    Utf8 { source: std::string::FromUtf8Error },
    #[snafu(display("Cargo metadata failed: {source}"))]
    Metadata { source: cargo_metadata::Error },
    #[snafu(display("file watcher failed: {source}"))]
    Watch { source: notify::Error },
    #[snafu(display("JSON failed: {source}"))]
    Json { source: serde_json::Error },
    #[snafu(display("cannot format {}: {message}", path.display()))]
    Format { path: PathBuf, message: String },
    #[snafu(display("build failed for {package}; last good application remains active"))]
    Build { package: String },
    #[snafu(display("Cargo did not produce a {kind} artifact for {package}"))]
    Artifact { package: String, kind: String },
}

impl Error {
    #[cold]
    pub(crate) fn workspace(message: impl Into<String>) -> Self {
        Self::Workspace {
            message: message.into(),
        }
    }
}

pub type Result<T> = std::result::Result<T, Error>;
#[derive(usage_rs::Cli)]
#[usage(
    bin = "plico",
    version,
    about = "Plico development CLI",
    arg_required_else_help = true
)]
struct Cli {
    #[usage(short = 'C', long = "directory", global = true)]
    directory: Option<PathBuf>,
    #[usage(long, global = true)]
    framework: Option<PathBuf>,
    #[usage(subcommand)]
    command: Action,
}
#[derive(usage_rs::Subcommands)]
enum Action {
    /// Generate application-owned SVG constants; normal builds need no generator.
    Icons {
        #[usage(subcommand)]
        command: icons::Action,
    },
    /// Create a standalone Plico application outside the framework workspace.
    New {
        path: PathBuf,
        #[usage(long)]
        name: Option<String>,
    },
    /// Run an application and restart on source changes by default.
    Dev {
        /// Application directory; defaults to the current working directory.
        path: Option<PathBuf>,
        /// Advanced workspace package override; normally inferred from the directory.
        #[usage(short = 'p', long)]
        package: Option<String>,
        /// Build once, without watching source files.
        #[usage(long)]
        no_watch: bool,
        /// Keep the host running and rebuild the configured WASM guest.
        #[usage(long)]
        wasm: bool,
        /// Use the release profile for native builds.
        #[usage(long)]
        release: bool,
        /// Select a native executable instead of package.default-run.
        #[usage(long)]
        bin: Option<String>,
        /// Enable comma-separated Cargo features for native builds.
        #[usage(long)]
        features: Option<String>,
        /// Disable default Cargo features for native builds.
        #[usage(long)]
        no_default_features: bool,
        #[usage(double_dash = "required")]
        arguments: Vec<OsString>,
    },
    /// Render an app-defined JSON scenario to PNG; optionally regenerate on edits.
    Capture {
        path: Option<PathBuf>,
        #[usage(short = 'p', long)]
        package: Option<String>,
        #[usage(long)]
        scenario: PathBuf,
        #[usage(long)]
        output: PathBuf,
        #[usage(long)]
        watch: bool,
    },
    /// Replay a JSON scenario and encode a fixed-rate MP4 using FFmpeg.
    Record {
        path: Option<PathBuf>,
        #[usage(short = 'p', long)]
        package: Option<String>,
        #[usage(long)]
        scenario: PathBuf,
        #[usage(long)]
        output: PathBuf,
        #[usage(long, default = "60")]
        fps: u32,
    },
    /// Format Rust, skipped Plico components and standalone WGSL together.
    Fmt {
        /// Report unformatted files without writing them.
        #[usage(long)]
        check: bool,
        /// Select a workspace package (defaults to all workspace members).
        #[usage(short = 'p', long)]
        package: Option<String>,
        /// Format all workspace members (the default).
        #[usage(long)]
        all: bool,
        /// Maximum flattened component chain width (default: 120).
        #[usage(long)]
        width: Option<usize>,
        /// Optional Rust/WGSL files or directories, relative to the working directory.
        paths: Vec<PathBuf>,
    },
}
fn cargo() -> OsString {
    // Cargo injects CARGO=the-real-toolchain-binary into `cargo run`/subcommands.
    // Reusing that path bypasses user PATH wrappers such as mbx and mise.
    env::var_os("PLICO_CARGO").unwrap_or_else(|| "cargo".into())
}
fn workspace(directory: &Path) -> Result<PathBuf> {
    let output = Command::new(cargo())
        .args(["locate-project", "--workspace", "--message-format", "plain"])
        .current_dir(directory)
        .output()
        .context(IoSnafu)?;
    snafu::ensure!(
        output.status.success(),
        WorkspaceSnafu {
            message: String::from_utf8_lossy(&output.stderr).trim().to_owned()
        }
    );
    let manifest = PathBuf::from(String::from_utf8(output.stdout).context(Utf8Snafu)?.trim());
    Ok(manifest)
}
fn run() -> Result<u8> {
    let cli = Cli::parse();
    let base = env::current_dir()
        .context(IoSnafu)?
        .join(cli.directory.unwrap_or_default());
    let launch = |path: Option<PathBuf>, options| {
        let dir = base.join(path.unwrap_or_default());
        development::run(&dir, &workspace(&dir)?, options)
    };
    let preview =
        |path, package, scenario: PathBuf, output: PathBuf, watch: bool, fps: Option<u32>| {
            let scenario = base.join(scenario).canonicalize().context(IoSnafu)?;
            let output = base.join(output);
            if let Some(parent) = output.parent() {
                std::fs::create_dir_all(parent).context(IoSnafu)?;
            }
            let mode = if fps.is_some() {
                "--record"
            } else {
                "--capture"
            };
            let mut arguments = vec![
                "--scenario".into(),
                scenario.into_os_string(),
                mode.into(),
                output.into_os_string(),
            ];
            if let Some(fps) = fps {
                arguments.extend(["--fps".into(), fps.to_string().into()]);
            }
            launch(
                path,
                development::Options {
                    package,
                    no_watch: !watch,
                    arguments,
                    ..Default::default()
                },
            )
        };
    match cli.command {
        Action::New { path, name } => {
            let framework = cli.framework.map_or_else(
                || {
                    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
                        .parent()
                        .unwrap()
                        .parent()
                        .unwrap()
                        .to_owned()
                },
                |p| base.join(p),
            );
            development::create(&base.join(path), name.as_deref(), &framework).map(|()| 0)
        }
        Action::Icons { command } => icons::run(&base, &command).map(|()| 0),
        Action::Dev {
            path,
            package,
            no_watch,
            wasm,
            release,
            bin,
            features,
            no_default_features,
            arguments,
        } => launch(
            path,
            development::Options {
                package,
                no_watch,
                wasm,
                release,
                bin,
                features,
                no_default_features,
                arguments,
            },
        ),
        Action::Capture {
            path,
            package,
            scenario,
            output,
            watch,
        } => preview(path, package, scenario, output, watch, None),
        Action::Record {
            path,
            package,
            scenario,
            output,
            fps,
        } => preview(path, package, scenario, output, false, Some(fps)),
        Action::Fmt {
            check,
            package,
            all,
            width,
            paths,
        } => formatting::run(
            &base,
            &workspace(&base)?,
            formatting::Options {
                check,
                package,
                all,
                width: width.unwrap_or(120),
                paths,
            },
        ),
    }
}
fn main() -> ExitCode {
    match run() {
        Ok(code) => ExitCode::from(code),
        Err(error) => {
            eprintln!("plico: {error}");
            ExitCode::FAILURE
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    fn parse<'a>(a: &'a [&'a str]) -> std::result::Result<Cli, usage_rs::Error<'static, 'a>> {
        let args = a.iter().map(std::ffi::OsStr::new).collect::<Vec<_>>();
        Cli::try_parse_from(&args)
    }
    #[test]
    fn usage_checks_commands_and_required_values() {
        for a in [
            vec!["plico", "typo"],
            vec!["plico", "bundle", "apps/gallery"],
            vec!["plico", "-C"],
            vec!["plico", "dev", "--package"],
        ] {
            assert!(parse(&a).is_err());
        }
    }
    #[test]
    fn dev_defaults_to_rebuild_and_restart() {
        let c = parse(&["plico", "dev"]).unwrap();
        assert!(matches!(
            c.command,
            Action::Dev {
                package: None,
                no_watch: false,
                ..
            }
        ));
    }
    #[test]
    fn dev_takes_an_application_directory_and_separates_host_arguments() {
        let c = parse(&[
            "plico",
            "dev",
            "apps/my app",
            "--no-watch",
            "--",
            "--width",
            "920",
        ])
        .unwrap();
        assert!(
            matches!(c.command, Action::Dev { path: Some(path), package: None, no_watch: true, arguments, .. }
            if path == Path::new("apps/my app") && arguments == vec![OsString::from("--width"), OsString::from("920")])
        );
        assert!(parse(&["plico", "dev", "one", "two"]).is_err());
    }
    #[test]
    fn retired_commands_are_rejected() {
        for command in [
            "run", "render", "probe", "check", "test", "clippy", "bundle",
        ] {
            assert!(parse(&["plico", command]).is_err(), "{command}");
        }
    }
}
