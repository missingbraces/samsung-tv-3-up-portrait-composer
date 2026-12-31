#![allow(clippy::unwrap_used)]
use std::{fs, path::Path};
use triptych_studio::{
    layout::LayoutMode,
    settings::{DefaultsFile, FILE_NAME, LayoutSettings, path_beside_executable},
};

#[test]
fn portable_location_is_outside_mac_bundle_and_beside_plain_executable() {
    assert_eq!(
        path_beside_executable(Path::new("apps/Composer.app/Contents/MacOS/composer")).unwrap(),
        Path::new("apps").join(FILE_NAME)
    );
    assert_eq!(
        path_beside_executable(Path::new("portable/composer.exe")).unwrap(),
        Path::new("portable").join(FILE_NAME)
    );
}

#[test]
fn both_layout_defaults_round_trip_and_last_saved_layout_starts_next_time() {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join(FILE_NAME);
    let mut file = DefaultsFile::load(&path).unwrap();
    assert!(file.two_up.is_none());
    let mut two = LayoutSettings::factory(LayoutMode::Two);
    two.separation = 256;
    two.vertical_margin = 400;
    two.border_width = 24;
    two.border_color = [230, 180, 100];
    two.max_mb = 3.5;
    file.set(LayoutMode::Two, two.clone());
    let mut three = LayoutSettings::factory(LayoutMode::Three);
    three.separation = 160;
    file.set(LayoutMode::Three, three.clone());
    file.save(&path).unwrap();
    let loaded = DefaultsFile::load(&path).unwrap();
    assert_eq!(loaded.startup_layout, LayoutMode::Three);
    assert_eq!(loaded.get(LayoutMode::Two), Some(&two));
    assert_eq!(loaded.get(LayoutMode::Three), Some(&three));
}

#[test]
fn corrupt_future_and_invalid_defaults_are_rejected_without_changing_file() {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join(FILE_NAME);
    for bytes in [
        b"broken".to_vec(),
        br#"{"schema":999,"startup_layout":"Two","two_up":null,"three_up":null}"#.to_vec(),
    ] {
        fs::write(&path, &bytes).unwrap();
        assert!(DefaultsFile::load(&path).is_err());
        assert_eq!(fs::read(&path).unwrap(), bytes);
    }
    let mut file = DefaultsFile::default();
    let mut invalid = LayoutSettings::factory(LayoutMode::Three);
    invalid.separation = 384;
    file.set(LayoutMode::Three, invalid);
    let before = fs::read(&path).unwrap();
    assert!(file.save(&path).is_err());
    assert_eq!(fs::read(&path).unwrap(), before);
    let blocked = folder.path().join("blocked");
    fs::create_dir(&blocked).unwrap();
    assert!(DefaultsFile::default().save(&blocked).is_err());
    assert!(blocked.is_dir());
}

#[test]
fn built_in_two_up_defaults_match_the_requested_preset() {
    let defaults = LayoutSettings::factory(LayoutMode::Two);
    assert_eq!(defaults.separation, 300);
    assert_eq!(defaults.vertical_margin, 120);
    assert_eq!(defaults.border_width, 30);
    assert_eq!(
        defaults.border_style,
        triptych_studio::border::BorderStyle::SoftBevel
    );
}
