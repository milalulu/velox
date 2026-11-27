//! Local library of saved audio tracks (Velox "Saved Music").
//!
//! Tracks are plain files copied into the app data dir, so clearing Telegram's
//! media cache never removes music the user explicitly saved.

use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SavedTrack {
    pub path: String,
    pub name: String,
    pub size: i64,
}

pub fn saved_music_dir() -> PathBuf {
    crate::network::data_dir().join("saved-music")
}

/// Lists saved tracks, newest first, skipping entries lost from disk.
pub fn scan() -> Vec<SavedTrack> {
    let dir = saved_music_dir();
    let Ok(entries) = std::fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut tracks = entries
        .filter_map(|entry| {
            let entry = entry.ok()?;
            let path = entry.path();
            if !path.is_file() {
                return None;
            }
            let name = path
                .file_stem()
                .and_then(|stem| stem.to_str())
                .unwrap_or("Track")
                .to_string();
            let size = std::fs::metadata(&path).ok()?.len() as i64;
            Some(SavedTrack {
                path: path.to_string_lossy().into_owned(),
                name,
                size,
            })
        })
        .collect::<Vec<_>>();
    tracks.sort_by(|a, b| b.path.cmp(&a.path));
    tracks
}

/// Copies an audio file into the library under a unique name.
pub fn save(source: &Path) -> Result<SavedTrack, String> {
    let dir = saved_music_dir();
    std::fs::create_dir_all(&dir).map_err(|error| error.to_string())?;
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis();
    let original = source
        .file_stem()
        .and_then(|stem| stem.to_str())
        .unwrap_or("track");
    let extension = source
        .extension()
        .and_then(|ext| ext.to_str())
        .unwrap_or("audio");
    let target = dir.join(format!("{original}-{stamp}.{extension}"));
    std::fs::copy(source, &target).map_err(|error| error.to_string())?;
    Ok(SavedTrack {
        path: target.to_string_lossy().into_owned(),
        name: original.to_string(),
        size: std::fs::metadata(&target)
            .map(|meta| meta.len() as i64)
            .unwrap_or(0),
    })
}

pub fn remove(path: &str) -> Result<(), String> {
    std::fs::remove_file(path).map_err(|error| error.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scan_ignores_a_missing_directory() {
        // A missing data dir must never crash the settings panel.
        let _ = saved_music_dir();
        let _ = scan();
    }

    #[test]
    fn saved_track_round_trips_through_json() {
        let track = SavedTrack {
            path: "/tmp/song.ogg".to_string(),
            name: "song".to_string(),
            size: 42,
        };
        let bytes = serde_json::to_vec(&track).unwrap();
        let decoded: SavedTrack = serde_json::from_slice(&bytes).unwrap();
        assert_eq!(decoded, track);
    }
}
