use gallery::component_preview::ComponentPreview;
use plico_renderer::{FrameSource, TextContext};
use plico_tree::{Theme, TreeSource, TreeTester};

#[test]
fn gallery_registry_mounts_migrated_previews_with_their_public_slugs() {
    for (slug, label) in [
        (
            "alert",
            "Storage is nearly full Free up space to continue uploading.",
        ),
        ("alert--activity-log", "Upload activity"),
        ("alert--tones", "Saved Your changes are ready."),
        ("alert-dialog", "Archive project"),
        ("animated-list", "Item 1"),
        ("anchored-popover", "Review settings"),
        ("anchored-popover--side", "Right to left"),
        ("avatar", "Robin Chen"),
        ("badge", "Synced"),
        ("badge--tones", "Failed"),
        ("button", "Add one"),
        ("button--appearances", "Standard"),
        ("button--disabled", "Standard"),
        ("net-image", "Coast photograph"),
        ("net-image--vector", "Plico logo"),
        ("router-navigation", "Project overview"),
        ("toast", "Save project"),
        ("tree", "src"),
        ("audio-waveform", "Stereo amplitude waveform"),
        ("chart-donut", "Platform shares"),
        ("chart-latency", "Latency in milliseconds"),
        ("chart-live", "Live samples"),
        ("chart-sales", "Sales by month"),
        ("chart-scatter", "Weight and fuel use of cars"),
        ("chart-stacked-area", "Stacked visits"),
        ("chart-streaming", "Three live waveforms"),
        ("chart-symlog", "Signed changes"),
        ("chart-time", "Measurements by time"),
        ("checkbox", "Accept the terms"),
        ("checkbox--states", "Select all files"),
        ("checkbox-group", "Mail"),
        ("decimal-input", "Amount"),
        ("drag-area", "Move marker"),
        ("drag-area--task-board", "To do"),
        ("draggable", "Fling card"),
        ("draggable--free", "Free drag handle"),
        ("editable-text", "release-notes.md"),
        ("editable-text--card", "Project card"),
        ("fieldset", "Delivery preferences"),
        ("find-bar", "Find"),
        ("form", "Project name"),
        ("breadcrumbs", "Projects"),
        ("breadcrumbs--groups-and-paths", "Macintosh HD"),
        ("sidebar", "Mailboxes"),
        ("navigation-menu", "Overview"),
        ("toolbar", "Open"),
        ("property-field", "1024 px"),
        ("search", "Search projects"),
        ("calendar", "Calendar language"),
        ("calendar--meeting", "Due date"),
        ("color-picker", "Saturation and brightness"),
        ("color-well", "Accent color"),
        ("calendar--pseudo-locales", "Pseudo-locale"),
        ("date-input", "Publish date"),
        ("time-input", "Start time hours"),
        ("search--choose", "Font"),
        ("combobox", "Font"),
        ("autocomplete", "City"),
        ("token-field", "Tags"),
        ("number-input", "Copies"),
        ("numeric-text", "0"),
        ("numeric-text--formatted", "120 ms"),
        ("timeline", "A timeline"),
        ("keyframes", "Moving card"),
        ("keyframes--cubic-bezier", "Wind fade"),
        ("menu", "Actions"),
        ("loading-indicators", "Pause animations"),
        ("liquid-action", "Deliver"),
        ("liquid-buttons", "Play"),
        ("liquid-cards", "Regular glass"),
        ("liquid-navigation", "Daily view"),
        ("liquid-overlays", "Actions"),
        ("liquid-toggles", "Notifications"),
        ("slide-to-confirm", "Slide to confirm"),
        ("meter", "Disk usage"),
        ("meter--indicators", "Ada Lovelace"),
        ("native-menu", "Desktop menu"),
        ("notification", "Dismiss notification"),
        ("popover", "Quick settings"),
        ("progress", "Upload"),
        ("progress--activity", "Receiving"),
        ("progress-ring", "Completion"),
        ("range-slider", "Price minimum"),
        ("rating", "Rating"),
        ("scroll", "Horizontal cards"),
        ("scroll--visibility", "Scroll viewport"),
        ("scroll--focus-ring", "Commands"),
        ("slider", "Volume"),
        ("slider--range", "Price maximum"),
        ("slider--stepped", "Volume"),
        ("slider--stepped-range", "Price minimum"),
        ("slider--vertical", "Volume"),
        ("stepper", "Copies"),
        ("switch", "Notifications"),
        ("switch--states", "Audit log"),
        ("text-area", "Notes"),
        ("text-input", "Project name"),
        ("text-input--states", "Workspace name"),
        ("select", "Release channel"),
        ("select--checkmarks", "Fruit"),
        ("select--long-labels", "Release channel"),
        ("segmented", "Period"),
        ("segmented--equal-width", "Time range"),
        ("tabs", "Project"),
        ("tabs--period", "Period"),
        ("tabs--sakuga-streak", "Project"),
        ("button--sakuga-impact", "Confirm"),
        ("checkbox--sakuga-slash", "Remember me"),
        ("progress--sakuga-storm", "Play"),
        ("radio--sakuga-pop", "Small"),
        ("rating--sakuga-stars", "Rating"),
        ("slider--sakuga-speed", "Volume"),
        ("switch--sakuga-splash", "Notifications"),
        ("text-input--sakuga-dust", "Message"),
        ("toast--sakuga-streak", "Notify"),
        ("tooltip--sakuga-speech", "Help"),
        ("tooltip", "Export"),
        ("tooltip--popup", "Settings"),
        ("grid-view", "Project 1"),
        ("data-table", "Build 1"),
        ("data-table--sectioned", "Run 1"),
        ("outline", "src"),
        ("outline-table", "src"),
        ("table", "Router"),
        ("variable-virtual-list", "Build 1"),
        ("virtual-list", "Build 1"),
    ] {
        let preview = ComponentPreview::from_slug(slug).unwrap();
        let view = preview.tree_view(Theme::light());
        let tester = TreeTester::new(view);
        let semantics = tester.semantics();
        assert!(
            semantics.exposed_nodes().iter().any(|node| {
                node.label.as_deref() == Some(label)
                    && node.bounds[2] > node.bounds[0]
                    && node.bounds[3] > node.bounds[1]
            }),
            "{slug} must expose {label} at a visible position"
        );
    }
}

#[test]
fn an_editor_preview_centers_its_own_size_inside_local_state() {
    let preview = ComponentPreview::from_slug("text-input").unwrap();
    let tester = TreeTester::new(preview.tree_view(Theme::light()));
    let semantics = tester.semantics();
    let input = semantics
        .node_by_role(
            plico_renderer::SemanticRole::TextInput,
            "Project name",
            None,
        )
        .unwrap();
    let [left, top, right, bottom] = input.bounds;
    assert!((right - left - 220.).abs() < 1., "{input:?}");
    assert!((right + left - 800.).abs() < 1., "{input:?}");
    assert!((top + bottom - 600.).abs() < 1., "{input:?}");
    assert!(bottom - top < 60., "{input:?}");
}

#[test]
fn range_thumb_accepts_accessibility_steps_without_stealing_pointer_routing() {
    use plico_renderer::{FrameSource, SemanticAction, SemanticRole};

    let preview = ComponentPreview::from_slug("slider--stepped-range").unwrap();
    let mut tester = TreeTester::new(preview.tree_view(Theme::light()));
    let thumb = |tester: &TreeTester<_>, name| {
        tester
            .semantics()
            .node_by_role(SemanticRole::Slider, name, None)
            .unwrap()
            .clone()
    };
    let high = thumb(&tester, "Price maximum");
    assert!(
        tester
            .source
            .handle_semantic_action(SemanticAction::Increment { target: high.id })
    );
    tester.frame();
    assert_eq!(thumb(&tester, "Price minimum").numeric_value, Some(50.));
    assert_eq!(thumb(&tester, "Price maximum").numeric_value, Some(60.));
    assert!(
        tester
            .source
            .handle_semantic_action(SemanticAction::Decrement { target: high.id })
    );
    tester.frame();
    assert_eq!(thumb(&tester, "Price maximum").numeric_value, Some(50.));
}

#[test]
fn feedback_preview_publishes_stable_log_entries_and_assertive_errors() {
    use plico_renderer::{
        SemanticRole,
        platform::accessibility::{LiveAnnouncements, LiveRegions},
    };

    let view = ComponentPreview::from_slug("alert--activity-log")
        .unwrap()
        .tree_view(Theme::light());
    let mut tester = TreeTester::new(view);
    let mut live = LiveRegions::default();
    let log = |tester: &TreeTester<_>| {
        tester
            .semantics()
            .node_by_role(SemanticRole::Log, "Upload activity", None)
            .unwrap()
            .clone()
    };
    let initial = log(&tester);
    assert_eq!(
        live.update_shared(&tester.semantics()),
        LiveAnnouncements::default()
    );
    tester.click_button("Report upload failure");
    assert_eq!(
        live.update_shared(&tester.semantics()),
        LiveAnnouncements {
            assertive: vec!["Upload failed Retry the upload.".into()],
            ..LiveAnnouncements::default()
        }
    );
    tester.click_button("Report upload failure");
    assert_eq!(
        live.update_shared(&tester.semantics()),
        LiveAnnouncements::default()
    );

    for index in 1..=2 {
        tester.click_button("Complete upload");
        assert_eq!(
            live.update_shared(&tester.semantics()),
            LiveAnnouncements {
                polite: vec![format!("Upload {index} complete")],
                ..LiveAnnouncements::default()
            }
        );
    }
    let current = log(&tester);
    assert_eq!(current.id, initial.id);
    assert!(current.children.starts_with(&initial.children));
    assert_eq!(current.children.len(), 3);
    assert_eq!(
        live.update_shared(&tester.semantics()),
        LiveAnnouncements::default()
    );
}

#[test]
fn every_preview_declares_with_unique_keys() {
    let mut text = TextContext::new();
    let mut errors = Vec::new();
    for slug in ComponentPreview::slugs() {
        let preview = ComponentPreview::from_slug(slug).unwrap();
        let mut source = TreeSource::new(preview.tree_view(Theme::light()));
        if let Err(error) = source.try_build_frame(&mut text, 800, 600) {
            errors.push(format!("{slug}: {error}"));
        }
    }
    assert!(errors.is_empty(), "{}", errors.join("\n"));
}
