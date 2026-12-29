use crate::{Bindings, Content, FUEL, MAX_DEPTH, NativeComponents, ScriptError};
use plico_tree::prelude::*;
use tyle::{
    Callback, Module, Read, Tyle, Vm,
    vm::{Frame, Slot},
};

struct Program<S> {
    cache: crate::memo::MemoCache,
    module: Module,
    view: Callback<(S,), ()>,
    slots: Vec<Slot>,
    frames: Vec<Frame>,
}

impl<S: Tyle> Program<S> {
    fn new(module: Module) -> Result<Self, ScriptError> {
        let view = module.function("view").map_err(ScriptError::entry)?;
        let slots = module
            .slots_for_depth(MAX_DEPTH)
            .ok_or_else(|| ScriptError::invalid("workspace size overflow"))?;
        Ok(Self {
            cache: Default::default(),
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
        let content =
            bindings.render(&self.module, &mut vm, &self.view, snapshot, &mut self.cache)?;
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
    #[cfg(feature = "compiler")]
    pub fn compile(source: &str, snapshot: S) -> Result<Self, ScriptError> {
        NativeComponents::default().panel(source, snapshot)
    }

    pub fn from_module(
        module: Module,
        snapshot: S,
        components: NativeComponents,
    ) -> Result<Self, ScriptError> {
        let mut program = Program::new(module)?;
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

    #[cfg(feature = "compiler")]
    pub fn reload(&mut self, source: &str, snapshot: S) -> Result<(), ScriptError> {
        self.reload_with(
            self.components.compile_module::<S>(source)?,
            snapshot,
            |_| Ok(()),
        )
    }

    #[cfg(feature = "compiler")]
    fn reload_with<R>(
        &mut self,
        module: Module,
        snapshot: S,
        validate: impl FnOnce(&Module) -> Result<R, ScriptError>,
    ) -> Result<R, ScriptError> {
        let mut candidate = Program::new(module)?;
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
    theme: Theme,
    panel: ScriptPanel<S>,
    update: Callback<(S, String), S>,
    state: S,
    error: Option<ScriptError>,
}

impl<S: Tyle + Clone + for<'a> Read<'a>> ScriptView<S> {
    #[cfg(feature = "compiler")]
    pub fn compile(source: &str, state: S) -> Result<Self, ScriptError> {
        NativeComponents::default().compile(source, state)
    }

    pub fn from_module(
        module: Module,
        state: S,
        components: NativeComponents,
    ) -> Result<Self, ScriptError> {
        let panel = ScriptPanel::from_module(module, state.clone(), components)?;
        let update = panel
            .program
            .module
            .function("update")
            .map_err(ScriptError::entry)?;
        Ok(Self {
            theme: Theme::light(),
            panel,
            update,
            state,
            error: None,
        })
    }

    /// Set the root view's theme. Inline components inherit their enclosing UI's theme.
    pub fn with_theme(mut self, theme: Theme) -> Self {
        self.theme = theme;
        self
    }

    /// Mount inline using the enclosing Rust component's call-site identity.
    pub fn component(&mut self) -> impl Component<Response = ()> + '_ {
        component_view(|ui| TreeView::show(self, ui))
    }

    /// Run a host reducer after the last script action, before declaring the next UI.
    /// Returns the reducer's effect only when the new state and UI both commit.
    /// No actions or a failed batch returns None. Inspect error() for failures.
    pub fn component_with<'a, R: 'a>(
        &'a mut self,
        reduce: impl FnOnce(&mut S) -> R + 'a,
    ) -> impl Component<Response = Option<R>> + 'a {
        component_view(move |ui| self.mount_with(ui, reduce))
    }

    fn mount_with<R>(&mut self, ui: &mut Ui<'_>, reduce: impl FnOnce(&mut S) -> R) -> Option<R> {
        let actions = self.panel.mount(ui);
        if actions.is_empty() {
            return None;
        }
        ui.request_rebuild();
        match self.dispatch_batch_with(actions, reduce) {
            Ok(effect) => effect,
            Err(error) => {
                self.error = Some(error);
                None
            }
        }
    }

    /// Validate a replacement module against the current state before publishing it.
    /// Schedule a host rebuild on success, just as for a Rust state change.
    #[cfg(feature = "compiler")]
    pub fn reload(&mut self, source: &str) -> Result<(), ScriptError> {
        self.replace_module(self.panel.components.compile_module::<S>(source)?)
    }

    #[cfg(feature = "compiler")]
    pub(crate) fn replace_module(&mut self, module: Module) -> Result<(), ScriptError> {
        self.update = self
            .panel
            .reload_with(module, self.state.clone(), |module| {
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

    plico::field_getters! {
        (&self);
        state: &S => &self.state,
        error: Option<&ScriptError> => self.error.as_ref(),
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
        self.dispatch_batch_with(actions, |_| ()).map(|_| ())
    }

    /// Fold host changes into the same declaration as the script updates.
    /// Keep the reducer free of side effects. Return work to start after a
    /// successful commit, since view validation can still reject the snapshot.
    pub fn dispatch_batch_with<R>(
        &mut self,
        actions: impl IntoIterator<Item = String>,
        reduce: impl FnOnce(&mut S) -> R,
    ) -> Result<Option<R>, ScriptError> {
        let mut actions = actions.into_iter().peekable();
        if actions.peek().is_none() {
            return Ok(None);
        }
        let (content, (state, effect)) =
            self.panel.program.render(&self.panel.components, |vm| {
                let mut state = self.state.clone();
                for action in actions {
                    state = self
                        .update
                        .call(vm, (state, action), FUEL)
                        .map_err(ScriptError::execution)?;
                }
                let effect = reduce(&mut state);
                Ok((state.clone(), (state, effect)))
            })?;
        self.error = None;
        self.state = state;
        self.panel.content = content;
        Ok(Some(effect))
    }
}

impl<S: Tyle + Clone + for<'a> Read<'a>> TreeView for ScriptView<S> {
    fn theme(&self) -> Theme {
        self.theme
    }

    fn show(&mut self, ui: &mut Ui<'_>) {
        self.mount_with(ui, |_| ());
    }
}
