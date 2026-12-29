//! Accessibility data exchanged between a frame source and the native host.

use rustc_hash::FxHashMap;
use std::sync::Arc;

macro_rules! semantic_roles {
    ($( $(#[$doc:meta])* $variant:ident => $name:literal ),+ $(,)?) => {
        #[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
        /// Renderer-independent role understood by Wabou's accessibility bridge.
        pub enum SemanticRole {
            $( $(#[$doc])* $variant, )+
        }

        impl SemanticRole {
            /// Every role supported by the native semantic contract.
            pub const ALL: &'static [Self] = &[$(Self::$variant),+];

            /// Parse the canonical role name used by the JS semantic contract.
            pub fn from_name(name: &str) -> Option<Self> {
                // Generic is an internal fallback, not an authored semantic role.
                if name == "generic" {
                    return None;
                }
                match name {
                    $( $name => Some(Self::$variant), )+
                    _ => None,
                }
            }

            /// Canonical role name exposed to JS tests and diagnostics.
            pub const fn as_str(self) -> &'static str {
                match self {
                    $( Self::$variant => $name, )+
                }
            }
        }
    };
}

semantic_roles! {
    /// Container without a more specific semantic role.
    Generic => "generic",
    /// Named or structural group of related controls.
    Group => "group",
    /// Static text label.
    Label => "label",
    /// Section or page heading.
    Heading => "heading",
    /// Activatable button.
    Button => "button",
    /// Editable text field.
    TextInput => "textbox",
    /// Informative image.
    Image => "img",
    /// Container for mutually exclusive radio controls.
    RadioGroup => "radiogroup",
    /// Named landmark region containing related content.
    Region => "region",
    /// Navigational link.
    Link => "link",
    /// Ordered or unordered collection of related items.
    List => "list",
    /// One item in a list.
    ListItem => "listitem",
    /// Dialog surface.
    Dialog => "dialog",
    /// Modal alert that requires an explicit user response.
    AlertDialog => "alertdialog",
    /// Assertive alert message.
    Alert => "alert",
    /// Non-assertive status message.
    Status => "status",
    /// A live region of messages added in order.
    Log => "log",
    /// Supplemental label shown for a hovered or focused control.
    Tooltip => "tooltip",
    /// Boolean checkbox.
    CheckBox => "checkbox",
    /// Mutually exclusive radio item.
    RadioButton => "radio",
    /// On/off switch.
    Switch => "switch",
    /// Control that opens a list of choices.
    ComboBox => "combobox",
    /// List of selectable options.
    ListBox => "listbox",
    /// Selectable item in a list box.
    Option => "option",
    /// Container for application or context commands.
    Menu => "menu",
    /// Persistent horizontal container for application menus.
    MenuBar => "menubar",
    /// One activatable command in a menu.
    MenuItem => "menuitem",
    /// Toggleable command in a menu.
    MenuItemCheckBox => "menuitemcheckbox",
    /// Mutually exclusive setting in a menu.
    MenuItemRadio => "menuitemradio",
    /// Hierarchical collection of expandable items.
    Tree => "tree",
    /// One item in a hierarchical tree.
    TreeItem => "treeitem",
    /// Container for a compact set of application controls.
    Toolbar => "toolbar",
    /// Tabular data container.
    Table => "table",
    /// One row in a table.
    Row => "row",
    /// One data cell in a table row.
    Cell => "cell",
    /// Header describing a table column.
    ColumnHeader => "columnheader",
    /// Header describing a table row.
    RowHeader => "rowheader",
    /// Adjustable divider between adjacent regions.
    Separator => "separator",
    /// Numeric value selected along a bounded range.
    Slider => "slider",
    /// Editable numeric value with discrete increment and decrement actions.
    SpinButton => "spinbutton",
    /// Read-only completion value along a bounded range.
    ProgressBar => "progressbar",
    /// Container for a set of tabs.
    TabList => "tablist",
    /// One selectable tab.
    Tab => "tab",
    /// Content controlled by a tab.
    TabPanel => "tabpanel",
    /// Interactive tabular grid.
    Grid => "grid",
    /// One cell in an interactive grid.
    GridCell => "gridcell",
    /// Landmark holding a navigation path or set of links.
    Navigation => "navigation",
    /// Read-only value within a bounded range, as a level indicator.
    Meter => "meter",
    /// A swatch that opens a color picker.
    ColorWell => "colorwell",
    /// A slot containing a native browser view.
    WebView => "webview",
}

macro_rules! semantic_state {
    (
        $(#[$doc:meta])*
        $ty:ident {
            $( $(#[$item:meta])* $variant:ident => $name:literal ),+ $(,)?
        }
    ) => {
        #[derive(Debug, Clone, Copy, PartialEq, Eq)]
        $(#[$doc])*
        pub enum $ty {
            $($(#[$item])* $variant,)+
        }

        impl $ty {
            /// Canonical value used by the JS semantic contract and diagnostics.
            pub const fn as_str(self) -> &'static str {
                match self {
                    $(Self::$variant => $name,)+
                }
            }
        }
    };
}

semantic_state! {
    /// State of a checkable or pressable semantic control.
    SemanticToggleState {
        /// The control is unchecked or unpressed.
        Off => "false",
        /// The control is checked or pressed.
        On => "true",
        /// A checkbox represents a mixture of checked and unchecked values.
        Mixed => "mixed",
    }
}

semantic_state! {
    /// Meaning of the item currently active within a related set. Used by aria-current.
    SemanticCurrent {
        /// Current item without a more specific category.
        True => "true",
        /// Current page.
        Page => "page",
        /// Current step in a process.
        Step => "step",
        /// Current location.
        Location => "location",
        /// Current date.
        Date => "date",
        /// Current time.
        Time => "time",
    }
}

semantic_state! {
    /// Kind of popup opened by a semantic control. Used by aria-haspopup.
    SemanticPopup {
        /// Command menu.
        Menu => "menu",
        /// List of selectable options.
        ListBox => "listbox",
        /// Hierarchical tree.
        Tree => "tree",
        /// Interactive grid.
        Grid => "grid",
        /// Dialog surface.
        Dialog => "dialog",
    }
}

/// Ordering associated with a table header.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SemanticSortDirection {
    /// Values increase from the first row to the last.
    Ascending,
    /// Values decrease from the first row to the last.
    Descending,
    /// An ordering other than ascending or descending.
    Other,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
/// Optional interaction states attached to one semantic node.
pub struct SemanticStates {
    /// The control reports its value without accepting edits.
    pub read_only: bool,
    /// The text input spans multiple lines.
    pub multiline: bool,
    /// Assistive technology can set or replace the editor's text.
    pub text_editable: bool,
    /// An editable text field for search queries.
    pub search: bool,
    /// An editable number in text form that supports numeric step actions.
    pub steppable_text: bool,
    /// The direction of a slider's value axis. Absent for other controls.
    pub slider_vertical: Option<bool>,
    /// The input has a validation error.
    pub invalid: bool,
    /// Total number of items in a collection, including unmounted items.
    pub set_size: Option<usize>,
    /// One-based item position within its collection.
    pub set_position: Option<usize>,
    /// The list accepts more than one selected item.
    pub multiselectable: bool,
    /// The list owns keyboard focus for the items it contains.
    pub focusable_collection: bool,
    /// The container accepts a focus action and stays outside the Tab order.
    pub focus_target: bool,
    /// The browser resource currently accepted for this accessible slot.
    pub embedded_view: Option<crate::platform::EmbeddedViewKey>,
    /// One-based depth of a hierarchical item.
    pub tree_level: Option<usize>,
    /// One-based level in a document outline.
    pub heading_level: Option<usize>,
    /// The column header can change the table's ordering.
    pub sortable_column: bool,
    /// A row-header column command that selects the entire table.
    pub selects_all_table_cells: bool,
    /// Total number of columns in a table, including unmounted columns.
    pub column_count: Option<usize>,
    /// Total number of rows in a table, including any header.
    pub row_count: Option<usize>,
    /// Zero-based index of a table row or cell.
    pub row_index: Option<usize>,
    /// Zero-based display index within the table's columns.
    pub column_index: Option<usize>,
    /// Active ordering for a row or column header.
    pub sort_direction: Option<SemanticSortDirection>,
    /// Checkbox, radio, or switch state when applicable.
    pub checked: Option<SemanticToggleState>,
    /// Toggle-button state when applicable.
    pub pressed: Option<SemanticToggleState>,
    /// Selection state for options, tabs, rows, and similar items.
    pub selected: Option<bool>,
    /// Expansion state for disclosure controls and combo boxes.
    pub expanded: Option<bool>,
    /// Current item state for navigation, progress, dates, and times.
    pub current: Option<SemanticCurrent>,
    /// Kind of popup opened by this control.
    pub popup: Option<SemanticPopup>,
    /// Whether this node is an explicitly modal surface.
    pub modal: Option<bool>,
}

#[derive(Debug, Clone, PartialEq)]
/// One node in a window's platform-neutral semantic tree.
#[derive(plico::Defaults)]
#[required(id, role, label, bounds)]
pub struct SemanticNode {
    /// Stable identifier within the snapshot's window.
    pub id: u64,
    /// Platform-neutral role.
    pub role: SemanticRole,
    /// Accessible name.
    pub label: Option<String>,
    /// Current textual value for value-bearing controls.
    pub value: Option<String>,
    /// Current numeric value for range-based controls.
    pub numeric_value: Option<f64>,
    /// Lower bound for a numeric value.
    pub min_numeric_value: Option<f64>,
    /// Upper bound for a numeric value.
    pub max_numeric_value: Option<f64>,
    /// Change applied by one accessible increment or decrement.
    pub numeric_value_step: Option<f64>,
    /// Bounds `(x0, y0, x1, y1)` in logical window coordinates.
    pub bounds: [f32; 4],
    /// Ordered semantic child identifiers.
    pub children: Vec<u64>,
    /// Semantic nodes controlled by this node through `aria-controls`.
    pub controls: Vec<u64>,
    /// Nodes providing an accessible description, independent of the name.
    pub described_by: Vec<u64>,
    /// Native references and a readable fallback for linked content.
    pub relations: Option<Box<SemanticRelations>>,
    /// Current composite-widget item referenced by `aria-activedescendant`.
    pub active_descendant: Option<u64>,
    /// Whether assistive technology should expose the node as disabled.
    pub disabled: bool,
    /// Interaction states that are meaningful for this node.
    pub states: SemanticStates,
}

impl SemanticNode {
    /// Logical bounds in window coordinates.
    pub fn rect(&self) -> kurbo::Rect {
        let [x0, y0, x1, y1] = self.bounds.map(f64::from);
        kurbo::Rect::new(x0, y0, x1, y1)
    }

    /// Describe a named control, retaining the label allocation between projections.
    pub fn set_role_and_label(&mut self, role: SemanticRole, label: &str) {
        self.role = role;
        label.clone_into(self.label.get_or_insert_default());
    }

    /// Publish one numeric control's value and bounds together. Continuous
    /// indicators omit the step while adjustable controls expose it.
    pub fn set_numeric_range(
        &mut self,
        value: f64,
        bounds: std::ops::RangeInclusive<f64>,
        step: Option<f64>,
    ) {
        self.numeric_value = Some(value);
        self.min_numeric_value = Some(*bounds.start());
        self.max_numeric_value = Some(*bounds.end());
        self.numeric_value_step = step;
    }

    // The test transport also needs the count when a selector is ambiguous or missing.
    pub(crate) fn match_in<'a>(
        nodes: impl Iterator<Item = &'a Self>,
        role: SemanticRole,
        label: &str,
        occurrence: Option<usize>,
    ) -> Result<&'a Self, usize> {
        let matches = nodes.filter(|n| n.role == role && n.label.as_deref() == Some(label));
        let mut first = None;
        let mut count = 0;
        for node in matches {
            if occurrence == Some(count) {
                return Ok(node);
            }
            first.get_or_insert(node);
            count += 1;
        }
        first
            .filter(|_| occurrence.is_none() && count == 1)
            .ok_or(count)
    }

    /// An enabled leaf without values, relationships or interaction states.
    #[inline]
    pub fn new(id: u64, role: SemanticRole, label: Option<String>, bounds: [f32; 4]) -> Self {
        Self::with_defaults(id, role, label, bounds)
    }
}

/// Optional name, help and validation metadata for one control.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SemanticRelations {
    /// Caption providing the accessible name, when it is projected.
    pub labelled_by: Option<u64>,
    /// Projected error messages in announcement order.
    pub error_messages: Vec<u64>,
    /// Text fallback for platform adapters and references outside the
    /// projected tree. Errors precede ordinary help text.
    pub description: Option<String>,
    /// Platform-formatted keyboard shortcut announced independently of the label.
    pub keyboard_shortcut: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq)]
/// Complete immutable semantic projection for one window.
pub struct SemanticSnapshot {
    /// Monotonic source revision; unchanged revisions need not be republished.
    pub revision: u64,
    /// Semantic nodes in source order.
    pub nodes: Vec<SemanticNode>,
    /// Children attached directly below the platform window root.
    pub root_children: Vec<u64>,
    /// Focused semantic node, if any.
    pub focus: Option<u64>,
    /// When set, only this modal subtree is exposed below the window root.
    pub modal_root: Option<u64>,
    /// Text ranges supplied by the hosted native widget.
    pub hosted_text: Option<(u64, SemanticText)>,
    /// Documents of the ordinary editors, keyed by semantic owner.
    pub input_text: std::collections::BTreeMap<u64, SemanticText>,
}

#[derive(Debug, Clone, PartialEq, plico::Defaults)]
/// Accessible text of a widget, independent of the current viewport.
pub struct SemanticText {
    /// Document revision used to reject stale selection actions.
    pub revision: u64,
    /// Anchor and head in Unicode scalar offsets into the document.
    pub selection: [usize; 2],
    /// Logical runs, ordered and including hard line breaks.
    pub runs: Arc<[SemanticTextRun]>,
    /// Widget content origin in logical window coordinates.
    pub origin: [f32; 2],
    /// Viewport zoom applied to widget-local geometry.
    #[initial(1.)]
    pub scale: f32,
    /// A custom handler can activate links outside the desktop URL policy.
    pub custom_links: bool,
    /// Visible paragraphs with runs split at the actual layout's line breaks.
    pub visible: Vec<SemanticTextLayout>,
}

impl SemanticText {
    /// Internal namespace for ordinary editor revisions.
    #[doc(hidden)]
    pub const INPUT_REVISION: u64 = 1 << 63;
}

#[derive(Debug, Clone)]
/// Layout projection replacing a paragraph's logical runs.
pub struct SemanticTextLayout {
    /// Index range into the logical runs of the document.
    pub replaces: std::ops::Range<usize>,
    /// Runs segmented by style, visual line, and text direction.
    pub runs: Arc<[SemanticTextRun]>,
    /// Vertical translation from run coordinates to widget coordinates.
    pub offset_y: f32,
}

impl PartialEq for SemanticTextLayout {
    fn eq(&self, other: &Self) -> bool {
        self.replaces == other.replaces
            && self.offset_y == other.offset_y
            && (Arc::ptr_eq(&self.runs, &other.runs) || self.runs == other.runs)
    }
}

#[derive(Debug, Clone, PartialEq)]
/// Widget-local geometry for the characters within one run.
pub struct SemanticTextGeometry {
    /// Left, top, right, and bottom in logical widget coordinates.
    pub bounds: [f32; 4],
    /// Advances from the leading edge of the bounds.
    pub positions: Vec<f32>,
    /// Advance size of each character.
    pub widths: Vec<f32>,
    /// Whether the leading edge is on the right.
    pub right_to_left: bool,
}

impl SemanticTextGeometry {
    /// Combine character boxes in logical order into AccessKit run coordinates.
    pub fn from_rects(
        rectangles: impl Iterator<Item = [f32; 4]> + Clone,
        right_to_left: bool,
    ) -> Option<Self> {
        let [left, top, right, bottom] = rectangles.clone().reduce(|a, b| {
            [
                a[0].min(b[0]),
                a[1].min(b[1]),
                a[2].max(b[2]),
                a[3].max(b[3]),
            ]
        })?;
        let (positions, widths) = rectangles
            .map(|[x0, _, x1, _]| {
                let leading = if right_to_left { right - x1 } else { x0 - left };
                (leading, (x1 - x0).max(0.))
            })
            .unzip();
        Some(Self {
            bounds: [left, top, right, bottom],
            positions,
            widths,
            right_to_left,
        })
    }
}

#[derive(Debug, Clone, Default, PartialEq)]
/// One contiguous accessible text range with uniform formatting.
pub struct SemanticTextRun {
    /// Starting Unicode scalar offset in the document.
    pub start: usize,
    /// Text including any paragraph separator at the end of this run.
    pub value: String,
    /// UTF-8 byte lengths of the selectable characters.
    pub character_lengths: Vec<u8>,
    /// Relative character indexes that begin words.
    pub word_starts: Vec<u8>,
    /// Font family used for the text.
    pub font_family: String,
    /// Font size in logical pixels.
    pub font_size: f32,
    /// Numeric CSS font weight.
    pub font_weight: u16,
    /// Italic text.
    pub italic: bool,
    /// Underlined text.
    pub underline: bool,
    /// Struck-through text.
    pub strikethrough: bool,
    /// Text foreground in sRGB RGBA.
    pub foreground: [u8; 4],
    /// Explicit background in sRGB RGBA, if present.
    pub background: Option<[u8; 4]>,
    /// Whether the next run starts a distinct visual line.
    pub ends_line: bool,
    /// Present for characters that have been laid out in the viewport.
    pub geometry: Option<SemanticTextGeometry>,
    /// The hyperlink containing this run, if any.
    pub link: Option<Arc<SemanticTextLink>>,
    /// The inline object represented by this run, if any.
    pub attachment: Option<Arc<SemanticTextAttachment>>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
/// A link covering a contiguous span of document text.
pub struct SemanticTextLink {
    /// Unicode scalar offset of the start of the link.
    pub start: usize,
    /// Text spoken when navigating to the link as an object.
    pub label: String,
    /// Link destination sent to the widget on activation.
    pub url: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
/// An inline document attachment.
pub struct SemanticTextAttachment {
    /// Unicode scalar offset of the replacement character.
    pub start: usize,
    /// Readable attachment name.
    pub label: String,
}

impl SemanticSnapshot {
    /// Construct a tree in source order with the given children of the window root.
    pub fn from_nodes(nodes: Vec<SemanticNode>, root_children: Vec<u64>) -> Self {
        Self {
            nodes,
            root_children,
            ..Self::default()
        }
    }

    /// Return the node ids attached directly below the platform accessibility
    /// root after modal isolation is applied.
    pub fn exposed_root_children(&self) -> Vec<u64> {
        self.modal_root
            .map_or_else(|| self.root_children.clone(), |modal| vec![modal])
    }

    /// Return nodes reachable from the platform accessibility root in logical
    /// source order. While a modal is active, background nodes remain in the
    /// immutable snapshot for diagnostics but are not exposed here.
    pub fn exposed_nodes(&self) -> Vec<&SemanticNode> {
        self.exposed().collect()
    }

    /// Traverse exposed nodes without allocating an additional vector of references.
    pub fn exposed(&self) -> impl DoubleEndedIterator<Item = &SemanticNode> {
        self.exposed_node_indices().map(|i| &self.nodes[i])
    }

    /// Exposed nodes matching an exact accessible name in source order.
    pub fn named<'a>(
        &'a self,
        label: &'a str,
    ) -> impl DoubleEndedIterator<Item = &'a SemanticNode> {
        self.exposed()
            .filter(move |node| node.label.as_deref() == Some(label))
    }

    /// Indices of exposed nodes in source order, valid for this snapshot only.
    pub fn exposed_node_indices(&self) -> impl DoubleEndedIterator<Item = usize> + '_ {
        let mut stack = self.exposed_root_children();
        stack.reverse();
        let mut by_id = self
            .nodes
            .iter()
            .map(|node| (node.id, (node, false)))
            .collect::<FxHashMap<_, _>>();
        while let Some(id) = stack.pop() {
            let Some((node, exposed)) = by_id.get_mut(&id) else {
                continue;
            };
            if !std::mem::replace(exposed, true) {
                stack.extend(node.children.iter().rev().copied());
            }
        }
        self.nodes
            .iter()
            .enumerate()
            .filter_map(move |(index, node)| {
                by_id
                    .get(&node.id)
                    .is_some_and(|(_, exposed)| *exposed)
                    .then_some(index)
            })
    }

    /// Browser resource for an enabled slot reachable from the accessibility root.
    pub fn embedded_view_for_focus(&self, target: u64) -> Option<crate::platform::EmbeddedViewKey> {
        self.exposed()
            .find(|node| node.id == target && node.role == SemanticRole::WebView && !node.disabled)?
            .states
            .embedded_view
    }

    /// Find a named role in the currently exposed tree.
    ///
    /// With no occurrence this is strict and rejects ambiguous matches. An
    /// explicit zero-based occurrence selects in semantic source order.
    pub fn node_by_role(
        &self,
        role: SemanticRole,
        label: &str,
        occurrence: Option<usize>,
    ) -> Option<&SemanticNode> {
        SemanticNode::match_in(self.exposed(), role, label, occurrence).ok()
    }
}

#[derive(Debug, Clone, PartialEq)]
/// Action requested by assistive technology and routed back to the UI source.
pub enum SemanticAction {
    /// Replace all text or the current selection in an editable control.
    ReplaceText {
        /// Semantic node owning the editor.
        target: u64,
        /// What part of the document to replace.
        range: plico::TextReplacement,
        /// Replacement contents. An empty string deletes the targeted range.
        text: String,
    },
    /// Activate a link inside a hosted text widget.
    ActivateTextLink {
        /// Semantic node owning the text.
        target: u64,
        /// Document revision containing the link.
        revision: u64,
        /// Unicode scalar offset of the link start.
        start: usize,
    },
    /// Change the anchor and head of a hosted text widget's selection.
    SetTextSelection {
        /// Semantic node owning the text.
        target: u64,
        /// Document revision from the published snapshot.
        revision: u64,
        /// Anchor and head as Unicode scalar offsets.
        selection: [usize; 2],
    },
    /// Open or close an expandable item.
    SetExpanded {
        /// Expandable item identifier.
        target: u64,
        /// Desired expansion state.
        expanded: bool,
    },
    /// Set a finite scalar value through the same route as pointer/keyboard input.
    SetNumericValue {
        /// Target semantic node identifier.
        target: u64,
        /// Requested scalar value.
        value: f64,
    },
    /// Increase a range control by its authored step.
    Increment {
        /// Target semantic node identifier.
        target: u64,
    },
    /// Decrease a range control by its authored step.
    Decrement {
        /// Target semantic node identifier.
        target: u64,
    },
    /// Activate a node through the same route as a pointer click.
    Click {
        /// Target semantic node identifier.
        target: u64,
    },
    /// Move semantic and keyboard focus to a node.
    Focus {
        /// Target semantic node identifier.
        target: u64,
    },
    /// Clear focus from a node.
    Blur {
        /// Target semantic node identifier.
        target: u64,
    },
    /// Reveal a node inside its nearest scroll containers.
    ScrollIntoView {
        /// Target semantic node identifier.
        target: u64,
    },
}

#[cfg(test)]
mod tests {
    use super::*;

    fn node(id: u64, children: &[u64]) -> SemanticNode {
        SemanticNode {
            children: children.to_vec(),
            ..SemanticNode::new(id, SemanticRole::Generic, None, [0.0; 4])
        }
    }

    #[test]
    fn semantic_role_names_round_trip_through_one_contract() {
        for role in SemanticRole::ALL
            .iter()
            .filter(|role| **role != SemanticRole::Generic)
        {
            assert_eq!(SemanticRole::from_name(role.as_str()), Some(*role));
        }
        assert_eq!(SemanticRole::from_name("generic"), None);
        assert_eq!(
            SemanticRole::from_name("alertdialog"),
            Some(SemanticRole::AlertDialog)
        );
    }

    #[test]
    fn semantic_state_names_share_the_authored_contract() {
        assert_eq!(SemanticToggleState::Off.as_str(), "false");
        assert_eq!(SemanticToggleState::On.as_str(), "true");
        assert_eq!(SemanticToggleState::Mixed.as_str(), "mixed");
        assert_eq!(SemanticCurrent::Page.as_str(), "page");
        assert_eq!(SemanticCurrent::Time.as_str(), "time");
        assert_eq!(SemanticPopup::ListBox.as_str(), "listbox");
        assert_eq!(SemanticPopup::Dialog.as_str(), "dialog");
    }

    #[test]
    fn exposed_nodes_follow_reachable_source_order_and_isolate_a_modal() {
        let mut snapshot = SemanticSnapshot::from_nodes(
            vec![node(1, &[]), node(2, &[3]), node(3, &[]), node(4, &[])],
            vec![1, 2],
        );
        assert_eq!(snapshot.exposed_root_children(), [1, 2]);
        assert_eq!(
            snapshot.exposed().map(|node| node.id).collect::<Vec<_>>(),
            [1, 2, 3]
        );

        snapshot.modal_root = Some(2);
        assert_eq!(snapshot.exposed_root_children(), [2]);
        assert_eq!(
            snapshot.exposed().map(|node| node.id).collect::<Vec<_>>(),
            [2, 3]
        );
    }

    #[test]
    fn exposed_indices_tolerate_repeated_and_dangling_child_links() {
        let snapshot = SemanticSnapshot::from_nodes(
            vec![
                node(2, &[]),
                node(1, &[2, 2, 3]),
                node(1, &[4, 4, 9]),
                node(4, &[1]),
            ],
            vec![1, 9],
        );
        assert_eq!(
            snapshot.exposed_node_indices().collect::<Vec<_>>(),
            [1, 2, 3]
        );
    }

    #[test]
    fn exposed_indices_skip_unreachable_nodes_on_large_pages() {
        let children: Vec<_> = (2..642).collect();
        let mut nodes = vec![node(1, &children)];
        nodes.extend(children.into_iter().map(|id| node(id, &[])));
        nodes.push(node(642, &[]));
        let snapshot = SemanticSnapshot::from_nodes(nodes, vec![1]);
        assert_eq!(snapshot.exposed_node_indices().count(), 641);
    }

    #[test]
    fn role_queries_are_strict_unless_an_occurrence_is_explicit() {
        let mut first = node(1, &[]);
        first.role = SemanticRole::Button;
        first.label = Some("Save".into());
        let mut second = first.clone();
        second.id = 2;
        let snapshot = SemanticSnapshot::from_nodes(vec![first, second], vec![1, 2]);

        assert!(
            snapshot
                .node_by_role(SemanticRole::Button, "Save", None)
                .is_none()
        );
        let save = crate::testing::Target::new("button", "Save");
        assert!(save.resolve(&snapshot).is_err());
        assert!(save.clone().nth(2).resolve(&snapshot).is_err());
        assert_eq!(save.nth(1).resolve(&snapshot).unwrap().id, 2);
        // An ambiguous lookup must not pass an absence assertion.
        assert!(
            std::panic::catch_unwind(|| {
                snapshot.expect_absent(SemanticRole::Button, "Save");
            })
            .is_err()
        );
        snapshot.expect_absent(SemanticRole::Button, "Discard");
        assert_eq!(
            snapshot
                .node_by_role(SemanticRole::Button, "Save", Some(1))
                .map(|node| node.id),
            Some(2)
        );
    }
}
