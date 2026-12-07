//! Headless end-to-end UI/task bridge. Replace the mock queue with an executor.
use plico_app_host::{TreeServiceApp, TreeServiceView};
use plico_dev::{
    services::Services,
    tasks::{TaskCommand, TaskFuture, TaskService, TaskStatus},
};
use plico_renderer::FrameSource;
use plico_tree::{TreeTester, prelude::*};
use std::{
    cell::RefCell,
    rc::Rc,
    task::{Context, Poll, Waker},
};

struct Demo;

impl TreeServiceApp for Demo {
    type Snapshot = TaskStatus<String, String>;
    type Command = TaskCommand<String>;

    fn show(&mut self, ui: &mut Ui<'_>, services: &mut Services<Self::Snapshot, Self::Command>) {
        let mut save = services.task();
        if button("Save").disabled(save.pending()).show(ui).clicked() {
            save.start("document".to_owned());
        }
        match save.status() {
            TaskStatus::Idle => text("Ready to save").show(ui),
            TaskStatus::Pending => {
                let status = text("Saving...").show(ui);
                if button("Cancel").show(ui).clicked() {
                    save.cancel();
                }
                status
            }
            TaskStatus::Ready(Ok(result)) => text(result.as_str()).show(ui),
            TaskStatus::Ready(Err(error)) => text(error.as_str()).show(ui),
            TaskStatus::Cancelled => text("Cancelled").show(ui),
        };
    }
}

fn task_service(jobs: Rc<RefCell<Vec<TaskFuture>>>) -> TaskService<String, String, String> {
    TaskService::new(
        |input: String| async move {
            if input == "fail" {
                Err("Save failed".to_owned())
            } else {
                Ok(format!("Saved {input}"))
            }
        },
        move |job| jobs.borrow_mut().push(job),
    )
}

fn run() {
    let jobs = Rc::new(RefCell::new(Vec::<TaskFuture>::new()));
    let mut ui = TreeTester::new(TreeServiceView::new(Demo, task_service(jobs.clone())));
    let flush = || {
        for mut job in jobs.borrow_mut().drain(..) {
            // Real executors schedule pending futures through their wakers.
            assert_eq!(
                job.as_mut().poll(&mut Context::from_waker(Waker::noop())),
                Poll::Ready(())
            );
        }
    };

    assert!(ui.has_text("Ready to save"));
    ui.click("Save");
    assert_eq!(jobs.borrow().len(), 1);
    assert!(ui.has_text("Saving..."));
    flush();
    assert!(ui.source.poll_async());
    ui.frame();
    assert!(ui.has_text("Saved document"));

    ui.source
        .update(|view| view.services.send(TaskCommand::Start("fail".into())));
    flush();
    assert!(ui.source.poll_async());
    ui.frame();
    assert!(ui.has_text("Save failed"));

    ui.source
        .update(|view| view.services.send(TaskCommand::Start("late".into())));
    ui.frame();
    ui.click("Cancel");
    assert!(ui.has_text("Cancelled"));
    flush();
    assert!(!ui.source.poll_async());
    assert!(ui.has_text("Cancelled"));

    ui.view_mut()
        .services
        .send(TaskCommand::Start("after reload".into()));
    let resident = std::mem::replace(&mut ui.view_mut().services, task_service(jobs.clone()));
    drop(ui);
    let mut ui = TreeTester::new(TreeServiceView::new(Demo, resident));
    assert!(ui.has_text("Saving..."));
    flush();
    assert!(ui.source.poll_async());
    ui.frame();
    assert!(ui.has_text("Saved after reload"));
    println!("UI task bridge: start, pending, success, failure, cancel and reload passed.");
}

fn main() {
    run();
}

#[test]
fn end_to_end() {
    run();
}
