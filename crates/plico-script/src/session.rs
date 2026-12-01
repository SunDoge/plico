use crate::fixture::{Fixture, FixtureView};
use plico_renderer::{SemanticNode, SemanticRole, SemanticToggleState};
use plico_runtime::testing::{Error, Tester};
use rune::{Any, Module, runtime::VmResult};
use std::time::Duration;

#[derive(Any)]
#[rune(item = ::plico)]
struct Session(Tester<FixtureView>);

#[rune::function]
fn mount(name: &str) -> VmResult<Session> {
    let mut matches = inventory::iter::<Fixture>
        .into_iter()
        .filter(|fixture| fixture.name == name);
    let Some(fixture) = matches.next() else {
        return VmResult::panic(format!("unknown Plico fixture {name:?}"));
    };
    if matches.next().is_some() {
        return VmResult::panic(format!("duplicate Plico fixture {name:?}"));
    }
    result(Tester::new(FixtureView((fixture.create)()), 640, 480).map(Session))
}

impl Session {
    #[rune::function]
    fn resize(&mut self, width: u32, height: u32) -> VmResult<()> {
        result(self.0.resize(width, height).map(drop))
    }

    #[rune::function]
    fn hover(&mut self, label: &str) -> VmResult<()> {
        result(
            self.0
                .move_to(label)
                .and_then(|_| self.0.advance(Duration::ZERO))
                .map(drop),
        )
    }

    #[rune::function]
    fn click(&mut self, label: &str) -> VmResult<()> {
        result(self.0.click(label).map(drop))
    }

    #[rune::function]
    fn press(&mut self, key: &str) -> VmResult<()> {
        result(
            self.0
                .key(key)
                .and_then(|_| self.0.advance(Duration::ZERO))
                .map(drop),
        )
    }

    #[rune::function]
    fn type_text(&mut self, text: &str) -> VmResult<()> {
        result(self.0.type_text(text).map(drop))
    }

    #[rune::function]
    fn advance_ms(&mut self, milliseconds: u32) -> VmResult<()> {
        result(
            self.0
                .advance(Duration::from_millis(u64::from(milliseconds)))
                .map(drop),
        )
    }

    #[rune::function]
    fn is_visible(&self, role: &str, label: &str) -> VmResult<bool> {
        match self.query(role, label) {
            Ok(node) => {
                let [left, top, right, bottom] = node.bounds;
                VmResult::Ok(left < right && top < bottom)
            }
            Err(Error::Target { matches: 0, .. }) => VmResult::Ok(false),
            Err(error) => VmResult::panic(error.to_string()),
        }
    }

    #[rune::function]
    fn is_checked(&self, label: &str) -> VmResult<bool> {
        result(
            self.0
                .get_by_role(SemanticRole::CheckBox, label)
                .map(|node| node.states.checked == Some(SemanticToggleState::On)),
        )
    }

    #[rune::function]
    fn numeric_value(&self, role: &str, label: &str) -> VmResult<f64> {
        property(self.query(role, label), "numeric value", |node| {
            node.numeric_value
        })
    }

    #[rune::function]
    fn text_value(&self, role: &str, label: &str) -> VmResult<String> {
        property(self.query(role, label), "text value", |node| node.value)
    }

    #[rune::function]
    fn is_selected(&self, role: &str, label: &str) -> VmResult<bool> {
        property(self.query(role, label), "selection state", |node| {
            node.states.selected
        })
    }

    fn query(&self, role: &str, label: &str) -> Result<SemanticNode, Error> {
        let role = SemanticRole::from_name(role)
            .ok_or_else(|| Error::UnknownRole { role: role.into() })?;
        self.0.get_by_role(role, label)
    }

    #[rune::function]
    fn poll_updates(&mut self) -> VmResult<bool> {
        result(self.0.poll_async())
    }
}

fn property<T>(
    node: Result<SemanticNode, Error>,
    field: &str,
    get: impl FnOnce(SemanticNode) -> Option<T>,
) -> VmResult<T> {
    match node {
        Ok(node) => {
            let label = node.label.clone().unwrap_or_default();
            match get(node) {
                Some(value) => VmResult::Ok(value),
                None => VmResult::panic(format!("{label:?} does not expose {field}")),
            }
        }
        Err(error) => VmResult::panic(error.to_string()),
    }
}

fn result<T>(result: Result<T, Error>) -> VmResult<T> {
    match result {
        Ok(value) => VmResult::Ok(value),
        Err(error) => VmResult::panic(error.to_string()),
    }
}

pub(crate) fn module() -> Result<Module, rune::ContextError> {
    let mut module = Module::with_crate("plico")?;
    module.ty::<Session>()?;
    module.function_meta(mount)?;
    module.function_meta(Session::resize)?;
    module.function_meta(Session::hover)?;
    module.function_meta(Session::click)?;
    module.function_meta(Session::press)?;
    module.function_meta(Session::type_text)?;
    module.function_meta(Session::advance_ms)?;
    module.function_meta(Session::is_visible)?;
    module.function_meta(Session::is_checked)?;
    module.function_meta(Session::numeric_value)?;
    module.function_meta(Session::text_value)?;
    module.function_meta(Session::is_selected)?;
    module.function_meta(Session::poll_updates)?;
    Ok(module)
}
