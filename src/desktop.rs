//! Native file-manager integration without a shell.
use anyhow::{Context, Result};
use std::{
    path::{Path, PathBuf},
    process::{Command, Stdio},
};

pub fn output_directory(export_path: &Path) -> Result<PathBuf> {
    let parent = export_path
        .parent()
        .context("The export has no output folder")?;
    let directory = parent
        .canonicalize()
        .context("The output folder no longer exists")?;
    anyhow::ensure!(directory.is_dir(), "The output location is not a folder");
    Ok(directory)
}

pub fn open_output_folder(export_path: &Path) -> Result<()> {
    let directory = output_directory(export_path)?;
    #[cfg(target_os = "macos")]
    let mut command = Command::new("open");
    #[cfg(target_os = "windows")]
    let mut command = {
        use std::os::windows::process::CommandExt;
        let mut command = Command::new("explorer.exe");
        command.creation_flags(0x08000000);
        command
    };
    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    let mut command = Command::new("xdg-open");
    let mut child = command
        .arg(directory)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .context("Cannot open the system file manager")?;
    std::thread::spawn(move || {
        let _ = child.wait();
    });
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn uses_the_export_destination_including_spaces_and_unicode() -> Result<()> {
        let temp = tempfile::tempdir()?;
        let folder = temp.path().join("Holiday photos 日本");
        std::fs::create_dir(&folder)?;
        assert_eq!(
            output_directory(&folder.join("tv-image.jpg"))?,
            folder.canonicalize()?
        );
        assert!(output_directory(&temp.path().join("missing/image.jpg")).is_err());
        Ok(())
    }
}
