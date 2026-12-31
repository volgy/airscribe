//! Local user preferences. Keep these separate from the receiver and CLI settings.
use super::map::MapPreferences;
use directories::ProjectDirs;
use serde::{Deserialize, Serialize};
use std::{
    fs, io,
    path::{Path, PathBuf},
};
use tempfile::NamedTempFile;

#[derive(Default, Deserialize, Serialize)]
#[serde(default)]
pub(super) struct Preferences {
    pub map: Option<MapPreferences>,
    pub guide_zoom: i8,
}

fn path() -> io::Result<PathBuf> {
    ProjectDirs::from("com", "volgy", "airscribe")
        .map(|dirs| dirs.config_dir().join("settings.json"))
        .ok_or_else(|| io::Error::other("No user configuration directory"))
}

impl Preferences {
    pub fn load() -> io::Result<Self> {
        Self::read(&path()?)
    }

    fn read(path: &Path) -> io::Result<Self> {
        let bytes = match fs::read(path) {
            Ok(bytes) => bytes,
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(Self::default()),
            Err(e) => return Err(e),
        };
        let mut preferences: Self = serde_json::from_slice(&bytes)?;
        preferences.guide_zoom = preferences.guide_zoom.clamp(-2, 5);
        if preferences.map.as_ref().is_some_and(|map| !map.valid()) {
            preferences.map = None;
        }
        Ok(preferences)
    }

    pub fn save(&self) -> io::Result<()> {
        self.write(&path()?)
    }

    fn write(&self, path: &Path) -> io::Result<()> {
        let dir = path.parent().unwrap();
        fs::create_dir_all(dir)?;
        let mut file = NamedTempFile::new_in(dir)?;
        serde_json::to_writer_pretty(file.as_file_mut(), self)?;
        file.persist(path)?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn changing_guide_zoom_preserves_the_applied_map_on_disk() {
        let tmp = tempfile::tempdir().unwrap();
        let file = tmp.path().join("settings.json");
        let mut preferences: Preferences = serde_json::from_str(
            r#"{
            "map": {
                "center": {"place": {"name": "Airport", "point": [35.5, -87.1], "airport": true}},
                "radius_nm": 3.0,
                "layers": {"counties": true}
            }
        }"#,
        )
        .unwrap();
        preferences.write(&file).unwrap();
        preferences.guide_zoom = 3;
        preferences.write(&file).unwrap();
        let loaded = Preferences::read(&file).unwrap();
        assert_eq!(loaded.guide_zoom, 3);
        let map = serde_json::to_value(loaded.map.unwrap()).unwrap();
        assert_eq!(map["center"]["place"]["name"], "Airport");
        assert_eq!(map["radius_nm"], 3.);
        assert_eq!(map["layers"]["counties"], true);
        assert_eq!(map["layers"]["runways"], true);
    }

    #[test]
    fn missing_partial_and_invalid_files() {
        let tmp = tempfile::tempdir().unwrap();
        let file = tmp.path().join("nested/settings.json");
        let mut preferences = Preferences::read(&file).unwrap();
        assert!(preferences.map.is_none());
        preferences.guide_zoom = 2;
        preferences.write(&file).unwrap();
        assert_eq!(Preferences::read(&file).unwrap().guide_zoom, 2);
        fs::write(&file, r#"{"guide_zoom":99,"map":{"radius_nm":0}}"#).unwrap();
        let preferences = Preferences::read(&file).unwrap();
        assert!(preferences.map.is_none());
        assert_eq!(preferences.guide_zoom, 5);
        fs::write(&file, b"{").unwrap();
        assert!(Preferences::read(&file).is_err());
    }
}
