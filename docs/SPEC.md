# Acceptance criteria

| Request | Acceptance |
| --- | --- |
| Local Rust app | Native executable for each supported OS, no server dependency |
| Mac or PC | Mac bundle and Windows executable packaging, CI native build matrix |
| Select a folder | Native picker, nonrecursive JPG and JPEG listing |
| Choose three portraits | Exactly three distinct revision-aware selections, EXIF-aware orientation |
| Centered layout | 3840 × 2160, identical 1152 × 1728 frames, 96 px side margins and gaps, 216 px top and bottom margins |
| Border styles | Flat default, subtle Soft bevel, Raised and Inset options, 8 px default width, 8–12 px adjustment, consistent preview and JPG shading |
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
