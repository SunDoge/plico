use plico_tree::prelude::TableColumnSpec;

pub(in crate::component_preview) const fn fixed_column(
    id: &'static str,
    title: &'static str,
    width: f32,
) -> TableColumnSpec<'static> {
    TableColumnSpec {
        width,
        ..TableColumnSpec::new(id, title)
    }
}
