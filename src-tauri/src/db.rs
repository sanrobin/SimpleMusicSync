use rusqlite::{params, Connection, Result as SqlResult};
use std::path::PathBuf;
use std::sync::Mutex;

use crate::models::{DuplicateGroup, Playlist, SyncRecord, Track};

/// Database manager wrapping a SQLite connection.
pub struct Database {
    conn: Mutex<Connection>,
}

impl Database {
    /// Open (or create) the database at the given path and run migrations.
    pub fn new(db_path: PathBuf) -> SqlResult<Self> {
        let conn = Connection::open(&db_path)?;

        // Enable WAL mode for better concurrent read performance
        conn.pragma_update(None, "journal_mode", "WAL")?;
        conn.pragma_update(None, "foreign_keys", "ON")?;

        let db = Self {
            conn: Mutex::new(conn),
        };
        db.run_migrations()?;
        Ok(db)
    }

    /// Create all tables if they don't exist.
    fn run_migrations(&self) -> SqlResult<()> {
        let conn = self.conn.lock().unwrap();

        conn.execute_batch(
            "
            CREATE TABLE IF NOT EXISTS tracks (
                id            TEXT PRIMARY KEY,
                file_path     TEXT NOT NULL UNIQUE,
                title         TEXT,
                artist        TEXT,
                album         TEXT,
                album_artist  TEXT,
                genre         TEXT,
                track_number  INTEGER,
                disc_number   INTEGER,
                year          INTEGER,
                duration_ms   INTEGER NOT NULL,
                bitrate       INTEGER,
                sample_rate   INTEGER,
                format        TEXT NOT NULL,
                file_size     INTEGER NOT NULL,
                has_album_art INTEGER DEFAULT 0,
                fingerprint   TEXT,
                date_added    TEXT NOT NULL,
                date_modified TEXT NOT NULL
            );

            CREATE INDEX IF NOT EXISTS idx_tracks_fingerprint ON tracks(fingerprint);
            CREATE INDEX IF NOT EXISTS idx_tracks_artist ON tracks(artist);
            CREATE INDEX IF NOT EXISTS idx_tracks_album ON tracks(album);
            CREATE INDEX IF NOT EXISTS idx_tracks_genre ON tracks(genre);
            CREATE INDEX IF NOT EXISTS idx_tracks_format ON tracks(format);

            CREATE TABLE IF NOT EXISTS duplicate_groups (
                id              TEXT PRIMARY KEY,
                canonical_title TEXT,
                canonical_artist TEXT
            );

            CREATE TABLE IF NOT EXISTS duplicate_members (
                group_id TEXT REFERENCES duplicate_groups(id) ON DELETE CASCADE,
                track_id TEXT REFERENCES tracks(id) ON DELETE CASCADE,
                PRIMARY KEY (group_id, track_id)
            );

            CREATE TABLE IF NOT EXISTS format_preferences (
                group_id           TEXT PRIMARY KEY REFERENCES duplicate_groups(id) ON DELETE CASCADE,
                preferred_track_id TEXT REFERENCES tracks(id) ON DELETE SET NULL
            );

            CREATE TABLE IF NOT EXISTS settings (
                key   TEXT PRIMARY KEY,
                value TEXT
            );

            CREATE TABLE IF NOT EXISTS playlists (
                id         TEXT PRIMARY KEY,
                name       TEXT NOT NULL,
                created_at TEXT NOT NULL,
                updated_at TEXT NOT NULL
            );

            CREATE TABLE IF NOT EXISTS playlist_tracks (
                playlist_id TEXT REFERENCES playlists(id) ON DELETE CASCADE,
                track_id    TEXT REFERENCES tracks(id) ON DELETE CASCADE,
                position    INTEGER NOT NULL,
                PRIMARY KEY (playlist_id, track_id)
            );

            CREATE TABLE IF NOT EXISTS library_folders (
                path      TEXT PRIMARY KEY,
                last_scan TEXT
            );

            CREATE TABLE IF NOT EXISTS sync_history (
                id          TEXT PRIMARY KEY,
                device_name TEXT NOT NULL,
                device_id   TEXT,
                device_path TEXT,
                synced_at   TEXT NOT NULL,
                track_count INTEGER,
                total_bytes INTEGER,
                status      TEXT
            );
        ",
        )?;

        Ok(())
    }

    // ── Track CRUD ──────────────────────────────────────────────────

    /// Insert or update a track. Returns true if inserted (new), false if updated.
    pub fn upsert_track(&self, track: &Track) -> SqlResult<bool> {
        let conn = self.conn.lock().unwrap();

        let existing: Option<String> = conn
            .query_row(
                "SELECT id FROM tracks WHERE file_path = ?1",
                params![track.file_path],
                |row| row.get(0),
            )
            .ok();

        if let Some(_existing_id) = existing {
            conn.execute(
                "UPDATE tracks SET title=?1, artist=?2, album=?3, album_artist=?4,
                 genre=?5, track_number=?6, disc_number=?7, year=?8, duration_ms=?9,
                 bitrate=?10, sample_rate=?11, format=?12, file_size=?13,
                 has_album_art=?14, fingerprint=?15, date_modified=?16
                 WHERE file_path=?17",
                params![
                    track.title,
                    track.artist,
                    track.album,
                    track.album_artist,
                    track.genre,
                    track.track_number,
                    track.disc_number,
                    track.year,
                    track.duration_ms,
                    track.bitrate,
                    track.sample_rate,
                    track.format,
                    track.file_size,
                    track.has_album_art,
                    track.fingerprint,
                    track.date_modified,
                    track.file_path,
                ],
            )?;
            Ok(false)
        } else {
            conn.execute(
                "INSERT INTO tracks (id, file_path, title, artist, album, album_artist,
                 genre, track_number, disc_number, year, duration_ms, bitrate, sample_rate,
                 format, file_size, has_album_art, fingerprint, date_added, date_modified)
                 VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12,?13,?14,?15,?16,?17,?18,?19)",
                params![
                    track.id,
                    track.file_path,
                    track.title,
                    track.artist,
                    track.album,
                    track.album_artist,
                    track.genre,
                    track.track_number,
                    track.disc_number,
                    track.year,
                    track.duration_ms,
                    track.bitrate,
                    track.sample_rate,
                    track.format,
                    track.file_size,
                    track.has_album_art,
                    track.fingerprint,
                    track.date_added,
                    track.date_modified,
                ],
            )?;
            Ok(true)
        }
    }

    /// Get all tracks in the library.
    pub fn get_all_tracks(&self) -> SqlResult<Vec<Track>> {
        let conn = self.conn.lock().unwrap();
        let mut stmt = conn.prepare(
            "SELECT id, file_path, title, artist, album, album_artist, genre,
             track_number, disc_number, year, duration_ms, bitrate, sample_rate,
             format, file_size, has_album_art, fingerprint, date_added, date_modified
             FROM tracks ORDER BY COALESCE(title, file_path)"
        )?;

        let tracks = stmt
            .query_map([], |row| {
                Ok(Track {
                    id: row.get(0)?,
                    file_path: row.get(1)?,
                    title: row.get(2)?,
                    artist: row.get(3)?,
                    album: row.get(4)?,
                    album_artist: row.get(5)?,
                    genre: row.get(6)?,
                    track_number: row.get(7)?,
                    disc_number: row.get(8)?,
                    year: row.get(9)?,
                    duration_ms: row.get(10)?,
                    bitrate: row.get(11)?,
                    sample_rate: row.get(12)?,
                    format: row.get(13)?,
                    file_size: row.get(14)?,
                    has_album_art: row.get::<_, i32>(15)? != 0,
                    fingerprint: row.get(16)?,
                    date_added: row.get(17)?,
                    date_modified: row.get(18)?,
                })
            })?
            .collect::<SqlResult<Vec<Track>>>()?;

        Ok(tracks)
    }

    /// Search tracks by a query string (matches title, artist, album).
    pub fn search_tracks(&self, query: &str) -> SqlResult<Vec<Track>> {
        let conn = self.conn.lock().unwrap();
        let pattern = format!("%{}%", query);
        let mut stmt = conn.prepare(
            "SELECT id, file_path, title, artist, album, album_artist, genre,
             track_number, disc_number, year, duration_ms, bitrate, sample_rate,
             format, file_size, has_album_art, fingerprint, date_added, date_modified
             FROM tracks
             WHERE title LIKE ?1 OR artist LIKE ?1 OR album LIKE ?1
             ORDER BY COALESCE(title, file_path)"
        )?;

        let tracks = stmt
            .query_map(params![pattern], |row| {
                Ok(Track {
                    id: row.get(0)?,
                    file_path: row.get(1)?,
                    title: row.get(2)?,
                    artist: row.get(3)?,
                    album: row.get(4)?,
                    album_artist: row.get(5)?,
                    genre: row.get(6)?,
                    track_number: row.get(7)?,
                    disc_number: row.get(8)?,
                    year: row.get(9)?,
                    duration_ms: row.get(10)?,
                    bitrate: row.get(11)?,
                    sample_rate: row.get(12)?,
                    format: row.get(13)?,
                    file_size: row.get(14)?,
                    has_album_art: row.get::<_, i32>(15)? != 0,
                    fingerprint: row.get(16)?,
                    date_added: row.get(17)?,
                    date_modified: row.get(18)?,
                })
            })?
            .collect::<SqlResult<Vec<Track>>>()?;

        Ok(tracks)
    }

    /// Get a single track by its ID.
    pub fn get_track(&self, id: &str) -> SqlResult<Option<Track>> {
        let conn = self.conn.lock().unwrap();
        let result = conn.query_row(
            "SELECT id, file_path, title, artist, album, album_artist, genre,
             track_number, disc_number, year, duration_ms, bitrate, sample_rate,
             format, file_size, has_album_art, fingerprint, date_added, date_modified
             FROM tracks WHERE id = ?1",
            params![id],
            |row| {
                Ok(Track {
                    id: row.get(0)?,
                    file_path: row.get(1)?,
                    title: row.get(2)?,
                    artist: row.get(3)?,
                    album: row.get(4)?,
                    album_artist: row.get(5)?,
                    genre: row.get(6)?,
                    track_number: row.get(7)?,
                    disc_number: row.get(8)?,
                    year: row.get(9)?,
                    duration_ms: row.get(10)?,
                    bitrate: row.get(11)?,
                    sample_rate: row.get(12)?,
                    format: row.get(13)?,
                    file_size: row.get(14)?,
                    has_album_art: row.get::<_, i32>(15)? != 0,
                    fingerprint: row.get(16)?,
                    date_added: row.get(17)?,
                    date_modified: row.get(18)?,
                })
            },
        );

        match result {
            Ok(track) => Ok(Some(track)),
            Err(rusqlite::Error::QueryReturnedNoRows) => Ok(None),
            Err(e) => Err(e),
        }
    }

    /// Check if a file path already exists in the database and if it's unchanged.
    pub fn is_file_unchanged(&self, file_path: &str, date_modified: &str) -> SqlResult<bool> {
        let conn = self.conn.lock().unwrap();
        let result: Option<String> = conn
            .query_row(
                "SELECT date_modified FROM tracks WHERE file_path = ?1",
                params![file_path],
                |row| row.get(0),
            )
            .ok();

        Ok(result.as_deref() == Some(date_modified))
    }

    /// Remove tracks whose file paths no longer exist from the database.
    pub fn remove_missing_tracks(&self, valid_paths: &[String]) -> SqlResult<usize> {
        let conn = self.conn.lock().unwrap();

        if valid_paths.is_empty() {
            return Ok(0);
        }

        // Get all current paths
        let mut stmt = conn.prepare("SELECT file_path FROM tracks")?;
        let all_paths: Vec<String> = stmt
            .query_map([], |row| row.get(0))?
            .filter_map(|r| r.ok())
            .collect();

        let mut removed = 0;
        for path in &all_paths {
            if !valid_paths.contains(path) {
                conn.execute("DELETE FROM tracks WHERE file_path = ?1", params![path])?;
                removed += 1;
            }
        }

        Ok(removed)
    }

    // ── Duplicate Groups ────────────────────────────────────────────

    /// Save a duplicate group and its members.
    pub fn save_duplicate_group(&self, group: &DuplicateGroup) -> SqlResult<()> {
        let conn = self.conn.lock().unwrap();

        conn.execute(
            "INSERT OR REPLACE INTO duplicate_groups (id, canonical_title, canonical_artist)
             VALUES (?1, ?2, ?3)",
            params![group.id, group.canonical_title, group.canonical_artist],
        )?;

        // Clear existing members
        conn.execute(
            "DELETE FROM duplicate_members WHERE group_id = ?1",
            params![group.id],
        )?;

        // Insert members
        for track in &group.tracks {
            conn.execute(
                "INSERT INTO duplicate_members (group_id, track_id) VALUES (?1, ?2)",
                params![group.id, track.id],
            )?;
        }

        // Set preferred if specified
        if let Some(ref preferred_id) = group.preferred_track_id {
            conn.execute(
                "INSERT OR REPLACE INTO format_preferences (group_id, preferred_track_id)
                 VALUES (?1, ?2)",
                params![group.id, preferred_id],
            )?;
        }

        Ok(())
    }

    /// Get all duplicate groups with their member tracks.
    pub fn get_duplicate_groups(&self) -> SqlResult<Vec<DuplicateGroup>> {
        let conn = self.conn.lock().unwrap();

        let mut group_stmt = conn.prepare(
            "SELECT id, canonical_title, canonical_artist FROM duplicate_groups",
        )?;

        let groups: Vec<(String, Option<String>, Option<String>)> = group_stmt
            .query_map([], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)))?
            .filter_map(|r| r.ok())
            .collect();

        let mut result = Vec::new();
        for (group_id, title, artist) in groups {
            // Get member tracks
            let mut member_stmt = conn.prepare(
                "SELECT t.id, t.file_path, t.title, t.artist, t.album, t.album_artist,
                 t.genre, t.track_number, t.disc_number, t.year, t.duration_ms,
                 t.bitrate, t.sample_rate, t.format, t.file_size, t.has_album_art,
                 t.fingerprint, t.date_added, t.date_modified
                 FROM tracks t
                 INNER JOIN duplicate_members dm ON t.id = dm.track_id
                 WHERE dm.group_id = ?1",
            )?;

            let tracks: Vec<Track> = member_stmt
                .query_map(params![group_id], |row| {
                    Ok(Track {
                        id: row.get(0)?,
                        file_path: row.get(1)?,
                        title: row.get(2)?,
                        artist: row.get(3)?,
                        album: row.get(4)?,
                        album_artist: row.get(5)?,
                        genre: row.get(6)?,
                        track_number: row.get(7)?,
                        disc_number: row.get(8)?,
                        year: row.get(9)?,
                        duration_ms: row.get(10)?,
                        bitrate: row.get(11)?,
                        sample_rate: row.get(12)?,
                        format: row.get(13)?,
                        file_size: row.get(14)?,
                        has_album_art: row.get::<_, i32>(15)? != 0,
                        fingerprint: row.get(16)?,
                        date_added: row.get(17)?,
                        date_modified: row.get(18)?,
                    })
                })?
                .filter_map(|r| r.ok())
                .collect();

            // Get preferred track
            let preferred: Option<String> = conn
                .query_row(
                    "SELECT preferred_track_id FROM format_preferences WHERE group_id = ?1",
                    params![group_id],
                    |row| row.get(0),
                )
                .ok();

            if tracks.len() >= 2 {
                result.push(DuplicateGroup {
                    id: group_id,
                    canonical_title: title,
                    canonical_artist: artist,
                    tracks,
                    preferred_track_id: preferred,
                });
            }
        }

        Ok(result)
    }

    /// Set the user's preferred format for a duplicate group.
    pub fn set_format_preference(&self, group_id: &str, track_id: &str) -> SqlResult<()> {
        let conn = self.conn.lock().unwrap();
        conn.execute(
            "INSERT OR REPLACE INTO format_preferences (group_id, preferred_track_id)
             VALUES (?1, ?2)",
            params![group_id, track_id],
        )?;
        Ok(())
    }

    /// Clear all duplicate groups (called before re-detection).
    pub fn clear_duplicate_groups(&self) -> SqlResult<()> {
        let conn = self.conn.lock().unwrap();
        conn.execute_batch(
            "DELETE FROM duplicate_members;
             DELETE FROM duplicate_groups;
             DELETE FROM format_preferences;"
        )?;
        Ok(())
    }

    // ── Playlists ───────────────────────────────────────────────────

    /// Create a new playlist.
    pub fn create_playlist(&self, playlist: &Playlist) -> SqlResult<()> {
        let conn = self.conn.lock().unwrap();
        conn.execute(
            "INSERT INTO playlists (id, name, created_at, updated_at)
             VALUES (?1, ?2, ?3, ?4)",
            params![
                playlist.id,
                playlist.name,
                playlist.created_at,
                playlist.updated_at
            ],
        )?;

        for (idx, track_id) in playlist.track_ids.iter().enumerate() {
            conn.execute(
                "INSERT INTO playlist_tracks (playlist_id, track_id, position)
                 VALUES (?1, ?2, ?3)",
                params![playlist.id, track_id, idx as i32],
            )?;
        }

        Ok(())
    }

    /// Get all playlists (without track details).
    pub fn get_all_playlists(&self) -> SqlResult<Vec<Playlist>> {
        let conn = self.conn.lock().unwrap();
        let mut stmt = conn.prepare(
            "SELECT id, name, created_at, updated_at FROM playlists ORDER BY name",
        )?;

        let playlists = stmt
            .query_map([], |row| {
                let id: String = row.get(0)?;
                Ok((id, row.get(1)?, row.get(2)?, row.get(3)?))
            })?
            .filter_map(|r| r.ok())
            .map(|(id, name, created_at, updated_at): (String, String, String, String)| {
                // Get track IDs for this playlist
                let track_ids = self.get_playlist_track_ids_inner(&conn, &id);
                Playlist {
                    id,
                    name,
                    track_ids: track_ids.unwrap_or_default(),
                    created_at,
                    updated_at,
                }
            })
            .collect();

        Ok(playlists)
    }

    fn get_playlist_track_ids_inner(
        &self,
        conn: &Connection,
        playlist_id: &str,
    ) -> SqlResult<Vec<String>> {
        let mut stmt = conn.prepare(
            "SELECT track_id FROM playlist_tracks WHERE playlist_id = ?1 ORDER BY position",
        )?;
        let ids = stmt
            .query_map(params![playlist_id], |row| row.get(0))?
            .filter_map(|r| r.ok())
            .collect();
        Ok(ids)
    }

    /// Update a playlist's name and track list.
    pub fn update_playlist(&self, playlist: &Playlist) -> SqlResult<()> {
        let conn = self.conn.lock().unwrap();
        conn.execute(
            "UPDATE playlists SET name = ?1, updated_at = ?2 WHERE id = ?3",
            params![playlist.name, playlist.updated_at, playlist.id],
        )?;

        // Rebuild track list
        conn.execute(
            "DELETE FROM playlist_tracks WHERE playlist_id = ?1",
            params![playlist.id],
        )?;

        for (idx, track_id) in playlist.track_ids.iter().enumerate() {
            conn.execute(
                "INSERT INTO playlist_tracks (playlist_id, track_id, position)
                 VALUES (?1, ?2, ?3)",
                params![playlist.id, track_id, idx as i32],
            )?;
        }

        Ok(())
    }

    /// Delete a playlist.
    pub fn delete_playlist(&self, id: &str) -> SqlResult<()> {
        let conn = self.conn.lock().unwrap();
        conn.execute("DELETE FROM playlists WHERE id = ?1", params![id])?;
        Ok(())
    }

    // ── Settings ────────────────────────────────────────────────────

    /// Get a setting value by key.
    pub fn get_setting(&self, key: &str) -> SqlResult<Option<String>> {
        let conn = self.conn.lock().unwrap();
        let result = conn.query_row(
            "SELECT value FROM settings WHERE key = ?1",
            params![key],
            |row| row.get(0),
        );
        match result {
            Ok(val) => Ok(Some(val)),
            Err(rusqlite::Error::QueryReturnedNoRows) => Ok(None),
            Err(e) => Err(e),
        }
    }

    /// Set a setting value.
    pub fn set_setting(&self, key: &str, value: &str) -> SqlResult<()> {
        let conn = self.conn.lock().unwrap();
        conn.execute(
            "INSERT OR REPLACE INTO settings (key, value) VALUES (?1, ?2)",
            params![key, value],
        )?;
        Ok(())
    }

    // ── Library Folders ─────────────────────────────────────────────

    /// Add a library folder.
    pub fn add_library_folder(&self, path: &str) -> SqlResult<()> {
        let conn = self.conn.lock().unwrap();
        conn.execute(
            "INSERT OR IGNORE INTO library_folders (path) VALUES (?1)",
            params![path],
        )?;
        Ok(())
    }

    /// Get all library folder paths.
    pub fn get_library_folders(&self) -> SqlResult<Vec<String>> {
        let conn = self.conn.lock().unwrap();
        let mut stmt = conn.prepare("SELECT path FROM library_folders")?;
        let folders = stmt
            .query_map([], |row| row.get(0))?
            .filter_map(|r| r.ok())
            .collect();
        Ok(folders)
    }

    /// Remove a library folder.
    pub fn remove_library_folder(&self, path: &str) -> SqlResult<()> {
        let conn = self.conn.lock().unwrap();
        conn.execute(
            "DELETE FROM library_folders WHERE path = ?1",
            params![path],
        )?;
        Ok(())
    }

    /// Update last scan time for a folder.
    pub fn update_folder_scan_time(&self, path: &str, time: &str) -> SqlResult<()> {
        let conn = self.conn.lock().unwrap();
        conn.execute(
            "UPDATE library_folders SET last_scan = ?1 WHERE path = ?2",
            params![time, path],
        )?;
        Ok(())
    }

    // ── Sync History ────────────────────────────────────────────────

    /// Record a sync operation.
    pub fn add_sync_record(&self, record: &SyncRecord) -> SqlResult<()> {
        let conn = self.conn.lock().unwrap();
        conn.execute(
            "INSERT INTO sync_history (id, device_name, device_id, device_path,
             synced_at, track_count, total_bytes, status)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
            params![
                record.id,
                record.device_name,
                record.device_id,
                record.device_path,
                record.synced_at,
                record.track_count,
                record.total_bytes,
                record.status,
            ],
        )?;
        Ok(())
    }

    /// Get sync history records, most recent first.
    pub fn get_sync_history(&self) -> SqlResult<Vec<SyncRecord>> {
        let conn = self.conn.lock().unwrap();
        let mut stmt = conn.prepare(
            "SELECT id, device_name, device_id, device_path, synced_at,
             track_count, total_bytes, status
             FROM sync_history ORDER BY synced_at DESC LIMIT 50",
        )?;

        let records = stmt
            .query_map([], |row| {
                Ok(SyncRecord {
                    id: row.get(0)?,
                    device_name: row.get(1)?,
                    device_id: row.get(2)?,
                    device_path: row.get(3)?,
                    synced_at: row.get(4)?,
                    track_count: row.get(5)?,
                    total_bytes: row.get(6)?,
                    status: row.get(7)?,
                })
            })?
            .filter_map(|r| r.ok())
            .collect();

        Ok(records)
    }
}
