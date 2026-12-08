use plico_tree::prelude::*;

pub(super) fn preview(ui: &mut Ui<'_>) {
    let options = [
        SelectOption::new("apple", "Apple", "Apple"),
        SelectOption::new("blueberry", "Blueberry", "Blueberry"),
        SelectOption::new("pear", "Pear", "Pear"),
        SelectOption::new("pineapple", "Pineapple", "Pineapple"),
        SelectOption::new("plum", "Plum", "Plum").disabled(true),
    ];
    ui.local(
        || ("Apple", String::new()),
        |(selected, query), ui| {
            select("Fruit", selected, &options)
                .searchable(query)
                .width(220.)
                .show(ui);
        },
    );
}
