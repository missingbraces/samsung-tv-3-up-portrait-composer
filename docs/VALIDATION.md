# Current validation

Validated locally on the available Apple Silicon Mac using Rust 1.101.0. The Mac release is ARM64. Windows x64 is cross-compiled with the matching official Rust toolchain and MinGW-w64. Native Windows GUI testing remains outstanding.

## Automated results

- Formatting and Clippy pass with warnings denied.
- All 24 tests pass. This includes 21 engine and persistence tests and three egui interaction and layout tests.
- All six drag-and-drop directions preserve the selected photo and crop.
- Crop panning survives a stationary pointer and release.
- Sidebar controls stay within their available width at an 1120 × 740 viewport and border widths 8, 10, and 12 px.
- Border tests cover every style at every integer width from 8 through 12, with white and colored frames. Flat white at 8 px preserves the existing appearance.
- Output-folder tests cover source-relative defaults, folder creation, input changes, persisted custom paths, resets, and blocked destinations.
- Schema migrations preserve existing exports, flat 8 px defaults, and configured output folders.
- The real-photo evaluator passes all 12 supplied inputs and all 12 JPG exports. Every JPG decodes to 3840 × 2160 and stays within its selected size ceiling.

| Group and style | Width | 1.5 MB limit | 4.5 MB limit | 10.5 MB limit |
| --- | ---: | --- | --- | --- |
| 1 / Flat | 8 px | 1.48 MB / Q80 | 3.94 MB / Q97 | 7.03 MB / Q100 |
| 2 / SoftBevel | 8 px | 1.48 MB / Q79 | 4.38 MB / Q98 | 6.75 MB / Q100 |
| 3 / Raised | 10 px | 1.47 MB / Q77 | 4.23 MB / Q97 | 7.39 MB / Q100 |
| 4 / Inset | 12 px | 1.49 MB / Q70 | 4.10 MB / Q96 | 7.69 MB / Q100 |

Quality is an encoder parameter rather than a perceptual score. Full JPGs and the machine-readable report are in the ignored `output/eval-border-styles/` folder. The reference-template check verifies the supplied reference independently. Current output geometry uses the later requested centered layout.

## Visual and native Mac checks

The packaged Mac app was exercised with the supplied photos and an isolated local data directory. The UI exposes Flat, Soft bevel, Raised, and Inset styles. Raised at 12 px updates the preview and width readout. The first-launch appearance remains flat white at 8 px.

A contact sheet in `output/border-options-review.png` was inspected at widths 8, 10, and 12 px. Each style includes a scaled full frame and magnified upper-left and lower-right corner details. Highlights and shadows remain restrained, including at 8 px.

The native Save dialog opens in the input folder's `output` directory. That folder is created before the dialog opens. Cancelling leaves the composition intact. The Generate button stays below the scrolling settings. Prior native smoke checks verified JPG publication, generated-photo styling, and history after restart.

The full interface was inspected in a 1680 × 1000 content viewport. The compact sidebar has a headless layout regression test. A separate full native 1120 × 740 device check remains a manual checklist item.

The Mac package has a local ad hoc signature and links only to macOS system libraries and frameworks. It does not require Rust or Homebrew to run. Windows PE imports were checked for external runtime DLLs. Apple notarization and Windows signing are distribution steps beyond these local checks.
