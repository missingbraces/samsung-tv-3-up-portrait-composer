//! Real-photo evaluation. Uses only the files explicitly supplied in the original request.
use anyhow::{Context, Result};
use image::RgbImage;
use serde_json::json;
use std::{
    fs,
    path::{Path, PathBuf},
    time::Instant,
};
use triptych_studio::{
    catalog::FileStamp,
    export::{compose, encode_to_budget, write_new},
    layout::{Background, HEIGHT, LayoutMode, WIDTH},
    model::{Composition, Crop, Placement},
    photos::load_oriented,
};

const INPUTS: [&str; 12] = [
    "PB282625.JPG",
    "PB282596.JPG",
    "PB282592.JPG",
    "PB272531.JPG",
    "PB272506.JPG",
    "PB272444.JPG",
    "PB272423.JPG",
    "PB272406-Edit.JPG",
    "PB272339.JPG",
    "PB272229.JPG",
    "PB262170.JPG",
    "PB262074_5_6_fused.JPG",
];

fn template_check(path: &Path) -> Result<serde_json::Value> {
    let image = load_oriented(path)?.into_rgb8();
    anyhow::ensure!(
        image.dimensions() == (WIDTH, HEIGHT),
        "Template dimensions differ from 4K UHD"
    );
    let background = image.get_pixel(0, 0).0;
    anyhow::ensure!(background == [51; 3], "Template background changed");
    // Independent scans, rather than comparing layout constants to themselves.
    let runs = |y: u32| -> Vec<(u32, u32)> {
        let mut runs = vec![];
        let mut start = None;
        for x in 0..WIDTH {
            let p = image.get_pixel(x, y).0;
            let white = p.iter().all(|c| *c >= 220)
                && p.iter().copied().max().unwrap_or(0) - p.iter().copied().min().unwrap_or(0) < 15;
            if white && start.is_none() {
                start = Some(x);
            }
            if !white
                && let Some(begin) = start.take()
                && x - begin >= 100
            {
                runs.push((begin, x));
            }
        }
        runs
    };
    let top = runs(210);
    anyhow::ensure!(
        top == vec![(96, 1248), (1342, 2495), (2592, 3744)],
        "Template frame measurements differ: {top:?}"
    );
    for &(x, _) in &top {
        anyhow::ensure!(
            image.get_pixel(x + 4, 208).0.iter().all(|v| *v > 220),
            "Reference top border changed"
        );
        anyhow::ensure!(
            image.get_pixel(x + 4, 1936).0.iter().all(|v| *v > 220),
            "Reference bottom border changed"
        );
    }
    Ok(
        json!({"passed": true, "dimensions": [WIDTH, HEIGHT], "background": background, "frame_runs_y210": top}),
    )
}

fn geometry_check(image: &RgbImage, composition: &Composition) -> Result<()> {
    anyhow::ensure!(image.dimensions() == (WIDTH, HEIGHT), "Wrong dimensions");
    let frames = composition.layout_mode.frames_with_margin(
        composition.separation,
        composition.border_width,
        composition.vertical_margin,
    );
    for (x, y) in [(0, 0), (WIDTH - 1, HEIGHT - 1)] {
        anyhow::ensure!(
            image.get_pixel(x, y).0 == composition.background.rgb(),
            "Background mismatch at {x},{y}"
        );
    }
    for pair in frames.windows(2) {
        let x = pair[0].x + pair[0].width + composition.separation / 2;
        anyhow::ensure!(
            image.get_pixel(x, HEIGHT / 2).0 == composition.background.rgb(),
            "Separation contains image pixels"
        );
    }
    for frame in frames {
        for y in [
            frame.y.checked_sub(1),
            (frame.y + frame.height < HEIGHT).then_some(frame.y + frame.height),
        ]
        .into_iter()
        .flatten()
        {
            let x = frame.x + frame.width / 2;
            anyhow::ensure!(
                image.get_pixel(x, y).0 == composition.background.rgb(),
                "Background touches frame at {x},{y}"
            );
        }
        for depth in 0..composition.border_width {
            let [top, left, bottom, right] = composition.border_style.ring_colors(
                composition.border_color,
                depth,
                composition.border_width,
            );
            let (x0, x1, y0, y1) = (
                frame.x + depth,
                frame.x + frame.width - 1 - depth,
                frame.y + depth,
                frame.y + frame.height - 1 - depth,
            );
            for x in x0..=x1 {
                anyhow::ensure!(
                    image.get_pixel(x, y0).0 == top && image.get_pixel(x, y1).0 == bottom,
                    "Horizontal border mismatch"
                );
            }
            for y in y0 + 1..y1 {
                anyhow::ensure!(
                    image.get_pixel(x0, y).0 == left && image.get_pixel(x1, y).0 == right,
                    "Vertical border mismatch"
                );
            }
        }
    }
    Ok(())
}

fn run() -> Result<()> {
    let mut input = None;
    let mut output = PathBuf::from("output/eval");
    let mut template = None;
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--input" => input = args.next().map(PathBuf::from),
            "--output" => {
                output = PathBuf::from(args.next().context("--output requires a folder")?)
            }
            "--template" => template = args.next().map(PathBuf::from),
            _ => anyhow::bail!("Unknown argument: {arg}"),
        }
    }
    let input = input.context("Usage: triptych-eval --input PHOTO_FOLDER [--template TEMPLATE.jpg] [--output REPORT_FOLDER]")?;
    fs::create_dir_all(&output)?;
    let started = Instant::now();
    let mut probes = vec![];
    let mut stamps = vec![];
    for name in INPUTS {
        let path = input.join(name);
        let image = load_oriented(&path).with_context(|| format!("Input fixture {name}"))?;
        anyhow::ensure!(image.height() > image.width(), "{name} is not portrait");
        probes.push(
            json!({"file": name, "dimensions": [image.width(), image.height()], "portrait": true}),
        );
        stamps.push(FileStamp::read(&path)?);
    }
    let mut results = vec![];
    for group in 0..12 {
        let fixture_group = group % 4;
        let layout_mode = if !(4..8).contains(&group) {
            LayoutMode::Three
        } else {
            LayoutMode::Two
        };
        let composition = Composition {
            placements: (0..layout_mode.count())
                .map(|i| Placement {
                    file: stamps[fixture_group * 3 + i].clone(),
                    crop: if fixture_group == 3 && i == 1 {
                        Crop {
                            x: 0.2,
                            y: 0.8,
                            zoom: 1.7,
                        }
                    } else {
                        Crop::default()
                    },
                })
                .collect(),
            layout_mode,
            separation: if layout_mode == LayoutMode::Two {
                [32, 300, 256, 384][fixture_group]
            } else if group >= 8 {
                [32, 96, 160, 192][fixture_group]
            } else {
                96
            },
            vertical_margin: if layout_mode == LayoutMode::Two {
                [0, 120, 400, 720][fixture_group]
            } else {
                200
            },
            background: if fixture_group == 3 {
                Background::Black
            } else {
                Background::Template
            },
            border_style: triptych_studio::border::BorderStyle::ALL[fixture_group],
            border_width: if group >= 8 {
                30
            } else {
                [
                    8,
                    if layout_mode == LayoutMode::Two {
                        30
                    } else {
                        12
                    },
                    20,
                    30,
                ][fixture_group]
            },
            border_color: if fixture_group == 3 {
                [220, 190, 130]
            } else {
                [255; 3]
            },
            max_mb: 4.5,
        };
        let render_start = Instant::now();
        let image = compose(&composition)?;
        geometry_check(&image, &composition)?;
        let render_ms = render_start.elapsed().as_millis();
        for max_mb in [1.5, 4.5, 10.5] {
            let encoding = Instant::now();
            let (bytes, quality) = encode_to_budget(&image, max_mb)?;
            anyhow::ensure!(
                bytes.len() <= (max_mb * 1_000_000.0) as usize,
                "Size limit exceeded"
            );
            let decoded = image::load_from_memory(&bytes)?;
            anyhow::ensure!(
                decoded.width() == WIDTH && decoded.height() == HEIGHT,
                "JPEG decode dimensions differ"
            );
            let path = output.join(format!("group-{}-limit-{max_mb:.1}mb.jpg", group + 1));
            write_new(&path, &bytes)?;
            let result = json!({"group": group + 1, "max_mb": max_mb, "actual_bytes": bytes.len(), "quality": quality, "render_ms": render_ms, "encode_ms": encoding.elapsed().as_millis(), "layout": composition.layout_mode, "separation": composition.separation, "vertical_margin": composition.vertical_margin, "border_style": composition.border_style, "border_width": composition.border_width, "geometry_passed": true, "decode_passed": true, "size_passed": true, "file": path});
            println!("{}", result);
            results.push(result);
        }
    }
    let template = template.as_deref().map(template_check).transpose()?;
    let report = json!({"schema": 1, "passed": true, "input_probes": probes, "template": template, "exports": results, "elapsed_ms": started.elapsed().as_millis(), "notes": ["MB means 1,000,000 bytes", "Size is an upper limit. Files are never padded.", "sRGB JPEG input is assumed. ICC profile conversion is not implemented.", "Performance is reported for comparison, not a hardware-independent pass threshold."]});
    let report_path = output.join("report.json");
    fs::write(&report_path, serde_json::to_vec_pretty(&report)?)?;
    println!(
        "PASS: 12 inputs, 36 exports. Report: {}",
        report_path.display()
    );
    Ok(())
}
fn main() {
    if let Err(error) = run() {
        eprintln!("Evaluation failed: {error:#}");
        std::process::exit(1);
    }
}
