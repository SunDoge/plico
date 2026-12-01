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

    pub const fn id(self) -> &'static str {
        match self {
            Self::Accessibility => "accessibility",
            Self::ScreenRecording => "screen-recording",
            Self::InputMonitoring => "input-monitoring",
            Self::FullDiskAccess => "full-disk-access",
            Self::AppManagement => "app-management",
            Self::DeveloperTools => "developer-tools",
            Self::Microphone => "microphone",
            Self::Camera => "camera",
            Self::Calendars => "calendars",
            Self::Reminders => "reminders",
            Self::Bluetooth => "bluetooth",
            Self::MediaAppleMusic => "media-apple-music",
            Self::Photos => "photos",
            Self::Contacts => "contacts",
            Self::Notifications => "notifications",
            Self::Location => "location",
        }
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
        match self {
            Self::Accessibility => "Accessibility",
            Self::ScreenRecording => "Screen Recording",
            Self::InputMonitoring => "Input Monitoring",
            Self::FullDiskAccess => "Full Disk Access",
            Self::AppManagement => "App Management",
            Self::DeveloperTools => "Developer Tools",
            Self::Microphone => "Microphone",
            Self::Camera => "Camera",
            Self::Calendars => "Calendars",
            Self::Reminders => "Reminders",
            Self::Bluetooth => "Bluetooth",
            Self::MediaAppleMusic => "Media & Apple Music",
            Self::Photos => "Photos",
            Self::Contacts => "Contacts",
            Self::Notifications => "Notifications",
            Self::Location => "Location",
        }
    }
}
impl fmt::Display for Permission {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.id())
    }
}
