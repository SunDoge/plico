use std::time::Duration;

/// Provenance of the encoded bytes and the network work required to display them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ImageSource {
    Network,
    FreshDisk,
    RevalidatedDisk,
    StaleDisk,
    /// A replacement body was downloaded and rejected by the decoder. The
    /// previous picture is displayed, with the same transition as a download.
    DiskAfterInvalidDownload,
}

impl ImageSource {
    /// Match MyGO's arrival transition. Pass the interval from the last
    /// display request to completion; cached bytes skip the fade below 50 ms.
    pub fn should_fade(self, wait: Duration) -> bool {
        matches!(self, Self::Network | Self::DiskAfterInvalidDownload)
            || wait >= Duration::from_millis(50)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LoadedImage<T> {
    pub image: T,
    pub source: ImageSource,
}
