use crate::{
    layout::{HEIGHT, WIDTH},
    model::{Composition, Crop, budget_bytes},
    photos::load_portrait,
};
use anyhow::{Context, Result};
use image::{
    Rgb, RgbImage,
    imageops::{self, FilterType},
};
use jpeg_encoder::{ColorType, Encoder, SamplingFactor};
use serde::{Deserialize, Serialize};
use std::{
    io::Write,
    path::{Path, PathBuf},
    time::Instant,
};

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ExportSummary {
    pub path: PathBuf,
    pub bytes: usize,
    pub quality: u8,
    pub max_mb: f32,
    pub elapsed_ms: u128,
}

/// Crop in source space before resizing. Work and memory do not grow with zoom.
pub fn crop_resize(source: &RgbImage, crop: Crop, target: [u32; 2]) -> RgbImage {
    let [x, y, width, height] = crop.source_rect([source.width(), source.height()], target);
    let width = (width.round() as u32).clamp(1, source.width());
    let height = (height.round() as u32).clamp(1, source.height());
    let x = (x.round() as u32).min(source.width() - width);
    let y = (y.round() as u32).min(source.height() - height);
    let cropped = imageops::crop_imm(source, x, y, width, height);
    imageops::resize(
        &cropped.to_image(),
        target[0],
        target[1],
        FilterType::Lanczos3,
    )
}

pub fn compose(composition: &Composition) -> Result<RgbImage> {
    budget_bytes(composition.max_mb)?;
    anyhow::ensure!(
        (crate::border::MIN_WIDTH..=crate::border::MAX_WIDTH).contains(&composition.border_width),
        "Border width must be between 8 and 30 pixels"
    );
    let count = composition.layout_mode.count();
    anyhow::ensure!(
        composition.placements.len() == count,
        "Choose exactly {count} portraits"
    );
    anyhow::ensure!(
        (32..=composition.layout_mode.max_gap()).contains(&composition.separation),
        "Separation is outside the layout range"
    );
    anyhow::ensure!(
        composition.vertical_margin <= crate::layout::MAX_VERTICAL_MARGIN,
        "Top/bottom margin must be between 0 and 720 pixels"
    );
    for i in 0..count {
        for j in i + 1..count {
            anyhow::ensure!(
                composition.placements[i].file.path != composition.placements[j].file.path,
                "Choose different photos"
            );
        }
    }
    let mut output = RgbImage::from_pixel(WIDTH, HEIGHT, Rgb(composition.background.rgb()));
    for (placement, frame) in
        composition
            .placements
            .iter()
            .zip(composition.layout_mode.frames_with_margin(
                composition.separation,
                composition.border_width,
                composition.vertical_margin,
            ))
    {
        placement.file.verify()?;
        let source = load_portrait(&placement.file.path)?;
        placement.file.verify()?;
        let inner = frame.inset(composition.border_width);
        let photo = crop_resize(&source, placement.crop, [inner.width, inner.height]);
        crate::border::paint_frame(
            &mut output,
            frame,
            composition.border_color,
            composition.border_style,
            composition.border_width,
        );
        imageops::replace(&mut output, &photo, i64::from(inner.x), i64::from(inner.y));
    }
    Ok(output)
}

fn encode(image: &RgbImage, quality: u8) -> Result<Vec<u8>> {
    let mut bytes = Vec::new();
    let mut encoder = Encoder::new(&mut bytes, quality);
    encoder.set_sampling_factor(SamplingFactor::F_1_1);
    encoder.set_optimized_huffman_tables(true);
    encoder.encode(
        image.as_raw(),
        image.width().try_into()?,
        image.height().try_into()?,
        ColorType::Rgb,
    )?;
    Ok(bytes)
}

/// Search quality with fixed 4:4:4 chroma. The selected size is a strict upper limit.
pub fn encode_to_budget(image: &RgbImage, max_mb: f32) -> Result<(Vec<u8>, u8)> {
    let budget = budget_bytes(max_mb)?;
    let highest = encode(image, 100)?;
    if highest.len() <= budget {
        return Ok((highest, 100));
    }
    let mut best = encode(image, 1)?;
    anyhow::ensure!(
        best.len() <= budget,
        "This image cannot fit the selected size limit at 4K"
    );
    let mut quality = 1;
    let (mut low, mut high) = (2u8, 99u8);
    while low <= high {
        let mid = low + (high - low) / 2;
        let candidate = encode(image, mid)?;
        if candidate.len() <= budget {
            quality = mid;
            best = candidate;
            low = mid + 1;
        } else {
            high = mid - 1;
        }
    }
    Ok((best, quality))
}

/// Write to a sibling temporary file, then atomically publish without overwriting.
pub fn write_new(path: &Path, bytes: &[u8]) -> Result<()> {
    let parent = path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    let mut temp = tempfile::NamedTempFile::new_in(parent)
        .context("Cannot create an output file in this folder")?;
    temp.write_all(bytes)?;
    temp.as_file().sync_all()?;
    temp.persist_noclobber(path).with_context(|| {
        format!(
            "Cannot save {}. Choose a new name if it already exists.",
            path.display()
        )
    })?;
    Ok(())
}

pub fn generate(composition: &Composition, path: &Path) -> Result<ExportSummary> {
    anyhow::ensure!(
        path.extension()
            .is_some_and(|e| e.eq_ignore_ascii_case("jpg") || e.eq_ignore_ascii_case("jpeg")),
        "Output filename must end in .jpg or .jpeg"
    );
    anyhow::ensure!(
        !path.exists(),
        "Output already exists. Choose a new filename."
    );
    let started = Instant::now();
    let image = compose(composition)?;
    let (bytes, quality) = encode_to_budget(&image, composition.max_mb)?;
    write_new(path, &bytes)?;
    Ok(ExportSummary {
        path: path.to_path_buf(),
        bytes: bytes.len(),
        quality,
        max_mb: composition.max_mb,
        elapsed_ms: started.elapsed().as_millis(),
    })
}
