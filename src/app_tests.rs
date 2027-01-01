//! Gesture regressions run egui across actual pointer frames, including a paused drag.
#![allow(clippy::unwrap_used)]
use super::*;
use crate::{layout::FRAMES, model::Placement};

fn test_app(ctx: &egui::Context, data: &std::path::Path) -> Studio {
    let mut app = Studio::with_context(
        ctx,
        LaunchOptions {
            data_dir: Some(data.to_path_buf()),
            ..Default::default()
        },
    );
    for i in 0..3 {
        let stamp = FileStamp {
            path: PathBuf::from(format!("fixture-{i}.jpg")),
            bytes: 100,
            modified_ns: 1,
        };
        app.photos.push(PhotoInfo {
            stamp: stamp.clone(),
            dimensions: [2400, 3600],
            created_ns: None,
            date_taken: None,
        });
        app.selection.slots[i] = Some(Placement {
            file: stamp,
            crop: Crop {
                zoom: 2.0,
                ..Default::default()
            },
        });
    }
    app
}

fn frame(app: &mut Studio, ctx: &egui::Context, events: Vec<egui::Event>) -> Rect {
    let mut canvas = Rect::NOTHING;
    let _ = ctx.run(
        egui::RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1100.0, 900.0))),
            events,
            ..Default::default()
        },
        |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                canvas = app.canvas(ui);
            });
        },
    );
    canvas
}
fn pointer(pos: Pos2, pressed: bool) -> egui::Event {
    egui::Event::PointerButton {
        pos,
        button: egui::PointerButton::Primary,
        pressed,
        modifiers: egui::Modifiers::NONE,
    }
}
fn slot_center(canvas: Rect, index: usize) -> Pos2 {
    let f = FRAMES[index];
    canvas.min
        + vec2(
            f.x as f32 + f.width as f32 / 2.0,
            f.y as f32 + f.height as f32 / 2.0,
        ) * (canvas.width() / WIDTH as f32)
}

#[test]
fn crop_drag_keeps_its_position_when_the_pointer_pauses_and_releases() {
    let data = tempfile::tempdir().unwrap();
    let ctx = egui::Context::default();
    let mut app = test_app(&ctx, data.path());
    app.mode = CanvasMode::Crop;
    let canvas = frame(&mut app, &ctx, vec![]);
    let start = slot_center(canvas, 0);
    let moved = start + vec2(35.0, 30.0);
    frame(
        &mut app,
        &ctx,
        vec![egui::Event::PointerMoved(start), pointer(start, true)],
    );
    frame(&mut app, &ctx, vec![egui::Event::PointerMoved(moved)]);
    let after_move = app.selection.slots[0].as_ref().unwrap().crop;
    assert!(
        after_move.x < 0.5 && after_move.y < 0.5,
        "Panning must move the crop"
    );
    frame(&mut app, &ctx, vec![egui::Event::PointerMoved(moved)]);
    assert_eq!(
        app.selection.slots[0].as_ref().unwrap().crop,
        after_move,
        "A stationary pointer must not reset the crop"
    );
    frame(&mut app, &ctx, vec![pointer(moved, false)]);
    assert_eq!(app.selection.slots[0].as_ref().unwrap().crop, after_move);
}

#[test]
fn canvas_drag_swaps_every_pair_of_positions_with_crop_intact() {
    let data = tempfile::tempdir().unwrap();
    for from in 0..3 {
        for to in 0..3 {
            if from == to {
                continue;
            }
            let ctx = egui::Context::default();
            let mut app = test_app(&ctx, data.path());
            app.selection.slots[from].as_mut().unwrap().crop.x = 0.2;
            let canvas = frame(&mut app, &ctx, vec![]);
            let start = slot_center(canvas, from);
            let end = slot_center(canvas, to);
            frame(
                &mut app,
                &ctx,
                vec![egui::Event::PointerMoved(start), pointer(start, true)],
            );
            frame(&mut app, &ctx, vec![egui::Event::PointerMoved(end)]);
            frame(&mut app, &ctx, vec![pointer(end, false)]);
            assert_eq!(
                app.selection.slots[to].as_ref().unwrap().file.name(),
                format!("fixture-{from}.jpg"),
                "Drag {from} to {to}"
            );
            assert_eq!(app.selection.slots[to].as_ref().unwrap().crop.x, 0.2);
            assert_eq!(
                app.selection.slots[from].as_ref().unwrap().file.name(),
                format!("fixture-{to}.jpg")
            );
            assert_eq!(app.selection.active, to);
        }
    }
}

#[test]
fn export_controls_fit_the_sidebar_at_thin_border_widths() {
    let data = tempfile::tempdir().unwrap();
    for width in [8, 12, 20, 30] {
        let ctx = egui::Context::default();
        let mut app = test_app(&ctx, data.path());
        app.set_layout(LayoutMode::Two);
        app.separation = 384;
        app.vertical_margin = 720;
        app.border_width = width;
        app.border_style = BorderStyle::Raised;
        let mut content_width = 0.0;
        let _ = ctx.run(
            egui::RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1120.0, 740.0))),
                ..Default::default()
            },
            |ctx| {
                app.top_bar(ctx);
                app.status_bar(ctx);
                content_width = app.export_panel(ctx);
            },
        );
        assert!(
            content_width <= 242.5,
            "Sidebar content expanded to {content_width} px at border width {width}"
        );
    }
}

#[test]
fn two_up_switching_keeps_crops_and_limits_selection_and_reordering() {
    let data = tempfile::tempdir().unwrap();
    let ctx = egui::Context::default();
    let mut app = test_app(&ctx, data.path());
    let first = app.selection.slots[0].clone().unwrap();
    let second = app.selection.slots[1].clone().unwrap();
    let third = app.selection.slots[2].clone().unwrap();
    app.selection.active = 2;
    app.set_layout(LayoutMode::Two);
    assert_eq!(app.separation, 240);
    assert_eq!(app.selection.count(), 2);
    assert!(app.selection.slots[2].is_none());
    assert_eq!(app.selection.active, 1);
    app.toggle(&third.file);
    assert_eq!(app.selection.count(), 2);
    let canvas = frame(&mut app, &ctx, vec![]);
    let frames = app.layout_mode.frames(app.separation);
    let center = |i: usize| {
        canvas.min
            + vec2(frames[i].x as f32 + frames[i].width as f32 / 2.0, 1080.0)
                * (canvas.width() / WIDTH as f32)
    };
    let from = center(0);
    let to = center(1);
    frame(
        &mut app,
        &ctx,
        vec![egui::Event::PointerMoved(from), pointer(from, true)],
    );
    frame(&mut app, &ctx, vec![egui::Event::PointerMoved(to)]);
    frame(&mut app, &ctx, vec![pointer(to, false)]);
    assert_eq!(app.selection.slots[0].as_ref().unwrap().file, second.file);
    assert_eq!(app.selection.slots[1].as_ref().unwrap().file, first.file);
    assert_eq!(app.selection.slots[1].as_ref().unwrap().crop, first.crop);
    app.selection.slots[0] = None;
    app.toggle(&third.file);
    assert_eq!(app.selection.position(&third.file), Some(0));
    app.set_layout(LayoutMode::Three);
    assert_eq!(app.selection.count(), 2);
    assert_eq!(app.separation, 96);
    assert!(app.selection.slots[2].is_none());
}

#[test]
fn reset_controls_restores_active_layout_defaults_and_preserves_the_work() {
    let data = tempfile::tempdir().unwrap();
    for mode in [LayoutMode::Two, LayoutMode::Three] {
        let ctx = egui::Context::default();
        let mut app = test_app(&ctx, data.path());
        app.set_layout(mode);
        let selected = app.selection.slots.clone();
        app.separation = 32;
        app.vertical_margin = 600;
        app.border_width = 30;
        app.border_style = BorderStyle::Inset;
        app.background = Background::Black;
        app.border_color = [200, 100, 50];
        app.max_mb = 10.5;
        let custom = data.path().join("custom");
        app.history.output_folder = Some(custom.clone());
        app.reset_controls();
        assert_eq!(app.layout_mode, mode);
        assert_eq!(app.separation, mode.default_gap());
        assert_eq!(
            app.vertical_margin,
            if mode == LayoutMode::Two { 120 } else { 200 }
        );
        assert_eq!(
            app.border_width,
            if mode == LayoutMode::Two { 30 } else { 12 }
        );
        assert_eq!(app.border_style, BorderStyle::SoftBevel);
        assert_eq!(app.background, Background::Template);
        assert_eq!(app.border_color, [255; 3]);
        assert_eq!(app.max_mb, 4.5);
        assert_eq!(app.history.output_folder, Some(custom));
        for (before, after) in selected.iter().zip(&app.selection.slots) {
            assert_eq!(
                before.as_ref().map(|p| (&p.file, p.crop)),
                after.as_ref().map(|p| (&p.file, p.crop))
            );
        }
        let loaded = History::load(app.history_path.as_ref().unwrap()).unwrap();
        assert_eq!(loaded.separation, mode.default_gap());
        assert_eq!(
            loaded.vertical_margin,
            if mode == LayoutMode::Two { 120 } else { 200 }
        );
        assert_eq!(
            loaded.border_width,
            if mode == LayoutMode::Two { 30 } else { 12 }
        );
    }
}

#[test]
fn saved_defaults_survive_restart_and_reset_without_losing_photos() {
    let data = tempfile::tempdir().unwrap();
    let ctx = egui::Context::default();
    let mut app = test_app(&ctx, data.path());
    app.set_layout(LayoutMode::Two);
    app.separation = 256;
    app.vertical_margin = 400;
    app.border_width = 24;
    app.border_style = BorderStyle::Inset;
    app.background = Background::Black;
    let expected = app.current_layout_settings();
    app.save_defaults();
    assert!(!app.status_error);
    let photos = app.selection.count();
    app.vertical_margin = 600;
    app.reset_controls();
    assert_eq!(app.current_layout_settings(), expected);
    assert_eq!(app.selection.count(), photos);
    app.vertical_margin = 700;
    app.persist();
    drop(app);
    let app = Studio::with_context(
        &ctx,
        LaunchOptions {
            data_dir: Some(data.path().to_path_buf()),
            ..Default::default()
        },
    );
    assert_eq!(app.layout_mode, LayoutMode::Two);
    assert_eq!(app.current_layout_settings(), expected);
}

#[test]
fn damaged_portable_config_is_preserved_and_save_is_blocked() {
    let data = tempfile::tempdir().unwrap();
    let path = data.path().join(crate::settings::FILE_NAME);
    std::fs::write(&path, b"damaged").unwrap();
    let ctx = egui::Context::default();
    let mut app = Studio::with_context(
        &ctx,
        LaunchOptions {
            data_dir: Some(data.path().to_path_buf()),
            ..Default::default()
        },
    );
    assert!(app.defaults_error.is_some());
    app.save_defaults();
    assert_eq!(std::fs::read(&path).unwrap(), b"damaged");
}
