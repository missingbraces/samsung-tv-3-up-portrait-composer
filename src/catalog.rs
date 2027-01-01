use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use std::{
    fs,
    path::{Path, PathBuf},
    time::UNIX_EPOCH,
};

/// Identity includes location and revision. An edited file becomes available again.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct FileStamp {
    pub path: PathBuf,
    pub bytes: u64,
    pub modified_ns: u128,
}

impl FileStamp {
    pub fn read(path: &Path) -> Result<Self> {
        let path = path
            .canonicalize()
            .with_context(|| format!("Cannot locate {}", path.display()))?;
        let metadata = fs::metadata(&path)?;
        anyhow::ensure!(metadata.is_file(), "Not a regular file: {}", path.display());
        let modified_ns = metadata.modified()?.duration_since(UNIX_EPOCH)?.as_nanos();
        Ok(Self {
            path,
            bytes: metadata.len(),
            modified_ns,
        })
    }
    pub fn name(&self) -> String {
        self.path
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .into_owned()
    }
    pub fn verify(&self) -> Result<()> {
        anyhow::ensure!(
            &Self::read(&self.path)? == self,
            "{} changed on disk. Refresh the folder and select it again.",
            self.name()
        );
        Ok(())
    }
}

/// Deliberately scans one folder only. Symlinked files are accepted, directories are not followed.
pub fn jpeg_files(folder: &Path) -> Result<Vec<PathBuf>> {
    let mut files = Vec::new();
    for entry in
        fs::read_dir(folder).with_context(|| format!("Cannot read {}", folder.display()))?
    {
        let path = entry?.path();
        if path.is_file()
            && path.extension().is_some_and(|e| {
                let e = e.to_string_lossy();
                e.eq_ignore_ascii_case("jpg") || e.eq_ignore_ascii_case("jpeg")
            })
        {
            files.push(path);
        }
    }
    files.sort_by_cached_key(|p| {
        p.file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .to_lowercase()
    });
    Ok(files)
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum PhotoSort {
    #[default]
    DateTaken,
    Filename,
    Created,
    Modified,
}

impl PhotoSort {
    pub const fn label(self) -> &'static str {
        match self {
            Self::DateTaken => "Date Taken",
            Self::Filename => "Filename",
            Self::Created => "Creation date",
            Self::Modified => "Modification date",
        }
    }
    pub fn compare(
        self,
        a: &FileStamp,
        a_date: Option<u128>,
        b: &FileStamp,
        b_date: Option<u128>,
        descending: bool,
    ) -> std::cmp::Ordering {
        let names = || {
            a.name()
                .to_lowercase()
                .cmp(&b.name().to_lowercase())
                .then_with(|| a.path.cmp(&b.path))
        };
        let reverse = |order: std::cmp::Ordering| if descending { order.reverse() } else { order };
        match self {
            Self::Filename => reverse(names()),
            Self::Modified => reverse(a.modified_ns.cmp(&b.modified_ns).then_with(names)),
            Self::Created | Self::DateTaken => match (a_date, b_date) {
                (Some(a), Some(b)) => reverse(a.cmp(&b).then_with(names)),
                (Some(_), None) => std::cmp::Ordering::Less,
                (None, Some(_)) => std::cmp::Ordering::Greater,
                (None, None) => reverse(names()),
            },
        }
    }
}
