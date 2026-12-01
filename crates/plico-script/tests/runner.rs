use plico_runtime::HostView;
use plico_script::{Error, Runner, rune, script_fixture};
use std::{future::poll_fn, task::Poll};

#[derive(Default)]
struct Counter(bool);

impl HostView for Counter {
    fn show(&mut self, cx: &mut plico::UiContext<'_>) {
        plico::widgets::checkbox(cx, "Enabled", &mut self.0);
    }
}

#[script_fixture("counter")]
fn counter() -> Counter {
    Counter::default()
}

#[rune::function]
async fn deferred_value(value: i64) -> i64 {
    let mut pending = true;
    poll_fn(|cx| {
        if std::mem::take(&mut pending) {
            cx.waker().wake_by_ref();
            Poll::Pending
        } else {
            Poll::Ready(value)
        }
    })
    .await
}

#[test]
fn runs_registered_fixtures_with_fresh_state_and_reports_script_errors() {
    let runner = Runner::new().unwrap();
    let script = r#"
        pub fn main() {
            let ui = plico::mount("counter");
            assert!(!ui.is_checked("Enabled"));
            ui.click("Enabled");
            assert!(ui.is_checked("Enabled"));
        }
    "#;
    for _ in 0..2 {
        pollster::block_on(runner.run("counter.rn", script)).unwrap();
    }
    let failure = pollster::block_on(runner.run(
        "missing.rn",
        r#"pub fn main() { plico::mount("missing"); }"#,
    ))
    .unwrap_err();
    assert!(matches!(failure, Error::Execution { .. }));
    assert!(failure.to_string().contains("unknown Plico fixture"));
    let syntax = pollster::block_on(runner.run("syntax.rn", "pub fn main(")).unwrap_err();
    assert!(matches!(syntax, Error::Compile { .. }));
    assert!(syntax.to_string().contains("syntax.rn"));
}

#[test]
fn awaits_host_futures_and_preserves_integer_values_across_yields() {
    let mut module = rune::Module::with_crate("probe").unwrap();
    module.function_meta(deferred_value).unwrap();
    let runner = Runner::with_modules([module]).unwrap();
    let script = r#"
        pub async fn main() {
            let value = probe::deferred_value(9007199254740993).await;
            let reply = yield value;
            reply + 1
        }
    "#;
    let result = pollster::block_on(runner.run_with_yields("async.rn", script, |value| {
        assert_eq!(
            rune::from_value::<i64>(value).unwrap(),
            9_007_199_254_740_993
        );
        Ok(rune::to_value(41_i64).unwrap())
    }))
    .unwrap();
    assert_eq!(rune::from_value::<i64>(result).unwrap(), 42);
    assert!(matches!(
        pollster::block_on(runner.run("async.rn", script)),
        Err(Error::UnexpectedYield)
    ));
}
