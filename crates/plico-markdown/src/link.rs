//! Link dispatch follows MyGO ui/markdown/view.go.

use std::sync::Arc;

use plico::{InlineLink, InlineLinkMenuBuilder, UiContext};

pub type LinkHandler<'a> = &'a mut dyn FnMut(&str);
pub type LinkMenuHandler<'a> = &'a mut dyn FnMut(&str, &str);
pub type LinkPreview<'a> = &'a dyn Fn(&str) -> Option<String>;
pub type LinkPreviewContent<'a> = Box<dyn FnOnce(&mut UiContext<'_>, &str) + 'a>;
pub type LinkPreviewFactory<'a> = &'a dyn Fn(&str) -> Option<LinkPreviewContent<'a>>;

/// Optional activation, menu and preview callbacks for a Markdown view.
#[derive(Default)]
pub struct LinkHandlers<'a> {
    /// Handle every destination, including anchors and external links.
    pub on_link: Option<LinkHandler<'a>>,
    /// Handle relative paths and queries. External URLs and fragment-only
    /// links retain their default behavior.
    pub on_route: Option<LinkHandler<'a>>,
    /// Build custom context menu items for a complete, non-fragment link.
    /// The preview appends the standard editing commands.
    pub menu: Option<InlineLinkMenuBuilder>,
    /// Receive the destination and the selected custom command ID.
    pub on_menu_command: Option<LinkMenuHandler<'a>>,
    /// Supply custom tooltip text for a complete link. Returning None keeps
    /// its title or default destination tip.
    pub preview: Option<LinkPreview<'a>>,
    /// Build an overlay from ordinary Plico widgets while the link is previewed.
    /// Returning None falls back to the text tip.
    pub preview_content: Option<LinkPreviewFactory<'a>>,
}

#[derive(Clone, Copy)]
pub(super) struct Policy<'a> {
    intercept: bool,
    route: bool,
    menu: bool,
    preview: Option<LinkPreview<'a>>,
    preview_content: bool,
}

impl<'a> From<&LinkHandlers<'a>> for Policy<'a> {
    fn from(handlers: &LinkHandlers<'a>) -> Self {
        Self {
            intercept: handlers.on_link.is_some(),
            route: handlers.on_route.is_some(),
            menu: handlers.menu.is_some(),
            preview: handlers.preview,
            preview_content: handlers.preview_content.is_some(),
        }
    }
}

impl Policy<'_> {
    pub(super) fn active(self, links: &Arc<[InlineLink]>) -> Arc<[InlineLink]> {
        if self.preview.is_none()
            && !self.preview_content
            && links.iter().all(|link| {
                if self.intercept {
                    link.is_scoped()
                } else {
                    self.allows(link)
                }
            })
        {
            return links.clone();
        }
        links
            .iter()
            .filter_map(|link| {
                if link.reference_target().is_some() {
                    return Some(link.clone());
                }
                let preview = self
                    .preview
                    .filter(|_| !link.url().is_empty())
                    .and_then(|preview| preview(link.url()));
                let has_content = self.preview_content && !link.url().is_empty();
                let mut displayed = if self.intercept {
                    link.clone().into_scoped()
                } else if self.allows(link) {
                    link.clone()
                } else if link.tooltip().is_some()
                    || preview.is_some()
                    || has_content
                    || (self.menu && !link.url().is_empty() && !link.url().starts_with('#'))
                {
                    link.clone().into_passive()
                } else {
                    return None;
                };
                if let Some(preview) = preview {
                    displayed = displayed.with_tooltip_preview(preview);
                }
                Some(if has_content {
                    displayed.with_component_preview()
                } else {
                    displayed
                })
            })
            .collect()
    }

    fn allows(self, link: &InlineLink) -> bool {
        link.reference_target().is_some()
            || !link.is_scoped()
            || anchor_destination(link.url())
            || (self.route && route_destination(link.url()))
    }
}

pub(super) fn anchor_destination(url: &str) -> bool {
    url.strip_prefix('#').is_some_and(|name| !name.is_empty()) && local_destination(url)
}

pub(super) fn route_destination(url: &str) -> bool {
    !url.starts_with('#') && local_destination(url)
}

fn local_destination(url: &str) -> bool {
    !url.is_empty()
        && url.trim() == url
        && !url.starts_with("//")
        && !url.contains('\\')
        && !url.chars().any(char::is_control)
        && !url
            .split(['/', '?', '#'])
            .next()
            .is_some_and(|part| part.contains(':'))
}
