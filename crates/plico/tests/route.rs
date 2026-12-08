use plico::{Route, Router, SvgAsset};

static HOME: SvgAsset = SvgAsset::new("<svg/>");
#[derive(Clone, Copy, Debug, PartialEq, Eq, Route)]
enum Page {
    #[route(id = "home", label = "Home page", icon = HOME)]
    Home = 7,
    Settings = 42,
    #[allow(non_camel_case_types)] // Exercise a raw keyword identifier.
    r#type,
}
#[derive(Clone, Copy, PartialEq, Eq, Route)]
enum RenamedPage {
    #[route(id = "home")]
    Dashboard,
}
// The trait requires Copy + Eq (routing compares routes); Default and serde
// remain the application's choice.
#[derive(Clone, Copy, PartialEq, Eq, Route)]
enum Minimal {
    One,
}
#[test]
fn ordered_metadata_and_exact_lookup() {
    assert_eq!(Page::ALL, &[Page::Home, Page::Settings, Page::r#type]);
    assert_eq!(Page::Home.label(), "Home page");
    assert!(std::ptr::eq(Page::Home.icon().unwrap(), &HOME));
    assert_eq!(Page::Settings.label(), "Settings");
    assert!(Page::Settings.icon().is_none());
    assert_eq!(Page::r#type.id(), "type");
    for &page in Page::ALL {
        assert_eq!(Page::from_id(page.id()), Some(page));
    }
    // iter() walks the same declaration order as ALL and knows its length.
    assert_eq!(Page::iter().len(), Page::ALL.len());
    assert!(Page::iter().copied().eq(Page::ALL.iter().copied()));
    let mut rev = Page::iter().rev();
    assert_eq!(rev.next(), Some(&Page::r#type));
    assert_eq!(rev.next(), Some(&Page::Settings));
    assert_eq!(Page::from_id("unknown"), None);
    assert_eq!(Page::from_id("Home"), None);
    assert_eq!(Page::from_id(" home"), None);
    assert_eq!(RenamedPage::Dashboard.id(), Page::Home.id());
    assert_eq!(RenamedPage::ALL.len(), 1);
    assert_eq!(Minimal::ALL.len(), 1);
    assert_eq!(Minimal::One.label(), "One");
}
#[test]
fn router_remains_independent_of_metadata() {
    let mut router = Router::new(Page::Home);
    router.go(Page::from_id("Settings").unwrap());
    assert!(router.show(Page::Settings));
    assert_eq!(router.back(), Page::Home);
    assert_eq!(router.forward(), Page::Settings);
}

#[test]
fn titles_belong_to_each_visit_and_follow_history_edits_and_restoration() {
    let mut router = Router::with_limit(1u32, 3);
    router.set_title("First visit");
    router.go(2);
    router.set_title("Second page");
    router.go(1);
    assert_eq!(router.title(), None);
    router.set_title("Return visit");
    assert_eq!(router.go_by(isize::MIN), 1);
    assert!(!router.can_back());
    assert_eq!(router.title(), Some("First visit"));
    assert_eq!(router.go_by(isize::MAX), 1);
    assert!(!router.can_forward());
    assert_eq!(router.title(), Some("Return visit"));
    router.go(3);
    router.back();
    assert_eq!(router.title(), Some("Return visit"));
    router.back();
    assert_eq!(router.title(), Some("Second page"));
    router.forward();
    router.replace(7);
    assert_eq!(router.title(), None);
    router.set_title("Replacement");
    router.go(8);
    assert_eq!(router.title(), None);
    router.back();

    let saved = serde_json::to_value(&router).unwrap();
    let mut restored = Router::new(0u32);
    restored.restore(serde_json::from_value(saved.clone()).unwrap());
    assert_eq!(restored.title(), Some("Replacement"));
    restored.forward();
    assert_eq!(restored.title(), None);
    restored.back();
    restored.set_title("");
    assert_eq!(restored.title(), None);

    let mut legacy = saved;
    legacy.as_object_mut().unwrap().remove("titles");
    restored.restore(serde_json::from_value(legacy).unwrap());
    assert_eq!(restored.current(), 7);
    assert_eq!(restored.title(), None);
}
