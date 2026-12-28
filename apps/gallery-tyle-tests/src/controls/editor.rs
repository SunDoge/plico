use super::*;
#[derive(Debug, Clone, tyle::Tyle, plico::Defaults)]
#[required(caption)]
pub struct Checkout {
    card: String,
    search: String,
    consent: bool,
    disabled: bool,
    #[initial(true)]
    linked: bool,
    #[initial(true)]
    invalid: bool,
    caption: String,
}

impl Checkout {
    #[rustfmt::skip]
    pub(super) fn show(&mut self, ui: &mut Ui<'_>) {
        column().gap(8.).show(ui, |ui| {
            let caption = text(&self.caption).show_id(ui);
            let (card, _) = text_input("Number", &mut self.card).show_id(ui);
            let (hint, _) = row().gap(4.).group("").show_id(ui, |ui| {
                text("Digits only.").show(ui);
                text("Keep the card nearby.").show(ui);
            });
            let error = text("Check the card number.").show_id(ui);
            if self.linked {
                ui.labelled_by(card, caption);
                ui.described_by(card, hint);
                ui.described_by(card, "Used for verification.");
                ui.described_by(card, hint);
                ui.error_message(card, "The card number is required.");
                ui.error_message(card, error);
                ui.set_invalid(card, self.invalid);
            }
            let (query, _) = text_input("Query", &mut self.search).search(true).show_id(ui);
            let query_label = text("Find a receipt").show_id(ui);
            ui.labelled_by(query, query_label);

            let (consent, _) = checkbox("", &mut self.consent).disabled(self.disabled).show_id(ui);
            ui.memo(consent, |ui| {
                let caption = text("Save payment method").show_id(ui);
                ui.labelled_by(consent, caption);
            });
        });
    }
}

#[tyle::export]
pub fn mount_checkout() {
    let checkout = Checkout::with_defaults("Card number".into());
    mount(Fixture::Checkout(checkout), Size::new(500., 620.))
}

#[derive(Debug, Clone, tyle::Tyle, plico::Defaults)]
#[required(name)]
pub struct FilenameState {
    pub name: String,
    pub changes: u32,
    pub other_clicks: u32,
}

#[tyle::export]
pub fn mount_editable_filename(name: String) {
    mount(
        Fixture::Filename(FilenameState::with_defaults(name)),
        Size::new(420., 160.),
    )
}

#[tyle::export]
pub fn checkout_state() -> Checkout {
    with_ui(|ui| match ui.view() {
        Fixture::Checkout(view) => view.clone(),
        _ => panic!("mount checkout first"),
    })
}
#[tyle::export]
pub fn filename_state() -> FilenameState {
    with_ui(|ui| match ui.view() {
        Fixture::Filename(view) => view.clone(),
        _ => panic!("mount editable filename first"),
    })
}
#[tyle::export]
pub fn update_checkout(caption: String, disabled: bool, linked: bool, invalid: bool) {
    update(|fixture| {
        let Fixture::Checkout(view) = fixture else {
            panic!("mount checkout first")
        };
        view.caption = caption;
        view.disabled = disabled;
        view.linked = linked;
        view.invalid = invalid;
    });
}
#[derive(tyle::Tyle)]
pub struct Composition {
    text: String,
    anchor: i64,
    head: i64,
    marked_start: Option<i64>,
    marked_end: Option<i64>,
    caret_height: f64,
    multiline: bool,
}
#[tyle::export]
pub fn ime_snapshot() -> Option<Composition> {
    UI.with_borrow(|ui| {
        let s = ui.as_ref()?.source.ime_state()?;
        let mut range = s.input.selection_utf16;
        if s.input.selection_reversed {
            std::mem::swap(&mut range.start, &mut range.end);
        }
        Some(Composition {
            text: s.input.surrounding_text,
            anchor: range.start as i64,
            head: range.end as i64,
            marked_start: s.input.marked_range_utf16.as_ref().map(|r| r.start as i64),
            marked_end: s.input.marked_range_utf16.map(|r| r.end as i64),
            caret_height: s.cursor_area[3] - s.cursor_area[1],
            multiline: s.input.multiline,
        })
    })
}
#[tyle::export]
pub fn preedit_selection(text: String, anchor: u32, head: u32) -> bool {
    let offset = |target: u32| {
        let mut units = 0;
        for (byte, ch) in text.char_indices() {
            if units == target {
                return Some(byte);
            }
            units += ch.len_utf16() as u32;
        }
        (units == target).then_some(text.len())
    };
    let (Some(a), Some(b)) = (offset(anchor), offset(head)) else {
        return false;
    };
    with_ui_mut(|ui| {
        ui.dispatch_event(plico_renderer::platform::event::UiEvent::ime_preedit(
            text,
            Some((a, b)),
        ))
    });
    true
}
