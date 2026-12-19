use std::sync::{Arc, Mutex};

use tyle::{Callback, Input, Module, Read, Runtime, Trap, Tyle, Vm};

use crate::{
    FUEL, ScriptError,
    content::{Content, ContentBuilder, UiBuilder},
};

#[derive(Default)]
struct Session {
    builder: Option<ContentBuilder>,
    error: Option<ScriptError>,
}

impl Session {
    fn edit(
        &mut self,
        operation: impl FnOnce(&mut ContentBuilder) -> Result<(), ScriptError>,
    ) -> Result<(), Trap> {
        let result = self
            .builder
            .as_mut()
            .ok_or_else(|| ScriptError::invalid("UI declaration outside a frame"))
            .and_then(operation);
        result.map_err(|error| {
            self.error = Some(error);
            Trap::HostError
        })
    }
}

pub(crate) struct Bindings(Arc<Mutex<Session>>);

impl Bindings {
    pub(crate) fn new(
        module: &Module,
        runtime: &mut Runtime<'_>,
        components: &crate::NativeComponents,
    ) -> Result<Self, ScriptError> {
        let shared = Arc::new(Mutex::new(Session::default()));
        let registry = module.registry();
        runtime
            .bind_registry(registry)
            .map_err(ScriptError::entry)?;
        let node = UiBuilder::ty(registry).map_err(ScriptError::entry)?;
        let string = String::ty(registry).map_err(ScriptError::entry)?;
        let boolean = bool::ty(registry).map_err(ScriptError::entry)?;
        let unit = <()>::ty(registry).map_err(ScriptError::entry)?;
        let source = module.clone();
        let session = shared.clone();
        runtime.grant_with_site(
            "__plico_declare",
            &[node, boolean],
            unit,
            1,
            move |heap, args, path| {
                let declaration = UiBuilder::read(Input::new(&source, heap, args[0]))?;
                let container = bool::read(Input::new(&source, heap, args[1]))?;
                session
                    .lock()
                    .map_err(|_| Trap::HostError)?
                    .edit(|builder| builder.declare(path.fingerprint(), declaration, container))?;
                ().write(&source, heap)
            },
        );
        let source = module.clone();
        let session = shared.clone();
        runtime.grant_with_site(
            "__plico_keyed",
            &[string],
            unit,
            1,
            move |heap, args, path| {
                let key = <&str>::read(Input::new(&source, heap, args[0]))?;
                session
                    .lock()
                    .map_err(|_| Trap::HostError)?
                    .edit(|builder| builder.keyed(path.fingerprint(), key))?;
                ().write(&source, heap)
            },
        );
        let source = module.clone();
        let session = shared.clone();
        runtime.grant("__plico_close", &[], unit, 1, move |heap, _| {
            session
                .lock()
                .map_err(|_| Trap::HostError)?
                .edit(ContentBuilder::close)?;
            ().write(&source, heap)
        });
        let bindings = Self(shared);
        components.bind(&bindings, module, runtime)?;
        runtime.link(module).map_err(ScriptError::entry)?;
        Ok(bindings)
    }

    pub(crate) fn bind_native<P: for<'a> Read<'a> + Send + 'static>(
        &self,
        module: &Module,
        runtime: &mut Runtime<'_>,
        index: usize,
        name: &str,
    ) -> Result<(), ScriptError> {
        let source = module.clone();
        let session = self.0.clone();
        let registry = module.registry();
        runtime.grant_with_site(
            &format!("__native_{name}"),
            &[
                P::ty(registry).map_err(ScriptError::entry)?,
                String::ty(registry).map_err(ScriptError::entry)?,
            ],
            <()>::ty(registry).map_err(ScriptError::entry)?,
            1,
            move |heap, args, path| {
                let props = P::read(Input::new(&source, heap, args[0]))?;
                let key = <&str>::read(Input::new(&source, heap, args[1]))?;
                session
                    .lock()
                    .map_err(|_| Trap::HostError)?
                    .edit(|builder| {
                        builder.native(path.fingerprint(), index, key, Box::new(props))
                    })?;
                ().write(&source, heap)
            },
        );
        Ok(())
    }

    pub(crate) fn begin(&self) -> Result<(), ScriptError> {
        let mut session = self
            .0
            .lock()
            .map_err(|_| ScriptError::invalid("UI session unavailable"))?;
        if session.builder.is_some() {
            return Err(ScriptError::invalid("UI frame already active"));
        }
        session.builder = Some(ContentBuilder::default());
        session.error = None;
        Ok(())
    }

    pub(crate) fn finish(&self) -> Result<Content, ScriptError> {
        let mut session = self
            .0
            .lock()
            .map_err(|_| ScriptError::invalid("UI session unavailable"))?;
        let builder = session
            .builder
            .take()
            .ok_or_else(|| ScriptError::invalid("missing UI declaration"))?;
        if let Some(error) = session.error.take() {
            return Err(error);
        }
        builder.finish()
    }

    pub(crate) fn failure(&self, failure: tyle::Failure) -> ScriptError {
        self.0
            .lock()
            .ok()
            .and_then(|mut session| session.error.take())
            .unwrap_or_else(|| ScriptError::execution(failure))
    }

    pub(crate) fn render<S: Tyle>(
        &self,
        module: &Module,
        vm: &mut Vm<'_, '_>,
        view: &Callback<(S,), ()>,
        state: S,
    ) -> Result<Content, ScriptError> {
        self.begin()?;
        module
            .with_schema_cache(|| view.call(vm, (state,), FUEL))
            .map_err(|failure| self.failure(failure))?;
        self.finish()
    }
}
