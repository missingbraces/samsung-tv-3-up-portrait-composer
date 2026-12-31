//! Small, directional bevels designed for an 8 to 12 pixel border.
use crate::layout::PixelRect;
use image::{Rgb, RgbImage};
use serde::{Deserialize, Serialize};

pub const MIN_WIDTH: u32 = 8;
pub const MAX_WIDTH: u32 = 12;
pub const fn default_width() -> u32 {
    MAX_WIDTH
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum BorderStyle {
    #[default]
    Flat,
    SoftBevel,
    Raised,
    Inset,
}

impl BorderStyle {
    pub const ALL: [Self; 4] = [Self::Flat, Self::SoftBevel, Self::Raised, Self::Inset];
    pub const fn label(self) -> &'static str {
        match self {
            Self::Flat => "Flat",
            Self::SoftBevel => "Soft bevel",
            Self::Raised => "Raised",
            Self::Inset => "Inset",
        }
    }
    /// Top, left, bottom, right colors for one pixel ring. Light falls from the upper left.
    pub fn ring_colors(self, color: [u8; 3], depth: u32, width: u32) -> [[u8; 3]; 4] {
        let bevel = (width / 4).max(2);
        let outer = (1.0 - depth as f32 / bevel as f32).max(0.0);
        let inner = (1.0 - (width.saturating_sub(depth + 1)) as f32 / bevel as f32).max(0.0);
        let (light, dark) = match self {
            Self::Flat => (0.0, 0.0),
            Self::SoftBevel => (0.10 * outer - 0.05 * inner, -0.12 * outer + 0.04 * inner),
            Self::Raised => (0.17 * outer - 0.12 * inner, -0.22 * outer + 0.09 * inner),
            Self::Inset => (-0.12 * outer - 0.20 * inner, 0.10 * outer + 0.08 * inner),
        };
        let a = shade(color, light);
        let b = shade(color, dark);
        [a, a, b, b]
    }
}

fn shade(color: [u8; 3], amount: f32) -> [u8; 3] {
    color.map(|c| {
        let c = f32::from(c);
        let value = if amount >= 0.0 {
            c + (255.0 - c) * amount
        } else {
            c * (1.0 + amount)
        };
        value.round().clamp(0.0, 255.0) as u8
    })
}

/// Draw only the border. Neither the photograph nor pixels outside the frame are touched.
pub fn paint_frame(
    image: &mut RgbImage,
    frame: PixelRect,
    color: [u8; 3],
    style: BorderStyle,
    width: u32,
) {
    for depth in 0..width {
        let [top, left, bottom, right] = style.ring_colors(color, depth, width);
        let x0 = frame.x + depth;
        let x1 = frame.x + frame.width - 1 - depth;
        let y0 = frame.y + depth;
        let y1 = frame.y + frame.height - 1 - depth;
        for x in x0..=x1 {
            image.put_pixel(x, y0, Rgb(top));
            image.put_pixel(x, y1, Rgb(bottom));
        }
        for y in y0 + 1..y1 {
            image.put_pixel(x0, y, Rgb(left));
            image.put_pixel(x1, y, Rgb(right));
        }
    }
}

pub const fn legacy_width() -> u32 {
    8
}
