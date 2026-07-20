use std::path::{Path, PathBuf};
use std::sync::Arc;

use tauri::{AppHandle, Emitter};

use crate::db::Database;
use crate::duplicates;
use crate::models::{Device, DeviceType, SyncProgress, SyncRecord, Track};
use crate::utils;

/// Synchronize selected tracks to a device, applying duplicate resolution.
pub async fn sync_to_device(
    app: AppHandle,
    db: Arc<Database>,
    device: Device,
    track_ids: Vec<String>,
    dest_folder: String,
) -> Result<SyncRecord, String> {
    // Resolve tracks from IDs
    let mut tracks: Vec<Track> = Vec::new();
    for id in &track_ids {
        if let Ok(Some(track)) = db.get_track(id) {
            tracks.push(track);
        }
    }

    if tracks.is_empty() {
        return Err("No valid tracks selected for sync".to_string());
    }

    // Apply duplicate resolution — ensure only ONE version per song
    let resolved_tracks = resolve_duplicates_for_sync(&db, &tracks)?;

    // Calculate total size
    let total_bytes: u64 = resolved_tracks.iter().map(|t| t.file_size).sum();
    let total_files = resolved_tracks.len();

    // Check available space
    if device.free_space > 0 && total_bytes > device.free_space {
        return Err(format!(
            "Insufficient space on device. Need {} but only {} available.",
            utils::format_bytes(total_bytes),
            utils::format_bytes(device.free_space)
        ));
    }

    // Determine destination path
    let dest_base = match &device.mount_path {
        Some(path) => PathBuf::from(path).join(&dest_folder),
        None => return Err("Device has no mount path available".to_string()),
    };

    // Create destination directory
    std::fs::create_dir_all(&dest_base)
        .map_err(|e| format!("Failed to create destination directory: {}", e))?;

    let mut bytes_done: u64 = 0;
    let mut files_done: usize = 0;
    let mut errors: Vec<String> = Vec::new();

    let sync_id = uuid::Uuid::new_v4().to_string();

    for track in &resolved_tracks {
        let source = Path::new(&track.file_path);
        let filename = source
            .file_name()
            .ok_or_else(|| "Invalid source filename".to_string())?;
        let dest = dest_base.join(filename);

        // Emit progress
        let _ = app.emit(
            "sync-progress",
            SyncProgress {
                current_file: filename.to_string_lossy().to_string(),
                files_done,
                files_total: total_files,
                bytes_done,
                bytes_total: total_bytes,
                is_complete: false,
                error: None,
            },
        );

        // Copy the file
        let copy_result = if device.device_type == DeviceType::Mtp
            && device.mount_path.is_some()
        {
            // For MTP devices with mount paths (Linux gvfs), use standard copy
            // The gvfs layer handles MTP protocol transparently
            copy_file_with_check(source, &dest)
        } else {
            copy_file_with_check(source, &dest)
        };

        match copy_result {
            Ok(()) => {
                bytes_done += track.file_size;
                files_done += 1;
            }
            Err(e) => {
                let error_msg = format!("Failed to copy {}: {}", filename.to_string_lossy(), e);
                log::error!("{}", error_msg);
                errors.push(error_msg.clone());

                // Check if the error is a disconnection
                if is_device_disconnected(&e) {
                    let _ = app.emit(
                        "sync-progress",
                        SyncProgress {
                            current_file: String::new(),
                            files_done,
                            files_total: total_files,
                            bytes_done,
                            bytes_total: total_bytes,
                            is_complete: true,
                            error: Some("Device disconnected during transfer".to_string()),
                        },
                    );

                    let record = SyncRecord {
                        id: sync_id,
                        device_name: device.name.clone(),
                        device_id: Some(device.id.clone()),
                        device_path: device.mount_path.clone(),
                        synced_at: utils::now_iso(),
                        track_count: files_done as u32,
                        total_bytes: bytes_done,
                        status: "partial".to_string(),
                    };
                    let _ = db.add_sync_record(&record);
                    return Err("Device disconnected during transfer".to_string());
                }
            }
        }
    }

    // Emit completion
    let status = if errors.is_empty() {
        "completed"
    } else {
        "partial"
    };

    let _ = app.emit(
        "sync-progress",
        SyncProgress {
            current_file: String::new(),
            files_done,
            files_total: total_files,
            bytes_done,
            bytes_total: total_bytes,
            is_complete: true,
            error: if errors.is_empty() {
                None
            } else {
                Some(format!("{} files failed to transfer", errors.len()))
            },
        },
    );

    // Send notification
    let _ = app.emit(
        "sync-notification",
        serde_json::json!({
            "title": "Sync Complete",
            "body": format!("Synced {} of {} tracks to {}", files_done, total_files, device.name),
            "status": status,
        }),
    );

    let record = SyncRecord {
        id: sync_id,
        device_name: device.name.clone(),
        device_id: Some(device.id.clone()),
        device_path: device.mount_path.clone(),
        synced_at: utils::now_iso(),
        track_count: files_done as u32,
        total_bytes: bytes_done,
        status: status.to_string(),
    };

    db.add_sync_record(&record).map_err(|e| e.to_string())?;

    Ok(record)
}

/// Resolve duplicates among the selected tracks, ensuring only one version per song.
fn resolve_duplicates_for_sync(
    db: &Arc<Database>,
    tracks: &[Track],
) -> Result<Vec<Track>, String> {
    let dup_groups = db.get_duplicate_groups().map_err(|e| e.to_string())?;
    let global_pref = db
        .get_setting("global_format_preference")
        .ok()
        .flatten();

    let mut resolved: Vec<Track> = Vec::new();
    let mut seen_groups: std::collections::HashSet<String> = std::collections::HashSet::new();
    let mut seen_track_ids: std::collections::HashSet<String> = std::collections::HashSet::new();

    for track in tracks {
        // Check if this track belongs to a duplicate group
        let mut in_group = false;
        for group in &dup_groups {
            if group.tracks.iter().any(|t| t.id == track.id) {
                if !seen_groups.contains(&group.id) {
                    seen_groups.insert(group.id.clone());

                    // Get the preferred track for this group
                    let preferred_id =
                        duplicates::get_preferred_track(group, global_pref.as_deref());

                    // Find the preferred track among the group's tracks
                    if let Some(preferred) = group.tracks.iter().find(|t| t.id == preferred_id) {
                        if !seen_track_ids.contains(&preferred.id) {
                            seen_track_ids.insert(preferred.id.clone());
                            resolved.push(preferred.clone());
                        }
                    }
                }
                in_group = true;
                break;
            }
        }

        // If not in any duplicate group, add as-is
        if !in_group && !seen_track_ids.contains(&track.id) {
            seen_track_ids.insert(track.id.clone());
            resolved.push(track.clone());
        }
    }

    Ok(resolved)
}

/// Copy a file with integrity checks.
fn copy_file_with_check(source: &Path, dest: &Path) -> Result<(), String> {
    // Skip if destination already exists and is the same size
    if dest.exists() {
        let src_size = std::fs::metadata(source)
            .map(|m| m.len())
            .unwrap_or(0);
        let dst_size = std::fs::metadata(dest)
            .map(|m| m.len())
            .unwrap_or(0);

        if src_size == dst_size && src_size > 0 {
            return Ok(()); // Already synced
        }
    }

    std::fs::copy(source, dest)
        .map(|_| ())
        .map_err(|e| format!("{}", e))
}

/// Check if an error indicates device disconnection.
fn is_device_disconnected(error: &str) -> bool {
    let lower = error.to_lowercase();
    lower.contains("not found")
        || lower.contains("no such file")
        || lower.contains("device not ready")
        || lower.contains("broken pipe")
        || lower.contains("i/o error")
        || lower.contains("permission denied")
        || lower.contains("access is denied")
}
