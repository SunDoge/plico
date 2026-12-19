use plico::AppLifecycleEvent;
use plico_app_host::{TreeServiceApp, TreeServiceView};
use plico_dev::services::{HostService, Services};
use plico_renderer::UiEvent;
use plico_tree::{Size, TreeTester, prelude::*};

#[derive(Default)]
struct LifecycleProbe {
    events: Vec<AppLifecycleEvent>,
    active: bool,
    urls: Vec<String>,
}

impl TreeServiceApp for LifecycleProbe {
    type Snapshot = ();
    type Command = ();

    fn on_app_lifecycle(&mut self, event: AppLifecycleEvent) -> bool {
        self.events.push(event);
        match event {
            AppLifecycleEvent::Resumed => !std::mem::replace(&mut self.active, true),
            AppLifecycleEvent::Suspended => std::mem::replace(&mut self.active, false),
            AppLifecycleEvent::MemoryWarning => false,
        }
    }

    fn on_reopen(&mut self, visible: bool) -> bool {
        self.active = !visible;
        self.active
    }
    fn on_open_urls(&mut self, urls: &[String]) -> bool {
        self.urls.extend_from_slice(urls);
        true
    }
    fn show(&mut self, ui: &mut Ui<'_>, _: &mut Services<(), ()>) {
        text(if self.active { "Active" } else { "Inactive" }).show(ui);
    }
}

#[derive(Default)]
struct Actor(Vec<AppLifecycleEvent>);

impl HostService for Actor {
    type Snapshot = ();
    type Command = ();

    fn snapshot(&self) {}

    fn send(&mut self, _: ()) {}

    fn on_app_lifecycle(&mut self, event: AppLifecycleEvent) -> bool {
        self.0.push(event);
        event == AppLifecycleEvent::Suspended
    }
}

#[test]
fn deliver_lifecycle_without_redrawing_for_cache_only_changes() {
    use AppLifecycleEvent::*;
    let view = TreeServiceView::new(LifecycleProbe::default(), Actor::default());
    let mut ui = TreeTester::with_viewport(view, Size::new(160., 80.));
    for (event, redraw, text) in [
        (Resumed, true, "Active"),
        (MemoryWarning, false, "Active"),
        (Suspended, true, "Inactive"),
    ] {
        let response = ui
            .source
            .dispatch(&mut ui.text, UiEvent::AppLifecycle(event));
        assert_eq!(response.request_redraw, redraw);
        ui.frame();
        assert!(ui.has_text(text));
    }
    assert_eq!(ui.view().app.events, [Resumed, MemoryWarning, Suspended]);
    assert_eq!(ui.view().services.0, [Resumed, MemoryWarning, Suspended]);
}

#[test]
fn deliver_dock_reopen_and_file_urls_to_the_primary_view() {
    let view = TreeServiceView::new(LifecycleProbe::default(), Actor::default());
    let mut ui = TreeTester::new(view);
    let urls = vec![
        String::from("file:///tmp/a%20b"),
        String::from("demo://item/2"),
    ];
    for event in [
        UiEvent::Reopen { visible: false },
        UiEvent::OpenUrls(urls.clone()),
    ] {
        assert!(ui.source.dispatch(&mut ui.text, event).request_redraw);
    }
    ui.frame();
    assert!(ui.has_text("Active"));
    assert_eq!(ui.view().app.urls, urls);
}
