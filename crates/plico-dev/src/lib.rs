//! Host services, tasks, and application checkpoints.
use snafu::Snafu;

pub mod services;
pub mod tasks;

mod snapshot;
pub use snapshot::StateSnapshot;

#[derive(Debug, Snafu)]
pub enum Error {
    #[snafu(display("invalid application tree: {message}"))]
    Tree { message: String },
    #[snafu(display("application checkpoint encoding failed: {source}"))]
    Checkpoint { source: rmp_serde::encode::Error },
    #[snafu(display("unsupported application protocol {actual}"))]
    Protocol { actual: u32 },
}

pub type Result<T> = std::result::Result<T, Error>;
