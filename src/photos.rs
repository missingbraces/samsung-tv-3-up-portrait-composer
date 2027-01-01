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

/// Camera-local DateTimeOriginal, with subsecond precision. Missing or damaged
/// capture dates stay unavailable rather than substituting a filesystem date.
pub fn date_taken(bytes: Vec<u8>) -> Option<u128> {
    let bytes = bytes.strip_prefix(b"Exif\0\0").unwrap_or(&bytes).to_vec();
    let exif = exif::Reader::new().read_raw(bytes).ok()?;
    let field = exif.get_field(exif::Tag::DateTimeOriginal, exif::In::PRIMARY)?;
    let exif::Value::Ascii(values) = &field.value else {
        return None;
    };
    let mut date = exif::DateTime::from_ascii(values.first()?).ok()?;
    let leap = date.year % 4 == 0 && (date.year % 100 != 0 || date.year % 400 == 0);
    let days = match date.month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 => {
            if leap {
                29
            } else {
                28
            }
        }
        _ => return None,
    };
    if date.year == 0
        || date.day == 0
        || date.day > days
        || date.hour > 23
        || date.minute > 59
        || date.second > 59
    {
        return None;
    }
    if let Some(field) = exif.get_field(exif::Tag::SubSecTimeOriginal, exif::In::PRIMARY)
        && let exif::Value::Ascii(values) = &field.value
        && let Some(value) = values.first()
    {
        let _ = date.parse_subsec(value);
    }
    let key = [
        u128::from(date.month),
        u128::from(date.day),
        u128::from(date.hour),
        u128::from(date.minute),
        u128::from(date.second),
    ]
    .into_iter()
    .fold(u128::from(date.year), |key, part| key * 100 + part);
    Some(key * 1_000_000_000 + u128::from(date.nanosecond.unwrap_or(0)))
}

#[cfg(test)]
mod capture_tests {
    use super::*;
    fn metadata(date: &[u8], tag: u16) -> Vec<u8> {
        let mut bytes = b"II\x2a\0\x08\0\0\0".to_vec();
        bytes.extend(1u16.to_le_bytes());
        bytes.extend(0x8769u16.to_le_bytes());
        bytes.extend(4u16.to_le_bytes());
        bytes.extend(1u32.to_le_bytes());
        bytes.extend(26u32.to_le_bytes());
        bytes.extend(0u32.to_le_bytes());
        bytes.extend(1u16.to_le_bytes());
        bytes.extend(tag.to_le_bytes());
        bytes.extend(2u16.to_le_bytes());
        bytes.extend(20u32.to_le_bytes());
        bytes.extend(44u32.to_le_bytes());
        bytes.extend(0u32.to_le_bytes());
        bytes.extend(date);
        bytes.push(0);
        bytes
    }
    #[test]
    fn reads_original_capture_date_and_rejects_invalid_or_non_capture_dates() {
        let early = metadata(b"2020:02:29 12:30:45", 0x9003);
        let later = metadata(b"2021:01:01 00:00:00", 0x9003);
        assert!(
            date_taken(early.clone()).is_some_and(|a| date_taken(later).is_some_and(|b| a < b))
        );
        let mut prefix = b"Exif\0\0".to_vec();
        prefix.extend(early);
        assert!(date_taken(prefix).is_some());
        for date in [
            b"2021:02:29 12:30:45",
            b"0000:01:01 00:00:00",
            b"2020:01:01 24:00:00",
        ] {
            assert!(date_taken(metadata(date, 0x9003)).is_none());
        }
        assert!(date_taken(metadata(b"2020:01:01 00:00:00", 0x9004)).is_none());
        assert!(date_taken(vec![0; 10]).is_none());
    }
    #[test]
    fn extracts_date_from_a_jpeg_header_without_changing_pixels() -> anyhow::Result<()> {
        let folder = tempfile::tempdir()?;
        let path = folder.path().join("capture.jpg");
        image::RgbImage::new(100, 150).save(&path)?;
        let original = std::fs::read(&path)?;
        let raw = metadata(b"2020:02:29 12:30:45", 0x9003);
        let mut exif = b"Exif\0\0".to_vec();
        exif.extend(raw.clone());
        let mut jpeg = original[..2].to_vec();
        jpeg.extend([0xff, 0xe1]);
        jpeg.extend(((exif.len() + 2) as u16).to_be_bytes());
        jpeg.extend(exif);
        jpeg.extend(&original[2..]);
        std::fs::write(&path, jpeg)?;
        let mut decoder = ImageReader::open(&path)?.into_decoder()?;
        let capture = decoder.exif_metadata()?.and_then(date_taken);
        assert_eq!(capture, date_taken(raw));
        assert!(capture.is_some());
        Ok(())
    }
}
