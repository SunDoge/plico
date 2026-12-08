//! Shared results and appearance for Liquid Glass controls.

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ClearButtonResponse {
    pub clicked: bool,
    /// The scripted press released during this declaration.
    pub pulse_finished: bool,
}

#[derive(Debug, Default, PartialEq, Eq, Clone, Copy)]
pub enum ActionState {
    #[default]
    Idle,
    Pending,
    Success,
}
