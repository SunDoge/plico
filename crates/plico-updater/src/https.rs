use crate::{ConfigSnafu, Error, Result, Source, feed::valid_name};
use snafu::ensure;
use std::{
    io::{self, Read},
    time::Duration,
};

/// Built-in blocking HTTPS transport. Use a custom [Source] for an existing HTTP stack.
pub struct Https {
    root: url::Url,
    agent: ureq::Agent,
}

impl Https {
    /// A directory URL, including the final slash.
    pub fn new(root: &str) -> Result<Self> {
        let root = url::Url::parse(root).map_err(|_| Error::Config {
            reason: "invalid feed URL",
        })?;
        ensure!(
            root.scheme() == "https"
                && root.has_host()
                && root.path().ends_with('/')
                && root.username().is_empty()
                && root.password().is_none()
                && root.query().is_none()
                && root.fragment().is_none(),
            ConfigSnafu {
                reason: "expected an HTTPS directory URL without credentials, query or fragment"
            }
        );
        let agent = ureq::Agent::config_builder()
            .https_only(true)
            .max_redirects(5)
            .timeout_resolve(Some(Duration::from_secs(10)))
            .timeout_connect(Some(Duration::from_secs(15)))
            // A slow but healthy transfer can take much longer than 30s.
            .timeout_per_read(Some(Duration::from_secs(30)))
            .timeout_global(Some(Duration::from_secs(600)))
            .build()
            .into();
        Ok(Self { root, agent })
    }

    /// The latest public GitHub Release of `owner/repository`. No GitHub CLI is needed.
    pub fn github(repository: &str) -> Result<Self> {
        ensure!(
            repository
                .split_once('/')
                .is_some_and(|(owner, repo)| valid_name(owner) && valid_name(repo)),
            ConfigSnafu {
                reason: "expected owner/repository"
            }
        );
        Self::new(&format!(
            "https://github.com/{repository}/releases/latest/download/"
        ))
    }
}

impl Source for Https {
    fn open(&self, name: &str) -> io::Result<Box<dyn Read>> {
        if !valid_name(name) {
            return Err(io::Error::from(io::ErrorKind::InvalidInput));
        }
        let url = self.root.join(name).map_err(io::Error::other)?;
        let response = self
            .agent
            .get(url.as_str())
            .header("Accept-Encoding", "identity")
            .header(
                "User-Agent",
                concat!("plico-updater/", env!("CARGO_PKG_VERSION")),
            )
            .call()
            .map_err(io::Error::other)?;
        if response.status() != 200 {
            return Err(io::Error::other("expected a complete HTTP response"));
        }
        Ok(Box::new(response.into_body().into_reader()))
    }
}
