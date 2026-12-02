//! PermissionFlow strings from the fixed MyGO permissionflow locale catalogs.
use crate::Permission;

fn language(locale: &str) -> Option<usize> {
    let mut parts = locale.split(['-', '_']);
    let primary = parts.next()?;
    if primary.eq_ignore_ascii_case("ja") {
        return Some(0);
    }
    if !primary.eq_ignore_ascii_case("zh") {
        return None;
    }
    let mut traditional = false;
    for tag in parts {
        if tag.eq_ignore_ascii_case("Hant") {
            return Some(2);
        }
        if tag.eq_ignore_ascii_case("Hans") {
            return Some(1);
        }
        if tag.len() == 1 {
            break;
        }
        traditional |= ["TW", "HK", "MO"]
            .iter()
            .any(|region| tag.eq_ignore_ascii_case(region));
    }
    Some(if traditional { 2 } else { 1 })
}
impl Permission {
    /// Name of this permission in the app's language. Unknown locales use English.
    pub fn title_in(self, locale: &str) -> &'static str {
        let Some(lang) = language(locale) else {
            return self.title();
        };
        match self {
            Self::Accessibility if self.title() == "Device Control and Data Access" => [
                "デバイス制御とデータアクセス",
                "设备控制与数据访问",
                "裝置控制與資料存取",
            ][lang],
            Self::Accessibility => ["アクセシビリティ", "辅助功能", "輔助功能"][lang],
            Self::ScreenRecording => ["画面収録", "屏幕录制", "螢幕錄製"][lang],
            Self::InputMonitoring => ["入力監視", "输入监控", "輸入監控"][lang],
            Self::FullDiskAccess => {
                ["フルディスクアクセス", "完全磁盘访问权限", "完整磁碟存取"][lang]
            }
            Self::AppManagement => ["アプリケーション管理", "应用管理", "應用程式管理"][lang],
            Self::DeveloperTools => ["デベロッパーツール", "开发者工具", "開發者工具"][lang],
            Self::Microphone => ["マイク", "麦克风", "麥克風"][lang],
            Self::Camera => ["カメラ", "相机", "相機"][lang],
            Self::Calendars => ["カレンダー", "日历", "行事曆"][lang],
            Self::Reminders => ["リマインダー", "提醒事项", "提醒事項"][lang],
            Self::Bluetooth => ["Bluetooth", "蓝牙", "藍牙"][lang],
            Self::MediaAppleMusic => [
                "メディアとApple Music",
                "媒体与 Apple Music",
                "媒體與 Apple Music",
            ][lang],
            _ => self.title(),
        }
    }
}

#[cfg(any(target_os = "macos", test))]
pub(crate) fn guide_copy(
    locale: &str,
    app: &str,
    permission: &str,
) -> (String, Vec<(usize, usize)>, &'static str) {
    let (mut format, hint) = match language(locale) {
        Some(0) => (
            "{app}を上のリストにドラッグして{permission}を許可してください。",
            "ドラッグ",
        ),
        Some(1) => ("将{app}拖入上方列表以允许{permission}。", "拖入"),
        Some(2) => ("將{app}拖入上方列表以允許{permission}。", "拖入"),
        _ => (
            "Drag {app} to the list above to allow {permission}.",
            "Drag",
        ),
    };
    let mut text = String::new();
    let mut bold = Vec::new();
    while let Some(i) = format.find('{') {
        text.push_str(&format[..i]);
        format = &format[i..];
        let (token, value) = if format.starts_with("{app}") {
            ("{app}", app)
        } else {
            ("{permission}", permission)
        };
        bold.push((text.encode_utf16().count(), value.encode_utf16().count()));
        text.push_str(value);
        format = &format[token.len()..];
    }
    text.push_str(format);
    (text, bold, hint)
}

#[test]
fn guide_copy_preserves_markers_in_names_and_localized_utf16_ranges() {
    let title = Permission::ScreenRecording.title_in("zh-Hans");
    assert_eq!(title, "屏幕录制");
    let (text, runs, _) = guide_copy("zh-CN", "🎐{app}", title);
    assert_eq!(text, "将🎐{app}拖入上方列表以允许屏幕录制。");
    let utf: Vec<_> = text.encode_utf16().collect();
    let extracted: Vec<_> = runs
        .into_iter()
        .map(|(i, n)| String::from_utf16(&utf[i..i + n]).unwrap())
        .collect();
    assert_eq!(extracted, ["🎐{app}", "屏幕录制"]);
    assert_eq!(Permission::ScreenRecording.title_in("zh-TW"), "螢幕錄製");
}
