#![allow(clippy::unwrap_used)]
use image::{Rgb, RgbImage};
use std::{
    fs,
    path::{Path, PathBuf},
};
use triptych_studio::{
    catalog::{FileStamp, jpeg_files},
    export::{compose, encode_to_budget, generate, write_new},
    history::History,
    layout::{Background, HEIGHT, WIDTH},
    model::{Composition, Crop, Placement, Selection, budget_bytes},
    photos::{load_oriented, load_portrait},
};

fn fixture(folder: &Path, name: &str, color: [u8; 3]) -> FileStamp {
    let path = folder.join(name);
    RgbImage::from_pixel(80, 120, Rgb(color))
        .save(&path)
        .unwrap();
    FileStamp::read(&path).unwrap()
}
fn composition(folder: &Path) -> Composition {
    let colors = [[220, 20, 20], [20, 220, 20], [20, 20, 220]];
    Composition {
        placements: (0..3)
            .map(|i| Placement {
                file: fixture(folder, &format!("photo-{i}.jpg"), colors[i]),
                crop: Crop::default(),
            })
            .collect(),
        layout_mode: Default::default(),
        separation: 96,
        vertical_margin: 200,
        background: Background::Template,
        border_color: [255; 3],
        border_style: triptych_studio::border::BorderStyle::Flat,
        border_width: 8,
        max_mb: 4.5,
    }
}

#[test]
fn centered_geometry_has_exact_edges_and_white_border() {
    let folder = tempfile::tempdir().unwrap();
    let result = compose(&composition(folder.path())).unwrap();
    assert_eq!(result.dimensions(), (3840, 2160));
    for point in [
        (0, 0),
        (95, 1080),
        (1248, 1080),
        (1343, 1080),
        (2496, 1080),
        (2591, 1080),
        (3744, 1080),
        (100, 215),
        (100, 1944),
        (3839, 2159),
    ] {
        assert_eq!(
            result.get_pixel(point.0, point.1).0,
            [51, 51, 51],
            "background at {point:?}"
        );
    }
    for x in [96, 1344, 2592] {
        assert_eq!(result.get_pixel(x, 216).0, [255; 3]);
        assert_eq!(result.get_pixel(x + 7, 1080).0, [255; 3]);
        assert_eq!(result.get_pixel(x + 8, 223).0, [255; 3]);
        assert_ne!(result.get_pixel(x + 8, 224).0, [255; 3]);
        assert_ne!(result.get_pixel(x + 8, 1935).0, [255; 3]);
        assert_eq!(result.get_pixel(x + 8, 1936).0, [255; 3]);
        assert_eq!(result.get_pixel(x + 8, 1943).0, [255; 3]);
    }
    for x in [1240, 2488, 3736] {
        assert_eq!(result.get_pixel(x, 1080).0, [255; 3]);
    }
    let white = result.pixels().filter(|p| p.0 == [255; 3]).count();
    assert_eq!(white, 3 * (1152 * 1728 - 1136 * 1712));
    assert!(result.get_pixel(600, 1000)[0] > 200);
    assert!(result.get_pixel(1800, 1000)[1] > 200);
    assert!(result.get_pixel(3000, 1000)[2] > 200);
}

#[test]
fn crop_stays_inside_source_for_all_edges_and_zoom_values() {
    for source in [[2000, 3000], [1000, 4000], [3999, 4000], [1, 2]] {
        for zoom in [1.0, 1.5, 3.0, f32::NAN, f32::INFINITY, -3.0] {
            for x in [-1.0, 0.0, 0.5, 1.0, 2.0, f32::NAN] {
                let [left, top, w, h] = Crop { x, y: x, zoom }.source_rect(source, [1136, 1713]);
                assert!(left >= 0.0 && top >= 0.0 && w > 0.0 && h > 0.0);
                assert!(left + w <= source[0] as f32 + 0.01);
                assert!(top + h <= source[1] as f32 + 0.01);
                assert!((w / h - 1136.0 / 1713.0).abs() < 0.0001);
            }
        }
    }
}

#[test]
fn reorder_carries_the_crop_and_preserves_unique_files() {
    let folder = tempfile::tempdir().unwrap();
    let composition = composition(folder.path());
    let mut selection = Selection::default();
    for p in &composition.placements {
        assert!(selection.toggle(&p.file));
    }
    selection.slots[0].as_mut().unwrap().crop.zoom = 2.0;
    selection.swap(0, 2);
    assert_eq!(selection.slots[2].as_ref().unwrap().crop.zoom, 2.0);
    assert_eq!(selection.position(&composition.placements[0].file), Some(2));
    assert!(!selection.toggle(&composition.placements[0].file));
    assert_eq!(selection.count(), 2);
    assert!(
        selection
            .composition(Background::Black, [255; 3], Default::default(), 8, 4.5)
            .is_none()
    );
}

#[test]
fn exif_rotation_is_applied_before_portrait_validation() {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("rotated.jpg");
    let mut jpeg = Vec::new();
    image::codecs::jpeg::JpegEncoder::new(&mut jpeg)
        .encode_image(&RgbImage::from_pixel(40, 20, Rgb([100, 80, 60])))
        .unwrap();
    // APP1 containing a minimal little-endian TIFF with orientation = 6 (90 degrees).
    let exif: Vec<u8> = vec![
        b'E', b'x', b'i', b'f', 0, 0, b'I', b'I', 42, 0, 8, 0, 0, 0, 1, 0, 0x12, 1, 3, 0, 1, 0, 0,
        0, 6, 0, 0, 0, 0, 0, 0, 0,
    ];
    let mut oriented = vec![0xff, 0xd8, 0xff, 0xe1];
    oriented.extend_from_slice(&((exif.len() + 2) as u16).to_be_bytes());
    oriented.extend(exif);
    oriented.extend_from_slice(&jpeg[2..]);
    fs::write(&path, oriented).unwrap();
    assert_eq!(load_portrait(&path).unwrap().dimensions(), (20, 40));
    fs::write(&path, jpeg).unwrap();
    assert!(load_portrait(&path).is_err());
}

#[test]
fn history_round_trips_and_revisions_become_available_again() {
    let folder = tempfile::tempdir().unwrap();
    let composition = composition(folder.path());
    let stamp = composition.placements[0].file.clone();
    let mut history = History::default();
    history.added(&stamp);
    history.added(&stamp);
    assert!(history.was_added(&stamp));
    assert!(!history.generated(&stamp));
    let summary = triptych_studio::export::ExportSummary {
        path: PathBuf::from("output.jpg"),
        bytes: 12345,
        quality: 95,
        max_mb: 4.5,
        elapsed_ms: 200,
    };
    history.record(composition, summary);
    let path = folder.path().join("data/history.json");
    history.save(&path).unwrap();
    let restored = History::load(&path).unwrap();
    assert_eq!(restored.additions[0].count, 2);
    assert!(restored.generated(&stamp));
    // Different length guarantees a different revision even on coarse filesystems.
    fs::write(&stamp.path, b"edited").unwrap();
    let changed = FileStamp::read(&stamp.path).unwrap();
    assert!(!restored.generated(&changed));
    assert!(stamp.verify().is_err());
    assert!(History::load(&path).unwrap().generated(&stamp));
}

#[test]
fn corrupt_or_future_history_is_preserved() {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("history.json");
    for content in ["broken", "{\"schema\":999}"] {
        fs::write(&path, content).unwrap();
        assert!(History::load(&path).is_err());
        assert_eq!(fs::read_to_string(&path).unwrap(), content);
    }
}

#[test]
fn catalog_accepts_case_and_unicode_but_ignores_directories_and_other_formats() {
    let folder = tempfile::tempdir().unwrap();
    fs::write(folder.path().join("東京.JPG"), b"jpg").unwrap();
    fs::write(folder.path().join("b.JpEg"), b"jpeg").unwrap();
    fs::write(folder.path().join("c.png"), b"png").unwrap();
    fs::create_dir(folder.path().join("nested.jpg")).unwrap();
    assert_eq!(jpeg_files(folder.path()).unwrap().len(), 2);
    assert!(load_oriented(&folder.path().join("東京.JPG")).is_err());
}

#[test]
fn atomic_output_never_overwrites_an_existing_file() {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("output.jpg");
    write_new(&path, b"first").unwrap();
    assert!(write_new(&path, b"second").is_err());
    assert_eq!(fs::read(&path).unwrap(), b"first");
}

#[test]
fn rejects_duplicates_missing_and_revised_inputs_without_partial_output() {
    let folder = tempfile::tempdir().unwrap();
    let mut composition = composition(folder.path());
    let path = folder.path().join("output.jpg");
    composition.placements[1] = composition.placements[0].clone();
    assert!(generate(&composition, &path).is_err());
    assert!(!path.exists());
    fs::remove_file(&composition.placements[0].file.path).unwrap();
    assert!(generate(&composition, &path).is_err());
    assert!(!path.exists());
}

#[test]
fn size_limits_are_decimal_megabytes_and_reject_invalid_values() {
    assert_eq!(budget_bytes(4.5).unwrap(), 4_500_000);
    assert_eq!(budget_bytes(1.5).unwrap(), 1_500_000);
    assert_eq!(budget_bytes(10.5).unwrap(), 10_500_000);
    for invalid in [0.0, 1.4, 10.6, f32::NAN, f32::INFINITY] {
        assert!(budget_bytes(invalid).is_err());
    }
}

#[test]
fn jpeg_search_meets_budget_and_decodes() {
    let mut state = 0x12345678u32;
    let noisy = RgbImage::from_fn(1200, 1600, |_, _| {
        let mut color = [0; 3];
        for c in &mut color {
            state ^= state << 13;
            state ^= state >> 17;
            state ^= state << 5;
            *c = state as u8;
        }
        Rgb(color)
    });
    let (bytes, quality) = encode_to_budget(&noisy, 1.5).unwrap();
    assert!(bytes.len() <= 1_500_000);
    assert!(quality > 1 && quality < 100);
    assert_eq!(image::load_from_memory(&bytes).unwrap().width(), 1200);
    let simple = RgbImage::from_pixel(WIDTH, HEIGHT, Rgb([51, 51, 51]));
    let (bytes, quality) = encode_to_budget(&simple, 10.5).unwrap();
    assert_eq!(quality, 100);
    assert!(bytes.len() < 1_500_000); // No artificial padding to reach the slider value.
}

#[test]
fn frames_are_identical_centered_and_evenly_spaced() {
    use triptych_studio::layout::FRAMES;
    assert!(FRAMES.iter().all(|f| f.width == 1152 && f.height == 1728));
    let gaps = [
        FRAMES[0].x,
        FRAMES[1].x - FRAMES[0].x - FRAMES[0].width,
        FRAMES[2].x - FRAMES[1].x - FRAMES[1].width,
        WIDTH - FRAMES[2].x - FRAMES[2].width,
    ];
    assert_eq!(gaps, [96; 4]);
    for frame in FRAMES {
        assert_eq!(frame.y, HEIGHT - frame.y - frame.height);
    }
    assert_eq!(FRAMES[1].x * 2 + FRAMES[1].width, WIDTH);
}

#[test]
fn custom_background_and_border_colors_are_rendered_and_persisted() {
    let folder = tempfile::tempdir().unwrap();
    let mut composition = composition(folder.path());
    composition.background = Background::Custom([12, 34, 56]);
    composition.border_color = [210, 180, 120];
    let image = compose(&composition).unwrap();
    assert_eq!(image.get_pixel(0, 0).0, [12, 34, 56]);
    for x in [96, 1344, 2592] {
        assert_eq!(image.get_pixel(x, 216).0, [210, 180, 120]);
    }
    let history = History {
        background: composition.background,
        border_color: composition.border_color,
        sort_order: triptych_studio::catalog::PhotoSort::Created,
        sort_descending: true,
        ..Default::default()
    };
    let path = folder.path().join("history.json");
    history.save(&path).unwrap();
    let restored = History::load(&path).unwrap();
    assert_eq!(restored.background, composition.background);
    assert_eq!(restored.border_color, composition.border_color);
    assert_eq!(
        restored.sort_order,
        triptych_studio::catalog::PhotoSort::Created
    );
    assert!(restored.sort_descending);
}

#[test]
fn photo_sort_handles_names_dates_direction_and_missing_creation_dates() {
    use triptych_studio::catalog::PhotoSort;
    let a = FileStamp {
        path: PathBuf::from("A.jpg"),
        bytes: 1,
        modified_ns: 30,
    };
    let b = FileStamp {
        path: PathBuf::from("b.JPG"),
        bytes: 1,
        modified_ns: 10,
    };
    use std::cmp::Ordering::{Greater, Less};
    assert_eq!(PhotoSort::Filename.compare(&a, None, &b, None, false), Less);
    assert_eq!(
        PhotoSort::Filename.compare(&a, None, &b, None, true),
        Greater
    );
    assert_eq!(
        PhotoSort::Modified.compare(&a, None, &b, None, false),
        Greater
    );
    assert_eq!(PhotoSort::Modified.compare(&a, None, &b, None, true), Less);
    assert_eq!(
        PhotoSort::Created.compare(&a, Some(10), &b, Some(20), false),
        Less
    );
    assert_eq!(
        PhotoSort::Created.compare(&a, Some(10), &b, Some(20), true),
        Greater
    );
    for descending in [false, true] {
        assert_eq!(
            PhotoSort::Created.compare(&a, None, &b, Some(20), descending),
            Greater
        );
        assert_eq!(
            PhotoSort::Created.compare(&b, Some(20), &a, None, descending),
            Less
        );
    }
}

#[test]
fn legacy_history_migrates_without_losing_exports_or_default_colors() {
    let folder = tempfile::tempdir().unwrap();
    let mut history = History::default();
    let summary = triptych_studio::export::ExportSummary {
        path: PathBuf::from("old.jpg"),
        bytes: 123,
        quality: 95,
        max_mb: 4.5,
        elapsed_ms: 1,
    };
    history.record(composition(folder.path()), summary);
    let mut value = serde_json::to_value(history).unwrap();
    value["schema"] = serde_json::json!(1);
    for field in ["border_color", "sort_order", "sort_descending"] {
        value.as_object_mut().unwrap().remove(field);
    }
    for field in ["border_color", "border_style", "border_width"] {
        value["exports"][0]["composition"]
            .as_object_mut()
            .unwrap()
            .remove(field);
    }
    let path = folder.path().join("history.json");
    fs::write(&path, serde_json::to_vec(&value).unwrap()).unwrap();
    let restored = History::load(&path).unwrap();
    assert_eq!(restored.schema, triptych_studio::history::SCHEMA);
    assert_eq!(restored.exports.len(), 1);
    assert_eq!(restored.border_color, [255; 3]);
    assert_eq!(restored.exports[0].composition.border_color, [255; 3]);
    assert_eq!(restored.background.rgb(), [51; 3]);
}

#[test]
fn default_output_follows_the_input_folder_and_is_created_on_demand() {
    let root = tempfile::tempdir().unwrap();
    let first = root.path().join("photos-one");
    let second = root.path().join("photos-two");
    fs::create_dir_all(&first).unwrap();
    fs::create_dir_all(&second).unwrap();
    let history = History::default();
    assert!(history.output_directory(None).is_none());
    assert_eq!(
        history.output_directory(Some(&first)),
        Some(first.join("output"))
    );
    assert!(!first.join("output").exists());
    assert_eq!(
        history.prepare_output_directory(&first).unwrap(),
        first.join("output")
    );
    assert!(first.join("output").is_dir());
    assert_eq!(
        history.output_directory(Some(&second)),
        Some(second.join("output"))
    );
    assert_eq!(
        history.prepare_output_directory(&first).unwrap(),
        first.join("output")
    );
}

#[test]
fn custom_output_folder_persists_and_can_be_reset_to_source_relative_default() {
    let root = tempfile::tempdir().unwrap();
    let custom = root.path().join("exports");
    let input = root.path().join("photos");
    let mut history = History {
        output_folder: Some(custom.clone()),
        ..Default::default()
    };
    assert_eq!(history.prepare_output_directory(&input).unwrap(), custom);
    let path = root.path().join("history.json");
    history.save(&path).unwrap();
    assert_eq!(
        History::load(&path).unwrap().output_directory(Some(&input)),
        Some(custom)
    );
    history.output_folder = None;
    assert_eq!(
        history.output_directory(Some(&input)),
        Some(input.join("output"))
    );
}

#[test]
fn output_folder_errors_preserve_files_and_legacy_save_location_is_not_a_custom_preference() {
    let root = tempfile::tempdir().unwrap();
    let blocked = root.path().join("output");
    fs::write(&blocked, b"keep me").unwrap();
    let history = History::default();
    assert!(history.prepare_output_directory(root.path()).is_err());
    assert_eq!(fs::read(&blocked).unwrap(), b"keep me");
    let mut legacy = serde_json::to_value(History {
        output_folder: Some(root.path().join("old-save-location")),
        ..Default::default()
    })
    .unwrap();
    legacy["schema"] = serde_json::json!(2);
    let path = root.path().join("history.json");
    fs::write(&path, serde_json::to_vec(&legacy).unwrap()).unwrap();
    let migrated = History::load(&path).unwrap();
    assert_eq!(migrated.schema, triptych_studio::history::SCHEMA);
    assert_eq!(
        migrated.output_directory(Some(root.path())),
        Some(root.path().join("output"))
    );
}

#[test]
fn thin_embossed_borders_keep_geometry_and_subtle_shading_at_every_supported_width() {
    use triptych_studio::{
        border::{BorderStyle, paint_frame},
        layout::PixelRect,
    };
    let frame = PixelRect {
        x: 5,
        y: 5,
        width: 100,
        height: 150,
    };
    for width in 8..=30 {
        for style in BorderStyle::ALL {
            for base in [[255; 3], [210, 180, 120], [40, 60, 80]] {
                let sentinel = [13, 17, 21];
                let mut image = RgbImage::from_pixel(110, 160, Rgb(sentinel));
                paint_frame(&mut image, frame, base, style, width);
                assert_eq!(image.get_pixel(4, 5).0, sentinel);
                assert_eq!(image.get_pixel(5 + width, 5 + width).0, sentinel);
                let painted = image.pixels().filter(|p| p.0 != sentinel).count();
                assert_eq!(
                    painted as u32,
                    100 * 150 - (100 - width * 2) * (150 - width * 2)
                );
                for depth in 0..width {
                    for color in style.ring_colors(base, depth, width) {
                        for (actual, original) in color.into_iter().zip(base) {
                            assert!(actual.abs_diff(original) <= 57);
                        }
                        if style == BorderStyle::Flat {
                            assert_eq!(color, base);
                        }
                    }
                }
                assert_eq!(style.ring_colors(base, width / 2, width), [base; 4]);
                let edge = style.ring_colors(base, 0, width);
                match style {
                    BorderStyle::Raised | BorderStyle::SoftBevel => {
                        assert!(edge[0][0] > edge[2][0])
                    }
                    BorderStyle::Inset => assert!(edge[0][0] < edge[2][0]),
                    BorderStyle::Flat => assert_eq!(edge[0], edge[2]),
                }
            }
        }
    }
}

#[test]
fn border_preferences_persist_and_older_preferences_upgrade_to_new_default() {
    use triptych_studio::border::BorderStyle;
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("history.json");
    let history = History {
        border_style: BorderStyle::Raised,
        border_width: 12,
        output_folder: Some(folder.path().join("custom")),
        ..Default::default()
    };
    history.save(&path).unwrap();
    let restored = History::load(&path).unwrap();
    assert_eq!(restored.border_style, BorderStyle::Raised);
    assert_eq!(restored.border_width, 12);
    let mut old = serde_json::to_value(history).unwrap();
    old["schema"] = serde_json::json!(3);
    old.as_object_mut().unwrap().remove("border_style");
    old.as_object_mut().unwrap().remove("border_width");
    fs::write(&path, serde_json::to_vec(&old).unwrap()).unwrap();
    let restored = History::load(&path).unwrap();
    assert_eq!(restored.border_style, BorderStyle::SoftBevel);
    assert_eq!(restored.border_width, 12);
    assert_eq!(restored.output_folder, Some(folder.path().join("custom")));
}

#[test]
fn raised_border_export_uses_selected_width_and_rejects_unsupported_sizes() {
    use triptych_studio::border::BorderStyle;
    let folder = tempfile::tempdir().unwrap();
    let mut composition = composition(folder.path());
    composition.border_style = BorderStyle::Raised;
    composition.border_width = 12;
    let image = compose(&composition).unwrap();
    assert_eq!(image.get_pixel(96 + 11, 1000).0, [224; 3]);
    assert!(image.get_pixel(96 + 12, 1000)[0] > 200);
    assert!(image.get_pixel(96 + 12, 1000)[1] < 50);
    assert_eq!(image.get_pixel(95, 1000).0, [51; 3]);
    for invalid in [0, 7, 31, u32::MAX] {
        composition.border_width = invalid;
        assert!(compose(&composition).is_err());
    }
}

#[test]
fn both_layouts_stay_centered_with_equal_gaps_through_the_slider_range() {
    use triptych_studio::layout::{FRAMES, LayoutMode};
    assert_eq!(LayoutMode::Three.frames(96), FRAMES);
    assert!(LayoutMode::Two.default_gap() > LayoutMode::Three.default_gap());
    for mode in [LayoutMode::Two, LayoutMode::Three] {
        for gap in (32..=mode.max_gap()).step_by(2) {
            let frames = mode.frames(gap);
            assert_eq!(frames.len(), mode.count());
            assert_eq!(
                frames[0].x,
                WIDTH - frames.last().unwrap().x - frames[0].width
            );
            for frame in &frames {
                assert_eq!(frame.y * 2 + frame.height, HEIGHT);
                assert_eq!(
                    (frame.width, frame.height),
                    if mode == LayoutMode::Two {
                        (1173, 1760)
                    } else {
                        (1152, 1728)
                    }
                );
            }
            for pair in frames.windows(2) {
                assert_eq!(pair[1].x - pair[0].x - pair[0].width, gap);
            }
        }
    }
}

#[test]
fn two_up_exports_only_two_photos_at_requested_separation_and_validates_inputs() {
    use triptych_studio::layout::LayoutMode;
    let folder = tempfile::tempdir().unwrap();
    let mut c = composition(folder.path());
    c.layout_mode = LayoutMode::Two;
    c.placements.truncate(2);
    c.separation = 144;
    c.border_width = 12;
    c.border_style = triptych_studio::border::BorderStyle::SoftBevel;
    let image = compose(&c).unwrap();
    let frames = c.layout_mode.frames(c.separation);
    assert_eq!(frames[0].x, 675);
    assert_eq!(frames[1].x, 1992);
    assert_eq!(image.get_pixel(1920, 1080).0, c.background.rgb());
    for (frame, placement) in frames.iter().zip(&c.placements) {
        let decoded = triptych_studio::photos::load_portrait(&placement.file.path).unwrap();
        assert_eq!(
            image.get_pixel(frame.x + 50, 1080).0,
            decoded.get_pixel(50, 50).0
        );
    }
    for gap in [0, 31, 385, u32::MAX] {
        c.separation = gap;
        assert!(compose(&c).is_err());
    }
    c.separation = 144;
    c.placements.pop();
    assert!(compose(&c).is_err());
}

#[test]
fn new_defaults_and_layout_settings_persist_without_changing_historical_exports() {
    use triptych_studio::{border::BorderStyle, layout::LayoutMode};
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("history.json");
    let mut history = History::default();
    assert_eq!(history.border_style, BorderStyle::SoftBevel);
    assert_eq!(history.border_width, 12);
    history.layout_mode = LayoutMode::Two;
    history.separation = 256;
    history.save(&path).unwrap();
    let loaded = History::load(&path).unwrap();
    assert_eq!(loaded.layout_mode, LayoutMode::Two);
    assert_eq!(loaded.separation, 256);
    let mut old = serde_json::to_value(composition(folder.path())).unwrap();
    for field in ["layout_mode", "separation", "border_style", "border_width"] {
        old.as_object_mut().unwrap().remove(field);
    }
    let restored: Composition = serde_json::from_value(old).unwrap();
    assert_eq!(restored.layout_mode, LayoutMode::Three);
    assert_eq!(restored.separation, 96);
    assert_eq!(restored.border_style, BorderStyle::Flat);
    assert_eq!(restored.border_width, 8);
    assert_eq!(restored.placements.len(), 3);
}

#[test]
fn wide_borders_fit_both_layouts_without_overlap_and_recover_photo_height() {
    use triptych_studio::layout::LayoutMode;
    for mode in [LayoutMode::Two, LayoutMode::Three] {
        for gap in (32..=mode.max_gap()).step_by(2) {
            for border in 8..=30 {
                let frames = mode.frames_with_border(gap, border);
                assert_eq!(
                    frames[0].x,
                    WIDTH - frames.last().unwrap().x - frames[0].width
                );
                for frame in &frames {
                    let photo = frame.inset(border);
                    assert!(photo.width > 0 && photo.height > 0);
                    assert_eq!(frame.y * 2 + frame.height, HEIGHT);
                    assert!(frame.x + frame.width <= WIDTH);
                    assert!(frame.y + frame.height <= HEIGHT);
                }
                for pair in frames.windows(2) {
                    assert_eq!(pair[1].x - pair[0].x - pair[0].width, gap);
                }
                if border <= 12 {
                    assert_eq!(frames, mode.frames(gap));
                }
            }
        }
    }
    let mode = LayoutMode::Three;
    let tight = mode.frames_with_border(192, 30)[0].inset(30);
    let roomy = mode.frames_with_border(96, 30)[0].inset(30);
    assert!(tight.height < roomy.height);
    assert!(tight.width < roomy.width);
    assert_eq!(roomy.height, 1704);
    assert_eq!(roomy.width, 1128);
    let restored = mode.frames_with_border(192, 12)[0].inset(12);
    assert_eq!(restored.height, roomy.height);
    assert_eq!(restored.width, roomy.width);
}

#[test]
fn widest_border_exports_resized_photos_and_keeps_the_requested_gap_clear() {
    use triptych_studio::layout::LayoutMode;
    let folder = tempfile::tempdir().unwrap();
    let mut c = composition(folder.path());
    c.layout_mode = LayoutMode::Three;
    c.separation = 192;
    c.border_width = 30;
    c.border_style = triptych_studio::border::BorderStyle::SoftBevel;
    let rendered = compose(&c).unwrap();
    let frames = c
        .layout_mode
        .frames_with_border(c.separation, c.border_width);
    for (frame, placement) in frames.iter().zip(&c.placements) {
        let photo = frame.inset(30);
        let source = triptych_studio::photos::load_portrait(&placement.file.path).unwrap();
        assert_eq!(
            rendered.get_pixel(photo.x, photo.y),
            source.get_pixel(50, 50)
        );
        assert_eq!(
            rendered.get_pixel(frame.x + 29, photo.y + 100).0,
            c.border_style.ring_colors(c.border_color, 29, 30)[1]
        );
    }
    for pair in frames.windows(2) {
        for x in pair[0].x + pair[0].width..pair[1].x {
            assert_eq!(rendered.get_pixel(x, HEIGHT / 2).0, c.background.rgb());
        }
    }
}

#[test]
fn old_two_up_defaults_migrate_to_200_but_custom_gaps_and_widths_persist() {
    use triptych_studio::layout::LayoutMode;
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("history.json");
    let mut history = History {
        schema: 5,
        layout_mode: LayoutMode::Two,
        separation: 144,
        border_width: 30,
        ..Default::default()
    };
    history.save(&path).unwrap();
    let loaded = History::load(&path).unwrap();
    assert_eq!(loaded.separation, 240);
    assert_eq!(loaded.border_width, 30);
    history.separation = 256;
    history.save(&path).unwrap();
    assert_eq!(History::load(&path).unwrap().separation, 256);
}

#[test]
fn two_up_keeps_200_pixel_vertical_margins_and_two_to_three_frames_at_every_setting() {
    use triptych_studio::layout::LayoutMode;
    let mode = LayoutMode::Two;
    assert_eq!(mode.default_gap(), 240);
    for gap in (32..=mode.max_gap()).step_by(2) {
        for border in 8..=30 {
            let frames = mode.frames_with_border(gap, border);
            for frame in &frames {
                assert_eq!(frame.y, 200);
                assert_eq!(HEIGHT - frame.y - frame.height, 200);
                assert_eq!(frame.height, 1760);
                // An exact 2:3 width is 1173 1/3 px. The raster rounds by 1/3 px.
                assert!(frame.width.abs_diff(frame.height * 2 / 3) <= 1);
                assert_eq!((frame.width * 3).abs_diff(frame.height * 2), 1);
                let photo = frame.inset(border);
                let [_, _, w, h] =
                    Crop::default().source_rect([2400, 3600], [photo.width, photo.height]);
                assert!((w / h - photo.width as f32 / photo.height as f32).abs() < 0.00001);
            }
            assert_eq!(frames[0].x, WIDTH - frames[1].x - frames[1].width);
            assert_eq!(frames[1].x - frames[0].x - frames[0].width, gap);
        }
    }
    let frames = mode.frames_with_border(200, 12);
    assert_eq!(frames[0].x, 647);
    assert_eq!(frames[1].x, 2020);
}

#[test]
fn schema_six_two_up_default_updates_without_changing_custom_gaps() {
    use triptych_studio::layout::LayoutMode;
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("history.json");
    let mut history = History {
        schema: 6,
        layout_mode: LayoutMode::Two,
        separation: 240,
        ..Default::default()
    };
    history.save(&path).unwrap();
    assert_eq!(History::load(&path).unwrap().separation, 240);
    history.separation = 256;
    history.save(&path).unwrap();
    assert_eq!(History::load(&path).unwrap().separation, 256);
}

#[test]
fn two_up_vertical_margin_resizes_portraits_proportionally_without_changing_the_gap() {
    use triptych_studio::layout::LayoutMode;
    let mode = LayoutMode::Two;
    for margin in 0..=720 {
        for gap in [32, 200, 384] {
            for border in [8, 12, 30] {
                let frames = mode.frames_with_margin(gap, border, margin);
                for frame in &frames {
                    assert_eq!(frame.y, margin);
                    assert_eq!(HEIGHT - frame.y - frame.height, margin);
                    assert_eq!(frame.height, HEIGHT - 2 * margin);
                    assert!((frame.width * 3).abs_diff(frame.height * 2) <= 1);
                    let photo = frame.inset(border);
                    assert!(photo.width > 0 && photo.height > 0);
                }
                assert_eq!(frames[1].x - frames[0].x - frames[0].width, gap);
                assert_eq!(frames[0].x, WIDTH - frames[1].x - frames[1].width);
            }
        }
    }
    assert!(
        mode.frames_with_margin(200, 12, 100)[0].height
            > mode.frames_with_margin(200, 12, 400)[0].height
    );
    assert_eq!(
        mode.frames_with_margin(200, 12, 200),
        mode.frames_with_border(200, 12)
    );
    let three = LayoutMode::Three;
    assert_eq!(
        three.frames_with_margin(96, 30, 600),
        three.frames_with_border(96, 30)
    );
}

#[test]
fn two_up_custom_margin_exports_at_matching_edges_and_rejects_unsupported_margins() {
    use triptych_studio::layout::LayoutMode;
    let folder = tempfile::tempdir().unwrap();
    let mut c = composition(folder.path());
    c.layout_mode = LayoutMode::Two;
    c.placements.truncate(2);
    c.separation = 200;
    c.vertical_margin = 400;
    let image = compose(&c).unwrap();
    let frames = c
        .layout_mode
        .frames_with_margin(c.separation, c.border_width, c.vertical_margin);
    for frame in &frames {
        assert_eq!(image.get_pixel(frame.x, 399).0, c.background.rgb());
        assert_eq!(image.get_pixel(frame.x, 400).0, c.border_color);
        assert_eq!(image.get_pixel(frame.x, HEIGHT - 401).0, c.border_color);
        assert_eq!(image.get_pixel(frame.x, HEIGHT - 400).0, c.background.rgb());
    }
    c.vertical_margin = 721;
    assert!(compose(&c).is_err());
    c.vertical_margin = u32::MAX;
    assert!(compose(&c).is_err());
}

#[test]
fn vertical_margin_preferences_and_export_snapshots_persist_with_legacy_default() {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("history.json");
    let history = History {
        vertical_margin: 400,
        ..Default::default()
    };
    history.save(&path).unwrap();
    assert_eq!(History::load(&path).unwrap().vertical_margin, 400);
    let mut old = serde_json::to_value(&history).unwrap();
    old["schema"] = serde_json::json!(7);
    old.as_object_mut().unwrap().remove("vertical_margin");
    fs::write(&path, serde_json::to_vec(&old).unwrap()).unwrap();
    assert_eq!(History::load(&path).unwrap().vertical_margin, 200);
    let mut c = composition(folder.path());
    c.vertical_margin = 600;
    let json = serde_json::to_value(&c).unwrap();
    assert_eq!(
        serde_json::from_value::<Composition>(json)
            .unwrap()
            .vertical_margin,
        600
    );
    let mut json = serde_json::to_value(&c).unwrap();
    json.as_object_mut().unwrap().remove("vertical_margin");
    assert_eq!(
        serde_json::from_value::<Composition>(json)
            .unwrap()
            .vertical_margin,
        200
    );
}

#[test]
fn date_taken_is_default_and_missing_dates_sort_last_in_both_directions() {
    use std::cmp::Ordering::{Greater, Less};
    use triptych_studio::catalog::PhotoSort;
    assert_eq!(PhotoSort::default(), PhotoSort::DateTaken);
    let a = FileStamp {
        path: "z.jpg".into(),
        bytes: 1,
        modified_ns: 500,
    };
    let b = FileStamp {
        path: "a.jpg".into(),
        bytes: 1,
        modified_ns: 1,
    };
    assert_eq!(
        PhotoSort::DateTaken.compare(&a, Some(100), &b, Some(200), false),
        Less
    );
    assert_eq!(
        PhotoSort::DateTaken.compare(&a, Some(100), &b, Some(200), true),
        Greater
    );
    for descending in [false, true] {
        assert_eq!(
            PhotoSort::DateTaken.compare(&a, None, &b, Some(200), descending),
            Greater
        );
        assert_eq!(
            PhotoSort::DateTaken.compare(&a, Some(100), &b, None, descending),
            Less
        );
    }
}
