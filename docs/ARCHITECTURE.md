# Architecture

## Facts

The project is a native Rust application. eframe and egui provide the UI. rfd provides native folder and save dialogs. Rust image libraries decode, orient, crop, resize, compose, and encode photos. There is no web frontend, local HTTP server, cloud service, or application database process.

A standalone executable is built for each OS and CPU architecture. The Mac app bundle contains its executable, icon, and metadata. The Windows package contains one executable.

## Assumptions

- 4K means UHD 3840 × 2160.
- The original reference guides the style. The requested centered layout supersedes its small alignment differences. Charcoal and white remain the default colors.
- Selecting positions means swapping photos among two or three fixed-size slots. Crop panning and zooming control framing without moving the template borders.
- A size setting means a maximum byte budget. Arbitrarily increasing file size offers no visual benefit.
- Input photos use sRGB. Wide-gamut ICC conversion is deferred.
- Folder selection covers the folder's direct children.

## Module boundaries

| Module | Responsibility |
| --- | --- |
| `catalog` | File discovery and canonical file revision identity |
| `photos` | Bounded image decoding and EXIF normalization |
| `layout` | Centered pixel geometry and background colors |
| `border` | Shared thin-border shading and pixel rendering |
| `model` | Composition, slot selection, crop math, size validation |
| `export` | Full-resolution rendering, JPEG size search, atomic output |
| `desktop` | Open the actual export folder with the OS file manager, shell-free path arguments |
| `settings` | Portable per-layout defaults, validation and atomic JSON persistence |
| `history` | Versioned local activity and atomic JSON persistence |
| `worker` | Background catalog, thumbnail, preview, and export jobs |
| `app` | Visual state, interactions, and rendering commands |
| `triptych-eval` | Reproducible real-photo evaluation |

The model and renderer do not depend on GUI coordinates. Crop positions are normalized. Both preview and export use `Crop::source_rect`. Export rounds crop boundaries to source pixels before Lanczos resizing. Preview uses normalized texture coordinates, so subpixel interpolation can differ slightly from the final encoded image.

The UI applies events on one thread. A dedicated loader decodes queued thumbnails and previews. A separate cancellable folder scan reads headers and metadata. An export runs on its own thread against an immutable composition snapshot. Event and image queues are bounded. Thumbnails are loaded on demand for visible rows. Virtual scrolling avoids laying out thousands of rows per frame. Texture caches are bounded to 192 thumbnails and six previews.

## Export and persistence guarantees

Inputs are checked against their selected revision before and after decoding. Duplicate source paths are rejected. Photos are processed sequentially to bound peak memory. Zoom crops the source before resizing, rather than creating an oversized intermediate canvas.

JPEG output uses fixed 4:4:4 chroma sampling so quality searches use comparable settings. Binary quality search chooses a fitting integer quality. A final byte-count check is inherent in candidate selection. A sibling temporary file is flushed before no-clobber publication. Output name collisions fail safely.

Only a successful export records a generated event. Failed exports leave inputs available. History persistence uses a sibling temporary file and atomic replacement. Schema mismatches and parse failures disable history writes while preserving the original file. Export and history are two separate filesystem operations. A power loss after image publication and before history publication can leave a valid JPG without a history event. This limitation should remain explicit until a transactional journal is justified.

The file revision identity is a pragmatic local-workflow tradeoff. It avoids hashing every large source during browsing. It does not detect replacements that preserve path, byte length, and modification time.

## Recommendations for future changes

Keep new image behavior in the shared engine. Keep OS integration behind narrow boundaries. Add a small module when a distinct responsibility emerges, rather than creating traits for hypothetical backends. History schema 2 adds custom colors and sorting preferences. Loading schema 1 supplies compatible defaults and upgrades the schema in memory. A regression fixture verifies preserved exports. Schema 3 defines the output folder as an explicit override. Legacy last-save locations reset to the source-relative default during migration. The default is resolved from the active source folder and created on demand before opening the Save dialog. Schema 4 adds border style and width. Older records default to flat at 8 px, and schema-3 custom output folders are preserved. Border width changes inset the photo and keep the outer frame geometry fixed. Schema 5 adds layout mode and separation. Historical compositions deserialize as 3-up with 96 px gaps and preserve their original border styles and widths. New settings default to Soft bevel at 12 px. Earlier default flat 8 px preferences upgrade to the new default while custom preferences are retained.

Composition placements are a vector validated against the selected layout's count. Selection capacity remains bounded at three. Switching layouts retains the first selected photos in order, clears hidden slots and transient gestures, and resets the separation to the selected preset. The same layout function supplies frame positions for preview and export. The 2-up built-in gap is now 240 px, wider than 3-up's 96 px. Schema 6 introduced the earlier 240 px default. Schema 7 migrates that default and the original 144 px default to 200 px, while preserving other custom gaps and historical export snapshots.

`frames_with_margin` is the shared preview and export geometry source. It delegates three-up geometry to `frames_with_border`. Two-up defaults to 1920 px tall frames with 120 px margins above and below. The top/bottom margin control ranges from 0 to 720 px. Frame height is the canvas height minus twice that margin, and width is rounded to the nearest pixel at a 2:3 ratio (1280 px at 120 px margins). Borders are inset at every width, preserving those outer bounds and aspect ratio. Source cropping uses the resulting inner rectangle, avoiding stretching. Three-up retains its earlier behavior. Borders through 12 px retain the prior frame bounds. Above 12 px, the default 1128 × 1704 photo area is surrounded by the requested border. The available frame width is the canvas width minus all selected gaps, divided by the slot count. If a thicker border exceeds that allowance, the photo width is reduced and its height follows proportionally. Dimensions are rounded to even pixels for symmetric margins. The photo grows back when constraints are relaxed. This preserves exact gaps and prevents overlap or clipping. Border width now accepts 8 through 30 px, with built-in widths of 30 px for 2-up and 12 px for 3-up.

Schema 8 adds `vertical_margin` to preferences and composition snapshots. Missing values deserialize to 200 px for compatibility. Preferences clamp to 0–720 px and export rejects invalid values. Switching layouts retains the margin preference, while three-up geometry ignores it.

Schema 9 initially set a 300 px gap. Schema 10 changes the built-in gap and earlier 300 px default to 240 px. Earlier migrations upgrade built-in two-up preferences to 240 px gap, 120 px margin and Soft bevel at 30 px. Historical composition snapshots are untouched. Compatibility deserialization retains the original 200 px margin for old snapshots.

Portable defaults are independent of activity history. `composer-settings.json` stores version 1 with optional presets for each layout and the last saved startup layout. Explicit Save as defaults atomically replaces this file, updates the startup layout and retains the other preset. On launch, a saved preset overrides last-used layout controls from history. Without a saved preset, history continues to restore the last session. Switching and resetting use saved presets or built-in settings. Photos, crop settings and output-folder preferences are excluded.

On macOS the file lives beside the `.app`, preserving the signed bundle. Other builds store it beside the executable. An explicit `--data-dir` redirects the file for isolated tests. Load errors preserve the file and block replacement through the UI. Write failures leave the previous defaults intact and display an error. A writable app folder is required. History remains in the established local app data directory.


For broader distribution, prioritize signed Windows binaries, Apple signing and notarization, cross-architecture artifacts, accessibility testing, and managed ICC conversion. Those require distribution targets or user requirements beyond this local build.

Schema 11 changes the initial sort to Date Taken, oldest first, and migrates the earlier filename preference. Other date-sort preferences are retained. Capture metadata is extracted during the background header scan using the EXIF parser. Invalid or missing capture dates do not reject an otherwise valid photo. DateTimeOriginal and optional SubSecTimeOriginal are ordered in camera local time. Filesystem dates are never substituted. Filename and path break ties.

## Open questions

- Should a future version use content-based history across moved or renamed files?
- Are wide-gamut photo workflows required?
- Should future templates be user-editable or remain fixed presets?

None of these questions blocks the requested local workflow.
