//! Shared inputs and page setup for Gallery integration tests.

use gallery::{Page, retained_gallery::RetainedGallery};
use plico_tree::testing::TreeTester;

pub fn gallery_at(page: Page) -> RetainedGallery {
    let mut view = RetainedGallery::default();
    view.shell.navigation.go(page);
    view
}

pub fn mount(page: Page, width: f32, height: f32) -> TreeTester<RetainedGallery> {
    TreeTester::with_viewport(gallery_at(page), (width, height))
}
