//! Saved progress: which levels are cleared, the best coin count on each, and whether
//! sound is muted. Stored as JSON in the usual per-user data folder:
//! - Linux: `$XDG_DATA_HOME/platformer/save.json` (normally `~/.local/share/...`)
//! - Windows: `%APPDATA%\platformer\save.json`
//! - macOS: `~/Library/Application Support/platformer/save.json`
//!
//! Delete the file to start over. A damaged file is set aside as `save.json.bad` and
//! the game starts fresh, rather than refusing to run.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::level::Level;

const SAVE_VERSION: u32 = 1;

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct LevelRecord {
    pub cleared: bool,
    pub best_coins: u32,
}

/// `#[serde(default)]`: fields added in later versions get their default when an older
/// save file is loaded, instead of the whole file being rejected.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct SaveData {
    pub version: u32,
    /// By level name, so adding or reordering levels in LDtk keeps records attached to
    /// the right level.
    pub levels: HashMap<String, LevelRecord>,
    pub muted: bool,
}

impl Default for SaveData {
    fn default() -> Self {
        SaveData { version: SAVE_VERSION, levels: HashMap::new(), muted: false }
    }
}

impl SaveData {
    pub fn record(&self, level_name: &str) -> Option<&LevelRecord> {
        self.levels.get(level_name)
    }

    /// Note that a level was finished with `coins` collected. Returns true if that's a
    /// new best (more coins than ever before on this level, and at least one).
    pub fn record_finish(&mut self, level_name: &str, coins: u32) -> bool {
        let record = self.levels.entry(level_name.to_owned()).or_default();
        let new_best = coins > record.best_coins;
        record.cleared = true;
        record.best_coins = record.best_coins.max(coins);
        new_best
    }

    /// The level the start screen should open on: the first one not cleared yet, or the
    /// last level if they're all done.
    pub fn first_unfinished(&self, levels: &[Level]) -> usize {
        levels
            .iter()
            .position(|l| !self.record(&l.name).is_some_and(|r| r.cleared))
            .unwrap_or(levels.len().saturating_sub(1))
    }
}

/// Where the save file goes, given a way to read environment variables (so tests can
/// supply their own). None if there's no home folder to put it in.
pub fn save_path_from(env: impl Fn(&str) -> Option<String>) -> Option<PathBuf> {
    let dir = if cfg!(target_os = "windows") {
        PathBuf::from(env("APPDATA")?)
    } else if cfg!(target_os = "macos") {
        PathBuf::from(env("HOME")?).join("Library/Application Support")
    } else {
        match env("XDG_DATA_HOME").filter(|d| !d.is_empty()) {
            Some(dir) => PathBuf::from(dir),
            None => PathBuf::from(env("HOME")?).join(".local/share"),
        }
    };
    Some(dir.join("platformer").join("save.json"))
}

pub fn save_path() -> Option<PathBuf> {
    save_path_from(|name| std::env::var(name).ok())
}

/// Load the save file. A missing file is a fresh start. A file that can't be read as a
/// save is renamed to `.bad` (kept in case it's wanted) and we start fresh.
pub fn load(path: &Path) -> SaveData {
    let text = match std::fs::read_to_string(path) {
        Ok(text) => text,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return SaveData::default(),
        Err(e) => {
            eprintln!("warning: can't read save file {}: {e}", path.display());
            return SaveData::default();
        }
    };
    match serde_json::from_str::<SaveData>(&text) {
        Ok(data) => data,
        Err(e) => {
            let bad = path.with_extension("json.bad");
            eprintln!("warning: save file {} is damaged ({e}); moved it to {}", path.display(), bad.display());
            let _ = std::fs::rename(path, &bad);
            SaveData::default()
        }
    }
}

/// Write the save file: first to a temporary file, then renamed over the old one, so
/// quitting mid-write can never leave a half-written save behind.
pub fn store(path: &Path, data: &SaveData) -> std::io::Result<()> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let tmp = path.with_extension("json.tmp");
    std::fs::write(&tmp, serde_json::to_string_pretty(data).expect("save data serializes"))?;
    std::fs::rename(&tmp, path)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::tests::level_from_ascii;

    /// A fresh, empty folder for one test's files.
    fn temp_dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("platformer-test-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn named_levels(names: &[&str]) -> Vec<Level> {
        names
            .iter()
            .map(|n| {
                let mut l = level_from_ascii(&["#P.X#", "#####"]);
                l.name = (*n).to_owned();
                l
            })
            .collect()
    }

    #[test]
    fn best_coins_only_go_up() {
        let mut save = SaveData::default();
        assert!(save.record_finish("A", 3), "first finish with coins is a new best");
        assert!(!save.record_finish("A", 2), "fewer coins isn't");
        assert!(!save.record_finish("A", 3), "the same isn't either");
        assert!(save.record_finish("A", 5));
        assert_eq!(save.record("A"), Some(&LevelRecord { cleared: true, best_coins: 5 }));
        assert!(!save.record_finish("B", 0), "zero coins is never a 'new best'");
        assert!(save.record("B").unwrap().cleared);
    }

    #[test]
    fn opens_on_the_first_unfinished_level() {
        let levels = named_levels(&["A", "B", "C"]);
        let mut save = SaveData::default();
        assert_eq!(save.first_unfinished(&levels), 0);
        save.record_finish("A", 0);
        assert_eq!(save.first_unfinished(&levels), 1);
        save.record_finish("C", 0);
        assert_eq!(save.first_unfinished(&levels), 1, "B is still not done");
        save.record_finish("B", 0);
        assert_eq!(save.first_unfinished(&levels), 2, "all done: the last level");
    }

    #[test]
    fn records_follow_level_names_not_positions() {
        let mut save = SaveData::default();
        save.record_finish("Old level", 4);
        let reordered = named_levels(&["New level", "Old level"]);
        assert_eq!(save.first_unfinished(&reordered), 0);
        assert_eq!(save.record("Old level").unwrap().best_coins, 4);
    }

    #[test]
    fn save_and_load_round_trip() {
        let path = temp_dir("roundtrip").join("sub/save.json");
        let mut save = SaveData::default();
        save.record_finish("First steps", 7);
        save.muted = true;
        store(&path, &save).unwrap();
        assert_eq!(load(&path), save);
        assert!(!path.with_extension("json.tmp").exists(), "temp file is renamed away");
    }

    #[test]
    fn older_save_files_without_newer_fields_still_load() {
        let old = r#"{ "levels": { "Ruins": { "cleared": true, "best_coins": 9 } } }"#;
        let save: SaveData = serde_json::from_str(old).unwrap();
        assert_eq!(save.record("Ruins").unwrap().best_coins, 9);
        assert!(!save.muted);
    }

    #[test]
    fn missing_file_is_a_fresh_start() {
        let path = temp_dir("missing").join("save.json");
        assert_eq!(load(&path), SaveData::default());
    }

    #[test]
    fn damaged_file_is_set_aside() {
        let path = temp_dir("damaged").join("save.json");
        std::fs::write(&path, "{ not json").unwrap();
        assert_eq!(load(&path), SaveData::default());
        assert!(!path.exists());
        assert_eq!(std::fs::read_to_string(path.with_extension("json.bad")).unwrap(), "{ not json");
    }

    #[cfg(all(unix, not(target_os = "macos")))]
    #[test]
    fn save_path_follows_xdg_then_home() {
        let env = |xdg: Option<&'static str>| {
            move |name: &str| match name {
                "XDG_DATA_HOME" => xdg.map(str::to_owned),
                "HOME" => Some("/home/me".to_owned()),
                _ => None,
            }
        };
        assert_eq!(save_path_from(env(Some("/data"))), Some(PathBuf::from("/data/platformer/save.json")));
        assert_eq!(save_path_from(env(None)), Some(PathBuf::from("/home/me/.local/share/platformer/save.json")));
        assert_eq!(save_path_from(env(Some(""))), Some(PathBuf::from("/home/me/.local/share/platformer/save.json")));
        assert_eq!(save_path_from(|_| None), None, "no home folder: no save");
    }
}
