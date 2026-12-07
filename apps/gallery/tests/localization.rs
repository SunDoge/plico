use gallery::{
    Page,
    i18n::{self, Language},
    retained_gallery::{RetainedGallery, ScenarioState},
};
use plico::Route;
use plico_renderer::SemanticRole;
use plico_tree::{Size, TreeTester};

type GalleryTester = TreeTester<RetainedGallery>;

fn start(view: RetainedGallery) -> GalleryTester {
    TreeTester::with_viewport(view, Size::new(1120., 820.))
}

fn increment_id(tester: &GalleryTester, label: &str) -> u64 {
    tester
        .semantics()
        .node_by_role(SemanticRole::Button, label, None)
        .unwrap()
        .id
}

#[test]
fn language_switch_preserves_route_count_and_widget_identity() {
    let scenario: ScenarioState =
        serde_json::from_str(r#"{"router":{"current":"Controls"},"count":12}"#).unwrap();
    let mut tester = start(scenario.gallery());
    let increment = increment_id(&tester, "Increment");
    tester.click_button("中文");
    assert_eq!(tester.view().shell.navigation.language, Language::Chinese);
    assert_eq!(tester.view().shell.navigation.page(), Page::Controls);
    assert_eq!(increment_id(&tester, "增加"), increment);
    assert!(tester.has_text("控件"));
    assert!(tester.has_text(&i18n::count_message(Language::Chinese, "clicked-count", 12)));
    tester.click_button("增加");
    assert!(tester.has_text(&i18n::count_message(Language::Chinese, "clicked-count", 13)));
    tester.click_button("English");
    assert_eq!(increment_id(&tester, "Increment"), increment);
    assert!(tester.has_text(&i18n::count_message(Language::English, "clicked-count", 13)));
}

#[test]
fn every_page_declares_in_both_languages_without_catalog_errors() {
    for language in [Language::English, Language::Chinese] {
        for &page in Page::ALL {
            // Images starts host IO in desktop builds; it has its own host tests.
            if page == Page::Images {
                continue;
            }
            let mut view = RetainedGallery::default();
            view.shell.navigation.language = language;
            view.shell.navigation.go(page);
            let tester = start(view);
            assert_eq!(tester.view().shell.navigation.page(), page);
            let errors = i18n::catalog(language).take_errors();
            assert!(errors.is_empty(), "{language:?}/{page:?}: {errors:?}");
        }
    }
}

#[test]
fn scenario_language_and_count_reach_the_live_gallery() {
    let scenario: ScenarioState =
        serde_json::from_str(r#"{"router":{"current":"Controls"},"language":"zh-CN","count":9}"#)
            .unwrap();
    let tester = start(scenario.gallery());
    assert_eq!(tester.view().shell.navigation.language, Language::Chinese);
    assert!(tester.has_text(&i18n::count_message(Language::Chinese, "clicked-count", 9)));
    let defaults: ScenarioState = serde_json::from_str("{}").unwrap();
    assert_eq!(
        defaults.gallery().shell.navigation.language,
        Language::English
    );
}
