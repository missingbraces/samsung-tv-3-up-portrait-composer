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

/// Fixed portrait sizes with a centered, adjustable separation.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum LayoutMode {
    Two,
    #[default]
    Three,
}

pub const fn default_separation() -> u32 {
    96
}

impl LayoutMode {
    pub const fn count(self) -> usize {
        match self {
            Self::Two => 2,
            Self::Three => 3,
        }
    }
    pub const fn label(self) -> &'static str {
        match self {
            Self::Two => "2-up",
            Self::Three => "3-up",
        }
    }
    pub const fn default_gap(self) -> u32 {
        match self {
            Self::Two => 200,
            Self::Three => 96,
        }
    }
    pub const fn max_gap(self) -> u32 {
        match self {
            Self::Two => 384,
            Self::Three => 192,
        }
    }
    /// Preserve legacy geometry through 12px. Larger borders grow around the
    /// default photo area, with proportional photo reduction when space is tight.
    pub fn frames_with_border(self, separation: u32, border_width: u32) -> Vec<PixelRect> {
        if self == Self::Two {
            return self.frames(separation);
        }
        if border_width <= crate::border::default_width() {
            return self.frames(separation);
        }
        let border = border_width.min(crate::border::MAX_WIDTH);
        let gap = separation.clamp(32, self.max_gap());
        let count = self.count() as u32;
        let max_width = (WIDTH - (count - 1) * gap) / count;
        let photo_width = 1128.min(max_width - border * 2) / 2 * 2;
        let photo_height = (photo_width * 1704 / 1128) / 2 * 2;
        let width = photo_width + border * 2;
        let height = photo_height + border * 2;
        let left = (WIDTH - count * width - (count - 1) * gap) / 2;
        (0..count)
            .map(|i| PixelRect {
                x: left + i * (width + gap),
                y: (HEIGHT - height) / 2,
                width,
                height,
            })
            .collect()
    }
    pub fn frames(self, separation: u32) -> Vec<PixelRect> {
        let gap = separation.clamp(32, self.max_gap());
        let count = self.count() as u32;
        let (width, height) = match self {
            // 200px top/bottom margins. Round the 2:3 width to the nearest pixel.
            Self::Two => ((HEIGHT - 400) * 2 / 3, HEIGHT - 400),
            Self::Three => (1152, 1728),
        };
        let left = (WIDTH - count * width - (count - 1) * gap) / 2;
        (0..count)
            .map(|i| PixelRect {
                x: left + i * (width + gap),
                y: (HEIGHT - height) / 2,
                width,
                height,
            })
            .collect()
    }
}
