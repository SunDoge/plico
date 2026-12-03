use serde::Deserialize;
use snafu::{ResultExt, Snafu, ensure};
use std::{env, fs, path::PathBuf, process::Command};

#[derive(Deserialize)]
struct Sdk {
    format: u32,
    target: String,
    rustc_commit: String,
    native_static_libraries: Vec<String>,
}

#[derive(Debug, Snafu)]
enum Error {
    #[snafu(display("Set PLICO_SDK_DIR to the extracted Plico SDK directory"))]
    MissingSdk,
    #[snafu(display("Could not read {}: {source}", path.display()))]
    Read {
        path: PathBuf,
        source: std::io::Error,
    },
    #[snafu(display("Could not parse SDK manifest: {source}"))]
    Manifest { source: serde_json::Error },
    #[snafu(display("{message}"))]
    Incompatible { message: String },
    #[snafu(display("Could not run rustc: {source}"))]
    Rustc { source: std::io::Error },
}

fn main() -> Result<(), Error> {
    println!("cargo:rerun-if-env-changed=PLICO_SDK_DIR");
    let root = PathBuf::from(env::var_os("PLICO_SDK_DIR").ok_or(Error::MissingSdk)?);
    let root = root.canonicalize().context(ReadSnafu { path: &root })?;
    let manifest = root.join("sdk.json");
    let library_dir = root.join("lib");
    println!("cargo:rerun-if-changed={}", manifest.display());
    let text = fs::read_to_string(&manifest).context(ReadSnafu { path: manifest })?;
    let sdk: Sdk = serde_json::from_str(&text).context(ManifestSnafu)?;
    let target = env::var("TARGET").expect("Cargo sets TARGET");
    ensure!(
        sdk.format == 1 && sdk.target == target,
        IncompatibleSnafu {
            message: format!(
                "SDK format {} targeting {} cannot build for {target}",
                sdk.format, sdk.target
            )
        }
    );

    println!("cargo:rustc-link-search=native={}", library_dir.display());
    if env::var_os("CARGO_FEATURE_STATIC").is_some() {
        verify_rustc(&sdk.rustc_commit)?;
        require_file(library_dir.join("libplico.a"))?;
        println!("cargo:rustc-link-lib=static=plico");
        for flag in &sdk.native_static_libraries {
            let Some(name) = flag.strip_prefix("-l") else {
                return IncompatibleSnafu {
                    message: format!("Unsupported static link flag: {flag}"),
                }
                .fail();
            };
            println!("cargo:rustc-link-lib={name}");
        }
    } else {
        require_file(library_dir.join("libplico.so"))?;
        println!("cargo:rustc-link-lib=dylib=plico");
        println!("cargo:rustc-link-arg=-Wl,-rpath,{}", library_dir.display());
    }
    Ok(())
}

fn require_file(path: PathBuf) -> Result<(), Error> {
    println!("cargo:rerun-if-changed={}", path.display());
    let metadata = fs::metadata(&path).context(ReadSnafu { path: &path })?;
    ensure!(
        metadata.is_file(),
        IncompatibleSnafu {
            message: format!("SDK is missing {}", path.display())
        }
    );
    Ok(())
}

fn verify_rustc(expected: &str) -> Result<(), Error> {
    let rustc = env::var_os("RUSTC").expect("Cargo sets RUSTC");
    let output = Command::new(rustc)
        .arg("-vV")
        .output()
        .context(RustcSnafu)?;
    let version = String::from_utf8_lossy(&output.stdout);
    let actual = version
        .lines()
        .find_map(|line| line.strip_prefix("commit-hash: "));
    ensure!(
        output.status.success() && actual == Some(expected),
        IncompatibleSnafu {
            message: format!(
                "Static Rust linking requires SDK rustc {expected}; found {}",
                actual.unwrap_or("unknown")
            )
        }
    );
    Ok(())
}
