//! Task commands follow MyGO ui/markdown/view.go: emit intent and render the source.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Marker {
    pub byte: usize,
    pub checked: bool,
}

/// A requested task-list change in the displayed Markdown.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TaskChange {
    /// One-based source line, including lines inside quotes and lists.
    pub line: usize,
    /// The requested state.
    pub checked: bool,
    marker: usize,
}

impl TaskChange {
    pub(super) fn new(source: &str, marker: Marker) -> Self {
        let mut line = 1;
        let mut previous = 0;
        for byte in source.as_bytes()[..marker.byte].iter().copied() {
            if byte == b'\r' || byte == b'\n' && previous != b'\r' {
                line += 1;
            }
            previous = byte;
        }
        Self {
            line,
            checked: !marker.checked,
            marker: marker.byte,
        }
    }

    /// Replace this task's marker in the source snapshot that produced the event.
    /// Returns false if the marker is absent or already has the requested state.
    pub fn apply_to(self, source: &mut String) -> bool {
        let Some(marker) = source
            .as_bytes()
            .get(self.marker..self.marker.saturating_add(3))
        else {
            return false;
        };
        let [b'[', status, b']'] = marker else {
            return false;
        };
        let checked = match status {
            b'x' | b'X' => true,
            b' ' | b'\t' | 0x0b | 0x0c => false,
            _ => return false,
        };
        if checked == self.checked {
            return false;
        }
        source.replace_range(
            self.marker + 1..self.marker + 2,
            if self.checked { "x" } else { " " },
        );
        true
    }
}
