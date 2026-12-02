use plist::Value;

pub(super) fn names(mut load: impl FnMut(&str) -> Option<Value>) -> Vec<String> {
    if let Some(Value::Array(order)) = load("symbol_order.plist") {
        let names: Vec<_> = order.into_iter().filter_map(Value::into_string).collect();
        if !names.is_empty() {
            return names;
        }
    }
    if let Some(Value::Dictionary(catalog)) = load("name_availability.plist")
        && let Some(Value::Dictionary(symbols)) = catalog.get("symbols")
    {
        let mut names: Vec<_> = symbols.keys().cloned().collect();
        names.sort_unstable();
        return names;
    }
    Vec::new()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn system_order_wins_and_missing_order_uses_sorted_symbol_keys() {
        let order = Value::Array(vec!["z".into(), true.into(), "a".into()]);
        assert_eq!(
            names(|file| {
                assert_eq!(file, "symbol_order.plist");
                Some(order.clone())
            }),
            ["z", "a"]
        );
        let catalog = Value::Dictionary(
            [(
                "symbols",
                Value::Dictionary([("z", true), ("a", false)].into_iter().collect()),
            )]
            .into_iter()
            .collect(),
        );
        assert_eq!(
            names(|file| match file {
                "symbol_order.plist" => Some(Value::Array(vec![true.into()])),
                "name_availability.plist" => Some(catalog.clone()),
                _ => unreachable!(),
            }),
            ["a", "z"]
        );
        assert!(names(|_| None).is_empty());
    }
}
