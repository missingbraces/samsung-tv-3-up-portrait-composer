# Samsung TV 3-Up Portrait Composer

A native Rust desktop app for turning two or three portrait JPGs into a 3840 × 2160 landscape composition. All photo processing happens locally. The app has no server, account, or runtime download requirement.

## See it in action

![Animated demo showing three portraits being added and rearranged with the left and right controls](docs/media/three-up-demo.gif)

Select three portraits, then move them between positions with the arrow controls. You can also drag photos between frames in **Arrange** mode. This recording uses generated sample illustrations.

[View a still image of the demo](docs/media/three-up-demo-poster.png).

## Run the app

On this Mac, open **dist/Samsung TV 3-Up Portrait Composer.app** after running the packaging script. On Windows x64, extract **dist/Samsung-TV-3-Up-Portrait-Composer-Windows.zip** and run **Samsung TV 3-Up Portrait Composer.exe**. The supplied PC executable was cross-compiled on Mac. A native Windows runtime check is still needed.

1. Open a folder of JPG or JPEG files. Filename extensions are case insensitive.
2. Choose **2-up** or **3-up** in the Layout controls, then select that many portrait photos. The slot numbers show their order.
3. The library defaults to **Date Taken**, oldest first. You can also sort by **Filename**, **Creation date**, or **Modification date**. Toggle the direction for A to Z or Z to A, or oldest or newest first. Date Taken uses EXIF DateTimeOriginal in camera local time, including available subseconds. Missing or invalid capture dates sort last in either direction. Equal dates use filename order. Creation date is the filesystem creation timestamp.
4. Use **Arrange** to drag photos between the frames. Arrow buttons also move slots.
5. Use **Adjust crop** to pan inside a frame. Select a photo and use its zoom slider for a closer crop. **Reset crop** restores the centered fit.
6. Choose background and border colors, then the size limit. Set **Output folder** if needed. Click **Generate 4K JPG**, then confirm a new output filename.

The source photos are never modified. The app refuses to overwrite existing output files, including source images. Generated photos appear dimmed and remain reusable. The **Available** filter hides generated photos. **History** lists exports and photos previously added to compositions.

Shortcuts: Command+O on Mac or Ctrl+O on Windows opens a folder. Command+Enter or Ctrl+Enter generates a composition.

## Save your own defaults

Choose a layout and adjust its controls, then click **Save as defaults**. The app saves a separate preset for 2-up and 3-up. It remembers the gap, top/bottom margin, background, border color, border style, border width, and output size limit. The last layout saved opens next time. Switching layouts and **Reset to defaults** restore that layout's saved preset. Layouts without a saved preset use their built-in defaults.

The file is **composer-settings.json**, beside the Windows executable or beside the macOS `.app` bundle. **Copy config path** copies its exact location. Keep the JSON beside the app when moving it. The app must be in a writable folder to save defaults. Failed writes are reported. Damaged or newer config files are preserved and saving stays disabled until repaired. History and output-folder preferences remain in local application data. `--data-dir` isolates both history and config for tests.

Built-in 2-up defaults are **240 px gap, 120 px top/bottom margin, Soft bevel, and 30 px border width**. Built-in 3-up defaults remain 96 px gap, Soft bevel and 12 px border width.

## Border styles

Choose **Flat**, **Soft bevel**, **Raised**, or **Inset** in the export settings. The built-in style is white **Soft bevel**, at **30 px for 2-up** or **12 px for 3-up**. A width slider supports **8–30 px**. Embossed styles use restrained highlights and shadows from the upper left. They also work with custom border colors. In 2-up, every border width stays inside the selected 2:3 portrait frame. In 3-up, widths through 12 px retain the existing frame bounds and thicker borders expand around the photo. If the frames would exceed the space available after reserving the selected gaps, photo width and height shrink together. Both layouts stay centered and the chosen gap remains exact. Reducing the border or gap restores the available photo height automatically. Style and width are remembered.

The preview and JPG renderer share the same shading rules. To inspect all styles at 8, 10, and 12 px with magnified corner details:

```sh
cargo run --locked --release --example border_samples -- /path/to/portrait.jpg output/border-review.png
```

The review image has Flat, Soft bevel, Raised, and Inset in rows, with 8, 10, and 12 px in columns.

## Output folder

By default, exports go to an `output` subfolder inside the selected input photo folder. For example, selecting `Pictures/Holiday` defaults to `Pictures/Holiday/output`. The app creates that subfolder when you generate an image.

Use **Change folder** in the export panel to choose another location. A custom folder is remembered between sessions and remains selected when you switch input folders. **Use default** restores the source-relative `output` folder and follows subsequent input-folder changes.

After a successful export, **Open output folder** opens the actual saved file’s folder in Finder on macOS, File Explorer on Windows, or the default file manager on Linux.

The Save dialog starts in the configured folder and lets you confirm the filename. Choosing another location in that dialog applies to that export only. It does not replace your configured preference. Output files are never overwritten.

## Layout and JPEG sizing

The output measures 3840 × 2160. In 2-up, the portrait frames default to 1920 px tall with exactly 120 px above and below them. The **Top / bottom margin** slider sets equal top and bottom space from 0 to 720 px. Moving it resizes both portraits proportionally, preserving the 2:3 frame ratio and selected middle gap. Frames keep the 2:3 portrait aspect ratio, with width rounded to the nearest pixel (1280 px at the built-in 120 px margin). Borders remain inside those bounds at every width. The margin setting is remembered between sessions and when switching layouts. In 3-up, frames are 1152 × 1728 at the default border, with 216 px top and bottom margins. Both layouts are centered horizontally and vertically. The **Gap** slider changes the space between frames while preserving centering. In 3-up with borders over 12 px, photo size adjusts when space is tight. 3-up defaults to 96 px, adjustable from 32 to 192 px. 2-up defaults to a wider 240 px, adjustable from 32 to 384 px. At the 2-up default, side margins are 520 px. Borders default to Soft bevel at 30 px for 2-up or 12 px for 3-up and can be adjusted from 8 to 30 px.

Switching to 2-up keeps the first two selected photos and their crops. Returning to 3-up leaves the third slot empty. **Reset to defaults** restores the active layout's saved preset, or its built-in settings if none are saved. Selected photos, crops, layout choice, history, and output folder are preserved.

The default 3-up frame positions are:

| Position | X | Y | Width | Height |
| --- | ---: | ---: | ---: | ---: |
| Left | 96 | 216 | 1152 | 1728 |
| Center | 1344 | 216 | 1152 | 1728 |
| Right | 2592 | 216 | 1152 | 1728 |

This symmetric layout supersedes the small offsets in the original reference, as requested. Photos fill their frames without stretching. Background and border color pickers update the preview and output. Defaults are charcoal `#333333` and white `#FFFFFF`. Charcoal, black, and white reset buttons are available. Colors and sorting preferences are remembered.

The size slider ranges from **1.5 to 10.5 MB**, with **4.5 MB** as the initial default. MB means 1,000,000 bytes. The app searches JPEG quality from 1 through 100 using 4:4:4 chroma and optimized Huffman tables. The slider is a strict size ceiling. A photo that fits at maximum quality will be smaller than the selected limit. Files are never padded. The actual size and quality appear after export. The last size setting is remembered.

Assumption: input JPGs use sRGB. The supplied samples contain sRGB markers. EXIF orientation is applied before portrait validation, previewing, and export. Metadata is stripped from exports. Arbitrary ICC color profile conversion is not implemented, so convert Adobe RGB, Display P3, or other wide-gamut sources to sRGB before use.

## Build

Install a current stable Rust toolchain, version 1.95 or newer. macOS builds also require Xcode command line tools. Windows builds require the MSVC C++ build tools and Windows SDK.

```sh
cargo run --locked --release
```

To open a particular folder:

```sh
cargo run --locked --release -- --folder "/path/to/photos"
```

To package the current Mac architecture:

```sh
sh scripts/package-macos.sh
```

On Windows, in PowerShell:

```powershell
./scripts/package-windows.ps1
```

Mac and Windows need separate native builds. A macOS binary cannot run on Windows. CI builds and tests on both operating systems and uploads portable packages. The local Mac package matches the architecture of the build machine. Build on Intel Mac or select an Intel target with rustup for Intel distribution. Signing with an Apple Developer identity and notarization are future distribution steps. The packaging script applies a local ad hoc signature.

## Quality and continued development

```sh
cargo fmt --all --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked --all-targets
```

Run the real-photo evaluation with the supplied 12 sample inputs and template:

```sh
cargo run --locked --release --bin triptych-eval -- \
  --input "/path/to/samsung_portrait" \
  --template "/path/to/3up_template.jpg" \
  --output "output/eval-run-001"
```

Use a new output folder for each evaluation. The evaluator creates 12 JPGs and a JSON report. It checks all supplied inputs, template measurements, exact borders before compression, 4K JPEG decoding, crop and black-background cases, and three file-size ceilings. Real photos stay outside source control.

See [the recorded local validation](docs/VALIDATION.md), [the evaluation process](docs/EVALUATION.md), [architecture](docs/ARCHITECTURE.md), and [acceptance criteria](docs/SPEC.md). These describe how AI and human contributors should turn feedback into regression cases without changing the baseline to hide failures.

## Local history

The internal package name and history directory retain their original identifiers so existing history continues to work after the rename.

History uses a versioned JSON file in the operating system's local application-data directory. It stores photo paths, file size, modification time, crop settings, and export records. It does not store image pixels.

Typical locations:

- macOS: `~/Library/Application Support/com.LocalStudio.TriptychStudio/history.json`
- Windows: `%LOCALAPPDATA%\LocalStudio\TriptychStudio\data\history.json`

The precise location is resolved by the `directories` crate. If history needs attention, the UI provides a button to copy its exact path. For isolated testing, pass `--data-dir "/path/to/test-data"`. `--demo` preselects the supplied three sample filenames when available, or the first three portraits.

Changed files are recognized by canonical path, length, and modification time. Moving a file treats it as a new photo. Replacing pixels while preserving both length and modification time cannot be detected by this lightweight identity scheme. Missing or damaged history is reported. Damaged or newer-schema history is preserved and never silently overwritten.

Folder scanning is nonrecursive. Landscape files are visible but cannot be selected. Corrupt files are skipped during scanning or show a decode error when loaded. Image decode limits are 20,000 pixels per dimension and 512 MiB of decoder allocation. Thumbnail caches and job queues are bounded.
