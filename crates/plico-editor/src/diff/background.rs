//! Host-owned full comparisons. Jobs only receive immutable source snapshots.

use std::sync::{Arc, Mutex, OnceLock};

use plico_renderer::WakeCallback;
use plico_runtime::background::{Context, Worker};

use super::{DiffDocument, source::SourceText};

pub(super) const SYNC_LINES: usize = 10_000;
pub(super) const SYNC_BYTES: usize = 1 << 20;

type Job = (DiffDocument, Arc<OnceLock<DiffDocument>>);
type CompareWorker = Worker<Job, ()>;

#[derive(Default)]
struct Service {
    worker: Option<CompareWorker>,
    wake: Arc<Mutex<Option<WakeCallback>>>,
}

impl Service {
    fn attach(&mut self, worker: CompareWorker) {
        let callback = self.wake.clone();
        worker.set_wake_callback(Arc::new(move || {
            let wake = callback.lock().unwrap().clone();
            if let Some(wake) = wake {
                wake();
            }
        }));
        self.worker = Some(worker);
    }
}

fn complete((document, output): Job, cx: &Context<()>) {
    let _ = output.set(DiffDocument::compare(document.0.text.clone(), true));
    cx.emit(());
}

#[derive(Clone, Default)]
pub(crate) struct ComparisonService(Arc<Mutex<Service>>);

#[derive(Clone)]
pub(super) struct PendingComparison {
    pub revision: u64,
    completed: Arc<OnceLock<DiffDocument>>,
}

impl PendingComparison {
    pub fn result(&self) -> Option<DiffDocument> {
        self.completed.get().cloned()
    }

    pub fn same_job(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.completed, &other.completed)
    }
}

impl ComparisonService {
    pub(super) fn compare(
        &self,
        text: [SourceText; 2],
        revision: u64,
    ) -> (DiffDocument, Option<PendingComparison>) {
        let line_count = text.iter().map(|text| text.line_count(true)).sum::<usize>();
        let bytes = text.iter().map(|text| text.rope.len()).sum::<usize>();
        if cfg!(target_arch = "wasm32") || (line_count <= SYNC_LINES && bytes <= SYNC_BYTES) {
            return (DiffDocument::compare(text, true), None);
        }

        let display = DiffDocument::uncompared(text);
        let completed = Arc::new(OnceLock::new());
        let mut service = self.0.lock().unwrap();
        if service.worker.is_none() {
            service.attach(Worker::new(|| (), |_, job, cx| complete(job, cx)));
        }
        let worker = service.worker.as_ref().unwrap();
        // A cloned DiffState can belong to another viewer. Each request has its
        // own result slot, so a later request never cancels another viewer.
        if worker
            .send_background((display.clone(), completed.clone()))
            .is_err()
        {
            drop(service);
            return (DiffDocument::compare(display.0.text.clone(), true), None);
        }
        (
            display,
            Some(PendingComparison {
                revision,
                completed,
            }),
        )
    }

    pub(crate) fn set_wake_callback(&self, wake: WakeCallback) {
        let pending = {
            let service = self.0.lock().unwrap();
            *service.wake.lock().unwrap() = Some(wake.clone());
            service.worker.as_ref().is_some_and(Worker::pending)
        };
        if pending {
            wake();
        }
    }

    pub(crate) fn poll(&self) -> bool {
        let service = self.0.lock().unwrap();
        service
            .worker
            .as_ref()
            .is_some_and(|worker| worker.drain().count() != 0)
    }

    pub(super) fn has_wake_callback(&self) -> bool {
        self.0.lock().unwrap().wake.lock().unwrap().is_some()
    }
}

#[cfg(all(test, not(target_arch = "wasm32")))]
mod tests {
    use super::*;
    use crate::{CodeEditorState, DiffLayout, DiffReviewAction, DiffState, diff_view};
    use plico::{UiContext, VirtualClock};
    use plico_renderer::{FrameSource, TextContext};
    use plico_runtime::{HostView, SurfaceSource};
    use std::{sync::mpsc, time::Duration};

    const TIMEOUT: Duration = Duration::from_secs(3);

    struct HeldWorker {
        service: ComparisonService,
        started: mpsc::Receiver<()>,
        release: mpsc::Sender<()>,
    }

    impl HeldWorker {
        fn new() -> Self {
            let (started, jobs) = mpsc::channel();
            let (release, gate) = mpsc::channel();
            let worker = Worker::new(
                || (),
                move |_, job, cx| {
                    let _ = started.send(());
                    if gate.recv().is_err() {
                        return;
                    }
                    complete(job, cx);
                },
            );
            let mut service = Service::default();
            service.attach(worker);
            Self {
                service: ComparisonService(Arc::new(Mutex::new(service))),
                started: jobs,
                release,
            }
        }
    }

    struct View(DiffState);

    impl HostView for View {
        fn show(&mut self, ui: &mut UiContext<'_>) {
            diff_view(ui, &mut self.0, 200.);
        }
    }

    #[test]
    fn hosted_comparison_wakes_and_rebases_onto_edits_made_while_pending() {
        let worker = HeldWorker::new();
        let old = "baseline\n".repeat(SYNC_LINES);
        let editor = CodeEditorState::new(&format!("new\n{old}"));
        let mut diff = DiffState::from_editor_with_service(
            old.clone().into(),
            editor.clone(),
            worker.service.clone(),
        );
        worker.started.recv_timeout(TIMEOUT).unwrap();
        let widget = diff.inline_editor("inline").unwrap();
        diff.hunk_actions = true;
        let mut source =
            SurfaceSource::with_clock(View(diff), widget, "inline", VirtualClock::default());
        let (notify, wake) = mpsc::channel();
        source.set_wake_callback(Arc::new(move || {
            let _ = notify.send(());
        }));
        let mut text = TextContext::new();
        source.build_frame(&mut text, 660, 320);

        let diff = &source.source.view().0;
        assert!(diff.comparing());
        assert!(diff.rows.is_empty());
        assert_eq!(diff.row_count(), SYNC_LINES + 2);
        assert!(diff.document().hunks().is_empty());
        assert!(diff.review_request(0, DiffReviewAction::Revert).is_none());

        // This simulates an edit from another surface while the diff is still open.
        editor.insert("later\n");
        source.source.request_rebuild();
        source.build_frame(&mut text, 660, 320);
        assert!(source.source.view().0.comparing());
        assert!(
            source
                .source
                .view()
                .0
                .document()
                .new_text()
                .starts_with("later\nnew\n")
        );

        worker.release.send(()).unwrap();
        wake.recv_timeout(TIMEOUT).unwrap();
        assert!(source.poll_async());
        source.build_frame(&mut text, 660, 320);
        let diff = &source.source.view().0;
        assert!(!diff.comparing());
        assert_eq!(diff.document().new_text(), editor.text());
        assert_eq!(diff.document().hunks()[0].new, 0..2);
        assert!(matches!(
            worker.started.try_recv(),
            Err(mpsc::TryRecvError::Empty)
        ));
    }

    #[test]
    fn large_edit_queues_a_new_snapshot_without_publishing_stale_hunks() {
        let worker = HeldWorker::new();
        let old = "a\n".repeat(SYNC_LINES);
        let editor = CodeEditorState::new(&old);
        let mut diff =
            DiffState::from_editor_with_service(old.into(), editor.clone(), worker.service.clone());
        let (notify, wake) = mpsc::channel();
        worker.service.set_wake_callback(Arc::new(move || {
            let _ = notify.send(());
        }));
        worker.started.recv_timeout(TIMEOUT).unwrap();

        editor.insert(&"x".repeat(SYNC_BYTES + 1));
        assert!(diff.refresh_document());
        worker.release.send(()).unwrap();
        wake.recv_timeout(TIMEOUT).unwrap();
        assert!(worker.service.poll());
        assert!(diff.refresh_document());
        assert!(diff.comparing());
        assert!(diff.document().hunks().is_empty());
        assert_eq!(diff.document().new_text(), editor.text());
        worker.started.recv_timeout(TIMEOUT).unwrap();

        worker.release.send(()).unwrap();
        wake.recv_timeout(TIMEOUT).unwrap();
        assert!(diff.refresh_document());
        assert!(!diff.comparing());
        assert_eq!(diff.document().new_text(), editor.text());
        assert_eq!(diff.document().hunks()[0].new, 0..1);
    }

    #[test]
    fn a_finished_job_cannot_replace_a_new_document() {
        let worker = HeldWorker::new();
        let editor = CodeEditorState::new(&"old\n".repeat(SYNC_LINES));
        let mut diff =
            DiffState::from_editor_with_service("".into(), editor, worker.service.clone());
        let (notify, wake) = mpsc::channel();
        worker.service.set_wake_callback(Arc::new(move || {
            let _ = notify.send(());
        }));
        worker.started.recv_timeout(TIMEOUT).unwrap();
        diff.layout = DiffLayout::Unified;
        diff.set_document(DiffDocument::new("baseline", "replacement"));
        worker.release.send(()).unwrap();
        wake.recv_timeout(TIMEOUT).unwrap();
        assert!(!diff.refresh_document());
        assert!(!diff.comparing());
        assert_eq!(diff.document().new_text(), "replacement");
    }

    #[test]
    fn normal_worker_selects_large_byte_counts_and_delivers_a_result() {
        let large = "z".repeat(SYNC_BYTES + 1);
        let mut diff = DiffState::from_editor(large.clone(), CodeEditorState::new(""));
        assert!(diff.comparing());
        let service = diff.live.as_ref().unwrap().comparisons.clone();
        let (notify, wake) = mpsc::channel();
        service.set_wake_callback(Arc::new(move || {
            let _ = notify.send(());
        }));
        wake.recv_timeout(TIMEOUT).unwrap();
        assert!(diff.refresh_document());
        assert!(!diff.comparing());
        assert_eq!(diff.document().old_text(), large);
        assert_eq!(diff.document().hunks()[0].old, 0..1);
    }
}
