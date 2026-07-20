use serde::{Deserialize, Serialize};

/// Represents a single audio track in the library.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Track {
    pub id: String,
    pub file_path: String,
    pub title: Option<String>,
    pub artist: Option<String>,
    pub album: Option<String>,
    pub album_artist: Option<String>,
    pub genre: Option<String>,
    pub track_number: Option<u32>,
    pub disc_number: Option<u32>,
    pub year: Option<i32>,
    pub duration_ms: u64,
    pub bitrate: Option<u32>,
    pub sample_rate: Option<u32>,
    pub format: String,
    pub file_size: u64,
    pub has_album_art: bool,
    pub fingerprint: Option<String>,
    pub date_added: String,
    pub date_modified: String,
}

/// A group of duplicate tracks (same song, different formats).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DuplicateGroup {
    pub id: String,
    pub canonical_title: Option<String>,
    pub canonical_artist: Option<String>,
    pub tracks: Vec<Track>,
    pub preferred_track_id: Option<String>,
}

/// A user-created playlist.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Playlist {
    pub id: String,
    pub name: String,
    pub track_ids: Vec<String>,
    pub created_at: String,
    pub updated_at: String,
}

/// Represents a connected device (USB or MTP).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Device {
    pub id: String,
    pub name: String,
    pub device_type: DeviceType,
    pub mount_path: Option<String>,
    pub total_space: u64,
    pub free_space: u64,
    pub is_writable: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub enum DeviceType {
    UsbMassStorage,
    Mtp,
}

/// The current state of the audio player.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PlayerState {
    pub current_track: Option<Track>,
    pub queue: Vec<Track>,
    pub queue_index: usize,
    pub position_ms: u64,
    pub duration_ms: u64,
    pub volume: f32,
    pub is_playing: bool,
    pub shuffle: bool,
    pub repeat_mode: RepeatMode,
}

impl Default for PlayerState {
    fn default() -> Self {
        Self {
            current_track: None,
            queue: Vec::new(),
            queue_index: 0,
            position_ms: 0,
            duration_ms: 0,
            volume: 0.7,
            is_playing: false,
            shuffle: false,
            repeat_mode: RepeatMode::Off,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub enum RepeatMode {
    Off,
    One,
    All,
}

/// Progress information for library scanning.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ScanProgress {
    pub scanned: usize,
    pub total: usize,
    pub current_file: String,
    pub is_complete: bool,
}

/// Progress information for device sync.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SyncProgress {
    pub current_file: String,
    pub files_done: usize,
    pub files_total: usize,
    pub bytes_done: u64,
    pub bytes_total: u64,
    pub is_complete: bool,
    pub error: Option<String>,
}

/// A sync history record.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SyncRecord {
    pub id: String,
    pub device_name: String,
    pub device_id: Option<String>,
    pub device_path: Option<String>,
    pub synced_at: String,
    pub track_count: u32,
    pub total_bytes: u64,
    pub status: String,
}

/// Audio format quality ranking (higher = better quality).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum FormatQuality {
    Mp3 = 1,
    Aac = 2,
    Ogg = 3,
    Wav = 4,
    Flac = 5,
}

impl FormatQuality {
    pub fn from_format(format: &str) -> Option<Self> {
        match format.to_lowercase().as_str() {
            "mp3" => Some(FormatQuality::Mp3),
            "aac" | "m4a" => Some(FormatQuality::Aac),
            "ogg" => Some(FormatQuality::Ogg),
            "wav" => Some(FormatQuality::Wav),
            "flac" => Some(FormatQuality::Flac),
            _ => None,
        }
    }
}

/// Settings key constants.
pub mod settings_keys {
    pub const THEME: &str = "theme";
    pub const GLOBAL_FORMAT_PREFERENCE: &str = "global_format_preference";
    pub const LAST_VOLUME: &str = "last_volume";
    pub const SHUFFLE_ENABLED: &str = "shuffle_enabled";
    pub const REPEAT_MODE: &str = "repeat_mode";
}

/// Supported audio file extensions.
pub const SUPPORTED_EXTENSIONS: &[&str] = &["mp3", "flac", "wav", "aac", "ogg", "m4a"];

/// Check if a file extension is a supported audio format.
pub fn is_supported_audio(extension: &str) -> bool {
    SUPPORTED_EXTENSIONS.contains(&extension.to_lowercase().as_str())
}
