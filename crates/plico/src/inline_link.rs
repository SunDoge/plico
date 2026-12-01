use std::{ops::Range, sync::Arc};

/// Builds the custom items for the inline link at the pointer.
pub type InlineLinkMenuBuilder = Arc<dyn Fn(&str) -> Vec<crate::ContextMenuItem> + Send + Sync>;

/// A command chosen from a particular inline link's context menu.
pub struct InlineLinkMenuSelection {
    pub destination: String,
    pub command: String,
}

/// The selectable scope that owns the currently visible inline-link preview.
#[doc(hidden)]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InlineTooltipRequest {
    pub scope: crate::Entity,
    pub link: u64,
    pub destination: String,
}

/// A declarative tooltip body requested by the host after hit testing.
#[doc(hidden)]
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TooltipPreviewRequest {
    Inline(InlineTooltipRequest),
    Anchor(crate::Entity),
    ClosingAnchor(crate::Entity),
}

/// Activation delivered to the enclosing selectable scope.
#[doc(hidden)]
pub enum InlineLinkActivation {
    Destination(String),
    DocumentReference(usize),
}

/// A link over a byte range in a shaped, selectable paragraph.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InlineLink {
    range: Range<usize>,
    url: String,
    title: String,
    action: Action,
    describe_destination: bool,
    tooltip: Tooltip,
    component_preview: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Action {
    External,
    Scope,
    DocumentReference(usize),
    Passive,
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum Tooltip {
    Off,
    Description,
    Preview(String),
}

impl InlineLink {
    /// Create a link for a host-supported HTTP or HTTPS destination.
    pub fn web(range: Range<usize>, url: &str, title: &str) -> Option<Self> {
        let parsed = plico_platform::allowed_external_url(url)?;
        matches!(parsed.scheme(), "http" | "https")
            .then(|| Self::new(range, url, title, Action::External))
            .flatten()
    }

    /// Create a link for a host-supported HTTP, HTTPS or mailto destination.
    pub fn external(range: Range<usize>, url: &str, title: &str) -> Option<Self> {
        plico_platform::allowed_external_url(url)?;
        Self::new(range, url, title, Action::External)
    }

    /// Create a link targeting a named anchor in the enclosing selectable layout.
    pub fn anchor(range: Range<usize>, url: &str, title: &str) -> Option<Self> {
        let name = url.strip_prefix('#')?;
        if name.is_empty() || name.contains('\\') || name.chars().any(char::is_control) {
            return None;
        }
        Self::scoped(range, url, title)
    }

    /// Deliver this destination to the enclosing selectable layout.
    pub fn scoped(range: Range<usize>, url: &str, title: &str) -> Option<Self> {
        Self::new(range, url, title, Action::Scope)
    }

    fn new(range: Range<usize>, url: &str, title: &str, action: Action) -> Option<Self> {
        (!range.is_empty()).then(|| Self {
            range,
            url: url.to_owned(),
            title: title.to_owned(),
            action,
            describe_destination: true,
            tooltip: Tooltip::Off,
            component_preview: false,
        })
    }

    pub fn is_scoped(&self) -> bool {
        matches!(self.action, Action::Scope | Action::DocumentReference(_))
    }

    /// Link to a document-owned target with no external URL.
    pub fn document_reference(
        range: Range<usize>,
        target: usize,
        description: &str,
    ) -> Option<Self> {
        Self::new(range, "", description, Action::DocumentReference(target))
    }

    pub fn reference_target(&self) -> Option<usize> {
        match self.action {
            Action::DocumentReference(target) => Some(target),
            _ => None,
        }
    }

    #[doc(hidden)]
    pub fn activation(&self) -> InlineLinkActivation {
        match self.reference_target() {
            Some(target) => InlineLinkActivation::DocumentReference(target),
            None => InlineLinkActivation::Destination(self.url.clone()),
        }
    }

    /// Route activation to the enclosing selectable layout instead of the host.
    pub fn into_scoped(mut self) -> Self {
        self.action = Action::Scope;
        self
    }

    /// Keep this byte range for context menus and tips without enabling activation.
    pub fn into_passive(mut self) -> Self {
        self.action = Action::Passive;
        self
    }

    pub fn can_activate(&self) -> bool {
        self.action != Action::Passive
    }

    /// Fragment name for document links, excluding its leading hash.
    pub fn anchor_name(&self) -> Option<&str> {
        self.url.strip_prefix('#')
    }

    /// Show the link title, or optionally its destination, as a tooltip.
    pub fn with_tooltip_description(mut self, include_destination: bool) -> Self {
        self.describe_destination = include_destination;
        self.tooltip = Tooltip::Description;
        self
    }

    /// Replace the visible tooltip while keeping the link's accessible description.
    pub fn with_tooltip_preview(mut self, preview: String) -> Self {
        if !preview.is_empty() {
            self.tooltip = Tooltip::Preview(preview);
        }
        self
    }

    /// Opt in to a lazy preview declared by the enclosing selectable scope.
    pub fn with_component_preview(mut self) -> Self {
        self.component_preview = true;
        self
    }

    pub fn has_component_preview(&self) -> bool {
        self.component_preview
    }

    pub fn description(&self) -> Option<&str> {
        if !self.title.is_empty() {
            Some(&self.title)
        } else if self.describe_destination && !self.url.is_empty() {
            Some(&self.url)
        } else {
            None
        }
    }

    pub fn tooltip(&self) -> Option<&str> {
        match &self.tooltip {
            Tooltip::Off => None,
            Tooltip::Description => self.description(),
            Tooltip::Preview(preview) => Some(preview),
        }
    }

    pub(crate) fn same_activation(&self, other: &Self) -> bool {
        self.range == other.range && self.url == other.url && self.action == other.action
    }

    pub fn range(&self) -> Range<usize> {
        self.range.clone()
    }
    pub fn url(&self) -> &str {
        &self.url
    }
    pub fn title(&self) -> &str {
        &self.title
    }
}
