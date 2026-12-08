use crate::WebHost;
use js_sys::Function;
use plico_tree::prelude::*;
use serde_json::json;
use wasm_bindgen::prelude::*;
use web_demo::protocol::{CAPACITY, Frame, Input, Node, Reply, ServiceSnapshot, Widget};

struct RemoteView {
    module: Function,
    frame: Frame,
    services: ServiceSnapshot,
    pending: Vec<u32>,
    dirty: bool,
    reloads: u64,
    calls: u64,
    input_bytes: u64,
    output_bytes: u64,
    module_error: Option<String>,
}

impl RemoteView {
    fn new(module: Function) -> Result<Self, JsValue> {
        let services = ServiceSnapshot {
            instance: 1,
            progress: 0,
        };
        let (reply, input, output) = call(
            &module,
            &Input {
                services: services.clone(),
                ..Default::default()
            },
        )?;
        Ok(Self {
            module,
            frame: reply.resolve(None, &[]).map_err(err)?,
            services,
            pending: Vec::new(),
            dirty: false,
            reloads: 0,
            calls: 1,
            input_bytes: input as u64,
            output_bytes: output as u64,
            module_error: None,
        })
    }

    fn request(&self) -> Input {
        Input {
            state: self.frame.state.clone(),
            services: self.services.clone(),
            ..Default::default()
        }
    }

    fn invoke(&mut self, module: &Function, request: &Input) -> Result<Reply, JsValue> {
        let (reply, input, output) = call(module, request)?;
        self.calls += 1;
        self.input_bytes += input as u64;
        self.output_bytes += output as u64;
        Ok(reply)
    }

    fn activate(&mut self, module: Function) -> Result<(), JsValue> {
        let request = self.request();
        let frame = self
            .invoke(&module, &request)?
            .resolve(None, &[])
            .map_err(err)?;
        self.module = module;
        self.accept(frame);
        self.reloads += 1;
        Ok(())
    }

    fn accept(&mut self, frame: Frame) {
        self.frame = frame;
        self.dirty = false;
        self.module_error = None;
    }

    fn update(&mut self, mut request: Input) -> bool {
        request.base = Some(self.frame.revision);
        let module = self.module.clone();
        let result = self.invoke(&module, &request).and_then(|reply| {
            if !request.key_events.is_empty() && !reply.key_handled {
                return Ok(None);
            }
            reply
                .resolve(request.base, &self.frame.nodes)
                .map(Some)
                .map_err(err)
        });
        match result {
            Ok(Some(frame)) => {
                self.accept(frame);
                true
            }
            Ok(None) => false,
            Err(error) => {
                self.module_error = Some(format!("{error:?}"));
                self.dirty = false;
                false
            }
        }
    }
}

impl TreeView for RemoteView {
    fn on_unhandled_key(&mut self, key: &plico::KeyEvent, _now: std::time::Duration) -> bool {
        let mut request = self.request();
        request.key_events.push(key.clone());
        self.update(request)
    }

    fn show(&mut self, ui: &mut Ui<'_>) {
        if self.dirty {
            self.update(self.request());
        }
        replay(
            ui,
            &mut self.frame.nodes.iter().peekable(),
            0,
            &mut self.pending,
        );
    }

    fn commit_declaration(&mut self) -> bool {
        if self.pending.is_empty() {
            return false;
        }
        let mut request = self.request();
        request.clicks = std::mem::take(&mut self.pending);
        self.update(request)
    }
}

fn replay(
    ui: &mut Ui<'_>,
    nodes: &mut std::iter::Peekable<std::slice::Iter<'_, Node>>,
    depth: u8,
    clicks: &mut Vec<u32>,
) {
    while nodes.peek().is_some_and(|node| node.depth == depth) {
        let node = nodes.next().expect("peeked node");
        let id = node.id;
        let children = |ui: &mut Ui<'_>| replay(ui, nodes, depth + 1, clicks);
        match &node.widget {
            Widget::Scroll => {
                scroll().key(id).size_full().show(ui, children);
            }
            Widget::Column { padding, gap } => {
                column()
                    .key(id)
                    .width_full()
                    .padding(f32::from(*padding))
                    .gap(f32::from(*gap))
                    .show(ui, children);
            }
            Widget::Row { gap } => {
                row().key(id).gap(f32::from(*gap)).show(ui, children);
            }
            Widget::Text { value, size } => {
                text(value.as_str())
                    .key(id)
                    .font_size(f32::from(*size))
                    .show(ui);
            }
            Widget::Svg { source, size } => {
                svg_source(source.as_str())
                    .key(id)
                    .size(f32::from(*size), f32::from(*size))
                    .show(ui);
            }
            Widget::Button { label } => {
                if button(label.as_str()).key(id).show(ui).clicked() {
                    clicks.push(id);
                }
            }
        }
    }
}

fn call(module: &Function, request: &Input) -> Result<(Reply, usize, usize), JsValue> {
    let input = rkyv::to_bytes::<rkyv::rancor::Error>(request).map_err(err)?;
    if input.len() > CAPACITY {
        return Err(err("UI request exceeds buffer capacity"));
    }
    let value = module.call1(&JsValue::NULL, &js_sys::Uint8Array::from(input.as_slice()))?;
    let output = value
        .dyn_into::<js_sys::Uint8Array>()
        .map_err(|_| err("UI module must return bytes"))?;
    if output.length() as usize > CAPACITY {
        return Err(err("UI reply exceeds buffer capacity"));
    }
    let bytes = output.to_vec();
    let frame = rkyv::from_bytes::<Reply, rkyv::rancor::Error>(&bytes).map_err(err)?;
    Ok((frame, input.len(), bytes.len()))
}
fn err(message: impl std::fmt::Display) -> JsValue {
    JsValue::from_str(&message.to_string())
}

/// Independently instantiated UI module with a retained browser host.
#[wasm_bindgen]
pub struct SplitHost {
    host: WebHost<TreeSource<RemoteView>>,
    font_loads: u64,
}
#[wasm_bindgen]
impl SplitHost {
    pub fn abi_version() -> u32 {
        web_demo::protocol::ABI
    }
    pub fn buffer_capacity() -> usize {
        CAPACITY
    }
    pub async fn create(
        canvas: web_sys::HtmlCanvasElement,
        module: Function,
    ) -> Result<Self, JsValue> {
        use plico_renderer::FrameSource;
        let clock = plico::VirtualClock::default();
        let mut source = TreeSource::with_clock(RemoteView::new(module)?, clock.clone());
        source.set_semantics_enabled(true);
        Ok(Self {
            host: WebHost::with_source(
                canvas,
                source,
                clock,
                plico_wgpu::web::BrowserBackend::Auto,
            )
            .await?,
            font_loads: 0,
        })
    }
    pub fn load_font(&mut self, bytes: Vec<u8>) {
        self.host.load_font(bytes);
        self.font_loads += 1;
    }
    pub fn activate(&mut self, module: Function) -> Result<(), JsValue> {
        self.host.source.view_mut().activate(module)?;
        self.host.source.request_rebuild();
        Ok(())
    }
    pub fn advance_service(&mut self) {
        self.host.source.update(|view| {
            view.services.progress += 1;
            view.dirty = true;
        });
    }
    pub fn stats(&self) -> String {
        let view = self.host.source.view();
        serde_json::to_string(&json!({
            "state": view.frame.state.decode::<serde_json::Value>().ok(),
            "state_bytes": view.frame.state,
            "reset": view.frame.reset,
            "error": view.module_error,
            "reloads": view.reloads,
            "calls": view.calls,
            "input_bytes": view.input_bytes,
            "output_bytes": view.output_bytes,
            "font_loads": self.font_loads,
            "text_cache": self.host.text.cache_entries(),
            "service": view.services,
            "nodes": view.frame.nodes.len(),
            "created": self.host.source.tree.last_created_nodes(),
        }))
        .unwrap()
    }
    pub fn semantics(&mut self) -> String {
        let snapshot = self.host.source.semantics();
        serde_json::to_string(
            &snapshot
                .nodes
                .iter()
                .map(|node| {
                    json!({
                        "label": node.label,
                        "bounds": node.bounds,
                        "role": format!("{:?}", node.role),
                    })
                })
                .collect::<Vec<_>>(),
        )
        .unwrap()
    }
}

crate::browser::export_input_bindings!(SplitHost);
