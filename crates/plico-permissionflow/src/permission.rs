//! Permission identifiers, display names and the order used in System Settings.

use std::fmt;

#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum Permission {
    Accessibility,
    ScreenRecording,
    InputMonitoring,
    FullDiskAccess,
    AppManagement,
    DeveloperTools,
    Microphone,
    Camera,
    Calendars,
    Reminders,
    Bluetooth,
    MediaAppleMusic,
    Photos,
    Contacts,
    Notifications,
    Location,
}

impl Permission {
    /// Desktop permissions in the order used by System Settings.
    pub const DESKTOP: [Self; 12] = [
        Self::Accessibility,
        Self::ScreenRecording,
        Self::InputMonitoring,
        Self::FullDiskAccess,
        Self::AppManagement,
        Self::DeveloperTools,
        Self::Microphone,
        Self::Camera,
        Self::Calendars,
        Self::Reminders,
        Self::Bluetooth,
        Self::MediaAppleMusic,
    ];
    /// Permissions on phones.
    pub const MOBILE: [Self; 8] = [
        Self::Camera,
        Self::Microphone,
        Self::Photos,
        Self::Contacts,
        Self::Notifications,
        Self::Location,
        Self::Bluetooth,
        Self::Calendars,
    ];

    const fn metadata(self) -> (&'static str, &'static str) {
        match self {
            Self::Accessibility => ("accessibility", "Accessibility"),
            Self::ScreenRecording => ("screen-recording", "Screen Recording"),
            Self::InputMonitoring => ("input-monitoring", "Input Monitoring"),
            Self::FullDiskAccess => ("full-disk-access", "Full Disk Access"),
            Self::AppManagement => ("app-management", "App Management"),
            Self::DeveloperTools => ("developer-tools", "Developer Tools"),
            Self::Microphone => ("microphone", "Microphone"),
            Self::Camera => ("camera", "Camera"),
            Self::Calendars => ("calendars", "Calendars"),
            Self::Reminders => ("reminders", "Reminders"),
            Self::Bluetooth => ("bluetooth", "Bluetooth"),
            Self::MediaAppleMusic => ("media-apple-music", "Media & Apple Music"),
            Self::Photos => ("photos", "Photos"),
            Self::Contacts => ("contacts", "Contacts"),
            Self::Notifications => ("notifications", "Notifications"),
            Self::Location => ("location", "Location"),
        }
    }

    pub const fn id(self) -> &'static str {
        self.metadata().0
    }

    pub fn title(self) -> &'static str {
        #[cfg(target_os = "macos")]
        if self == Self::Accessibility
            && objc2_foundation::NSProcessInfo::processInfo()
                .operatingSystemVersion()
                .majorVersion
                >= 27
        {
            return "Device Control and Data Access";
        }
        self.metadata().1
    }
}

impl fmt::Display for Permission {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.id())
    }
}
