use anyhow::{Context, Result};
use image::{DynamicImage, ImageDecoder, ImageReader, RgbImage};
use std::path::Path;

pub fn load_oriented(path: &Path) -> Result<DynamicImage> {
    let mut reader =
        ImageReader::open(path).with_context(|| format!("Cannot open {}", path.display()))?;
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(20_000);
    limits.max_image_height = Some(20_000);
    limits.max_alloc = Some(512 * 1024 * 1024);
    reader.limits(limits);
    let mut decoder = reader
        .into_decoder()
        .context("Unsupported or damaged JPG")?;
    let orientation = decoder
        .orientation()
        .context("Cannot read photo orientation")?;
    let mut image = DynamicImage::from_decoder(decoder).context("Cannot decode JPG")?;
    image.apply_orientation(orientation);
    Ok(image)
}

pub fn load_portrait(path: &Path) -> Result<RgbImage> {
    let image = load_oriented(path)?;
    anyhow::ensure!(
        image.height() > image.width(),
        "{} is not portrait after applying EXIF orientation",
        path.display()
    );
    Ok(image.into_rgb8())
}

pub fn thumbnail(image: &DynamicImage, width: u32, height: u32) -> image::RgbaImage {
    image.thumbnail(width, height).into_rgba8()
}
