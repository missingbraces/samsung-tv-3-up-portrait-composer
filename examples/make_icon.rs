use anyhow::{Context, Result};
use image::{RgbaImage, imageops::FilterType};
use std::{fs, path::PathBuf};
fn main() -> Result<()> {
    let folder = PathBuf::from(
        std::env::args_os()
            .nth(1)
            .context("Supply an iconset output folder")?,
    );
    fs::create_dir_all(&folder)?;
    let icon = triptych_studio::app::app_icon();
    let image =
        RgbaImage::from_raw(icon.width, icon.height, icon.rgba).context("Invalid icon buffer")?;
    for base in [16, 32, 128, 256, 512] {
        for scale in [1, 2] {
            let size = base * scale;
            let name = format!(
                "icon_{base}x{base}{}.png",
                if scale == 2 { "@2x" } else { "" }
            );
            image::imageops::resize(&image, size, size, FilterType::Lanczos3)
                .save(folder.join(name))?;
        }
    }
    Ok(())
}
