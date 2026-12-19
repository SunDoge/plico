use crate::{Bindings, Content, FUEL, MAX_DEPTH, NativeComponents, ScriptError, compile_module};
use plico_tree::prelude::*;
use tyle::{
    Callback, Module, Read, Tyle, Vm,
    vm::{Frame, Slot},
};

struct Program<S> {
    module: Module,
    view: Callback<(S,), ()>,
    slots: Vec<Slot>,
    frames: Vec<Frame>,
}

impl<S: Tyle> Program<S> {
    fn compile(source: &str, components: &NativeComponents) -> Result<Self, ScriptError> {
        let module = compile_module(source, &components.declarations::<S>())?;
        let view = module.function("view").map_err(ScriptError::entry)?;
        let slots = module
            .slots_for_depth(MAX_DEPTH)
            .ok_or_else(|| ScriptError::invalid("workspace size overflow"))?;
        Ok(Self {
            module,
            view,
            slots: vec![Slot::default(); slots],
            frames: vec![Frame::default(); MAX_DEPTH],
        })
    }

    fn render<R>(
        &mut self,
        components: &NativeComponents,
        prepare: impl FnOnce(&mut Vm<'_, '_>) -> Result<(S, R), ScriptError>,
    ) -> Result<(Content, R), ScriptError> {
        let mut vm = Vm::new(&self.module, &mut self.slots, &mut self.frames);
        vm.runtime.heap.enable_incremental_gc();
        vm.set_auto_gc(true);
        let bindings = Bindings::new(&self.module, &mut vm.runtime, components)?;
        let (snapshot, result) = prepare(&mut vm)?;
        let content = bindings.render(&self.module, &mut vm, &self.view, snapshot)?;
        Ok((content, result))
    }

    fn snapshot(
        &mut self,
        components: &NativeComponents,
        snapshot: S,
    ) -> Result<Content, ScriptError> {
        self.render(components, |_| Ok((snapshot, ())))
            .map(|(content, ())| content)
    }
}

/// A Rust-controlled subtree. Only explicit snapshot changes run Tyle.
/// Mounting replays the last valid declarations and returns actions to Rust.
pub struct ScriptPanel<S> {
    program: Program<S>,
    components: NativeComponents,
    content: Content,
}

impl<S: Tyle> ScriptPanel<S> {
    pub fn compile(source: &str, snapshot: S) -> Result<Self, ScriptError> {
        NativeComponents::default().panel(source, snapshot)
    }

    pub(crate) fn with_components(
        source: &str,
        snapshot: S,
        components: NativeComponents,
    ) -> Result<Self, ScriptError> {
        let mut program = Program::compile(source, &components)?;
        let content = program.snapshot(&components, snapshot)?;
        Ok(Self {
            program,
            components,
            content,
        })
    }

    pub fn set_snapshot(&mut self, snapshot: S) -> Result<(), ScriptError> {
        self.content = self.program.snapshot(&self.components, snapshot)?;
        Ok(())
    }

    pub fn reload(&mut self, source: &str, snapshot: S) -> Result<(), ScriptError> {
        self.reload_with(source, snapshot, |_| Ok(()))
    }

    fn reload_with<R>(
        &mut self,
        source: &str,
        snapshot: S,
        validate: impl FnOnce(&Module) -> Result<R, ScriptError>,
    ) -> Result<R, ScriptError> {
        let mut candidate = Program::compile(source, &self.components)?;
        let result = validate(&candidate.module)?;
        let content = candidate.snapshot(&self.components, snapshot)?;
        self.program = candidate;
        self.content = content;
        Ok(result)
    }

    pub fn component(&mut self) -> impl Component<Response = Vec<String>> + '_ {
        component_view(|ui| self.mount(ui))
    }

    fn mount(&mut self, ui: &mut Ui<'_>) -> Vec<String> {
        let mut actions = Vec::new();
        self.content.show(ui, &mut self.components, &mut actions);
        actions
    }
}
/// A typed application whose view and state transitions are implemented in Tyle.
/// The last valid declaration is retained between inputs and on script failure.
pub struct ScriptView<S> {
    panel: ScriptPanel<S>,
    update: Callback<(S, String), S>,
    state: S,
    error: Option<ScriptError>,
}

impl<S: Tyle + Clone + for<'a> Read<'a>> ScriptView<S> {
    pub fn compile(source: &str, state: S) -> Result<Self, ScriptError> {
        NativeComponents::default().compile(source, state)
    }

    pub(crate) fn with_components(
        source: &str,
        state: S,
        components: NativeComponents,
    ) -> Result<Self, ScriptError> {
        let panel = components.panel(source, state.clone())?;
        let update = panel
            .program
            .module
            .function("update")
            .map_err(ScriptError::entry)?;
        Ok(Self {
            panel,
            update,
            state,
            error: None,
        })
    }

    /// Mount inline using the enclosing Rust component's call-site identity.
    pub fn component(&mut self) -> impl Component<Response = ()> + '_ {
        component_view(|ui| TreeView::show(self, ui))
    }

    /// Validate a replacement module against the current state before publishing it.
    /// Schedule a host rebuild on success, just as for a Rust state change.
    pub fn reload(&mut self, source: &str) -> Result<(), ScriptError> {
        self.update = self
            .panel
            .reload_with(source, self.state.clone(), |module| {
                module.function("update").map_err(ScriptError::entry)
            })?;
        self.error = None;
        Ok(())
    }

    /// Publish a host snapshot without synthesizing a user action.
    pub fn set_state(&mut self, state: S) -> Result<(), ScriptError> {
        self.panel.set_snapshot(state.clone())?;
        self.state = state;
        self.error = None;
        Ok(())
    }

    pub fn state(&self) -> &S {
        &self.state
    }
    pub fn error(&self) -> Option<&ScriptError> {
        self.error.as_ref()
    }

    pub fn dispatch(&mut self, action: String) -> Result<(), ScriptError> {
        self.dispatch_batch(std::iter::once(action))
    }

    /// Apply state transitions in order and declare the final UI only once.
    /// Neither the state nor the content is committed if the batch fails.
    pub fn dispatch_batch(
        &mut self,
        actions: impl IntoIterator<Item = String>,
    ) -> Result<(), ScriptError> {
        let mut actions = actions.into_iter().peekable();
        if actions.peek().is_none() {
            return Ok(());
        }
        let (content, state) = self.panel.program.render(&self.panel.components, |vm| {
            let mut state = self.state.clone();
            for action in actions {
                state = self
                    .update
                    .call(vm, (state, action), FUEL)
                    .map_err(ScriptError::execution)?;
            }
            Ok((state.clone(), state))
        })?;
        self.error = None;
        self.state = state;
        self.panel.content = content;
        Ok(())
    }
}

impl<S: Tyle + Clone + for<'a> Read<'a>> TreeView for ScriptView<S> {
    fn show(&mut self, ui: &mut Ui<'_>) {
        let actions = self.panel.mount(ui);
        if !actions.is_empty() {
            self.error = self.dispatch_batch(actions).err();
            ui.request_rebuild();
        }
    }
}
