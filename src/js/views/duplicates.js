import { api } from '../api.js';
import { getState, setState, subscribe } from '../state.js';
import { formatTime, formatBytes } from '../utils.js';

let containerEl;
let unsubscribeFns = [];

export async function render(container) {
  containerEl = container;
  
  const viewHtml = `
    <div class="duplicates-view h-full">
      <div class="duplicates-header">
        <div>
          <h2>Duplicate Formats</h2>
          <p class="text-secondary mt-1 text-sm">Manage tracks that exist in multiple audio formats</p>
        </div>
        <div class="flex items-center gap-4">
          <div class="global-format-pref">
            <label for="global-pref-select">Global Preference:</label>
            <select id="global-pref-select" class="select">
              <option value="">Auto (Best Quality)</option>
              <option value="flac">FLAC</option>
              <option value="wav">WAV</option>
              <option value="ogg">OGG</option>
              <option value="aac">AAC</option>
              <option value="mp3">MP3</option>
              <option value="m4a">M4A</option>
            </select>
          </div>
          <button class="btn btn-secondary" id="btn-detect-duplicates">
            <span class="menu-icon">🔄</span> Scan for Duplicates
          </button>
        </div>
      </div>
      
      <div class="duplicates-stats" id="duplicates-stats">
        Loading...
      </div>
      
      <div id="duplicates-list" class="flex-1 overflow-y-auto pr-2 pb-8">
        <!-- Rendered duplicate groups go here -->
      </div>
    </div>
  `;
  
  containerEl.innerHTML = viewHtml;
  
  setupEventListeners();
  await loadData();
}

export function destroy() {
  unsubscribeFns.forEach(fn => fn());
  unsubscribeFns = [];
}

function setupEventListeners() {
  document.getElementById('btn-detect-duplicates')?.addEventListener('click', async () => {
    try {
      const stats = document.getElementById('duplicates-stats');
      if (stats) stats.textContent = 'Scanning library for duplicates...';
      
      const groups = await api.detectDuplicates();
      setState('duplicates.groups', groups);
      renderGroups();
    } catch (e) {
      console.error('Failed to detect duplicates:', e);
    }
  });

  const prefSelect = document.getElementById('global-pref-select');
  if (prefSelect) {
    prefSelect.addEventListener('change', async (e) => {
      const format = e.target.value;
      try {
        await api.setGlobalFormatPreference(format);
        setState('duplicates.globalPreference', format);
        
        // Changing global preference might change which track is preferred in each group,
        // so we re-fetch groups to get updated preferred_track_id if we want backend logic to run,
        // or just re-render and let frontend evaluate it. For simplicity, just re-render.
        renderGroups();
      } catch (e) {
        console.error('Failed to set global preference:', e);
      }
    });
  }

  // Handle cross-component events
  document.addEventListener('run-duplicate-detection', () => {
    document.getElementById('btn-detect-duplicates')?.click();
  });
}

async function loadData() {
  try {
    const globalPref = await api.getSetting('global_format_preference');
    if (globalPref) {
      setState('duplicates.globalPreference', globalPref);
      const prefSelect = document.getElementById('global-pref-select');
      if (prefSelect) prefSelect.value = globalPref;
    }
    
    const groups = await api.getDuplicateGroups();
    setState('duplicates.groups', groups);
    renderGroups();
  } catch (e) {
    console.error('Failed to load duplicates:', e);
  }
}

function renderGroups() {
  const groups = getState('duplicates.groups') || [];
  const listEl = document.getElementById('duplicates-list');
  const statsEl = document.getElementById('duplicates-stats');
  
  if (!listEl || !statsEl) return;
  
  const totalTracks = groups.reduce((acc, g) => acc + g.tracks.length, 0);
  const redundantTracks = totalTracks - groups.length;
  
  if (groups.length === 0) {
    statsEl.textContent = 'No duplicates found.';
    listEl.innerHTML = `
      <div class="empty-state">
        <svg class="empty-state-icon" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.5">
          <circle cx="12" cy="12" r="10"/>
          <path d="M8 12h8"/>
        </svg>
        <h3>No duplicates found</h3>
        <p>Your library is perfectly clean! No multiple formats of the same song were detected.</p>
      </div>
    `;
    return;
  }
  
  statsEl.innerHTML = `Found <strong>${groups.length}</strong> unique songs with <strong>${redundantTracks}</strong> redundant files across formats.`;
  
  listEl.innerHTML = '';
  
  groups.forEach(group => {
    const groupEl = document.createElement('div');
    groupEl.className = 'duplicate-group mb-4';
    
    // Sort tracks by format quality roughly
    const sortedTracks = [...group.tracks].sort((a, b) => {
      // Just visual sorting, actual logic is in Rust
      return (b.bitrate || 0) - (a.bitrate || 0);
    });
    
    // Determine preferred track
    let preferredId = group.preferred_track_id;
    const globalPref = getState('duplicates.globalPreference');
    
    // If no explicit group preference but global preference exists, find it
    if (!preferredId && globalPref) {
      const preferredTrack = group.tracks.find(t => t.format === globalPref);
      if (preferredTrack) {
        preferredId = preferredTrack.id;
      }
    }
    
    // If still no preference, fallback to Rust's auto-selection which was set during detection
    
    let variantsHtml = '';
    sortedTracks.forEach(track => {
      const isPreferred = track.id === preferredId;
      const cardClass = isPreferred ? 'variant-card preferred' : 'variant-card';
      
      variantsHtml += `
        <div class="${cardClass}" data-track-id="${track.id}" data-group-id="${group.id}">
          <div class="variant-header">
            <span class="badge badge-format badge-${track.format}">${track.format.toUpperCase()}</span>
            ${isPreferred ? '<span class="badge badge-preferred">Will Sync</span>' : ''}
          </div>
          <div class="mt-2">
            <div class="variant-detail" title="File path: ${track.file_path}">
              📁 <span style="text-overflow: ellipsis; overflow: hidden; white-space: nowrap;">${getFilename(track.file_path)}</span>
            </div>
            <div class="variant-detail mt-1">
              🎵 <span>${Math.round((track.bitrate || 0) / 1000)} kbps • ${formatBytes(track.file_size)}</span>
            </div>
          </div>
        </div>
      `;
    });
    
    groupEl.innerHTML = `
      <div class="duplicate-group-header">
        <div>
          <div class="duplicate-group-title">${group.canonical_title || 'Unknown Title'}</div>
          <div class="duplicate-group-artist">${group.canonical_artist || 'Unknown Artist'}</div>
        </div>
      </div>
      <div class="duplicate-variants">
        ${variantsHtml}
      </div>
    `;
    
    listEl.appendChild(groupEl);
  });
  
  // Attach click handlers to variant cards
  listEl.querySelectorAll('.variant-card').forEach(card => {
    card.addEventListener('click', async (e) => {
      const groupId = e.currentTarget.dataset.groupId;
      const trackId = e.currentTarget.dataset.trackId;
      
      try {
        await api.setFormatPreference(groupId, trackId);
        
        // Update local state without full reload
        const currentGroups = getState('duplicates.groups');
        const updatedGroups = currentGroups.map(g => {
          if (g.id === groupId) {
            return { ...g, preferred_track_id: trackId };
          }
          return g;
        });
        
        setState('duplicates.groups', updatedGroups);
        renderGroups();
      } catch (err) {
        console.error('Failed to set preference:', err);
      }
    });
  });
}

function getFilename(path) {
  if (!path) return 'Unknown';
  const parts = path.split(/[/\\]/);
  return parts[parts.length - 1];
}
