//! MyGO clipboard Formats (internal/{darwin,linux,windows}/clipboard.go, MIT, 2b2ff53d).
#[cfg(any(not(target_os = "linux"), feature = "system-clipboard"))]
use clipboard_rs::{Clipboard, ClipboardContext};
use plico_renderer::transfer::{FILE_LIST, HTML, MARKDOWN, PNG, TEXT, URI_LIST, mime::text_offer};

#[cfg(any(not(target_os = "linux"), feature = "system-clipboard"))]
pub(super) fn available(clipboard: &ClipboardContext) -> Result<Vec<String>, String> {
    let names = clipboard
        .available_formats()
        .map_err(|e| format!("cannot list clipboard formats: {e}"))?;
    Ok(portable(names, std::env::consts::OS))
}

pub(super) fn portable(names: Vec<String>, os: &str) -> Vec<String> {
    let mut result = Vec::new();
    let mut add = |name: &str| {
        if !result.iter().any(|existing| existing == name) {
            result.push(name.to_owned());
        }
    };
    for name in &names {
        let name = name.as_str();
        if name.starts_with("MyGo.Transfer.Length:")
            || name.is_empty()
            || name.contains(['\0', '\r', '\n'])
            || name == "application/x-mygo-drag-session"
        {
            continue;
        }
        if os == "linux"
            && let Some((kind, _)) = text_offer(name)
        {
            add(kind);
            continue;
        }
        let mapped = match (os, name) {
            ("windows", "CF_UNICODETEXT" | "CF_TEXT" | "CF_OEMTEXT") => TEXT,
            ("windows", "HTML Format") => HTML,
            ("windows", "Rich Text Format") => "text/rtf",
            ("windows", "CF_HDROP") => FILE_LIST,
            ("windows", "UniformResourceLocatorW") => URI_LIST,
            ("windows", "PNG" | "CF_BITMAP" | "CF_DIB" | "CF_DIBV5") => PNG,
            (
                "macos",
                "public.utf8-plain-text"
                | "public.plain-text"
                | "NSStringPboardType"
                | "public.utf16-plain-text"
                | "public.utf16-external-plain-text",
            ) => TEXT,
            ("macos", "public.html") => HTML,
            ("macos", "public.png" | "public.tiff") => PNG,
            ("macos", "public.file-url" | "dev.mygo.file-list" | "NSFilenamesPboardType") => {
                FILE_LIST
            }
            ("macos", "public.url" | "dev.mygo.uri-list") => URI_LIST,
            ("macos", "public.rtf") => "text/rtf",
            ("macos", "net.daringfireball.markdown") => MARKDOWN,
            (_, mime) if mime.contains('/') => mime,
            _ => continue,
        };
        add(mapped);
        if mapped == FILE_LIST {
            add(URI_LIST);
        }
        if os == "linux" && mapped == URI_LIST {
            add(FILE_LIST);
        }
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn source_order_and_custom_formats_survive_native_aliases() {
        for (os, input, expected) in [
            (
                "linux",
                vec![
                    "TARGETS",
                    "UTF8_STRING",
                    "text/plain",
                    "text/HTML; charset=\"UTF-8\"",
                    "text/plain;charset=iso-8859-1",
                    "text/uri-list",
                    "application/x-note",
                ],
                vec![TEXT, HTML, URI_LIST, FILE_LIST, "application/x-note"],
            ),
            (
                "windows",
                vec![
                    "MyGo.Transfer.Length:text/html",
                    "CF_HDROP",
                    "UniformResourceLocatorW",
                    "CF_DIBV5",
                    "PNG",
                    "CF_LOCALE",
                    "HTML Format",
                ],
                vec![FILE_LIST, URI_LIST, PNG, HTML],
            ),
            (
                "macos",
                vec![
                    "public.utf8-plain-text",
                    "public.utf16-plain-text",
                    "public.file-url",
                    "public.url",
                    "net.daringfireball.markdown",
                ],
                vec![TEXT, FILE_LIST, URI_LIST, MARKDOWN],
            ),
        ] {
            assert_eq!(
                portable(input.into_iter().map(String::from).collect(), os),
                expected
            );
        }
        assert!(
            portable(
                vec![
                    "text/x\nspoof".into(),
                    "application/x-mygo-drag-session".into()
                ],
                "linux"
            )
            .is_empty()
        );
    }

    #[cfg(all(target_os = "linux", feature = "system-clipboard"))]
    #[test]
    #[ignore = "requires an isolated X server with a clipboard owner offering application/x-plico-format-probe"]
    fn live_x11_format_offer() {
        let clipboard = ClipboardContext::new().unwrap();
        assert_eq!(
            available(&clipboard).unwrap(),
            ["application/x-plico-format-probe"]
        );
    }
}
