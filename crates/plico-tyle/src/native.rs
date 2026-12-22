//! Per-view native extensions. Only owned props cross the VM boundary.
//! Renderers can capture UI-thread resources and never run inside the VM.
use std::any::Any;

use plico_tree::prelude::Ui;
#[cfg(feature = "compiler")]
use tyle::Tyle;
use tyle::{Module, Read, Runtime};

use crate::{ScriptError, bindings::Bindings};

pub(crate) type Props = Box<dyn Any + Send>;
type Renderer = dyn FnMut(&mut Ui<'_>, &dyn Any) -> Option<String>;
type Binder = fn(&Bindings, &Module, &mut Runtime<'_>, usize, &str) -> Result<(), ScriptError>;

#[doc(hidden)]
pub type Fields = &'static [(&'static str, fn() -> String)];

struct Registration {
    name: String,
    #[cfg(feature = "compiler")]
    schema: fn(tyle::Host) -> tyle::Host,
    #[cfg(feature = "compiler")]
    fields: Option<Fields>,
    #[cfg(feature = "compiler")]
    ty: String,
    bind: Binder,
    render: Box<Renderer>,
}

/// The native widgets available to one script. Registrations survive reloads.
#[derive(Default)]
pub struct NativeComponents(Vec<Registration>);

impl NativeComponents {
    /// Expose `name(props).show()`. The callback runs during ordinary tree
    /// declaration and can return an action for the script's update function.
    pub fn register<P: for<'a> Read<'a> + Send + 'static>(
        &mut self,
        name: &str,
        render: impl FnMut(&mut Ui<'_>, &P) -> Option<String> + 'static,
    ) -> Result<(), ScriptError> {
        self.register_fields(name, None, render)
    }

    #[doc(hidden)]
    pub fn register_fields<P: for<'a> Read<'a> + Send + 'static>(
        &mut self,
        name: &str,
        _fields: Option<Fields>,
        mut render: impl FnMut(&mut Ui<'_>, &P) -> Option<String> + 'static,
    ) -> Result<(), ScriptError> {
        if !name.starts_with(|c: char| c.is_ascii_alphabetic())
            || !name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
            || self.0.iter().any(|entry| entry.name == name)
        {
            return Err(ScriptError::invalid(
                "invalid or duplicate native component name",
            ));
        }
        self.0.push(Registration {
            name: name.into(),
            #[cfg(feature = "compiler")]
            schema: tyle::Host::ty::<P>,
            #[cfg(feature = "compiler")]
            fields: _fields,
            #[cfg(feature = "compiler")]
            ty: P::name(),
            bind: Bindings::bind_native::<P>,
            render: Box::new(move |ui, props| {
                render(
                    ui,
                    props.downcast_ref::<P>().expect("registered native props"),
                )
            }),
        });
        Ok(())
    }

    #[cfg(feature = "compiler")]
    pub fn panel<S: Tyle>(
        self,
        source: &str,
        snapshot: S,
    ) -> Result<crate::ScriptPanel<S>, ScriptError> {
        crate::ScriptPanel::from_module(self.compile_module::<S>(source)?, snapshot, self)
    }

    #[cfg(feature = "compiler")]
    pub fn compile<S: Tyle + Clone + for<'a> Read<'a>>(
        self,
        source: &str,
        state: S,
    ) -> Result<crate::ScriptView<S>, ScriptError> {
        crate::ScriptView::from_module(self.compile_module::<S>(source)?, state, self)
    }

    /// Compile the complete UI and native schemas on the build host.
    #[cfg(feature = "compiler")]
    pub fn compile_module<S: Tyle>(&self, source: &str) -> Result<Module, ScriptError> {
        crate::compile_module(source, &self.sdk::<S>()?)
    }

    /// Tyle declarations for the snapshot and registered native controls.
    #[cfg(feature = "compiler")]
    pub fn sdk<S: Tyle>(&self) -> Result<String, ScriptError> {
        let types = self
            .0
            .iter()
            .fold(tyle::Host::new().ty::<S>(), |host, entry| {
                (entry.schema)(host)
            });
        let mut code = types
            .sdk()
            .map_err(|err| ScriptError::invalid(&err.to_string()))?;
        for entry in &self.0 {
            let name = &entry.name;
            let ty = &entry.ty;
            let (params, props) = if let Some(fields) = entry.fields {
                let params = fields
                    .iter()
                    .map(|(field, kind)| format!("{field}: {}", kind()))
                    .collect::<Vec<_>>()
                    .join(", ");
                let values = fields
                    .iter()
                    .map(|(field, _)| format!("{field}: {field}"))
                    .collect::<Vec<_>>()
                    .join(", ");
                (params, format!("{ty} {{ {values} }}"))
            } else {
                (format!("props: {ty}"), "props".into())
            };
            code.push_str(&format!(
                r#"
import fn __native_{name}(props: {ty}, key: str) -> void;
struct Native_{name} {{ props: {ty}, identity: str }}
fn {name}({params}) -> Native_{name} {{
    return Native_{name} {{ props: {props}, identity: "" }};
}}
impl Native_{name} {{
    fn key(self, value: str) -> Native_{name} {{
        return Native_{name} {{ props: self.props, identity: value }};
    }}
    fn show(self) -> void {{ __native_{name}(self.props, self.identity); }}
}}
"#
            ));
        }
        Ok(code)
    }

    pub(crate) fn bind(
        &self,
        bindings: &Bindings,
        module: &Module,
        runtime: &mut Runtime<'_>,
    ) -> Result<(), ScriptError> {
        for (index, entry) in self.0.iter().enumerate() {
            (entry.bind)(bindings, module, runtime, index, &entry.name)?;
        }
        Ok(())
    }

    pub(crate) fn show(
        &mut self,
        index: usize,
        ui: &mut Ui<'_>,
        props: &dyn Any,
    ) -> Option<String> {
        (self.0[index].render)(ui, props)
    }
}
