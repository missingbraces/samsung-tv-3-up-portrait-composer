use crate::{
    catalog::FileStamp,
    export::ExportSummary,
    layout::Background,
    model::{Composition, DEFAULT_MB, MAX_MB, MIN_MB},
};
use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use std::{
    fs,
    io::Write,
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};

pub const SCHEMA: u32 = 11;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Addition {
    pub file: FileStamp,
    pub last_added: u64,
    pub count: u32,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ExportRecord {
    pub composition: Composition,
    pub summary: ExportSummary,
    pub generated_at: u64,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct History {
    pub schema: u32,
    pub additions: Vec<Addition>,
    pub exports: Vec<ExportRecord>,
    pub last_folder: Option<PathBuf>,
    pub output_folder: Option<PathBuf>,
    pub max_mb: f32,
    pub background: Background,
    pub border_color: [u8; 3],
    pub border_style: crate::border::BorderStyle,
    pub border_width: u32,
    pub layout_mode: crate::layout::LayoutMode,
    pub separation: u32,
    pub vertical_margin: u32,
    pub sort_order: crate::catalog::PhotoSort,
    pub sort_descending: bool,
}

impl Default for History {
    fn default() -> Self {
        Self {
            schema: SCHEMA,
            additions: vec![],
            exports: vec![],
            last_folder: None,
            output_folder: None,
            max_mb: DEFAULT_MB,
            background: Background::default(),
            border_color: crate::layout::default_border_color(),
            border_style: crate::border::BorderStyle::SoftBevel,
            border_width: crate::border::default_width(),
            layout_mode: crate::layout::LayoutMode::default(),
            separation: crate::layout::default_separation(),
            vertical_margin: crate::layout::default_vertical_margin(),
            sort_order: crate::catalog::PhotoSort::default(),
            sort_descending: false,
        }
    }
}

pub fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

impl History {
    pub fn load(path: &Path) -> Result<Self> {
        if !path.exists() {
            return Ok(Self::default());
        }
        let bytes = fs::read(path).context("Cannot read local history")?;
        let mut history: Self = serde_json::from_slice(&bytes)
            .context("Local history is damaged. The original file has been preserved.")?;
        anyhow::ensure!(
            (1..=SCHEMA).contains(&history.schema),
            "History was written by a newer app. The original file has been preserved."
        );
        // Before schema 3 this held the last Save As location, not an explicit preference.
        if history.schema < 3 {
            history.output_folder = None;
        }
        if history.schema < 5
            && (history.schema < 4
                || (history.border_style == crate::border::BorderStyle::Flat
                    && history.border_width == 8))
        {
            history.border_style = crate::border::BorderStyle::SoftBevel;
            history.border_width = 12;
        }
        if history.schema < 7
            && history.layout_mode == crate::layout::LayoutMode::Two
            && ((history.schema < 6 && history.separation == 144) || history.separation == 240)
        {
            history.separation = history.layout_mode.default_gap();
        }
        if history.schema < 9 && history.layout_mode == crate::layout::LayoutMode::Two {
            if history.separation == 200 {
                history.separation = history.layout_mode.default_gap();
            }
            if history.vertical_margin == 200 {
                history.vertical_margin = 120;
            }
            if history.border_style == crate::border::BorderStyle::SoftBevel
                && history.border_width == 12
            {
                history.border_width = 30;
            }
        }
        if history.schema < 10
            && history.layout_mode == crate::layout::LayoutMode::Two
            && history.separation == 300
        {
            history.separation = 240;
        }
        history.separation = history.separation.clamp(32, history.layout_mode.max_gap());
        history.vertical_margin = history
            .vertical_margin
            .min(crate::layout::MAX_VERTICAL_MARGIN);
        if history.schema < 11 && history.sort_order == crate::catalog::PhotoSort::Filename {
            history.sort_order = crate::catalog::PhotoSort::DateTaken;
            history.sort_descending = false;
        }
        history.schema = SCHEMA;
        history.border_width = history
            .border_width
            .clamp(crate::border::MIN_WIDTH, crate::border::MAX_WIDTH);
        if !history.max_mb.is_finite() {
            history.max_mb = DEFAULT_MB;
        }
        history.max_mb = history.max_mb.clamp(MIN_MB, MAX_MB);
        Ok(history)
    }

    /// An unset preference follows the active source folder, including after a folder switch.
    pub fn output_directory(&self, input_folder: Option<&Path>) -> Option<PathBuf> {
        self.output_folder
            .clone()
            .or_else(|| input_folder.map(|folder| folder.join("output")))
    }

    pub fn prepare_output_directory(&self, input_folder: &Path) -> Result<PathBuf> {
        let directory = self
            .output_directory(Some(input_folder))
            .context("Choose a photo folder first")?;
        fs::create_dir_all(&directory).with_context(|| {
            format!(
                "Cannot create output folder {}. Choose another output folder.",
                directory.display()
            )
        })?;
        Ok(directory)
    }
    pub fn save(&self, path: &Path) -> Result<()> {
        let parent = path.parent().context("History needs a parent directory")?;
        fs::create_dir_all(parent)?;
        let mut temp = tempfile::NamedTempFile::new_in(parent)?;
        temp.write_all(&serde_json::to_vec_pretty(self)?)?;
        temp.as_file().sync_all()?;
        temp.persist(path).context("Cannot publish local history")?;
        Ok(())
    }
    pub fn added(&mut self, file: &FileStamp) {
        if let Some(item) = self.additions.iter_mut().find(|a| &a.file == file) {
            item.last_added = now();
            item.count = item.count.saturating_add(1);
        } else {
            self.additions.push(Addition {
                file: file.clone(),
                last_added: now(),
                count: 1,
            });
        }
    }
    pub fn generated(&self, file: &FileStamp) -> bool {
        self.exports
            .iter()
            .any(|e| e.composition.placements.iter().any(|p| &p.file == file))
    }
    pub fn was_added(&self, file: &FileStamp) -> bool {
        self.additions.iter().any(|a| &a.file == file)
    }
    pub fn record(&mut self, composition: Composition, summary: ExportSummary) {
        self.exports.push(ExportRecord {
            composition,
            summary,
            generated_at: now(),
        });
    }
}
