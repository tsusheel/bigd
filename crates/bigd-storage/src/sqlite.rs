use std::path::{Path, PathBuf};

use bigd_core::{AppError, Result, Track};
use rusqlite::{params, Connection};

/// SQLite-backed persistence for library roots and tracks.
pub struct LibraryStore {
    conn: Connection,
}

impl LibraryStore {
    /// Opens or creates the SQLite database at `path` and ensures schema exists.
    pub fn open(path: &Path) -> Result<Self> {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let conn = Connection::open(path).map_err(|e| AppError::Storage(e.to_string()))?;
        let store = Self { conn };
        store.init_pragmas()?;
        store.init_schema()?;
        Ok(store)
    }

    /// Opens an in-memory SQLite database (useful for tests).
    pub fn open_in_memory() -> Result<Self> {
        let conn = Connection::open_in_memory().map_err(|e| AppError::Storage(e.to_string()))?;
        let store = Self { conn };
        store.init_schema()?;
        Ok(store)
    }

    fn init_pragmas(&self) -> Result<()> {
        self.conn
            .execute_batch(
                "PRAGMA journal_mode = WAL;
                 PRAGMA synchronous = NORMAL;
                 PRAGMA temp_store = MEMORY;",
            )
            .map_err(|e| AppError::Storage(e.to_string()))
    }

    fn init_schema(&self) -> Result<()> {
        self.conn
            .execute_batch(
                "CREATE TABLE IF NOT EXISTS library_roots (
                    path TEXT PRIMARY KEY NOT NULL
                );
                CREATE TABLE IF NOT EXISTS tracks (
                    id INTEGER PRIMARY KEY AUTOINCREMENT,
                    path TEXT UNIQUE NOT NULL,
                    title TEXT NOT NULL,
                    artist TEXT NOT NULL,
                    album TEXT NOT NULL,
                    album_artist TEXT,
                    track_number INTEGER,
                    disc_number INTEGER,
                    duration_secs INTEGER NOT NULL,
                    codec TEXT,
                    bitrate INTEGER,
                    file_size INTEGER NOT NULL,
                    modified_unix INTEGER NOT NULL
                );
                CREATE INDEX IF NOT EXISTS idx_tracks_artist ON tracks(artist);
                CREATE INDEX IF NOT EXISTS idx_tracks_album ON tracks(album);
                CREATE INDEX IF NOT EXISTS idx_tracks_title ON tracks(title);",
            )
            .map_err(|e| AppError::Storage(e.to_string()))
    }

    /// Saves the configured library root directories.
    pub fn save_roots(&mut self, roots: &[PathBuf]) -> Result<()> {
        let tx = self
            .conn
            .transaction()
            .map_err(|e| AppError::Storage(e.to_string()))?;
        tx.execute("DELETE FROM library_roots", [])
            .map_err(|e| AppError::Storage(e.to_string()))?;
        {
            let mut stmt = tx
                .prepare("INSERT OR IGNORE INTO library_roots (path) VALUES (?1)")
                .map_err(|e| AppError::Storage(e.to_string()))?;
            for root in roots {
                stmt.execute(params![root.to_string_lossy().as_ref()])
                    .map_err(|e| AppError::Storage(e.to_string()))?;
            }
        }
        tx.commit().map_err(|e| AppError::Storage(e.to_string()))
    }

    /// Loads saved library root directories.
    pub fn load_roots(&self) -> Result<Vec<PathBuf>> {
        let mut stmt = self
            .conn
            .prepare("SELECT path FROM library_roots ORDER BY path")
            .map_err(|e| AppError::Storage(e.to_string()))?;
        let rows = stmt
            .query_map([], |row| {
                let p: String = row.get(0)?;
                Ok(PathBuf::from(p))
            })
            .map_err(|e| AppError::Storage(e.to_string()))?;

        let mut roots = Vec::new();
        for row in rows {
            roots.push(row.map_err(|e| AppError::Storage(e.to_string()))?);
        }
        Ok(roots)
    }

    /// Replaces the stored track catalog inside a single transaction.
    pub fn replace_tracks(&mut self, tracks: &[Track]) -> Result<()> {
        let tx = self
            .conn
            .transaction()
            .map_err(|e| AppError::Storage(e.to_string()))?;
        tx.execute("DELETE FROM tracks", [])
            .map_err(|e| AppError::Storage(e.to_string()))?;
        {
            let mut stmt = tx
                .prepare(
                    "INSERT INTO tracks (
                        path, title, artist, album, album_artist,
                        track_number, disc_number, duration_secs,
                        codec, bitrate, file_size, modified_unix
                    ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)",
                )
                .map_err(|e| AppError::Storage(e.to_string()))?;

            for t in tracks {
                stmt.execute(params![
                    t.path.to_string_lossy().as_ref(),
                    t.title,
                    t.artist,
                    t.album,
                    t.album_artist,
                    t.track_number,
                    t.disc_number,
                    t.duration_secs as i64,
                    t.codec,
                    t.bitrate,
                    t.file_size as i64,
                    t.modified_unix,
                ])
                .map_err(|e| AppError::Storage(e.to_string()))?;
            }
        }
        tx.commit().map_err(|e| AppError::Storage(e.to_string()))
    }

    /// Updates a single track's metadata and file attributes by its unique path.
    pub fn update_track(&self, t: &Track) -> Result<()> {
        self.conn
            .execute(
                "UPDATE tracks
                 SET title = ?1, artist = ?2, album = ?3, album_artist = ?4,
                     track_number = ?5, disc_number = ?6, duration_secs = ?7,
                     codec = ?8, bitrate = ?9, file_size = ?10, modified_unix = ?11
                 WHERE path = ?12",
                params![
                    t.title,
                    t.artist,
                    t.album,
                    t.album_artist,
                    t.track_number,
                    t.disc_number,
                    t.duration_secs as i64,
                    t.codec,
                    t.bitrate,
                    t.file_size as i64,
                    t.modified_unix,
                    t.path.to_string_lossy().as_ref(),
                ],
            )
            .map_err(|e| AppError::Storage(e.to_string()))?;
        Ok(())
    }

    /// Loads all tracks ordered by artist, album, disc, track number, and title.
    pub fn load_tracks(&self) -> Result<Vec<Track>> {
        let mut stmt = self
            .conn
            .prepare(
                "SELECT id, path, title, artist, album, album_artist,
                        track_number, disc_number, duration_secs,
                        codec, bitrate, file_size, modified_unix
                 FROM tracks
                 ORDER BY artist, album, COALESCE(disc_number, 0), COALESCE(track_number, 0), title",
            )
            .map_err(|e| AppError::Storage(e.to_string()))?;

        let rows = stmt
            .query_map([], |row| {
                let path_str: String = row.get(1)?;
                let duration_i64: i64 = row.get(8)?;
                let file_size_i64: i64 = row.get(11)?;
                Ok(Track {
                    id: row.get(0)?,
                    path: PathBuf::from(path_str),
                    title: row.get(2)?,
                    artist: row.get(3)?,
                    album: row.get(4)?,
                    album_artist: row.get(5)?,
                    track_number: row.get(6)?,
                    disc_number: row.get(7)?,
                    duration_secs: duration_i64.max(0) as u64,
                    codec: row.get(9)?,
                    bitrate: row.get(10)?,
                    file_size: file_size_i64.max(0) as u64,
                    modified_unix: row.get(12)?,
                })
            })
            .map_err(|e| AppError::Storage(e.to_string()))?;

        let mut tracks = Vec::new();
        for row in rows {
            tracks.push(row.map_err(|e| AppError::Storage(e.to_string()))?);
        }
        Ok(tracks)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn saves_and_loads_roots_and_tracks() {
        let mut store = LibraryStore::open_in_memory().expect("open memory db");
        let roots = vec![PathBuf::from("/music/a"), PathBuf::from("/music/b")];
        store.save_roots(&roots).expect("save roots");
        assert_eq!(store.load_roots().expect("load roots"), roots);

        let tracks = vec![Track {
            id: 0,
            path: PathBuf::from("/music/a/yellow.flac"),
            title: "Yellow".to_string(),
            artist: "Coldplay".to_string(),
            album: "Parachutes".to_string(),
            album_artist: None,
            track_number: Some(5),
            disc_number: Some(1),
            duration_secs: 269,
            codec: Some("Flac".to_string()),
            bitrate: Some(900),
            file_size: 20_000_000,
            modified_unix: 1_700_000_000,
        }];
        store.replace_tracks(&tracks).expect("replace tracks");

        let loaded = store.load_tracks().expect("load tracks");
        assert_eq!(loaded.len(), 1);
        assert_eq!(loaded[0].title, "Yellow");
        assert_eq!(loaded[0].artist, "Coldplay");

        let mut updated = loaded[0].clone();
        updated.title = "Yellow (Remastered)".to_string();
        store.update_track(&updated).expect("update track");
        let reloaded = store.load_tracks().expect("reload tracks");
        assert_eq!(reloaded[0].title, "Yellow (Remastered)");
    }
}
