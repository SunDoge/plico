//! Rune test scripts driven by Plico's renderer-independent Tester.
mod fixture;
mod session;

use rune::{
    Context, Diagnostics, Source, Sources, Value, Vm, runtime::GeneratorState, termcolor::NoColor,
};
use snafu::{ResultExt, Snafu};
use std::sync::Arc;

pub use plico_macros::script_fixture;
pub use rune;

#[doc(hidden)]
pub mod __private {
    pub use crate::fixture::Fixture;
    pub use inventory::submit;
}

#[derive(Debug, Snafu)]
pub enum Error {
    #[snafu(display("could not register Rune test bindings: {source}"))]
    Registration { source: rune::ContextError },
    #[snafu(display("could not allocate Rune test state: {source}"))]
    Allocation { source: rune::alloc::Error },
    #[snafu(display("could not compile {name}\n{diagnostics}"))]
    Compile { name: String, diagnostics: String },
    #[snafu(display("Rune test {name} failed\n{diagnostics}"))]
    Execution { name: String, diagnostics: String },
    #[snafu(display("Rune test yielded a value without a host handler"))]
    UnexpectedYield,
}

/// Holds the native bindings across runs. Every run compiles the supplied text
/// and starts a fresh VM and fixture state.
pub struct Runner {
    context: Context,
    runtime: Arc<rune::runtime::RuntimeContext>,
}

impl Runner {
    pub fn new() -> Result<Self, Error> {
        Self::with_modules([])
    }

    /// Install application-owned Rust functions, including async functions,
    /// before compiling scripts.
    pub fn with_modules(modules: impl IntoIterator<Item = rune::Module>) -> Result<Self, Error> {
        let mut context = Context::with_default_modules().context(RegistrationSnafu)?;
        context
            .install(session::module().context(RegistrationSnafu)?)
            .context(RegistrationSnafu)?;
        for module in modules {
            context.install(module).context(RegistrationSnafu)?;
        }
        let runtime = Arc::new(context.runtime().context(AllocationSnafu)?);
        Ok(Self { context, runtime })
    }

    /// Execute the script's public main function, awaiting native futures.
    pub async fn run(&self, name: &str, script: &str) -> Result<Value, Error> {
        self.run_with_yields(name, script, |_| Err(Error::UnexpectedYield))
            .await
    }

    /// Execute a script and send the host's reply back into each explicit yield.
    pub async fn run_with_yields(
        &self,
        name: &str,
        script: &str,
        mut on_yield: impl FnMut(Value) -> Result<Value, Error>,
    ) -> Result<Value, Error> {
        let mut sources = Sources::new();
        sources
            .insert(Source::new(name, script).context(AllocationSnafu)?)
            .context(AllocationSnafu)?;
        let mut diagnostics = Diagnostics::new();
        let unit = rune::prepare(&mut sources)
            .with_context(&self.context)
            .with_diagnostics(&mut diagnostics)
            .build()
            .map_err(|error| {
                let mut output = NoColor::new(Vec::new());
                let diagnostics = if diagnostics.emit(&mut output, &sources).is_ok()
                    && !output.get_ref().is_empty()
                {
                    String::from_utf8_lossy(output.get_ref()).into_owned()
                } else {
                    error.to_string()
                };
                Error::Compile {
                    name: name.into(),
                    diagnostics,
                }
            })?;
        let execution_error = |error: rune::runtime::VmError| {
            let mut output = NoColor::new(Vec::new());
            let diagnostics = if error.emit(&mut output, &sources).is_ok() {
                String::from_utf8_lossy(output.get_ref()).into_owned()
            } else {
                error.to_string()
            };
            Error::Execution {
                name: name.into(),
                diagnostics,
            }
        };
        let mut vm = Vm::new(self.runtime.clone(), Arc::new(unit));
        let mut execution = vm.execute(["main"], ()).map_err(execution_error)?;
        let mut state = execution
            .async_resume()
            .await
            .into_result()
            .map_err(execution_error)?;
        loop {
            match state {
                GeneratorState::Complete(value) => return Ok(value),
                GeneratorState::Yielded(value) => {
                    let reply = on_yield(value)?;
                    state = execution
                        .async_resume_with(reply)
                        .await
                        .into_result()
                        .map_err(execution_error)?;
                }
            }
        }
    }
}
