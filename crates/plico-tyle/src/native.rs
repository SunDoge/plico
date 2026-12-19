//! Per-view native extensions. Only owned props cross the VM boundary.
//! Renderers can capture UI-thread resources and never run inside the VM.
use std::any::Any;

use plico_tree::prelude::Ui;
use tyle::{Module, Read, Runtime, Tyle};

use crate::{ScriptError, ScriptView, bindings::Bindings};

pub(crate) type Props = Box<dyn Any + Send>;
type Renderer = dyn FnMut(&mut Ui<'_>, &dyn Any) -> Option<String>;
type Binder = fn(&Bindings, &Module, &mut Runtime<'_>, usize, &str) -> Result<(), ScriptError>;

struct Registration {
    name: String,
    schema: String,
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
            schema: P::declaration(),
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

    pub fn panel<S: Tyle>(
        self,
        source: &str,
        snapshot: S,
    ) -> Result<crate::ScriptPanel<S>, ScriptError> {
        crate::ScriptPanel::with_components(source, snapshot, self)
    }

    pub fn compile<S: Tyle + Clone + for<'a> Read<'a>>(
        self,
        source: &str,
        state: S,
    ) -> Result<ScriptView<S>, ScriptError> {
        ScriptView::with_components(source, state, self)
    }

    pub(crate) fn declarations<S: Tyle>(&self) -> String {
        let state = S::declaration();
        let mut code = state.clone();
        for (index, entry) in self.0.iter().enumerate() {
            if entry.schema != state && !self.0[..index].iter().any(|r| r.schema == entry.schema) {
                code.push('\n');
                code.push_str(&entry.schema);
            }
            let name = &entry.name;
            let ty = &entry.ty;
            code.push_str(&format!(
                r#"
import fn __native_{name}(props: {ty}, key: str) -> void;
struct Native_{name} {{ props: {ty}, identity: str }}
fn {name}(props: {ty}) -> Native_{name} {{
    return Native_{name} {{ props: props, identity: "" }};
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
        code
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
