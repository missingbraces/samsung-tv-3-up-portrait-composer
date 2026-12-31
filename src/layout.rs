//! Symmetric 4K layout, centered with equal side margins and gaps.
use serde::{Deserialize, Serialize};

pub const WIDTH: u32 = 3840;
pub const HEIGHT: u32 = 2160;
pub const BORDER: u32 = 8;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PixelRect {
    pub x: u32,
    pub y: u32,
    pub width: u32,
    pub height: u32,
}

impl PixelRect {
    pub const fn inset(self, amount: u32) -> Self {
        Self {
            x: self.x + amount,
            y: self.y + amount,
            width: self.width - amount * 2,
            height: self.height - amount * 2,
        }
    }
}

pub const FRAMES: [PixelRect; 3] = [
    PixelRect {
        x: 96,
        y: 216,
        width: 1152,
        height: 1728,
    },
    PixelRect {
        x: 1344,
        y: 216,
        width: 1152,
        height: 1728,
    },
    PixelRect {
        x: 2592,
        y: 216,
        width: 1152,
        height: 1728,
    },
];

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Background {
    #[default]
    Template,
    Black,
    Custom([u8; 3]),
}

impl Background {
    pub const fn rgb(self) -> [u8; 3] {
        match self {
            Self::Template => [51, 51, 51],
            Self::Black => [0, 0, 0],
            Self::Custom(rgb) => rgb,
        }
    }
}

pub const fn default_border_color() -> [u8; 3] {
    [255; 3]
}
