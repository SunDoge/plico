#[cfg(any(
    all(target_os = "macos", feature = "macos-webview"),
    all(target_os = "windows", feature = "windows-webview"),
    all(target_os = "linux", feature = "linux-webview")
))]
mod app {
    #[cfg(target_os = "linux")]
    use plico_desktop::linux_webview::{WebView, WebViewError, WebViews};
    #[cfg(target_os = "macos")]
    use plico_desktop::macos_webview::{WebView, WebViewError, WebViews};
    #[cfg(target_os = "windows")]
    use plico_desktop::windows_webview::{WebView, WebViewError, WebViews};
    use plico_desktop::{
        EmbeddedViewKey, EventLoopOptions, ExtensionContext, ShellExtension, WakeCallback,
        WindowOptions, initial_window_resource_key, run_windows,
    };
    use plico_tree::prelude::*;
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
                        .zoom-indicator::before {content: "Normal width";}
                        @media (max-width: 500px) {.zoom-indicator::before {content: "Page zoomed";}}
                        .zoom-indicator {position: fixed; bottom: 8px; right: 24px; background: Canvas; pointer-events: none;}
                        .scroll {overflow: auto; height: 86px; border: 1px solid gray; padding: 8px;}
                        .scroll p {width: max-content;}
                    </style>
                    <h1>Browser inside Plico</h1>
                    <output class="zoom-indicator"></output>
                    <output id="touch-status" style="position: absolute; top: 98px; right: 32px; width: 155px; height: 50px; touch-action: none">Touch test</output>
                    <script>
                      {
                        const status = document.getElementById('touch-status');
                        const contacts = new Set();
                        let movedOutside = false;
                        for (const type of ['touchstart', 'touchmove', 'touchend', 'touchcancel']) {
                          status.addEventListener(type, event => {
                            event.preventDefault();
                            for (const touch of event.changedTouches) {
                              if (type === 'touchstart') contacts.add(touch.identifier);
                              if (type === 'touchmove' && touch.clientX > innerWidth) movedOutside = true;
                              if (type === 'touchend' || type === 'touchcancel') contacts.delete(touch.identifier);
                            }
                            status.textContent = contacts.size === 2 ? 'Two contacts'
                                : contacts.size === 1 ? (movedOutside ? 'Outside move' : 'One contact')
                                : type === 'touchcancel' ? 'Contact cancelled' : 'No contacts';
                            if (contacts.size === 0) movedOutside = false;
                          }, {passive: false});
                        }
                      }
                    </script>
                    <label>Page state <input placeholder="Edit this text"></label>
                    <p><button type="button" onclick="this.textContent = Number(this.textContent) + 1">0</button>
                    clicks in the page</p>
                    <div class="scroll" tabindex="0">
                        <p>Scroll down for more content. The long line here also lets you try horizontal scrolling.</p>
                        <p>This is the second row.</p><p>This is the last row.</p>
                    </div>
                    <p><label>Notes <input placeholder="Optional notes"></label></p>
                    <p><button type="button" onclick="this.textContent = prompt('Name this page', 'Draft') ?? 'Name unchanged'">Rename page</button>
                    <label>Attach text <input type="file" accept="text/plain" onchange="this.files[0]?.text().then(text => document.getElementById('file-contents').textContent = text)"></label>
                    <output id="file-contents" style="display: block"></output></p>"#;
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

    impl TreeView for Demo {
        fn show(&mut self, ui: &mut Ui<'_>) {
            column().padding(16.).gap(12.).size_full().show(ui, |ui| {
                let label = if self.shown { "Hide page" } else { "Show page" };
                if button(label).show(ui).clicked() {
                    self.shown = !self.shown;
                }
                if self.shown
                    && let Some(view) = self.slot.get()
                {
                    web_view(view)
                        .aria_label("Browser preview")
                        .width_full()
                        .grow(1.)
                        .radius(16.)
                        .show(ui, |ui| {
                            if self.overlay {
                                row()
                                    .absolute(260., 14.)
                                    .padding(8.)
                                    .radius(8.)
                                    .background(Color::Accent)
                                    .show(ui, |ui| {
                                        text("Plico overlay").color(Color::OnAccent).show(ui);
                                    });
                            }
                        });
                }
                let overlay_label = if self.overlay {
                    "Hide overlay"
                } else {
                    "Show overlay"
                };
                if button(overlay_label).show(ui).clicked() {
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
        let source = TreeSource::new(Demo {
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
    all(target_os = "macos", feature = "macos-webview"),
    all(target_os = "windows", feature = "windows-webview"),
    all(target_os = "linux", feature = "linux-webview")
))]
fn main() -> Result<(), plico_desktop::DesktopError> {
    app::run()
}

#[cfg(not(any(
    all(target_os = "macos", feature = "macos-webview"),
    all(target_os = "windows", feature = "windows-webview"),
    all(target_os = "linux", feature = "linux-webview")
)))]
fn main() {
    eprintln!(
        "Enable the platform WebView feature: macos-webview, windows-webview or linux-webview."
    );
}
