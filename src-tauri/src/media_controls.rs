use std::sync::Arc;

use souvlaki::{
    MediaControlEvent, MediaControls, MediaMetadata, MediaPlayback, PlatformConfig,
};

use crate::models::Track;
use crate::player::Player;

/// Manages OS-level media controls (SMTC on Windows, MPRIS on Linux).
pub struct MediaControlsManager {
    controls: Option<MediaControls>,
}

// souvlaki's MediaControls isn't Send on all platforms, but we manage thread safety ourselves
unsafe impl Send for MediaControlsManager {}
unsafe impl Sync for MediaControlsManager {}

impl MediaControlsManager {
    /// Initialize the media controls with platform-specific configuration.
    #[cfg(target_os = "windows")]
    pub fn new(hwnd: Option<*mut std::ffi::c_void>) -> Self {
        let config = PlatformConfig {
            dbus_name: "SimpleMusicSync",
            display_name: "SimpleMusicSync",
            hwnd,
        };

        let controls = MediaControls::new(config).ok();
        Self { controls }
    }

    #[cfg(target_os = "linux")]
    pub fn new(_hwnd: Option<*mut std::ffi::c_void>) -> Self {
        let config = PlatformConfig {
            dbus_name: "SimpleMusicSync",
            display_name: "SimpleMusicSync",
            hwnd: None,
        };

        let controls = MediaControls::new(config).ok();
        Self { controls }
    }

    #[cfg(not(any(target_os = "windows", target_os = "linux")))]
    pub fn new(_hwnd: Option<*mut std::ffi::c_void>) -> Self {
        Self { controls: None }
    }

    /// Attach event handler for media key events.
    pub fn attach_handler(&mut self, player: Arc<Player>) {
        if let Some(ref mut controls) = self.controls {
            let player_clone = player.clone();

            let result = controls.attach(move |event: MediaControlEvent| {
                match event {
                    MediaControlEvent::Play => {
                        player_clone.resume();
                    }
                    MediaControlEvent::Pause => {
                        player_clone.pause();
                    }
                    MediaControlEvent::Toggle => {
                        let state = player_clone.get_state();
                        if state.is_playing {
                            player_clone.pause();
                        } else {
                            player_clone.resume();
                        }
                    }
                    MediaControlEvent::Next => {
                        if let Some(next_track) = player_clone.next() {
                            let _ = player_clone.play_track(&next_track);
                        }
                    }
                    MediaControlEvent::Previous => {
                        if let Some(prev_track) = player_clone.prev() {
                            let _ = player_clone.play_track(&prev_track);
                        }
                    }
                    MediaControlEvent::Stop => {
                        player_clone.stop();
                    }
                    _ => {}
                }
            });

            if let Err(e) = result {
                log::error!("Failed to attach media control handler: {:?}", e);
            }
        }
    }

    /// Update the displayed metadata for the currently playing track.
    pub fn update_metadata(&mut self, track: &Track) {
        if let Some(ref mut controls) = self.controls {
            let title_owned = track.title.clone().unwrap_or_else(|| "Unknown".to_string());
            let artist_owned = track.artist.clone().unwrap_or_else(|| "Unknown Artist".to_string());
            let album_owned = track.album.clone().unwrap_or_else(|| "Unknown Album".to_string());

            let metadata = MediaMetadata {
                title: Some(&title_owned),
                artist: Some(&artist_owned),
                album: Some(&album_owned),
                ..Default::default()
            };

            let _ = controls.set_metadata(metadata);
        }
    }

    /// Update the playback status.
    pub fn update_playback(&mut self, is_playing: bool) {
        if let Some(ref mut controls) = self.controls {
            let playback = if is_playing {
                MediaPlayback::Playing { progress: None }
            } else {
                MediaPlayback::Paused { progress: None }
            };

            let _ = controls.set_playback(playback);
        }
    }

    /// Set playback to stopped.
    pub fn set_stopped(&mut self) {
        if let Some(ref mut controls) = self.controls {
            let _ = controls.set_playback(MediaPlayback::Stopped);
        }
    }
}
