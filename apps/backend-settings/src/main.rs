//! Routed settings application running on `plico-tree` and `wgpu`.
#[cfg(feature = "wgpu")]
use snafu::ResultExt;
use snafu::Snafu;

#[derive(Debug, Snafu)]
enum Error {
    #[cfg(not(feature = "wgpu"))]
    #[snafu(display("enable the wgpu feature to launch backend-settings"))]
    NoBackend,
    #[cfg(feature = "wgpu")]
    #[snafu(display("wgpu window failed: {source}"))]
    Wgpu { source: plico_desktop::DesktopError },
}

fn main() -> std::process::ExitCode {
    match run() {
        Ok(code) => code,
        Err(error) => {
            eprintln!("backend-settings: {error}");
            std::process::ExitCode::FAILURE
        }
    }
}

fn run() -> Result<std::process::ExitCode, Error> {
    #[cfg(feature = "wgpu")]
    {
        let subscriber = tracing_subscriber::fmt().with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env().unwrap_or_else(|_| "info".into()),
        );
        #[cfg(feature = "profiling")]
        let subscriber =
            subscriber.with_span_events(tracing_subscriber::fmt::format::FmtSpan::CLOSE);
        let _ = subscriber.try_init();
        plico_desktop::run_tree_with_services(
            backend_settings::ImmediateSettings::default(),
            plico_desktop::WindowOptions::new()
                .title("Plico settings — wgpu")
                .initial_inner_size(1100, 820),
            plico_desktop::DesktopServices::interactive().clipboard(),
        )
        .context(WgpuSnafu)?;
        Ok(std::process::ExitCode::SUCCESS)
    }
    #[cfg(not(feature = "wgpu"))]
    {
        Err(Error::NoBackend)
    }
}
