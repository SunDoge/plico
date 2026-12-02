# Loading indicator comparison

Build the Gallery GPU addon and run the comparison with a read-only MyGO checkout.

```sh
bun run --cwd apps/gallery-bun-tests build:gpu
uv run --with pillow --with numpy scripts/loading-parity/compare.py --mygo /path/to/mygo
```

The script checks the MyGO checkout against `2b2ff53df70eea8fe5edf74e05b941e6e44cb4dc` and records both revisions. Pass `--reference-revision <commit>` to measure a different baseline, or `--reuse --output <report>` to reanalyze saved captures. Both renderers use 40-DIP indicators, one-second cycles and virtual times of 0 and 300 ms. The suite captures the full Gallery through its GPU addon, locates the 29 indicators via their accessibility bounds, and compares them to 64-DIP MyGO Tester canvases at 1× and 4× device scale.

Results go to `reports/loading-parity`. Each scale has a `metrics.csv`, `summary.json` and labeled `overlays.png`. In the overlay, black denotes shared ink, red indicates more reference ink and blue indicates more Gallery ink. The script samples the Gallery's flat background and opaque foreground to convert both themes to ink opacity. It allows one integer physical-pixel translation per row and records the result. Individual indicators and animation phases share the same row translation.

The CSV reports raw and aligned opacity errors, relative integrated ink, and a smoothed error after a separable 1:2:1 filter at logical-pixel resolution. Relative errors are normalized by the sum of the maximum ink opacities. Interior errors measure opacity in reference neighborhoods that are already flat. At 4×, both images are area-averaged to 1-DIP samples before these metrics are computed.
