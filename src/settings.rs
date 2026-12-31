//! Portable, explicitly saved defaults for each layout.
use crate::{
    border::{self, BorderStyle},
    history::History,
    layout::{self, Background, LayoutMode},
    model,
};
use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use std::{
    fs,
    io::Write,
    path::{Path, PathBuf},
};

pub const FILE_NAME: &str = "composer-settings.json";

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct LayoutSettings {
    pub separation: u32,
    pub vertical_margin: u32,
    pub background: Background,
    pub border_color: [u8; 3],
    pub border_style: BorderStyle,
    pub border_width: u32,
    pub max_mb: f32,
}
impl LayoutSettings {
    pub fn factory(mode: LayoutMode) -> Self {
        Self {
            separation: mode.default_gap(),
            vertical_margin: if mode == LayoutMode::Two {
                120
            } else {
                layout::default_vertical_margin()
            },
            background: Background::default(),
            border_color: layout::default_border_color(),
            border_style: BorderStyle::SoftBevel,
            border_width: if mode == LayoutMode::Two {
                30
            } else {
                border::default_width()
            },
            max_mb: model::DEFAULT_MB,
        }
    }
    fn validate(&self, mode: LayoutMode) -> Result<()> {
        anyhow::ensure!(
            (32..=mode.max_gap()).contains(&self.separation),
            "Invalid gap in saved defaults"
        );
        anyhow::ensure!(
            self.vertical_margin <= layout::MAX_VERTICAL_MARGIN,
            "Invalid top/bottom margin in saved defaults"
        );
        anyhow::ensure!(
            (border::MIN_WIDTH..=border::MAX_WIDTH).contains(&self.border_width),
            "Invalid border width in saved defaults"
        );
        model::budget_bytes(self.max_mb)?;
        Ok(())
    }
    pub fn apply(&self, history: &mut History) {
        history.separation = self.separation;
        history.vertical_margin = self.vertical_margin;
        history.background = self.background;
        history.border_color = self.border_color;
        history.border_style = self.border_style;
        history.border_width = self.border_width;
        history.max_mb = self.max_mb;
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct DefaultsFile {
    pub schema: u32,
    pub startup_layout: LayoutMode,
    pub two_up: Option<LayoutSettings>,
    pub three_up: Option<LayoutSettings>,
}
impl Default for DefaultsFile {
    fn default() -> Self {
        Self {
            schema: 1,
            startup_layout: LayoutMode::Three,
            two_up: None,
            three_up: None,
        }
    }
}
impl DefaultsFile {
    pub fn get(&self, mode: LayoutMode) -> Option<&LayoutSettings> {
        match mode {
            LayoutMode::Two => self.two_up.as_ref(),
            LayoutMode::Three => self.three_up.as_ref(),
        }
    }
    pub fn set(&mut self, mode: LayoutMode, settings: LayoutSettings) {
        match mode {
            LayoutMode::Two => self.two_up = Some(settings),
            LayoutMode::Three => self.three_up = Some(settings),
        }
        self.startup_layout = mode;
    }
    fn validate(&self) -> Result<()> {
        anyhow::ensure!(
            self.schema == 1,
            "Unsupported settings version. Original file preserved"
        );
        for mode in [LayoutMode::Two, LayoutMode::Three] {
            if let Some(settings) = self.get(mode) {
                settings.validate(mode)?;
            }
        }
        Ok(())
    }
    pub fn load(path: &Path) -> Result<Self> {
        let bytes = match fs::read(path) {
            Ok(bytes) => bytes,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Self::default()),
            Err(e) => return Err(e).context("Cannot read saved defaults"),
        };
        let value: Self = serde_json::from_slice(&bytes)
            .context("Saved defaults are damaged. Original file preserved")?;
        value.validate()?;
        Ok(value)
    }
    pub fn save(&self, path: &Path) -> Result<()> {
        self.validate()?;
        let parent = path
            .parent()
            .context("Settings file needs a parent folder")?;
        let mut temp = tempfile::NamedTempFile::new_in(parent).context(
            "Cannot write beside the app. Move the app to a writable folder to save defaults",
        )?;
        temp.write_all(&serde_json::to_vec_pretty(self)?)?;
        temp.as_file().sync_all()?;
        temp.persist(path)
            .context("Cannot publish saved defaults")?;
        Ok(())
    }
}

/// Store beside a macOS bundle, or beside an ordinary executable on other platforms.
pub fn path_beside_executable(executable: &Path) -> Result<PathBuf> {
    for ancestor in executable.ancestors() {
        if ancestor
            .extension()
            .is_some_and(|e| e.eq_ignore_ascii_case("app"))
        {
            return Ok(ancestor
                .parent()
                .context("App bundle needs a parent folder")?
                .join(FILE_NAME));
        }
    }
    Ok(executable
        .parent()
        .context("Executable needs a parent folder")?
        .join(FILE_NAME))
}
