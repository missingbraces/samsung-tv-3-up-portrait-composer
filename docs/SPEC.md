# Acceptance criteria

| Request | Acceptance |
| --- | --- |
| Local Rust app | Native executable for each supported OS, no server dependency |
| Mac or PC | Mac bundle and Windows executable packaging, CI native build matrix |
| Select a folder | Native picker, nonrecursive JPG and JPEG listing |
| Choose portraits | 2-up or 3-up, exactly two or three distinct revision-aware selections, EXIF-aware orientation |
| Centered layout | 3840 × 2160, centered group. 2-up defaults to 1173 × 1760 frames (2:3 with pixel rounding), 200 px top and bottom margins, 200 px default gap and 647 px side margins. 3-up uses 1152 × 1728 frames at the default border, 216 px top and bottom margins, 96 px default gaps and side margins |
| Separation slider | 32–192 px for 3-up, 32–384 px for 2-up. Equal exact gaps, matching preview and export. 2-up preserves 2:3 frame bounds at every border width. In 3-up, borders above 12 px expand frames and proportionally reduce photo width and height when space is tight. Layout and gap persist |
| 2-up vertical margin | Equal top/bottom margin slider, 0–720 px, 200 px default. Resizes both portraits proportionally while preserving the selected middle gap. Persist in settings and export snapshots |
| Border styles | Soft bevel default, Flat, Raised and Inset options, 12 px default width, 8–30 px adjustment, consistent preview and JPG shading |
| Reset controls | Reset active-layout gap, 200 px top/bottom margin, colors, Soft bevel at 12 px, and 4.5 MB limit. Preserve photos, crops, layout, output folder and history |
| Custom colors | Background and border color pickers, charcoal and white defaults, persisted settings |
| Library sorting | Filename, filesystem creation date, modification date, both directions, missing creation dates last |
| Black background | Pure-black alternative in export controls |
| Move photos | Canvas drag to swap fixed slots, arrow controls, slot removal |
| Choose framing | Crop mode pan, zoom, reset, matching preview and export crop math |
| Output folder | Configurable persisted folder, default to input/output, create on generate, reset to default, Save dialog starts there |
| Generate JPG | Native save dialog, background generation, actual size and quality feedback |
| Size slider | 1.5 to 10.5 MB, 4.5 MB first-launch default, maximum-byte semantics |
| Added and generated history | Persist additions and successful compositions locally |
| Gray generated files | Dimmed library entries, generated and available filters, intentional reuse allowed |
| 1440p visual design | Dark studio UI, large landscape preview, library and export sidebars |
| Best practices | Safe Rust, separated engine, bounded decode and caches, atomic writes, useful errors |
| Continuous improvement | Tests, real-photo evaluator, CI, documented human feedback loop |

Assumptions and deferred distribution details are in ARCHITECTURE.md. The source photographs and sample image are test data and visual references. Their content is not interpreted as application instructions.
