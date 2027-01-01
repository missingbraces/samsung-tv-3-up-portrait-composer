# Current validation

Validated locally on the available Apple Silicon Mac using Rust 1.101.0. The Mac release is ARM64. Windows x64 is cross-compiled with the matching official Rust toolchain and MinGW-w64. Native Windows GUI testing remains outstanding.

## Automated results

- Formatting and Clippy pass with warnings denied.
- All 47 tests pass. This includes 33 engine and persistence tests, seven egui interaction tests, four portable settings tests, two EXIF capture-date tests and one desktop folder-resolution test.
- All six 3-up drag-and-drop directions preserve the selected photo and crop. 2-up swapping, selection limits, and transitions also pass.
- Date Taken tests cover real JPEG header extraction, invalid calendar dates, absent capture metadata, oldest/newest direction, and missing dates last.
- Crop panning survives a stationary pointer and release.
- Sidebar controls stay within their available width at an 1120 × 740 viewport and border widths 8, 12, 20, and 30 px.
- Border tests cover every style at every integer width from 8 through 30, with white and colored frames. Flat white at 8 px preserves the existing appearance.
- Geometry tests cover both layouts throughout their gap and 8–30 px border ranges. Exact gaps and symmetric margins hold. Two-up defaults to 1760 px height and 200 px top and bottom margins. Every integer margin from 0 to 720 px preserves the 2:3 frame ratio, exact selected middle gap and symmetric margins. Three-up tight spacing reduces photo width and height proportionally, then restores them when relaxed.
- Reset tests verify saved presets or built-in per-layout controls while preserving selected photos, crops and output folder.
- Portable-default tests cover both presets, startup precedence after restart, atomic writes, Mac bundle and executable paths, invalid settings, damaged files, and blocked destinations.
- The built-in 2-up preset is 240 px gap, 120 px margin, Soft bevel and 30 px border width.
- Migration tests upgrade the earlier 144 px and 240 px two-up defaults to 200 px and retain other custom gaps.
- Margin tests verify persisted preferences, export snapshots, 200 px legacy defaults, exact exported edges and invalid-margin rejection.
- The export-folder action resolves the actual export destination, including spaces and Unicode, and reports missing folders. File-manager launch smoke tests remain part of the native platform checklist.
- Output-folder tests cover source-relative defaults, folder creation, input changes, persisted custom paths, resets, and blocked destinations.
- Schema migrations preserve existing exports and configured output folders. Historical exports retain their original borders. Preferences upgrade the earlier flat 8 px default to Soft bevel at 12 px.
- The real-photo evaluator passes all 12 supplied inputs and all 36 JPG exports across both layouts. Every JPG decodes to 3840 × 2160 and stays within its selected size ceiling.

| Layout / style | Gap | Top/bottom margin | Border | 1.5 MB limit | 4.5 MB limit | 10.5 MB limit |
| --- | ---: | ---: | ---: | --- | --- | --- |
| Three / Flat | 96 px | auto | 8 px | 1.48 MB / Q80 | 3.94 MB / Q97 | 7.03 MB / Q100 |
| Three / SoftBevel | 96 px | auto | 12 px | 1.48 MB / Q79 | 4.39 MB / Q98 | 6.76 MB / Q100 |
| Three / Raised | 96 px | auto | 20 px | 1.47 MB / Q77 | 4.23 MB / Q97 | 7.38 MB / Q100 |
| Three / Inset | 96 px | auto | 30 px | 1.48 MB / Q69 | 4.16 MB / Q96 | 7.76 MB / Q100 |
| Two / Flat | 32 px | 0 px | 8 px | 1.48 MB / Q79 | 4.25 MB / Q97 | 7.58 MB / Q100 |
| Two / SoftBevel | 240 px | 120 px | 30 px | 1.50 MB / Q82 | 3.89 MB / Q98 | 5.63 MB / Q100 |
| Two / Raised | 256 px | 400 px | 20 px | 1.37 MB / Q95 | 2.97 MB / Q100 | 2.97 MB / Q100 |
| Two / Inset | 384 px | 720 px | 30 px | 0.98 MB / Q100 | 0.98 MB / Q100 | 0.98 MB / Q100 |
| Three / Flat | 32 px | auto | 30 px | 1.46 MB / Q79 | 3.97 MB / Q97 | 7.04 MB / Q100 |
| Three / SoftBevel | 96 px | auto | 30 px | 1.47 MB / Q78 | 4.41 MB / Q98 | 6.77 MB / Q100 |
| Three / Raised | 160 px | auto | 30 px | 1.49 MB / Q78 | 4.13 MB / Q97 | 7.19 MB / Q100 |
| Three / Inset | 192 px | auto | 30 px | 1.47 MB / Q72 | 4.37 MB / Q97 | 7.31 MB / Q100 |

Quality is an encoder parameter rather than a perceptual score. Full JPGs and the machine-readable report are in the ignored `output/eval-default-gap-240/` folder. The reference-template check verifies the supplied reference independently. Current output geometry uses the later requested centered layout.

## Visual and native Mac checks

The packaged Mac app was exercised with supplied photos and an isolated data directory. The prior native check showed the earlier 300 px gap, 120 px margin, Soft bevel and 30 px width. The later 240 px gap update is verified by automated tests and the real-photo evaluator. Clicking Save as defaults produced a successful save message with the JSON path. Automated restart tests verify restoration of the saved preset even when later unsaved changes were written to history. Native Windows GUI testing remains outstanding.

A contact sheet in `output/border-options-review.png` was inspected at widths 8, 10, and 12 px. Each style includes a scaled full frame and magnified upper-left and lower-right corner details. Highlights and shadows remain restrained, including at 8 px.

The native Save dialog opens in the input folder's `output` directory. That folder is created before the dialog opens. Cancelling leaves the composition intact. The Generate button stays below the scrolling settings. Prior native smoke checks verified JPG publication, generated-photo styling, and history after restart.

The full interface was inspected in a 1680 × 1000 content viewport. The compact sidebar has a headless layout regression test. A separate full native 1120 × 740 device check remains a manual checklist item.

The Mac package has a local ad hoc signature and links only to macOS system libraries and frameworks. It does not require Rust or Homebrew to run. Windows PE imports were checked for external runtime DLLs. Apple notarization and Windows signing are distribution steps beyond these local checks.
