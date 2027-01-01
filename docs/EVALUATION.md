# Evaluation and improvement process

## Required gates

Run formatting, Clippy with warnings denied, and all tests before shipping. CI repeats the checks and native tests on Mac and Windows. Do not claim a platform has been tested until its native job or device run passes.

Gesture tests simulate real egui pointer frames. They check two-up layout transitions and swaps plus all six three-up source-to-destination slot swaps and crop stability while the pointer pauses and releases.

Engine tests cover geometry, aspect ratio, EXIF rotation, corrupt files, folder filtering, crop bounds, reorder semantics, decimal size limits, JPEG quality search, revision-aware history, history corruption, schema mismatch, atomic no-clobber output, duplicate inputs, and failed export cleanup.

The real-photo evaluator uses the 12 filenames provided with the original request. It renders twelve groups at three size ceilings, covering both layouts and border fitting at maximum width. The fourth group includes a noncentered zoom crop and pure-black background and a custom border color. A template scan independently verifies frame edges. Every export must decode to 3840 × 2160 and stay within its size ceiling. Every border pixel must match its selected style shading before JPEG compression. Each layout exercises Flat at 8 px, Soft bevel at 12 px, Raised at 20 px, and Inset at 30 px. Two-up gaps cover 32, 240, 256, and 384 px, with respective top/bottom margins of 0, 120, 400, and 720 px. Four extra 3-up groups use 30 px borders with gaps of 32, 96, 160, and 192 px. JPEG artifacts make exact postcompression border colors unsuitable as a gate.

Performance values are observations tied to machine, build profile, and workload. Compare release builds on the same machine. Investigate a repeatable slowdown above 20 percent over three runs before changing the accepted baseline. Do not hard-fail tests on a single timing sample.

## Human visual evaluation

Use a 2560 × 1440 monitor, plus a 1120 × 740 window for overflow checks. Check empty, partially selected, fully selected, loading, exporting, error, and history states.

| Area | Acceptance |
| --- | --- |
| Library | Smooth scrolling, legible filenames, selection count, portrait filtering, clear generated styling |
| Borders | Review all styles at 8, 12, 20, and 30 px. Inspect whole frames plus magnified corners. Flat white 8 px must preserve the original appearance |
| Canvas | Both layouts centered, 2-up defaults to 120 px vertical margins, adjusts them with its slider and preserves consistent 2:3 frames, gap slider preserves exact separation and 3-up thick borders shrink photos proportionally when needed, correct borders and spacing, sharp previews, selection outline excluded from export |
| Arrange | Drag to each destination, drop outside to cancel, arrow controls preserve crop |
| Crop | Select all slots, pan to every edge, zoom 1× to 3×, reset without gaps or stretching |
| Output folder | Default input/output, create on generate, switch input folders, persist a custom folder, reset, cancel picker, blocked folder error |
| Reset | Restore saved or built-in active-layout controls, while preserving selection, crops and output folder |
| Defaults | Save different presets for both layouts, restart restores last saved layout and values, file beside executable or bundle, copy path, blocked writes and invalid config preserve original |
| Generate | Native save dialog, cancel leaves state intact, repeated filename does not overwrite. Open output folder opens the actual export directory, including Save As destinations, in the OS file manager |
| File size | Test 1.5, 4.5, 10.5 MB. Actual size is shown and never exceeds the limit |
| History | Restart after export, generated photos stay dimmed, edited photos become available |
| Failures | Corrupt JPG, removed photo, changed source, read-only output, invalid history |
| Close | Closing during export is blocked until publication completes |
| Platforms | Native folder selection and save dialog checked separately on Mac and Windows |

## Feedback loop

1. Record human feedback as a concrete expected and actual behavior. Include app version, OS, window size, and reproducible steps.
2. Classify it as a defect, requirement change, or visual preference. Keep these separate in the issue.
3. Add a regression case at the narrowest meaningful boundary. Use synthetic fixtures where possible. Use explicit opt-in local photo fixtures for visual issues.
4. Make the smallest coherent change. Run the relevant test during development.
5. Run the required gates once the change stabilizes. Re-run real-photo evaluation for renderer, encoder, crop, orientation, or layout changes.
6. Compare artifacts and ask the human to judge visual preference changes. Keep before and after evidence.
7. Update the acceptance criteria only when the requirement itself changes. Never relax a failing check just to make a patch pass.

Generated reports and photos belong under `output/`. Do not commit personal photos, absolute user paths, or local history. The application does not modify its own code, train a model, or send feedback anywhere.
