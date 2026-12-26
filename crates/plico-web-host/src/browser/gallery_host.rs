use super::{InputAnchor, WebHost, error};
use plico::VirtualClock;
use plico_renderer::{EventResponse, FrameSource, SemanticSnapshot, UiEvent, WidgetImePurpose};
use plico_tree::TreeSource;
use std::sync::Arc;
use wasm_bindgen::prelude::*;

enum GalleryHost {
    #[cfg(feature = "gallery")]
    Full(Box<WebHost<TreeSource<gallery::retained_gallery::RetainedGallery>>>),
    Tree(Box<WebHost<TreeSource<gallery::component_preview::PreviewView>>>),
}

macro_rules! forward_web_host {
    ($($name:ident($this:ident : $receiver:ty $(, $arg:ident : $ty:ty)*) $(-> $ret:ty)?;)*) => {
        $(
            fn $name($this: $receiver $(, $arg: $ty)*) $(-> $ret)? {
                match $this {
                    #[cfg(feature = "gallery")]
                    Self::Full(host) => host.$name($($arg),*),
                    Self::Tree(host) => host.$name($($arg),*),
                }
            }
        )*
    };
}

impl GalleryHost {
    forward_web_host! {
        renderer_name(self: &Self) -> &'static str;
        load_font(self: &mut Self, bytes: Vec<u8>);
        dispatch(self: &mut Self, time: f64, event: UiEvent) -> Result<EventResponse, JsValue>;
        frame(self: &mut Self, time: f64, width: u32, height: u32, scale: f64) -> Result<bool, JsValue>;
        selected_text(self: &Self) -> Option<String>;
        next_frame_delay_ms(self: &Self) -> f64;
        pointer(self: &mut Self, time: f64, event: &web_sys::PointerEvent) -> Result<(), JsValue>;
        key(self: &mut Self, time: f64, event: &web_sys::KeyboardEvent) -> Result<bool, JsValue>;
        visibility(self: &mut Self, time: f64, hidden: bool) -> Result<(), JsValue>;
        set_reduced_motion(self: &mut Self, reduced: bool);
        wheel(self: &mut Self, time: f64, event: &web_sys::WheelEvent) -> Result<bool, JsValue>;
        paste(self: &mut Self, time: f64, text: String) -> Result<bool, JsValue>;
        cut_selection(self: &mut Self, time: f64) -> Result<(), JsValue>;
        focus(self: &mut Self, time: f64, focused: bool) -> Result<(), JsValue>;
    }

    fn input_anchor(&self) -> Option<(u64, [f64; 4], WidgetImePurpose)> {
        let state = match self {
            #[cfg(feature = "gallery")]
            Self::Full(host) => host.source.ime_state(),
            Self::Tree(host) => host.source.ime_state(),
        }?;
        Some((state.client_id, state.cursor_area, state.purpose))
    }

    fn semantics(&self) -> Option<Arc<SemanticSnapshot>> {
        match self {
            #[cfg(feature = "gallery")]
            Self::Full(host) => host.source.semantic_snapshot(),
            Self::Tree(host) => host.source.semantic_snapshot(),
        }
    }
}

/// Optional gallery binding; applications can wrap WebHost with their own wasm-bindgen API.
#[cfg(any(feature = "gallery", feature = "component-previews"))]
#[wasm_bindgen]
pub struct Gallery {
    host: GalleryHost,
}
#[cfg(any(feature = "gallery", feature = "component-previews"))]
#[wasm_bindgen]
impl Gallery {
    #[cfg(feature = "wgpu")]
    pub async fn create_wgpu(
        canvas: web_sys::HtmlCanvasElement,
        backend: String,
        preview: Option<String>,
    ) -> Result<Self, JsValue> {
        use plico_wgpu::web::BrowserBackend;
        let backend = match backend.as_str() {
            "auto" => BrowserBackend::Auto,
            "webgpu" => BrowserBackend::WebGpu,
            "webgl" | "webgl2" => BrowserBackend::WebGl,
            _ => return Err(error("unknown browser renderer")),
        };
        let component_preview = preview
            .map(|slug| {
                gallery::component_preview::ComponentPreview::from_slug(&slug)
                    .ok_or_else(|| error("unknown component preview"))
            })
            .transpose()?;
        let clock = VirtualClock::default();
        if let Some(preview) = component_preview {
            let view = preview.tree_view(plico::Theme::light());
            let mut source = TreeSource::with_clock(view, clock.clone());
            source.set_semantics_enabled(true);
            let host = WebHost::with_source(canvas, source, clock, backend).await?;
            return Ok(Self {
                host: GalleryHost::Tree(Box::new(host)),
            });
        }
        #[cfg(feature = "gallery")]
        {
            let view = gallery::retained_gallery::RetainedGallery::default();
            let mut source = TreeSource::with_clock(view, clock.clone());
            source.set_semantics_enabled(true);
            let host = WebHost::with_source(canvas, source, clock, backend).await?;
            Ok(Self {
                host: GalleryHost::Full(Box::new(host)),
            })
        }
        #[cfg(not(feature = "gallery"))]
        Err(error("missing component slug"))
    }
    pub fn renderer_name(&self) -> String {
        self.host.renderer_name().into()
    }
    /// Change the palette in place so controls keep their local state and focus.
    pub fn set_preview_dark(&mut self, dark: bool) {
        let host = match &mut self.host {
            GalleryHost::Tree(host) => host,
            #[cfg(feature = "gallery")]
            GalleryHost::Full(_) => return,
        };
        host.source.update(|view| {
            view.set_theme(if dark {
                plico::Theme::dark()
            } else {
                plico::Theme::light()
            });
        });
    }
    pub fn load_font(&mut self, bytes: Vec<u8>) {
        self.host.load_font(bytes);
    }
    pub fn input_anchor(&self) -> Option<InputAnchor> {
        let (client, [x, y, _, bottom], purpose) = self.host.input_anchor()?;
        Some(InputAnchor {
            client,
            x,
            y,
            height: (bottom - y).max(1.),
            secret: matches!(purpose, WidgetImePurpose::Password | WidgetImePurpose::Pin),
            otp: matches!(purpose, WidgetImePurpose::OneTimeCode { .. }),
            numeric: matches!(purpose, WidgetImePurpose::OneTimeCode { numeric: true }),
        })
    }
    pub fn composition(
        &mut self,
        time: f64,
        client: u64,
        text: String,
        finished: bool,
    ) -> Result<(), JsValue> {
        use plico_renderer::ImeEvent;
        if self.host.input_anchor().map(|(id, _, _)| id) != Some(client) {
            return Ok(());
        }
        let event = match (finished, text.is_empty()) {
            (true, true) => ImeEvent::Disabled,
            (true, false) => ImeEvent::Commit(text),
            (false, _) => ImeEvent::Preedit { text, cursor: None },
        };
        self.host.dispatch(time, UiEvent::Ime(event))?;
        Ok(())
    }
    pub fn text(&mut self, time: f64, text: String) -> Result<(), JsValue> {
        self.host.dispatch(time, UiEvent::TextInput(text))?;
        Ok(())
    }
    pub fn debug_state(&self) -> String {
        #[cfg(feature = "gallery")]
        if let GalleryHost::Full(host) = &self.host {
            let shell = &host.source.view().shell;
            return serde_json::json!({
                "page": shell.navigation.page(),
                "language": shell.navigation.language,
                "dark": shell.dark,
                "large": shell.large,
                "compact": shell.navigation.compact,
            })
            .to_string();
        }
        "{}".to_owned()
    }
    pub fn semantics(&self) -> String {
        let Some(snapshot) = self.host.semantics() else {
            return "[]".to_owned();
        };
        let nodes: Vec<_> = snapshot
            .nodes
            .iter()
            .map(|n| {
                serde_json::json!({
                    "id":n.id, "role":format!("{:?}",n.role), "label":n.label,
                    "bounds":n.bounds, "disabled":n.disabled, "value":n.value,
                    "checked":n.states.checked.map(|state| state.as_str())
                })
            })
            .collect();
        serde_json::to_string(&nodes).unwrap()
    }
}

#[cfg(any(feature = "gallery", feature = "component-previews"))]
export_input_bindings!(Gallery);
