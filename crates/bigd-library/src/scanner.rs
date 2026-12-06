use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

use bigd_core::Track;
use jwalk::WalkDir;
use lofty::config::ParseOptions;
use lofty::file::{AudioFile, TaggedFileExt};
use lofty::probe::Probe;
use lofty::tag::{Accessor, ItemKey};
use rayon::prelude::*;

const SUPPORTED_EXTENSIONS: &[&str] = &["mp3", "flac", "ogg", "opus", "m4a", "aac", "wav"];

/// Output of scanning one or more directories.
#[derive(Debug, Default)]
pub struct ScanResult {
    pub tracks: Vec<Track>,
    pub warnings: Vec<String>,
}

/// Returns true if the path has a supported audio extension.
pub fn is_supported_audio(path: &Path) -> bool {
    path.extension()
        .and_then(|ext| ext.to_str())
        .map(|ext| {
            let lower = ext.to_ascii_lowercase();
            SUPPORTED_EXTENSIONS.contains(&lower.as_str())
        })
        .unwrap_or(false)
}

/// Recursively scans directories in parallel and extracts audio metadata.
pub fn scan_directories(roots: &[PathBuf]) -> ScanResult {
    let mut files = Vec::new();
    let mut warnings = Vec::new();

    for root in roots {
        if root.is_file() {
            if is_supported_audio(root) {
                files.push(root.clone());
            }
            continue;
        }
        if !root.exists() {
            warnings.push(format!("Path does not exist: {}", root.display()));
            continue;
        }
        for entry in WalkDir::new(root).skip_hidden(true) {
            match entry {
                Ok(dir_entry) if dir_entry.file_type().is_file() => {
                    let path = dir_entry.path();
                    if is_supported_audio(&path) {
                        files.push(path);
                    }
                }
                Ok(_) => {}
                Err(err) => warnings.push(format!("Walk error: {err}")),
            }
        }
    }

    let results: Vec<Result<Track, String>> = files
        .into_par_iter()
        .map(|path| read_track_metadata(&path))
        .collect();

    let mut tracks = Vec::with_capacity(results.len());
    for res in results {
        match res {
            Ok(track) => tracks.push(track),
            Err(warn) => warnings.push(warn),
        }
    }

    tracks.sort_by(|a, b| {
        a.artist
            .cmp(&b.artist)
            .then_with(|| a.album.cmp(&b.album))
            .then_with(|| a.disc_number.cmp(&b.disc_number))
            .then_with(|| a.track_number.cmp(&b.track_number))
            .then_with(|| a.title.cmp(&b.title))
    });

    ScanResult { tracks, warnings }
}

pub(crate) fn read_track_metadata(path: &Path) -> Result<Track, String> {
    let meta = std::fs::metadata(path)
        .map_err(|err| format!("Cannot read file metadata {}: {err}", path.display()))?;
    let file_size = meta.len();
    let modified_unix = meta
        .modified()
        .ok()
        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0);

    let fallback_title = path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("Unknown Track")
        .to_string();

    let probe = Probe::open(path)
        .map_err(|err| format!("Cannot open {}: {err}", path.display()))?
        .options(ParseOptions::new().read_cover_art(false));

    let tagged_file = probe
        .read()
        .map_err(|err| format!("Cannot decode tags {}: {err}", path.display()))?;

    let properties = tagged_file.properties();
    let duration_secs = properties.duration().as_secs();
    let bitrate = properties.audio_bitrate();
    let codec = Some(format!("{:?}", tagged_file.file_type()));

    let tag = tagged_file
        .primary_tag()
        .or_else(|| tagged_file.first_tag());

    let title = tag
        .and_then(|t| t.title())
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or(fallback_title);

    let artist = tag
        .and_then(|t| t.artist())
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "Unknown Artist".to_string());

    let album = tag
        .and_then(|t| t.album())
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "Unknown Album".to_string());

    let album_artist = tag
        .and_then(|t| t.get_string(&ItemKey::AlbumArtist))
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty());

    let track_number = tag.and_then(|t| t.track());
    let disc_number = tag.and_then(|t| t.disk());

    Ok(Track {
        id: 0,
        path: path.to_path_buf(),
        title,
        artist,
        album,
        album_artist,
        track_number,
        disc_number,
        duration_secs,
        codec,
        bitrate,
        file_size,
        modified_unix,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn recognizes_supported_extensions() {
        assert!(is_supported_audio(Path::new("/a/b/song.mp3")));
        assert!(is_supported_audio(Path::new("/a/b/song.FLAC")));
        assert!(!is_supported_audio(Path::new("/a/b/cover.jpg")));
    }

    #[test]
    fn handles_missing_directory_gracefully() {
        let res = scan_directories(&[PathBuf::from("/nonexistent/bigd/dir")]);
        assert!(res.tracks.is_empty());
        assert_eq!(res.warnings.len(), 1);
    }
}
