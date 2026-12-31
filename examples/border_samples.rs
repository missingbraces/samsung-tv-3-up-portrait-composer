//! Rows: Flat, Soft bevel, Raised, Inset. Columns: 8, 10, 12 pixels.
//! Each cell includes a scaled full frame and two corner crops magnified 2.5x.
use anyhow::{Context, Result};
use image::{
    Rgb, RgbImage,
    imageops::{self, FilterType},
};
use std::path::PathBuf;
use triptych_studio::{
    border::{BorderStyle, paint_frame},
    export::crop_resize,
    layout::PixelRect,
    model::Crop,
    photos::load_portrait,
};
fn main() -> Result<()> {
    let input = PathBuf::from(std::env::args_os().nth(1).context("Supply a source JPG")?);
    let output = PathBuf::from(
        std::env::args_os()
            .nth(2)
            .context("Supply a review PNG path")?,
    );
    let source = load_portrait(&input)?;
    let mut sheet = RgbImage::from_pixel(1260, 1680, Rgb([51; 3]));
    for (row, style) in BorderStyle::ALL.into_iter().enumerate() {
        for (col, width) in [8, 10, 12].into_iter().enumerate() {
            let mut frame = RgbImage::from_pixel(1152, 1728, Rgb([51; 3]));
            let photo = crop_resize(
                &source,
                Crop::default(),
                [1152 - width * 2, 1728 - width * 2],
            );
            imageops::replace(&mut frame, &photo, width.into(), width.into());
            paint_frame(
                &mut frame,
                PixelRect {
                    x: 0,
                    y: 0,
                    width: 1152,
                    height: 1728,
                },
                [255; 3],
                style,
                width,
            );
            let overview = imageops::resize(&frame, 150, 225, FilterType::Lanczos3);
            let top = imageops::resize(
                &imageops::crop_imm(&frame, 0, 0, 80, 80).to_image(),
                200,
                200,
                FilterType::Nearest,
            );
            let bottom = imageops::resize(
                &imageops::crop_imm(&frame, 1072, 1648, 80, 80).to_image(),
                200,
                200,
                FilterType::Nearest,
            );
            let x = col as i64 * 420;
            let y = row as i64 * 420;
            imageops::replace(&mut sheet, &overview, x + 10, y + 10);
            imageops::replace(&mut sheet, &top, x + 180, y + 5);
            imageops::replace(&mut sheet, &bottom, x + 180, y + 215);
        }
    }
    sheet.save(output)?;
    Ok(())
}
