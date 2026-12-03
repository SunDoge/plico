mod ffi;

use counter_contract::{Frame, State};
use snafu::{Snafu, ensure};
use std::{
    cell::RefCell,
    panic::{AssertUnwindSafe, catch_unwind},
};

type Render = Box<dyn Fn(State) -> Result<Frame, Error>>;

struct Window {
    count: i32,
    render: Render,
}

thread_local! {
    static WINDOW: RefCell<Option<Window>> = const { RefCell::new(None) };
}

#[derive(Debug, Snafu)]
enum Error {
    #[snafu(display(
        "Plico SDK ABI {actual} does not match required ABI {}",
        ffi::ABI_VERSION
    ))]
    Abi { actual: usize },
    #[snafu(display("Could not run the Plico window: status {status}"))]
    WindowRun { status: isize },
    #[snafu(display("Could not submit the view: status {status}"))]
    Update { status: isize },
    #[cfg(not(feature = "static"))]
    #[snafu(display("Could not locate the counter module: {source}"))]
    ModulePath { source: std::io::Error },
    #[cfg(not(feature = "static"))]
    #[snafu(display("Could not load the counter module: {source}"))]
    Module { source: xabi::Error },
    #[snafu(display("Could not render the counter: {message}"))]
    RenderView { message: String },
}

extern "C" fn action(window: usize, action: usize) {
    if action == 0 {
        return;
    }
    let outcome = catch_unwind(AssertUnwindSafe(|| {
        WINDOW.with_borrow_mut(|slot| {
            let Some(view) = slot.as_mut() else {
                return Ok(());
            };
            let frame = (view.render)(State {
                count: view.count,
                action: action as u32,
            })?;
            // Plico copies the view before this call returns.
            let status =
                unsafe { ffi::plico_update_view(window, frame.json.as_ptr(), frame.json.len()) };
            ensure!(status == 0, UpdateSnafu { status });
            view.count = frame.count;
            println!("Counter: {}", view.count);
            Ok::<(), Error>(())
        })
    }));
    match outcome {
        Ok(Ok(())) => {}
        Ok(Err(error)) => eprintln!("{error}"),
        Err(_) => eprintln!("The counter callback panicked"),
    }
}

fn run(render: Render) -> Result<(), Error> {
    let actual = unsafe { ffi::plico_abi_version() };
    ensure!(actual == ffi::ABI_VERSION, AbiSnafu { actual });
    let frame = render(State {
        count: 0,
        action: 0,
    })?;
    WINDOW.with_borrow_mut(|slot| {
        *slot = Some(Window {
            count: frame.count,
            render,
        });
    });
    // The window runs on the main thread. The declaration and callback live until it returns.
    let status = unsafe { ffi::plico_run(frame.json.as_ptr(), frame.json.len(), Some(action)) };
    WINDOW.with_borrow_mut(|slot| *slot = None);
    ensure!(status == 0, WindowRunSnafu { status });
    Ok(())
}

#[cfg(feature = "static")]
fn load_view() -> Result<Render, Error> {
    use counter_contract::CounterView;
    Ok(Box::new(|state| {
        counter_ui::Counter
            .render(state)
            .map_err(|error| Error::RenderView {
                message: error.to_string(),
            })
    }))
}

#[cfg(not(feature = "static"))]
fn load_view() -> Result<Render, Error> {
    use snafu::ResultExt;

    let mut path = std::env::current_exe().context(ModulePathSnafu)?;
    path.set_file_name("libcounter_ui.so");
    // This example loads an application-owned module built from this workspace.
    let module = unsafe { xabi::load(path) }.context(ModuleSnafu)?;
    let handle =
        counter_contract::XabiV1HandleTraitCounterView::xabi_load(&module).context(ModuleSnafu)?;
    Ok(Box::new(move |state| {
        handle.render(state).map_err(|error| Error::RenderView {
            message: error.to_string(),
        })
    }))
}

fn main() -> Result<(), Error> {
    run(load_view()?)
}
