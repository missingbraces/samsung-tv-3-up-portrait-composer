# Local validation

Validated on the available Apple Silicon Mac using Rust 1.101.0. The release package is an ARM64 macOS app. A Windows x64 executable was also successfully cross-compiled with the matching official Rust 1.101.0 toolchain and MinGW-w64. Its runtime has not been tested on Windows.

## Automated results

- Formatting passes.
- Clippy passes for all targets with warnings denied.
- 17 tests pass. This includes 15 engine tests and two egui gesture regression tests.
- The real-photo evaluator passes all 12 supplied inputs and 12 exports.
- The supplied template passes the independent frame-edge measurement check.
- All evaluation outputs decode to 3840 × 2160 and stay within their size limits.

| Photo group | 1.5 MB limit | 4.5 MB limit | 10.5 MB limit |
| --- | --- | --- | --- |
| 1 | 1.48 MB / Q80 | 3.94 MB / Q97 | 7.03 MB / Q100 |
| 2 | 1.47 MB / Q79 | 4.37 MB / Q98 | 6.73 MB / Q100 |
| 3 | 1.49 MB / Q78 | 4.19 MB / Q97 | 7.35 MB / Q100 |
| 4 | 1.47 MB / Q70 | 4.06 MB / Q96 | 7.63 MB / Q100 |

The maximum-quality outputs are naturally smaller than 10.5 MB. JPEG quality is an encoder parameter, not a measured perceptual score. Full machine-readable results and JPGs are in the ignored `output/eval-centered-colors/` folder.

## Native Mac checks

The packaged app opened successfully and listed 179 portraits from the supplied local folder. Three sample photos appeared in the correct template. Selection, slot reordering, zoom controls, background choices, both slider endpoints, and the native save dialog were exercised.

A native GUI export produced a 4,498,149-byte JPG at quality 98. Its three filenames appeared in history. The library dimmed all three generated photos. After closing and reopening the app with the same isolated data directory, the generated count remained three.

The UI review found clipped footer controls and missing arrow glyphs. The final build fixes both. Crop panning was also corrected after inspection found that a per-frame drag delta could reset the position while the pointer paused. A real pointer-frame regression test now verifies that panning holds its position through pause and release. Both gesture tests pass. The reorder test covers all six source-to-destination combinations.

The final 1680 × 1000 content viewport was visually inspected. A separate 1120 × 740 native device check and a Windows GUI run remain manual checklist items. Do not describe those as validated.

The Mac package has an ad hoc local signature. Its executable links to macOS system libraries and frameworks only. It does not require Homebrew or Rust to run. Apple notarization and Windows signing are not part of this local validation.

## Windows artifact checks

The Windows executable is a 64-bit PE GUI application built for `x86_64-pc-windows-gnu`. C runtime linkage is static where supported. The PE import table was inspected to check for external runtime DLL requirements. The native Windows CI job remains responsible for MSVC compilation and runtime tests on a Windows host. Cross-compilation alone does not validate native dialogs, rendering drivers, or filesystem behavior on a PC.

## Centered layout and color update

The current package uses identical centered frames and equal gaps. Regression tests verify all margins, custom background and border colors, sorting direction, missing creation timestamps, and schema-1 history migration to schema 2. The updated real-photo run passed all 12 exports. The renamed Mac UI exposes both color pickers and all three sort modes. Creation-date sorting was exercised on the supplied folder.
