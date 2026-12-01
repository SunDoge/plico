use serde::{Deserialize, Serialize};
use std::time::{SystemTime, UNIX_EPOCH};
use ureq::http::HeaderMap;

pub(super) fn unix_now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}

#[derive(Default, Serialize, Deserialize)]
pub(super) struct Metadata {
    pub(super) fresh_until: u64,
    pub(super) etag: Option<String>,
    pub(super) modified: Option<String>,
}

impl Metadata {
    pub(super) fn from_headers(headers: &HeaderMap, now: u64) -> (Self, bool) {
        let value = |key| headers.get(key).and_then(|h| h.to_str().ok());
        let mut max_age = None;
        let mut no_cache = false;
        let mut no_store = false;
        for line in headers.get_all("cache-control") {
            for part in line.to_str().unwrap_or_default().split(',').map(str::trim) {
                no_cache |= part.eq_ignore_ascii_case("no-cache");
                no_store |= part.eq_ignore_ascii_case("no-store");
                if let Some((name, n)) = part.split_once('=')
                    && name.eq_ignore_ascii_case("max-age")
                    && let Ok(seconds) = n.trim_matches('"').parse::<i64>()
                {
                    max_age = Some(seconds.max(0) as u64);
                }
            }
        }
        let fresh_until = if no_cache {
            now
        } else if let Some(n) = max_age {
            now.saturating_add(n)
        } else if let Some(expires) = value("expires") {
            httpdate::parse_http_date(expires)
                .ok()
                .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
                .map_or(0, |t| t.as_secs())
        } else {
            now.saturating_add(7 * 24 * 60 * 60)
        };
        (
            Self {
                fresh_until,
                etag: value("etag").map(String::from),
                modified: value("last-modified").map(String::from),
            },
            no_store,
        )
    }
}
