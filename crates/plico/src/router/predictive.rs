//! Android predictive back, after MyGO ui/touch_back.go at 2b2ff53d.

/// Preview notifications preceding a separately dispatched, committed system Back.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum BackGesture {
    Started,
    Progress(f32),
    Cancelled,
}
