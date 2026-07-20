use std::path::Path;
use std::sync::Arc;

use lofty::config::ParseOptions;
use lofty::file::TaggedFileExt;
use lofty::prelude::*;
use tauri::{AppHandle, Emitter};
use walkdir::WalkDir;

use crate::db::Database;
use crate::models::{is_supported_audio, ScanProgress, Track};
use crate::utils;

/// Scan a directory for audio files and add them to the database.
/// Emits "scan-progress" events to the frontend.
pub async fn scan_directory(
    app: AppHandle,
    db: Arc<Database>,
    folder_path: String,
) -> Result<usize, String> {
    let path = Path::new(&folder_path);
    if !path.exists() || !path.is_dir() {
        return Err(format!("Directory does not exist: {}", folder_path));
    }

    // First pass: count files
    let audio_files: Vec<String> = WalkDir::new(path)
        .follow_links(true)
        .into_iter()
        .filter_map(|e| e.ok())
        .filter(|e| e.file_type().is_file())
        .filter(|e| {
            e.path()
                .extension()
                .and_then(|ext| ext.to_str())
                .map(|ext| is_supported_audio(ext))
                .unwrap_or(false)
        })
        .map(|e| e.path().to_string_lossy().to_string())
        .collect();

    let total = audio_files.len();
    let mut scanned = 0;
    let mut added = 0;

    for file_path in &audio_files {
        scanned += 1;

        // Emit progress
        let _ = app.emit(
            "scan-progress",
            ScanProgress {
                scanned,
                total,
                current_file: file_path.clone(),
                is_complete: false,
            },
        );

        // Check if file is unchanged (skip if already in DB and not modified)
        let metadata = match std::fs::metadata(file_path) {
            Ok(m) => m,
            Err(_) => continue,
        };

        let modified_time = metadata
            .modified()
            .map(|t| {
                chrono::DateTime::<chrono::Utc>::from(t).to_rfc3339()
            })
            .unwrap_or_default();

        if db.is_file_unchanged(file_path, &modified_time).unwrap_or(false) {
            continue;
        }

        // Read audio metadata
        match read_audio_metadata(file_path) {
            Ok(track) => {
                if db.upsert_track(&track).unwrap_or(false) {
                    added += 1;
                }
            }
            Err(e) => {
                log::warn!("Failed to read metadata for {}: {}", file_path, e);
                // Still add the track with minimal metadata
                if let Ok(minimal) = create_minimal_track(file_path, &metadata) {
                    if db.upsert_track(&minimal).unwrap_or(false) {
                        added += 1;
                    }
                }
            }
        }
    }

    // Update scan time
    let _ = db.update_folder_scan_time(&folder_path, &utils::now_iso());
    let _ = db.add_library_folder(&folder_path);

    // Emit completion
    let _ = app.emit(
        "scan-progress",
        ScanProgress {
            scanned: total,
            total,
            current_file: String::new(),
            is_complete: true,
        },
    );

    Ok(added)
}

/// Read audio metadata from a file using the lofty crate.
fn read_audio_metadata(file_path: &str) -> Result<Track, String> {
    let path = Path::new(file_path);

    let tagged_file = lofty::read_from_path(path)
        .map_err(|e| format!("Failed to read tags: {}", e))?;

    let properties = tagged_file.properties();
    let tag = tagged_file
        .primary_tag()
        .or_else(|| tagged_file.first_tag());

    let metadata = std::fs::metadata(path).map_err(|e| e.to_string())?;

    let format = path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("unknown")
        .to_lowercase();

    let title = tag.and_then(|t| t.title().map(|s| s.to_string()));
    let artist = tag.and_then(|t| t.artist().map(|s| s.to_string()));
    let album = tag.and_then(|t| t.album().map(|s| s.to_string()));
    let genre = tag.and_then(|t| t.genre().map(|s| s.to_string()));
    let track_number = tag.and_then(|t| t.track());
    let disc_number = tag.and_then(|t| t.disk());
    let year = tag.and_then(|t| t.year());

    let duration_ms = properties.duration().as_millis() as u64;
    let bitrate = properties.audio_bitrate();
    let sample_rate = properties.sample_rate();

    // Check for album art
    let has_album_art = tag
        .map(|t| t.pictures().len() > 0)
        .unwrap_or(false);

    // Generate fingerprint from title + artist + duration
    let fingerprint = if let (Some(ref t), Some(ref a)) = (&title, &artist) {
        Some(utils::generate_fingerprint(t, a, duration_ms))
    } else {
        // Fall back to filename-based fingerprint
        let stem = path
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("unknown");
        Some(utils::generate_fingerprint(
            stem,
            &artist.clone().unwrap_or_default(),
            duration_ms,
        ))
    };

    let modified_time = metadata
        .modified()
        .map(|t| chrono::DateTime::<chrono::Utc>::from(t).to_rfc3339())
        .unwrap_or_else(|_| utils::now_iso());

    Ok(Track {
        id: uuid::Uuid::new_v4().to_string(),
        file_path: file_path.to_string(),
        title,
        artist,
        album,
        album_artist: tag.and_then(|t| {
            t.get_string(&lofty::tag::ItemKey::AlbumArtist)
                .map(|s| s.to_string())
        }),
        genre,
        track_number,
        disc_number,
        year: year.map(|y| y as i32),
        duration_ms,
        bitrate,
        sample_rate,
        format,
        file_size: metadata.len(),
        has_album_art,
        fingerprint,
        date_added: utils::now_iso(),
        date_modified: modified_time,
    })
}

/// Create a minimal track entry when metadata reading fails.
fn create_minimal_track(
    file_path: &str,
    metadata: &std::fs::Metadata,
) -> Result<Track, String> {
    let path = Path::new(file_path);
    let format = path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("unknown")
        .to_lowercase();

    let title = path
        .file_stem()
        .and_then(|s| s.to_str())
        .map(|s| s.to_string());

    let modified_time = metadata
        .modified()
        .map(|t| chrono::DateTime::<chrono::Utc>::from(t).to_rfc3339())
        .unwrap_or_else(|_| utils::now_iso());

    Ok(Track {
        id: uuid::Uuid::new_v4().to_string(),
        file_path: file_path.to_string(),
        title,
        artist: None,
        album: None,
        album_artist: None,
        genre: None,
        track_number: None,
        disc_number: None,
        year: None,
        duration_ms: 0,
        bitrate: None,
        sample_rate: None,
        format,
        file_size: metadata.len(),
        has_album_art: false,
        fingerprint: None,
        date_added: utils::now_iso(),
        date_modified: modified_time,
    })
}

/// Extract album art from a track file and return as base64-encoded PNG.
pub fn get_album_art_base64(file_path: &str) -> Option<String> {
    let path = Path::new(file_path);
    let tagged_file = lofty::read_from_path(path).ok()?;

    let tag = tagged_file
        .primary_tag()
        .or_else(|| tagged_file.first_tag())?;

    let picture = tag.pictures().first()?;
    let data = picture.data();

    // If it's already JPEG or PNG, just base64 encode it
    let mime = match picture.mime_type() {
        Some(lofty::picture::MimeType::Jpeg) => "image/jpeg",
        Some(lofty::picture::MimeType::Png) => "image/png",
        Some(lofty::picture::MimeType::Bmp) => "image/bmp",
        _ => "image/jpeg", // default assume JPEG
    };

    let encoded = base64::Engine::encode(&base64::engine::general_purpose::STANDARD, data);
    Some(format!("data:{};base64,{}", mime, encoded))
}
