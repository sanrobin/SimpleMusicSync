mod db;
mod devices;
mod duplicates;
mod media_controls;
mod models;
mod mtp;
mod player;
mod scanner;
mod sync;
mod utils;

use std::sync::Arc;

use parking_lot::RwLock;
use tauri::Manager;

use db::Database;
use media_controls::MediaControlsManager;
use models::*;
use player::Player;

/// Application state managed by Tauri.
pub struct AppState {
    pub db: Arc<Database>,
    pub player: Arc<Player>,
    pub media_controls: Arc<RwLock<MediaControlsManager>>,
}

// ── Tauri Commands ──────────────────────────────────────────────────

// -- Library --

#[tauri::command]
async fn get_library_folders(state: tauri::State<'_, AppState>) -> Result<Vec<String>, String> {
    state.db.get_library_folders().map_err(|e| e.to_string())
}

#[tauri::command]
async fn add_library_folder(
    app: tauri::AppHandle,
    state: tauri::State<'_, AppState>,
    path: String,
) -> Result<usize, String> {
    let db = state.db.clone();
    scanner::scan_directory(app, db, path).await
}

#[tauri::command]
async fn remove_library_folder(
    state: tauri::State<'_, AppState>,
    path: String,
) -> Result<(), String> {
    state
        .db
        .remove_library_folder(&path)
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn rescan_library(
    app: tauri::AppHandle,
    state: tauri::State<'_, AppState>,
) -> Result<usize, String> {
    let db = state.db.clone();
    let folders = db.get_library_folders().map_err(|e| e.to_string())?;
    let mut total_added = 0;

    for folder in folders {
        match scanner::scan_directory(app.clone(), db.clone(), folder).await {
            Ok(added) => total_added += added,
            Err(e) => log::error!("Scan error: {}", e),
        }
    }

    Ok(total_added)
}

#[tauri::command]
async fn get_all_tracks(state: tauri::State<'_, AppState>) -> Result<Vec<Track>, String> {
    state.db.get_all_tracks().map_err(|e| e.to_string())
}

#[tauri::command]
async fn search_tracks(
    state: tauri::State<'_, AppState>,
    query: String,
) -> Result<Vec<Track>, String> {
    state.db.search_tracks(&query).map_err(|e| e.to_string())
}

#[tauri::command]
async fn get_album_art(file_path: String) -> Result<Option<String>, String> {
    Ok(scanner::get_album_art_base64(&file_path))
}

// -- Duplicates --

#[tauri::command]
async fn detect_duplicates(
    state: tauri::State<'_, AppState>,
) -> Result<Vec<DuplicateGroup>, String> {
    duplicates::detect_duplicates(&state.db)
}

#[tauri::command]
async fn get_duplicate_groups(
    state: tauri::State<'_, AppState>,
) -> Result<Vec<DuplicateGroup>, String> {
    state.db.get_duplicate_groups().map_err(|e| e.to_string())
}

#[tauri::command]
async fn set_format_preference(
    state: tauri::State<'_, AppState>,
    group_id: String,
    track_id: String,
) -> Result<(), String> {
    state
        .db
        .set_format_preference(&group_id, &track_id)
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn set_global_format_preference(
    state: tauri::State<'_, AppState>,
    format: String,
) -> Result<(), String> {
    state
        .db
        .set_setting("global_format_preference", &format)
        .map_err(|e| e.to_string())
}

// -- Player --

#[tauri::command]
async fn player_play(
    state: tauri::State<'_, AppState>,
    track_id: String,
) -> Result<(), String> {
    let track = state
        .db
        .get_track(&track_id)
        .map_err(|e| e.to_string())?
        .ok_or_else(|| "Track not found".to_string())?;

    state.player.play_track(&track)?;

    // Update media controls
    state.media_controls.write().update_metadata(&track);
    state.media_controls.write().update_playback(true);

    Ok(())
}

#[tauri::command]
async fn player_play_tracks(
    state: tauri::State<'_, AppState>,
    track_ids: Vec<String>,
    start_index: usize,
) -> Result<(), String> {
    let mut tracks = Vec::new();
    for id in &track_ids {
        if let Ok(Some(track)) = state.db.get_track(id) {
            tracks.push(track);
        }
    }

    if tracks.is_empty() {
        return Err("No valid tracks".to_string());
    }

    // Set the queue
    state.player.queue_clear();
    state.player.queue_add(tracks.clone());

    // Play the specified track
    let idx = start_index.min(tracks.len() - 1);
    state.player.play_track(&tracks[idx])?;

    state.media_controls.write().update_metadata(&tracks[idx]);
    state.media_controls.write().update_playback(true);

    Ok(())
}

#[tauri::command]
async fn player_pause(state: tauri::State<'_, AppState>) -> Result<(), String> {
    state.player.pause();
    state.media_controls.write().update_playback(false);
    Ok(())
}

#[tauri::command]
async fn player_resume(state: tauri::State<'_, AppState>) -> Result<(), String> {
    state.player.resume();
    state.media_controls.write().update_playback(true);
    Ok(())
}

#[tauri::command]
async fn player_stop(state: tauri::State<'_, AppState>) -> Result<(), String> {
    state.player.stop();
    state.media_controls.write().set_stopped();
    Ok(())
}

#[tauri::command]
async fn player_next(state: tauri::State<'_, AppState>) -> Result<(), String> {
    if let Some(track) = state.player.next() {
        state.player.play_track(&track)?;
        state.media_controls.write().update_metadata(&track);
        state.media_controls.write().update_playback(true);
    }
    Ok(())
}

#[tauri::command]
async fn player_prev(state: tauri::State<'_, AppState>) -> Result<(), String> {
    if let Some(track) = state.player.prev() {
        state.player.play_track(&track)?;
        state.media_controls.write().update_metadata(&track);
        state.media_controls.write().update_playback(true);
    }
    Ok(())
}

#[tauri::command]
async fn player_seek(
    state: tauri::State<'_, AppState>,
    position_ms: u64,
) -> Result<(), String> {
    state.player.seek(position_ms);
    Ok(())
}

#[tauri::command]
async fn player_set_volume(
    state: tauri::State<'_, AppState>,
    volume: f32,
) -> Result<(), String> {
    state.player.set_volume(volume);
    Ok(())
}

#[tauri::command]
async fn player_toggle_shuffle(state: tauri::State<'_, AppState>) -> Result<(), String> {
    state.player.toggle_shuffle();
    Ok(())
}

#[tauri::command]
async fn player_set_repeat(
    state: tauri::State<'_, AppState>,
    mode: String,
) -> Result<(), String> {
    let repeat_mode = match mode.as_str() {
        "one" => RepeatMode::One,
        "all" => RepeatMode::All,
        _ => RepeatMode::Off,
    };
    state.player.set_repeat(repeat_mode);
    Ok(())
}

#[tauri::command]
async fn player_queue_add(
    state: tauri::State<'_, AppState>,
    track_ids: Vec<String>,
) -> Result<(), String> {
    let mut tracks = Vec::new();
    for id in &track_ids {
        if let Ok(Some(track)) = state.db.get_track(id) {
            tracks.push(track);
        }
    }
    state.player.queue_add(tracks);
    Ok(())
}

#[tauri::command]
async fn player_get_state(state: tauri::State<'_, AppState>) -> Result<PlayerState, String> {
    Ok(state.player.get_state())
}

// -- Playlists --

#[tauri::command]
async fn get_playlists(state: tauri::State<'_, AppState>) -> Result<Vec<Playlist>, String> {
    state.db.get_all_playlists().map_err(|e| e.to_string())
}

#[tauri::command]
async fn create_playlist(
    state: tauri::State<'_, AppState>,
    name: String,
) -> Result<Playlist, String> {
    let playlist = Playlist {
        id: uuid::Uuid::new_v4().to_string(),
        name,
        track_ids: Vec::new(),
        created_at: utils::now_iso(),
        updated_at: utils::now_iso(),
    };
    state
        .db
        .create_playlist(&playlist)
        .map_err(|e| e.to_string())?;
    Ok(playlist)
}

#[tauri::command]
async fn update_playlist(
    state: tauri::State<'_, AppState>,
    playlist: Playlist,
) -> Result<(), String> {
    state
        .db
        .update_playlist(&playlist)
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn delete_playlist(
    state: tauri::State<'_, AppState>,
    id: String,
) -> Result<(), String> {
    state.db.delete_playlist(&id).map_err(|e| e.to_string())
}

// -- Devices & Sync --

#[tauri::command]
async fn list_devices() -> Result<Vec<Device>, String> {
    Ok(mtp::list_all_devices())
}

#[tauri::command]
async fn sync_to_device(
    app: tauri::AppHandle,
    state: tauri::State<'_, AppState>,
    device: Device,
    track_ids: Vec<String>,
    dest_folder: String,
) -> Result<SyncRecord, String> {
    let db = state.db.clone();
    sync::sync_to_device(app, db, device, track_ids, dest_folder).await
}

#[tauri::command]
async fn get_sync_history(state: tauri::State<'_, AppState>) -> Result<Vec<SyncRecord>, String> {
    state.db.get_sync_history().map_err(|e| e.to_string())
}

// -- Settings --

#[tauri::command]
async fn get_setting(
    state: tauri::State<'_, AppState>,
    key: String,
) -> Result<Option<String>, String> {
    state.db.get_setting(&key).map_err(|e| e.to_string())
}

#[tauri::command]
async fn set_setting(
    state: tauri::State<'_, AppState>,
    key: String,
    value: String,
) -> Result<(), String> {
    state
        .db
        .set_setting(&key, &value)
        .map_err(|e| e.to_string())
}

// ── App Setup ───────────────────────────────────────────────────────

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    env_logger::init();

    tauri::Builder::default()
        .plugin(tauri_plugin_notification::init())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_shell::init())
        .setup(|app| {
            // Determine database path
            let app_data = app
                .path()
                .app_data_dir()
                .expect("Failed to get app data directory");
            std::fs::create_dir_all(&app_data).expect("Failed to create app data dir");

            let db_path = app_data.join("library.db");
            let db = Arc::new(
                Database::new(db_path).expect("Failed to initialize database"),
            );

            // Initialize player
            let player = Arc::new(Player::new(db.clone()));

            // Initialize media controls
            // Get HWND for Windows
            let hwnd = {
                #[cfg(target_os = "windows")]
                {
                    use tauri::Manager;
                    app.get_webview_window("main")
                        .and_then(|w| {
                            use raw_window_handle::HasWindowHandle;
                            w.window_handle().ok().and_then(|handle| {
                                match handle.as_raw() {
                                    raw_window_handle::RawWindowHandle::Win32(h) => {
                                        Some(h.hwnd.get() as *mut std::ffi::c_void)
                                    }
                                    _ => None,
                                }
                            })
                        })
                }
                #[cfg(not(target_os = "windows"))]
                {
                    None
                }
            };

            let mut media_ctrl = MediaControlsManager::new(hwnd);
            media_ctrl.attach_handler(player.clone());
            let media_controls = Arc::new(RwLock::new(media_ctrl));

            // Start player state emitter
            Player::start_state_emitter(player.clone(), app.handle().clone());

            // Store app state
            app.manage(AppState {
                db,
                player,
                media_controls,
            });

            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            // Library
            get_library_folders,
            add_library_folder,
            remove_library_folder,
            rescan_library,
            get_all_tracks,
            search_tracks,
            get_album_art,
            // Duplicates
            detect_duplicates,
            get_duplicate_groups,
            set_format_preference,
            set_global_format_preference,
            // Player
            player_play,
            player_play_tracks,
            player_pause,
            player_resume,
            player_stop,
            player_next,
            player_prev,
            player_seek,
            player_set_volume,
            player_toggle_shuffle,
            player_set_repeat,
            player_queue_add,
            player_get_state,
            // Playlists
            get_playlists,
            create_playlist,
            update_playlist,
            delete_playlist,
            // Devices & Sync
            list_devices,
            sync_to_device,
            get_sync_history,
            // Settings
            get_setting,
            set_setting,
        ])
        .run(tauri::generate_context!())
        .expect("error while running SimpleMusicSync");
}
