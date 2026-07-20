use std::fs::File;
use std::io::BufReader;
use std::path::Path;
use std::sync::Arc;
use std::time::{Duration, Instant};

use parking_lot::RwLock;
use rodio::{Decoder, OutputStream, OutputStreamHandle, Sink, Source};
use tauri::{AppHandle, Emitter};

use crate::db::Database;
use crate::models::{PlayerState, RepeatMode, Track};

/// The audio player engine, wrapping rodio for cross-platform playback.
pub struct Player {
    state: Arc<RwLock<PlayerState>>,
    sink: Arc<RwLock<Option<Sink>>>,
    _stream: Option<OutputStream>,
    stream_handle: Option<OutputStreamHandle>,
    db: Arc<Database>,
    track_start_time: Arc<RwLock<Option<Instant>>>,
    pause_elapsed: Arc<RwLock<Duration>>,
}

// Safety: OutputStream isn't Send but we only use stream_handle across threads
unsafe impl Send for Player {}
unsafe impl Sync for Player {}

impl Player {
    /// Create a new player instance.
    pub fn new(db: Arc<Database>) -> Self {
        let (stream, stream_handle) = match OutputStream::try_default() {
            Ok((s, h)) => (Some(s), Some(h)),
            Err(e) => {
                log::error!("Failed to open audio output: {}", e);
                (None, None)
            }
        };

        // Restore saved state from DB
        let volume = db
            .get_setting("last_volume")
            .ok()
            .flatten()
            .and_then(|v| v.parse::<f32>().ok())
            .unwrap_or(0.7);

        let shuffle = db
            .get_setting("shuffle_enabled")
            .ok()
            .flatten()
            .map(|v| v == "true")
            .unwrap_or(false);

        let repeat_mode = db
            .get_setting("repeat_mode")
            .ok()
            .flatten()
            .map(|v| match v.as_str() {
                "one" => RepeatMode::One,
                "all" => RepeatMode::All,
                _ => RepeatMode::Off,
            })
            .unwrap_or(RepeatMode::Off);

        let mut initial_state = PlayerState::default();
        initial_state.volume = volume;
        initial_state.shuffle = shuffle;
        initial_state.repeat_mode = repeat_mode;

        Self {
            state: Arc::new(RwLock::new(initial_state)),
            sink: Arc::new(RwLock::new(None)),
            _stream: stream,
            stream_handle,
            db,
            track_start_time: Arc::new(RwLock::new(None)),
            pause_elapsed: Arc::new(RwLock::new(Duration::ZERO)),
        }
    }

    /// Play a specific track by loading it from disk.
    pub fn play_track(&self, track: &Track) -> Result<(), String> {
        let stream_handle = self
            .stream_handle
            .as_ref()
            .ok_or_else(|| "No audio output available".to_string())?;

        // Stop current playback
        self.stop_current();

        // Open and decode the audio file
        let path = Path::new(&track.file_path);
        let file =
            File::open(path).map_err(|e| format!("Failed to open file: {}", e))?;
        let reader = BufReader::new(file);
        let source =
            Decoder::new(reader).map_err(|e| format!("Failed to decode audio: {}", e))?;

        // Create a new sink and play
        let sink =
            Sink::try_new(stream_handle).map_err(|e| format!("Failed to create sink: {}", e))?;

        let volume = self.state.read().volume;
        sink.set_volume(volume);
        sink.append(source);

        *self.sink.write() = Some(sink);
        *self.track_start_time.write() = Some(Instant::now());
        *self.pause_elapsed.write() = Duration::ZERO;

        // Update state
        {
            let mut state = self.state.write();
            state.current_track = Some(track.clone());
            state.is_playing = true;
            state.position_ms = 0;
            state.duration_ms = track.duration_ms;
        }

        Ok(())
    }

    /// Pause playback.
    pub fn pause(&self) {
        if let Some(ref sink) = *self.sink.read() {
            sink.pause();

            // Record elapsed time at pause
            if let Some(start) = *self.track_start_time.read() {
                let current_pause = *self.pause_elapsed.read();
                let elapsed = start.elapsed() - current_pause;
                *self.pause_elapsed.write() = start.elapsed();
            }
        }
        self.state.write().is_playing = false;
    }

    /// Resume playback.
    pub fn resume(&self) {
        if let Some(ref sink) = *self.sink.read() {
            sink.play();
        }
        self.state.write().is_playing = true;
    }

    /// Stop playback completely.
    pub fn stop(&self) {
        self.stop_current();
        let mut state = self.state.write();
        state.current_track = None;
        state.is_playing = false;
        state.position_ms = 0;
        state.duration_ms = 0;
    }

    fn stop_current(&self) {
        let mut sink_guard = self.sink.write();
        if let Some(sink) = sink_guard.take() {
            sink.stop();
        }
        *self.track_start_time.write() = None;
        *self.pause_elapsed.write() = Duration::ZERO;
    }

    /// Set volume (0.0 to 1.0).
    pub fn set_volume(&self, volume: f32) {
        let vol = volume.clamp(0.0, 1.0);
        if let Some(ref sink) = *self.sink.read() {
            sink.set_volume(vol);
        }
        self.state.write().volume = vol;
        let _ = self.db.set_setting("last_volume", &vol.to_string());
    }

    /// Seek to a position in milliseconds.
    pub fn seek(&self, position_ms: u64) {
        if let Some(ref sink) = *self.sink.read() {
            let _ = sink.try_seek(Duration::from_millis(position_ms));

            // Reset timing for position tracking
            *self.track_start_time.write() = Some(Instant::now());
            *self.pause_elapsed.write() = Duration::ZERO;
        }
        self.state.write().position_ms = position_ms;
    }

    /// Toggle shuffle mode.
    pub fn toggle_shuffle(&self) {
        let mut state = self.state.write();
        state.shuffle = !state.shuffle;
        let _ = self
            .db
            .set_setting("shuffle_enabled", &state.shuffle.to_string());
    }

    /// Set repeat mode.
    pub fn set_repeat(&self, mode: RepeatMode) {
        let mode_str = match mode {
            RepeatMode::Off => "off",
            RepeatMode::One => "one",
            RepeatMode::All => "all",
        };
        let _ = self.db.set_setting("repeat_mode", mode_str);
        self.state.write().repeat_mode = mode;
    }

    /// Add tracks to the queue.
    pub fn queue_add(&self, tracks: Vec<Track>) {
        self.state.write().queue.extend(tracks);
    }

    /// Remove a track from the queue by index.
    pub fn queue_remove(&self, index: usize) {
        let mut state = self.state.write();
        if index < state.queue.len() {
            state.queue.remove(index);
            if state.queue_index > index && state.queue_index > 0 {
                state.queue_index -= 1;
            }
        }
    }

    /// Clear the entire queue.
    pub fn queue_clear(&self) {
        let mut state = self.state.write();
        state.queue.clear();
        state.queue_index = 0;
    }

    /// Play the next track in the queue.
    pub fn next(&self) -> Option<Track> {
        let mut state = self.state.write();

        if state.queue.is_empty() {
            return None;
        }

        if state.repeat_mode == RepeatMode::One {
            // Replay current track
            return state.current_track.clone();
        }

        let next_index = if state.shuffle {
            use std::collections::hash_map::DefaultHasher;
            use std::hash::{Hash, Hasher};
            let mut hasher = DefaultHasher::new();
            Instant::now().hash(&mut hasher);
            hasher.finish() as usize % state.queue.len()
        } else {
            state.queue_index + 1
        };

        if next_index >= state.queue.len() {
            if state.repeat_mode == RepeatMode::All {
                state.queue_index = 0;
            } else {
                return None; // End of queue
            }
        } else {
            state.queue_index = next_index;
        }

        Some(state.queue[state.queue_index].clone())
    }

    /// Play the previous track in the queue.
    pub fn prev(&self) -> Option<Track> {
        let mut state = self.state.write();

        if state.queue.is_empty() {
            return None;
        }

        // If we're more than 3 seconds in, restart current track
        if state.position_ms > 3000 {
            return state.current_track.clone();
        }

        if state.queue_index > 0 {
            state.queue_index -= 1;
        } else if state.repeat_mode == RepeatMode::All {
            state.queue_index = state.queue.len() - 1;
        } else {
            state.queue_index = 0;
        }

        Some(state.queue[state.queue_index].clone())
    }

    /// Check if the current track has finished playing.
    pub fn is_finished(&self) -> bool {
        if let Some(ref sink) = *self.sink.read() {
            sink.empty()
        } else {
            true
        }
    }

    /// Get the current player state.
    pub fn get_state(&self) -> PlayerState {
        let mut state = self.state.read().clone();

        // Calculate current position from timing
        if state.is_playing {
            if let Some(start) = *self.track_start_time.read() {
                let pause_dur = *self.pause_elapsed.read();
                let elapsed = start.elapsed().saturating_sub(pause_dur);
                state.position_ms = elapsed.as_millis() as u64;

                // Clamp to duration
                if state.duration_ms > 0 && state.position_ms > state.duration_ms {
                    state.position_ms = state.duration_ms;
                }
            }
        }

        state
    }

    /// Start the position tracking loop that emits state updates to the frontend.
    pub fn start_state_emitter(player: Arc<Player>, app: AppHandle) {
        std::thread::spawn(move || {
            loop {
                std::thread::sleep(Duration::from_millis(250));

                let state = player.get_state();
                let _ = app.emit("player-state-changed", &state);

                // Check if track finished and auto-advance
                if state.is_playing && player.is_finished() {
                    if let Some(next_track) = player.next() {
                        let _ = player.play_track(&next_track);
                    } else {
                        player.stop();
                        let _ = app.emit("player-state-changed", &player.get_state());
                    }
                }
            }
        });
    }
}
