//! Versioned interface between the counter host and its independently compiled UI.

#[derive(Clone, Copy)]
#[xabi::data]
pub struct State {
    pub count: i32,
    pub action: u32,
}

#[xabi::data]
pub struct Frame {
    pub json: String,
    pub count: i32,
}

#[xabi::xabi(id = "dev.plico.sdk.counter", version = 1)]
pub trait CounterView {
    fn render(&self, state: State) -> xabi::Result<Frame>;
}

#[cfg(test)]
#[test]
fn abi_layout() {
    xabi_assert::assert_abi!(XabiV1AbiTraitCounterView);
}
