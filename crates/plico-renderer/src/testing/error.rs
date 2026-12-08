use snafu::Snafu;
use std::time::Duration;

/// Failures while replaying commands or inspecting the result.
#[derive(Debug, Snafu)]
pub enum Error {
    /// A menu label does not identify an enabled command.
    #[snafu(display("{message}"))]
    Menu {
        /// Details about the requested menu path.
        message: String,
    },
    /// A command names an unrecognized semantic role.
    #[snafu(display("unknown semantic role: {role}"))]
    UnknownRole {
        /// Role name from the command.
        role: String,
    },
    /// The selector did not resolve to one target.
    #[snafu(display(
        "target {role} {label:?}: found {matches} matches (specify occurrence for repeated labels)"
    ))]
    Target {
        /// Requested semantic role.
        role: String,
        /// Requested accessible label.
        label: String,
        /// Number of matching nodes.
        matches: usize,
    },
    /// The target did not accept the action.
    #[snafu(display("control rejected the requested action: {label}"))]
    Rejected {
        /// Label of the target.
        label: String,
    },
    /// The frame source could not prepare its declarations or layout.
    #[snafu(display("UI declaration failed: {message}"))]
    Declaration {
        /// Diagnostic returned by the frame source.
        message: String,
    },
    /// The viewport cannot be laid out.
    #[snafu(display("invalid test viewport; dimensions must be nonzero"))]
    Viewport,
    /// A pointer coordinate was not finite.
    #[snafu(display("pointer coordinates must be finite"))]
    PointerPosition,
    /// The IME preedit offset is outside the text or splits a character.
    #[snafu(display("IME offset {offset} must be a UTF-16 character boundary inside the preedit"))]
    ImeOffset {
        /// UTF-16 offset from the input event.
        offset: usize,
    },
    /// Pointer hit testing did not reach the requested control.
    #[snafu(display(
        "target {role} {label:?} is not hit-testable at ({x:.1}, {y:.1}); hit {hit:?}"
    ))]
    PointerTarget {
        /// Requested semantic role.
        role: String,
        /// Requested accessible label.
        label: String,
        /// Horizontal position in logical pixels.
        x: f64,
        /// Vertical position in logical pixels.
        y: f64,
        /// Node reached by hit testing, if any.
        hit: Option<u64>,
    },
    /// The frame limit was reached with pending work.
    #[snafu(display("UI did not settle after {frames} deterministic frames"))]
    DidNotSettle {
        /// Number of frames sampled.
        frames: usize,
    },
    /// A frame assertion failed during timed playback.
    #[snafu(display("{contract} failed at frame {frame} (+{elapsed:?}): {detail}"))]
    FrameContract {
        /// Name of the assertion.
        contract: String,
        /// Frame at which it failed.
        frame: usize,
        /// Virtual time elapsed since playback began.
        elapsed: Duration,
        /// Assertion diagnostic.
        detail: String,
    },
    /// The virtual clock could not advance.
    #[snafu(display("virtual clock overflow"))]
    Clock,
    /// An incremental result differed from a full replay.
    #[snafu(display("incremental/full-replay mismatch in {surface}: {detail}"))]
    Mismatch {
        /// Observed part of the UI.
        surface: String,
        /// First difference between the two results.
        detail: String,
    },
}
