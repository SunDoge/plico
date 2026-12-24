//! Per-view native extensions. Only owned props cross the VM boundary.
//! Renderers can capture UI-thread resources and never run inside the VM.
use std::{any::Any, rc::Rc};

use plico_tree::prelude::Ui;
#[cfg(feature = "compiler")]
use tyle::Tyle;
use tyle::{Module, Read, Runtime};

use crate::{ScriptError, bindings::Bindings};

pub(crate) type Props = Box<dyn Any + Send>;
type Leaf = dyn FnMut(&mut Ui<'_>, &dyn Any) -> Option<String>;
pub(crate) type Container =
    dyn Fn(&mut Ui<'_>, &dyn Any, &mut dyn FnMut(&mut Ui<'_>)) -> Option<String>;
type StyledRenderer = fn(&mut Ui<'_>, &crate::content::UiBuilder, &mut Vec<String>);
enum Renderer {
    Styled(StyledRenderer, #[cfg(feature = "compiler")] &'static str),
    Leaf(Box<Leaf>),
    Container(Rc<Container>),
}
type Binder =
    fn(&Bindings, &Module, &mut Runtime<'_>, usize, &str, bool) -> Result<(), ScriptError>;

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
    #[cfg(feature = "packages")]
    public: fn() -> String,
    render: Renderer,
}

/// The native widgets available to one script. Registrations survive reloads.
#[derive(Default)]
pub struct NativeComponents {
    registrations: Vec<Registration>,
    #[cfg(feature = "packages")]
    public_types: std::collections::BTreeMap<String, String>,
}

impl NativeComponents {
    #[cfg(all(feature = "packages", feature = "bytecode"))]
    pub(crate) fn names(&self) -> impl ExactSizeIterator<Item = &str> {
        self.registrations.iter().map(|entry| entry.name.as_str())
    }

    /// Publish a nested property type in the Plico package prelude.
    /// Single-file hosts discover these types through Tyle::dependencies.
    pub fn expose_type<T: tyle::Tyle>(&mut self) {
        #[cfg(feature = "packages")]
        self.public_types.insert(T::name(), T::public_declaration());
    }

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
        self.insert::<P>(
            name,
            _fields,
            Renderer::Leaf(Box::new(move |ui, props| {
                render(
                    ui,
                    props.downcast_ref::<P>().expect("registered native props"),
                )
            })),
        )
    }

    /// Declare a scoped native host. Its body is retained Tyle content and may
    /// itself contain native controls, including another instance of this host.
    pub fn register_container<P: for<'a> Read<'a> + Send + 'static>(
        &mut self,
        name: &str,
        render: impl Fn(&mut Ui<'_>, &P, &mut dyn FnMut(&mut Ui<'_>)) -> Option<String> + 'static,
    ) -> Result<(), ScriptError> {
        self.insert::<P>(
            name,
            None,
            Renderer::Container(Rc::new(move |ui, props, body| {
                render(
                    ui,
                    props.downcast_ref::<P>().expect("registered native props"),
                    body,
                )
            })),
        )
    }

    pub(crate) fn register_styled(
        &mut self,
        name: &str,
        render: StyledRenderer,
        #[cfg(feature = "compiler")] constructor: &'static str,
    ) -> Result<(), ScriptError> {
        self.insert::<crate::content::UiBuilder>(
            name,
            None,
            Renderer::Styled(
                render,
                #[cfg(feature = "compiler")]
                constructor,
            ),
        )
    }

    fn insert<P: for<'a> Read<'a> + Send + 'static>(
        &mut self,
        name: &str,
        _fields: Option<Fields>,
        render: Renderer,
    ) -> Result<(), ScriptError> {
        if !name.starts_with(|c: char| c.is_ascii_alphabetic())
            || !name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
            || self.registrations.iter().any(|entry| entry.name == name)
        {
            return Err(ScriptError::invalid(
                "invalid or duplicate native component name",
            ));
        }
        self.registrations.push(Registration {
            name: name.into(),
            #[cfg(feature = "compiler")]
            schema: tyle::Host::ty::<P>,
            #[cfg(feature = "compiler")]
            fields: _fields,
            #[cfg(feature = "compiler")]
            ty: P::name(),
            bind: Bindings::bind_native::<P>,
            #[cfg(feature = "packages")]
            public: P::public_declaration,
            render,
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
            .registrations
            .iter()
            .filter(|r| !matches!(r.render, Renderer::Styled(..)))
            .fold(tyle::Host::new().ty::<S>(), |host, entry| {
                (entry.schema)(host)
            });
        let mut code = types
            .sdk()
            .map_err(|err| ScriptError::invalid(&err.to_string()))?;
        let mut scopes = String::new();
        self.constructors(&mut code, &mut scopes, "");
        code.push_str(&scopes);
        Ok(code)
    }

    #[cfg(feature = "packages")]
    pub(crate) fn package_sdk(&self, api: &mut String, entry: &mut String) {
        let mut seen = std::collections::HashSet::new();
        for (name, decl) in &self.public_types {
            seen.insert(name);
            api.push_str(decl);
            api.push('\n');
        }
        for registration in &self.registrations {
            if !matches!(registration.render, Renderer::Styled(..)) && seen.insert(&registration.ty)
            {
                api.push_str(&(registration.public)());
                api.push('\n');
            }
        }
        self.constructors(api, entry, "pub ");
    }

    #[cfg(feature = "compiler")]
    fn constructors(&self, code: &mut String, scopes: &mut String, vis: &str) {
        for entry in &self.registrations {
            if let Renderer::Styled(_, constructor) = entry.render {
                code.push_str(&constructor.replace("pub ", vis));
                continue;
            }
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
            let container = matches!(entry.render, Renderer::Container(_));
            let method = if container { "begin" } else { "show" };
            if container {
                scopes.push_str(&format!(
                    r#"
impl Native_{name} {{
    #[trailing]
    fn show(self, #[noescape] children: fn() -> void) -> void {{
        self.begin();
        children();
        __plico_close();
    }}
}}
"#
                ));
            }
            code.push_str(&format!(
                r#"
import fn __native_{name}(props: {ty}, key: str) -> void;
{vis}struct Native_{name} {{ props: {ty}, identity: str }}
{vis}fn {name}({params}) -> Native_{name} {{
    return Native_{name} {{ props: {props}, identity: "" }};
}}
impl Native_{name} {{
    {vis}fn key(self, value: str) -> Native_{name} {{
        return Native_{name} {{ props: self.props, identity: value }};
    }}
    {vis}fn {method}(self) -> void {{ __native_{name}(self.props, self.identity); }}
}}
"#
            ));
        }
    }

    pub(crate) fn bind(
        &self,
        bindings: &Bindings,
        module: &Module,
        runtime: &mut Runtime<'_>,
    ) -> Result<(), ScriptError> {
        for (index, entry) in self.registrations.iter().enumerate() {
            (entry.bind)(
                bindings,
                module,
                runtime,
                index,
                &entry.name,
                matches!(entry.render, Renderer::Container(_)),
            )?;
        }
        Ok(())
    }

    pub(crate) fn container(&self, index: usize) -> Option<Rc<Container>> {
        match &self.registrations[index].render {
            Renderer::Container(render) => Some(render.clone()),
            Renderer::Leaf(_) | Renderer::Styled(..) => None,
        }
    }

    pub(crate) fn show(
        &mut self,
        index: usize,
        ui: &mut Ui<'_>,
        props: &dyn Any,
        actions: &mut Vec<String>,
    ) -> Option<String> {
        match &mut self.registrations[index].render {
            Renderer::Styled(render, ..) => {
                render(
                    ui,
                    props.downcast_ref().expect("registered builder props"),
                    actions,
                );
                None
            }
            Renderer::Leaf(render) => render(ui, props),
            Renderer::Container(_) => unreachable!(),
        }
    }
}
