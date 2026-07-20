import { invoke } from '@tauri-apps/api/core';

/**
 * API wrapper for all Tauri IPC commands.
 */
export const api = {
  // ── Library ──────────────────────────────────────────────────
  
  async getLibraryFolders() {
    return invoke('get_library_folders');
  },
  
  async addLibraryFolder(path) {
    return invoke('add_library_folder', { path });
  },
  
  async removeLibraryFolder(path) {
    return invoke('remove_library_folder', { path });
  },
  
  async rescanLibrary() {
    return invoke('rescan_library');
  },
  
  async getAllTracks() {
    return invoke('get_all_tracks');
  },
  
  async searchTracks(query) {
    return invoke('search_tracks', { query });
  },
  
  async getAlbumArt(filePath) {
    return invoke('get_album_art', { filePath });
  },
  
  // ── Duplicates ───────────────────────────────────────────────
  
  async detectDuplicates() {
    return invoke('detect_duplicates');
  },
  
  async getDuplicateGroups() {
    return invoke('get_duplicate_groups');
  },
  
  async setFormatPreference(groupId, trackId) {
    return invoke('set_format_preference', { groupId, trackId });
  },
  
  async setGlobalFormatPreference(format) {
    return invoke('set_global_format_preference', { format });
  },
  
  // ── Player ───────────────────────────────────────────────────
  
  async playerPlay(trackId) {
    return invoke('player_play', { trackId });
  },
  
  async playerPlayTracks(trackIds, startIndex = 0) {
    return invoke('player_play_tracks', { trackIds, startIndex });
  },
  
  async playerPause() {
    return invoke('player_pause');
  },
  
  async playerResume() {
    return invoke('player_resume');
  },
  
  async playerStop() {
    return invoke('player_stop');
  },
  
  async playerNext() {
    return invoke('player_next');
  },
  
  async playerPrev() {
    return invoke('player_prev');
  },
  
  async playerSeek(positionMs) {
    return invoke('player_seek', { positionMs });
  },
  
  async playerSetVolume(volume) {
    return invoke('player_set_volume', { volume });
  },
  
  async playerToggleShuffle() {
    return invoke('player_toggle_shuffle');
  },
  
  async playerSetRepeat(mode) {
    return invoke('player_set_repeat', { mode });
  },
  
  async playerQueueAdd(trackIds) {
    return invoke('player_queue_add', { trackIds });
  },
  
  async playerGetState() {
    return invoke('player_get_state');
  },
  
  // ── Playlists ────────────────────────────────────────────────
  
  async getPlaylists() {
    return invoke('get_playlists');
  },
  
  async createPlaylist(name) {
    return invoke('create_playlist', { name });
  },
  
  async updatePlaylist(playlist) {
    return invoke('update_playlist', { playlist });
  },
  
  async deletePlaylist(id) {
    return invoke('delete_playlist', { id });
  },
  
  // ── Devices & Sync ───────────────────────────────────────────
  
  async listDevices() {
    return invoke('list_devices');
  },
  
  async syncToDevice(device, trackIds, destFolder) {
    return invoke('sync_to_device', { device, trackIds, destFolder });
  },
  
  async getSyncHistory() {
    return invoke('get_sync_history');
  },
  
  // ── Settings ─────────────────────────────────────────────────
  
  async getSetting(key) {
    return invoke('get_setting', { key });
  },
  
  async setSetting(key, value) {
    return invoke('set_setting', { key, value });
  }
};
