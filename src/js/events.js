import { listen } from '@tauri-apps/api/event';
import { setState, batchUpdate, getState } from './state.js';
import { formatTime } from './utils.js';
import { isPermissionGranted, requestPermission, sendNotification } from '@tauri-apps/plugin-notification';

/**
 * Initialize event listeners from the Rust backend.
 */
export async function initEventListeners() {
  // ── Player State Events ──────────────────────────────────────
  
  await listen('player-state-changed', (event) => {
    const data = event.payload;
    
    batchUpdate({
      'player.currentTrack': data.current_track,
      'player.queue': data.queue,
      'player.queueIndex': data.queue_index,
      'player.positionMs': data.position_ms,
      'player.durationMs': data.duration_ms,
      'player.volume': data.volume,
      'player.isPlaying': data.is_playing,
      'player.shuffle': data.shuffle,
      'player.repeatMode': data.repeat_mode,
    });
    
    updateMiniPlayerUI(data);
  });
  
  // ── Scan Progress Events ─────────────────────────────────────
  
  const scanOverlay = document.getElementById('scan-overlay');
  const scanProgressFill = document.getElementById('scan-progress-fill');
  const scanStatus = document.getElementById('scan-status');
  const scanFile = document.getElementById('scan-current-file');
  
  await listen('scan-progress', (event) => {
    const data = event.payload;
    setState('library.isScanning', !data.is_complete);
    
    if (data.is_complete) {
      setTimeout(() => {
        scanOverlay.classList.add('hidden');
      }, 1000);
      scanStatus.textContent = `Completed! Scanned ${data.total} files.`;
      scanProgressFill.style.width = '100%';
      scanFile.textContent = '';
      
      // Trigger a refresh of the library
      document.dispatchEvent(new CustomEvent('library-needs-refresh'));
    } else {
      scanOverlay.classList.remove('hidden');
      const percent = data.total > 0 ? (data.scanned / data.total) * 100 : 0;
      scanProgressFill.style.width = `${percent}%`;
      scanStatus.textContent = `Scanning: ${data.scanned} / ${data.total}`;
      
      // Extract filename from path for display
      const pathParts = data.current_file.split(/[/\\]/);
      scanFile.textContent = pathParts[pathParts.length - 1];
    }
  });
  
  // ── Sync Progress Events ─────────────────────────────────────
  
  await listen('sync-progress', (event) => {
    const data = event.payload;
    setState('devices.syncProgress', data);
    
    if (data.is_complete) {
      setState('devices.syncInProgress', false);
      document.dispatchEvent(new CustomEvent('sync-completed', { detail: data }));
    } else {
      setState('devices.syncInProgress', true);
    }
  });
  
  // ── Desktop Notifications ────────────────────────────────────
  
  await listen('sync-notification', async (event) => {
    const { title, body } = event.payload;
    
    try {
      let permissionGranted = await isPermissionGranted();
      if (!permissionGranted) {
          const permission = await requestPermission();
          permissionGranted = permission === 'granted';
      }
      if (permissionGranted) {
        sendNotification({ title, body });
      }
    } catch (e) {
      console.warn('Failed to send notification:', e);
    }
  });
}

/**
 * Update the DOM elements of the mini-player directly for performance,
 * bypassing full virtual DOM diffing (since we don't use one).
 */
function updateMiniPlayerUI(data) {
  // Update time display
  const currentEl = document.getElementById('time-current');
  const totalEl = document.getElementById('time-total');
  const barEl = document.getElementById('seek-bar-fill');
  const inputEl = document.getElementById('seek-bar');
  
  if (currentEl) currentEl.textContent = formatTime(data.position_ms);
  if (totalEl) totalEl.textContent = formatTime(data.duration_ms);
  
  if (data.duration_ms > 0 && barEl && inputEl) {
    // Only update if the user isn't currently dragging the seek bar
    if (document.activeElement !== inputEl) {
      const percent = (data.position_ms / data.duration_ms) * 100;
      barEl.style.width = `${percent}%`;
      inputEl.value = percent;
    }
  }
}
