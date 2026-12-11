# Interaction Studio

Run `cargo run --locked -p gallery` and open **Interaction studio** in the sidebar. The buttons below the preview open each scene for direct interaction. **Play sequence** runs through the reference order in the Gallery. **Present** hides the Gallery chrome. Press Escape to leave the presentation.

The Gallery reuses the framework's segmented selection, accordion, popover, canvas, text input, drag and drop, and scalar animation APIs. `plico_tree::widgets::interaction` provides the shared card surface, numeric code editor, timed reveal, and expiring undo state. The examples use local sample content for checkout, verification, travel, weather, chat and API keys.

Record the same views with the virtual clock at 1080 × 1080:

```sh
cargo run --locked -p gallery -- \
  --scenario apps/gallery/scenarios/interaction-studio.json \
  --record reports/interaction-studio.mp4 --fps 60
```

To iterate on a single chapter, set `record_from_ms` and `time_ms` in a copy of
the scenario. For the checkout chapter use `"record_from_ms": 9683` and
`"time_ms": 12199`. The recorder replays the preceding frames without pixel
readback, so the chapter sees the same retained state as in the full sequence.
