//! Search field following MyGO ui/combobox.go at
//! 74c3f26d8725e839a611e7ce0ef38388a906db20 (third_party/mygo-LICENSE).
use crate::{InputNavigation, Key, Layout, prelude::*};

const SEARCH: SvgAsset = SvgAsset::new(
    r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none"
stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">
<path d="m21 21-4.34-4.34"/><circle cx="11" cy="11" r="8"/></svg>"#,
);

/// Events and focus from a search field.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SearchResponse {
    changed: bool,
    submitted: bool,
    focused: bool,
    navigation: Option<InputNavigation>,
}

impl SearchResponse {
    pub const fn changed(self) -> bool {
        self.changed
    }
    pub const fn submitted(self) -> bool {
        self.submitted
    }
    pub const fn focused(self) -> bool {
        self.focused
    }
    pub const fn navigation(self) -> Option<InputNavigation> {
        self.navigation
    }
}

/// A search field with a label, placeholder, and native editing.
pub fn search_field(
    cx: &mut UiContext,
    label: &str,
    placeholder: &str,
    value: &mut String,
) -> SearchResponse {
    search_box(cx, label, value)
        .placeholder(placeholder)
        .response()
}

/// Configure a search field with a controlled query.
pub fn search_box<'u, 'e, 's>(
    cx: &'u mut UiContext<'e>,
    label: &'s str,
    value: &'s mut String,
) -> SearchField<'u, 'e, 's> {
    let spacing = f32::from(cx.theme().metrics.spacing);
    let layout = cx
        .input_field()
        .focus_editor_on_click()
        .align(Align::Center)
        .padding_x(spacing * 2.)
        .gap(spacing * 1.5);
    SearchField {
        layout,
        label,
        placeholder: None,
        value,
        autofocus: false,
        focus: false,
        navigation: false,
        find: false,
    }
}

#[must_use = "call response to declare the search field"]
pub struct SearchField<'u, 'e, 's> {
    layout: Layout<'u, 'e>,
    label: &'s str,
    placeholder: Option<&'s str>,
    value: &'s mut String,
    autofocus: bool,
    focus: bool,
    navigation: bool,
    find: bool,
}

impl ImplicitKey for SearchField<'_, '_, '_> {
    fn key_of(&self) -> Key {
        self.layout.key_of()
    }

    fn set_key(mut self, key: Key) -> Self {
        self.layout = self.layout.set_key(key);
        self
    }
}

impl<'s> SearchField<'_, '_, 's> {
    /// Text shown when the query is empty.
    pub fn placeholder(mut self, placeholder: &'s str) -> Self {
        self.placeholder = Some(placeholder);
        self
    }

    pub fn width(mut self, width: impl Into<Length>) -> Self {
        self.layout = self.layout.width(width);
        self
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.layout = self.layout.disabled(disabled);
        self
    }

    /// Focus the editor when it first mounts.
    pub fn autofocus(mut self, enabled: bool) -> Self {
        self.autofocus = enabled;
        self
    }

    /// Request focus explicitly for this declaration.
    pub fn request_focus(mut self, requested: bool) -> Self {
        self.focus = requested;
        self
    }

    /// Route arrows and page navigation into the search response.
    pub fn navigation(mut self, enabled: bool) -> Self {
        self.navigation = enabled;
        self
    }

    pub(crate) fn for_find(mut self) -> Self {
        self.find = true;
        self.autofocus = true;
        self
    }

    pub fn response(self) -> SearchResponse {
        let Self {
            layout,
            label,
            placeholder,
            value,
            autofocus,
            focus,
            navigation,
            find,
        } = self;
        layout
            .children(|cx| {
                let m = cx.theme().metrics;
                let magnifier = f32::from(m.spacing) * 3.75;
                column(cx)
                    .width(magnifier)
                    .height(magnifier)
                    .shrink(0.)
                    .children(|cx| {
                        svg(cx, &SEARCH)
                            .size(magnifier, magnifier)
                            .color(Color::Muted);
                    });
                let placeholder = placeholder.map_or_else(
                    || cx.tr("search-placeholder", "Search"),
                    std::borrow::Cow::Borrowed,
                );
                let (mut editor, response) = text_input_string(cx, label, value)
                    .placeholder(placeholder)
                    .search(true)
                    .clear_search_on_escape(!find)
                    .autofocus(autofocus)
                    .request_focus(focus)
                    .select_all_on_autofocus(find)
                    .find_navigation(find)
                    .navigation(navigation)
                    .unstyled()
                    .width(0.)
                    .min_width(m.space(if find { 25 } else { 15 }))
                    .grow(1.)
                    .bound_response();

                let mut changed = response.changed();
                if !find && !editor.value.is_empty() {
                    let clear_label = cx.tr("search-clear", "Clear search");
                    let size = f32::from(m.space(4));
                    if button_base(cx, clear_label)
                        .keep_pointer_focus()
                        .tab_stop(false)
                        .width(size)
                        .height(size)
                        .shrink(0.)
                        .min_height(0.)
                        .padding(0.)
                        .align(Align::Center)
                        .justify(Justify::Center)
                        .radius(size * 0.5)
                        .background(Color::Muted)
                        .background_alpha(0.5)
                        .children(|cx| {
                            let inset = f64::from(size) * 0.3;
                            let end = f64::from(size) - inset;
                            let mut cross = crate::drawing::BezPath::new();
                            cross.move_to((inset, inset));
                            cross.line_to((end, end));
                            cross.move_to((end, inset));
                            cross.line_to((inset, end));
                            let mut drawing = crate::drawing::Drawing::default();
                            drawing.stroke(cross, Color::Surface, 1.5);
                            cx.draw(drawing);
                        })
                        .response
                        .clicked()
                    {
                        editor.clear(cx);
                        changed = true;
                        cx.engine.request_focus(editor.entity);
                        cx.request_rebuild();
                    }
                }
                SearchResponse {
                    changed,
                    submitted: response.submitted(),
                    focused: response.focused(),
                    navigation: response.navigation(),
                }
            })
            .inner
    }
}
