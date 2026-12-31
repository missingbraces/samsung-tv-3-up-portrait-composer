use crate::{catalog::FileStamp, layout::Background};
use serde::{Deserialize, Serialize};

pub const MIN_MB: f32 = 1.5;
pub const MAX_MB: f32 = 10.5;
pub const DEFAULT_MB: f32 = 4.5;

/// Normalized crop coordinates survive thumbnail and canvas size changes.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Crop {
    pub x: f32,
    pub y: f32,
    pub zoom: f32,
}

impl Default for Crop {
    fn default() -> Self {
        Self {
            x: 0.5,
            y: 0.5,
            zoom: 1.0,
        }
    }
}

impl Crop {
    pub fn normalized(self) -> Self {
        Self {
            x: if self.x.is_finite() {
                self.x.clamp(0.0, 1.0)
            } else {
                0.5
            },
            y: if self.y.is_finite() {
                self.y.clamp(0.0, 1.0)
            } else {
                0.5
            },
            zoom: if self.zoom.is_finite() {
                self.zoom.clamp(1.0, 3.0)
            } else {
                1.0
            },
        }
    }

    /// Returns a source-space crop. Preview and final export use this exact formula.
    pub fn source_rect(self, source: [u32; 2], target: [u32; 2]) -> [f32; 4] {
        let crop = self.normalized();
        let sw = source[0].max(1) as f32;
        let sh = source[1].max(1) as f32;
        let ratio = target[0] as f32 / target[1].max(1) as f32;
        let width = sw.min(sh * ratio) / crop.zoom;
        let height = width / ratio;
        [(sw - width) * crop.x, (sh - height) * crop.y, width, height]
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Placement {
    pub file: FileStamp,
    pub crop: Crop,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Composition {
    pub placements: Vec<Placement>,
    #[serde(default)]
    pub layout_mode: crate::layout::LayoutMode,
    #[serde(default = "crate::layout::default_separation")]
    pub separation: u32,
    #[serde(default = "crate::layout::default_vertical_margin")]
    pub vertical_margin: u32,
    pub background: Background,
    #[serde(default = "crate::layout::default_border_color")]
    pub border_color: [u8; 3],
    #[serde(default)]
    pub border_style: crate::border::BorderStyle,
    #[serde(default = "crate::border::legacy_width")]
    pub border_width: u32,
    pub max_mb: f32,
}

pub fn budget_bytes(mb: f32) -> anyhow::Result<usize> {
    anyhow::ensure!(
        mb.is_finite() && (MIN_MB..=MAX_MB).contains(&mb),
        "Size limit must be between 1.5 and 10.5 MB"
    );
    Ok((f64::from(mb) * 1_000_000.0).round() as usize)
}

/// Slot edits never create duplicate selections. Reordering carries crop settings.
#[derive(Default)]
pub struct Selection {
    pub slots: [Option<Placement>; 3],
    pub active: usize,
}

impl Selection {
    pub fn count(&self) -> usize {
        self.slots.iter().flatten().count()
    }
    pub fn position(&self, stamp: &FileStamp) -> Option<usize> {
        self.slots
            .iter()
            .position(|p| p.as_ref().is_some_and(|p| &p.file == stamp))
    }
    pub fn toggle(&mut self, stamp: &FileStamp) -> bool {
        if let Some(index) = self.position(stamp) {
            self.slots[index] = None;
            return false;
        }
        if let Some(index) = self.slots.iter().position(Option::is_none) {
            self.slots[index] = Some(Placement {
                file: stamp.clone(),
                crop: Crop::default(),
            });
            self.active = index;
            return true;
        }
        false
    }
    pub fn swap(&mut self, from: usize, to: usize) {
        if from < 3 && to < 3 {
            self.slots.swap(from, to);
            self.active = to;
        }
    }
    pub fn composition(
        &self,
        background: Background,
        border_color: [u8; 3],
        border_style: crate::border::BorderStyle,
        border_width: u32,
        max_mb: f32,
    ) -> Option<Composition> {
        self.composition_for(
            crate::layout::LayoutMode::Three,
            96,
            crate::layout::default_vertical_margin(),
            background,
            border_color,
            border_style,
            border_width,
            max_mb,
        )
    }
    #[allow(clippy::too_many_arguments)]
    pub fn composition_for(
        &self,
        layout_mode: crate::layout::LayoutMode,
        separation: u32,
        vertical_margin: u32,
        background: Background,
        border_color: [u8; 3],
        border_style: crate::border::BorderStyle,
        border_width: u32,
        max_mb: f32,
    ) -> Option<Composition> {
        let placements = self.slots[..layout_mode.count()]
            .iter()
            .cloned()
            .collect::<Option<Vec<_>>>()?;
        Some(Composition {
            placements,
            layout_mode,
            separation,
            vertical_margin,
            background,
            border_color,
            border_style,
            border_width,
            max_mb,
        })
    }
}
