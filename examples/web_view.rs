#[cfg(any(
    target_os = "macos",
    target_os = "windows",
    all(target_os = "linux", feature = "linux-webview")
))]
mod app {
    use plico::prelude::*;
    #[cfg(target_os = "linux")]
    use plico_desktop::linux_webview::{WebView, WebViewError, WebViews};
    #[cfg(target_os = "macos")]
    use plico_desktop::macos_webview::{WebView, WebViewError, WebViews};
    #[cfg(target_os = "windows")]
    use plico_desktop::windows_webview::{WebView, WebViewError, WebViews};
    use plico_desktop::{
        EmbeddedViewKey, EventLoopOptions, ExtensionContext, HostView, ShellExtension, Source,
        WakeCallback, WindowOptions, initial_window_resource_key, run_windows,
    };
    use std::{cell::Cell, rc::Rc};

    struct Browser {
        slot: Rc<Cell<Option<EmbeddedViewKey>>>,
        page: Option<WebView>,
    }

    impl ShellExtension for Browser {
        fn initialize(&mut self, _: WakeCallback) -> Result<(), String> {
            Ok(())
        }

        fn poll(&mut self, context: &mut ExtensionContext<'_>) {
            if let Some(_page) = &self.page {
                #[cfg(target_os = "windows")]
                if let Err(error) = _page.is_ready() {
                    eprintln!("{error}");
                    context.exit();
                }
                return;
            }
            let loaded = (|| {
                let key = initial_window_resource_key(0);
                #[cfg(any(target_os = "macos", target_os = "linux"))]
                let views = WebViews::attach(context, key)?;
                #[cfg(target_os = "windows")]
                let views = {
                    let data_directory = std::env::var_os("LOCALAPPDATA")
                        .map(std::path::PathBuf::from)
                        .unwrap_or_else(std::env::temp_dir)
                        .join("Plico")
                        .join("WebViewExample");
                    WebViews::attach(context, key, &data_directory)?
                };
                let page = views.create()?;
                let html = r#"<meta name="viewport" content="width=device-width, initial-scale=1">
                    <style>
                        body {font: 17px system-ui; padding: 24px; color-scheme: light dark;}
                        input, button {font: inherit;}
                        .scroll {overflow: auto; height: 86px; border: 1px solid gray; padding: 8px;}
                        .scroll p {width: max-content;}
                    </style>
                    <h1>Browser inside Plico</h1>
                    <label>Page state <input placeholder="Edit this text"></label>
                    <p><button type="button" onclick="this.textContent = Number(this.textContent) + 1">0</button>
                    clicks in the page</p>
                    <div class="scroll" tabindex="0">
                        <p>Scroll down for more content. The long line here also lets you try horizontal scrolling.</p>
                        <p>This is the second row.</p><p>This is the last row.</p>
                    </div>
                    <p><label>Notes <input placeholder="Optional notes"></label></p>"#;
                #[cfg(any(target_os = "macos", target_os = "linux"))]
                page.load_html(html, None)?;
                #[cfg(target_os = "windows")]
                page.load_html(html)?;
                Ok::<_, WebViewError>(page)
            })();
            match loaded {
                Ok(page) => {
                    self.slot.set(Some(page.key()));
                    self.page = Some(page);
                }
                Err(error) => {
                    eprintln!("{error}");
                    context.exit();
                }
            }
        }
    }

    struct Demo {
        slot: Rc<Cell<Option<EmbeddedViewKey>>>,
        shown: bool,
        overlay: bool,
    }

    impl HostView for Demo {
        fn show(&mut self, cx: &mut UiContext<'_>) {
            column(cx)
                .padding(16.)
                .gap(12.)
                .height_percent(100.)
                .children(|cx| {
                    let label = if self.shown { "Hide page" } else { "Show page" };
                    if button(cx).text(label).response().clicked() {
                        self.shown = !self.shown;
                    }
                    if self.shown
                        && let Some(view) = self.slot.get()
                    {
                        web_view(cx, view)
                            .aria_label("Browser preview")
                            .grow(1.)
                            .radius(16.)
                            .children(|cx| {
                                if self.overlay {
                                    row(cx)
                                        .absolute(260., 14.)
                                        .padding(8.)
                                        .radius(8.)
                                        .background(Color::Accent)
                                        .children(|cx| {
                                            text(cx, "Plico overlay").color(Color::OnAccent);
                                        });
                                }
                            });
                    }
                    let overlay_label = if self.overlay {
                        "Hide overlay"
                    } else {
                        "Show overlay"
                    };
                    if button(cx).text(overlay_label).response().clicked() {
                        self.overlay = !self.overlay;
                    }
                });
        }
    }

    pub fn run() -> Result<(), plico_desktop::DesktopError> {
        let slot = Rc::new(Cell::new(None));
        let window = WindowOptions::new()
            .title("Plico Web View")
            .initial_inner_size(640, 460)
            .background(plico_desktop::WindowBackground::Transparent);
        let source = Source::new(Demo {
            slot: slot.clone(),
            shown: true,
            overlay: true,
        });
        let options = EventLoopOptions {
            extensions: vec![Box::new(Browser { slot, page: None })],
            ..Default::default()
        };
        run_windows(vec![(Box::new(source), window)], options).map(|_| ())
    }
}

#[cfg(any(
    target_os = "macos",
    target_os = "windows",
    all(target_os = "linux", feature = "linux-webview")
))]
fn main() -> Result<(), plico_desktop::DesktopError> {
    app::run()
}

#[cfg(not(any(
    target_os = "macos",
    target_os = "windows",
    all(target_os = "linux", feature = "linux-webview")
)))]
fn main() {
    eprintln!("On Linux, build with --features linux-webview and run under X11.");
}
