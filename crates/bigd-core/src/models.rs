use std::collections::BTreeMap;
use std::path::PathBuf;

/// Represents a single audio track in the library.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Track {
    pub id: i64,
    pub path: PathBuf,
    pub title: String,
    pub artist: String,
    pub album: String,
    pub album_artist: Option<String>,
    pub track_number: Option<u32>,
    pub disc_number: Option<u32>,
    pub duration_secs: u64,
    pub codec: Option<String>,
    pub bitrate: Option<u32>,
    pub file_size: u64,
    pub modified_unix: i64,
}

impl Track {
    /// Returns the preferred artist name for album grouping.
    pub fn display_album_artist(&self) -> &str {
        self.album_artist.as_deref().unwrap_or(&self.artist)
    }

    /// Returns the file name without directory components.
    pub fn file_name(&self) -> &str {
        self.path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("")
    }
}

/// Aggregated artist view derived from tracks.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Artist {
    pub name: String,
    pub album_count: usize,
    pub track_count: usize,
}

/// Aggregated album view derived from tracks.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Album {
    pub name: String,
    pub artist: String,
    pub track_count: usize,
    pub total_duration_secs: u64,
}

/// Full metadata and audio properties loaded on demand for viewing/editing.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TrackMetadata {
    pub path: PathBuf,
    pub title: String,
    pub artist: String,
    pub album: String,
    pub album_artist: Option<String>,
    pub track_number: Option<u32>,
    pub disc_number: Option<u32>,
    pub year: Option<u32>,
    pub genre: Option<String>,
    pub comment: Option<String>,
    pub duration_secs: u64,
    pub codec: Option<String>,
    pub bitrate: Option<u32>,
    pub sample_rate: Option<u32>,
    pub channels: Option<u8>,
    pub file_size: u64,
    pub raw_tags: Vec<(String, String)>,
}

/// Current player transport status.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum PlaybackStatus {
    #[default]
    Stopped,
    Playing,
    Paused,
}

/// Live playback state exposed to the UI.
#[derive(Debug, Clone, PartialEq)]
pub struct PlaybackState {
    pub status: PlaybackStatus,
    pub current_track: Option<Track>,
    pub position_secs: u64,
    pub duration_secs: u64,
    pub volume: f32,
    pub muted: bool,
}

impl Default for PlaybackState {
    fn default() -> Self {
        Self {
            status: PlaybackStatus::Stopped,
            current_track: None,
            position_secs: 0,
            duration_secs: 0,
            volume: 0.8,
            muted: false,
        }
    }
}

/// Formats seconds as `MM:SS` or `HH:MM:SS`.
pub fn format_duration(total_secs: u64) -> String {
    let hours = total_secs / 3600;
    let minutes = (total_secs % 3600) / 60;
    let seconds = total_secs % 60;
    if hours > 0 {
        format!("{hours}:{minutes:02}:{seconds:02}")
    } else {
        format!("{minutes:02}:{seconds:02}")
    }
}

/// Builds sorted artist summaries from a slice of tracks.
pub fn aggregate_artists(tracks: &[Track]) -> Vec<Artist> {
    let mut map: BTreeMap<String, (std::collections::BTreeSet<String>, usize)> = BTreeMap::new();
    for track in tracks {
        let entry = map
            .entry(track.display_album_artist().to_string())
            .or_insert_with(|| (std::collections::BTreeSet::new(), 0));
        entry.0.insert(track.album.clone());
        entry.1 += 1;
    }

    map.into_iter()
        .map(|(name, (albums, track_count))| Artist {
            name,
            album_count: albums.len(),
            track_count,
        })
        .collect()
}

/// Builds sorted album summaries from a slice of tracks.
pub fn aggregate_albums(tracks: &[Track]) -> Vec<Album> {
    let mut map: BTreeMap<(String, String), (usize, u64)> = BTreeMap::new();
    for track in tracks {
        let key = (track.album.clone(), track.display_album_artist().to_string());
        let entry = map.entry(key).or_insert((0, 0));
        entry.0 += 1;
        entry.1 += track.duration_secs;
    }

    map.into_iter()
        .map(|((name, artist), (track_count, total_duration_secs))| Album {
            name,
            artist,
            track_count,
            total_duration_secs,
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_track(id: i64, title: &str, artist: &str, album: &str, secs: u64) -> Track {
        Track {
            id,
            path: PathBuf::from(format!("/music/{title}.flac")),
            title: title.to_string(),
            artist: artist.to_string(),
            album: album.to_string(),
            album_artist: None,
            track_number: Some(id as u32),
            disc_number: Some(1),
            duration_secs: secs,
            codec: Some("FLAC".to_string()),
            bitrate: Some(900),
            file_size: 1024,
            modified_unix: 100,
        }
    }

    #[test]
    fn formats_durations_cleanly() {
        assert_eq!(format_duration(0), "00:00");
        assert_eq!(format_duration(65), "01:05");
        assert_eq!(format_duration(3661), "1:01:01");
    }

    #[test]
    fn aggregates_artists_and_albums() {
        let tracks = vec![
            sample_track(1, "Yellow", "Coldplay", "Parachutes", 269),
            sample_track(2, "Shiver", "Coldplay", "Parachutes", 300),
            sample_track(3, "Clocks", "Coldplay", "A Rush", 307),
        ];

        let artists = aggregate_artists(&tracks);
        assert_eq!(artists.len(), 1);
        assert_eq!(artists[0].album_count, 2);
        assert_eq!(artists[0].track_count, 3);

        let albums = aggregate_albums(&tracks);
        assert_eq!(albums.len(), 2);
        assert_eq!(albums[1].name, "Parachutes");
        assert_eq!(albums[1].total_duration_secs, 569);
    }

    #[test]
    fn groups_compilation_tracks_under_album_artist() {
        let mut t = sample_track(1, "Track 1", "Guest Artist", "Compilation", 180);
        t.album_artist = Some("Various Artists".to_string());
        let tracks = vec![t];

        let artists = aggregate_artists(&tracks);
        let albums = aggregate_albums(&tracks);
        assert_eq!(artists.len(), 1);
        assert_eq!(artists[0].name, "Various Artists");
        assert_eq!(albums.len(), 1);
        assert_eq!(albums[0].artist, "Various Artists");
    }
}
