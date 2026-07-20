import { api } from '../api.js';
import { getState, setState, subscribe } from '../state.js';
import { formatTime } from '../utils.js';

let containerEl;
let unsubscribeFns = [];
let progressInterval = null;

export async function render(container) {
  containerEl = container;
  
  const viewHtml = `
    <div class="now-playing-view h-full">
      <div class="now-playing-bg" id="now-playing-bg"></div>
      
      <div class="now-playing-content">
        <div class="now-playing-art" id="np-art">
          <svg class="placeholder-icon" width="64" height="64" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.5">
            <path d="M9 18V5l12-2v13"/>
            <circle cx="6" cy="18" r="3"/>
            <circle cx="18" cy="16" r="3"/>
          </svg>
        </div>
        
        <div class="now-playing-info">
          <div class="now-playing-title" id="np-title">No track playing</div>
          <div class="now-playing-artist" id="np-artist">—</div>
          <div class="now-playing-album" id="np-album"></div>
        </div>
        
        <div class="now-playing-seek">
          <span class="time-display" id="np-time-current">0:00</span>
          <div class="seek-bar-container">
            <div class="seek-bar-track" style="background: rgba(255,255,255,0.2);">
              <div class="seek-bar-fill" id="np-seek-fill" style="background: white;"></div>
            </div>
            <input type="range" class="seek-bar-input" id="np-seek-bar" min="0" max="100" value="0" />
          </div>
          <span class="time-display" id="np-time-total">0:00</span>
        </div>
        
        <div class="now-playing-controls">
          <button class="control-btn" id="np-btn-shuffle">
            <svg width="20" height="20" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">
              <polyline points="16 3 21 3 21 8"/>
              <line x1="4" y1="20" x2="21" y2="3"/>
              <polyline points="21 16 21 21 16 21"/>
              <line x1="15" y1="15" x2="21" y2="21"/>
              <line x1="4" y1="4" x2="9" y2="9"/>
            </svg>
          </button>
          
          <button class="control-btn" id="np-btn-prev">
            <svg width="24" height="24" viewBox="0 0 24 24" fill="currentColor">
              <path d="M6 6h2v12H6zm3.5 6l8.5 6V6z"/>
            </svg>
          </button>
          
          <button class="control-btn control-btn-play" id="np-btn-play">
            <svg width="28" height="28" viewBox="0 0 24 24" fill="currentColor" id="np-play-icon">
              <polygon points="5 3 19 12 5 21 5 3"/>
            </svg>
          </button>
          
          <button class="control-btn" id="np-btn-next">
            <svg width="24" height="24" viewBox="0 0 24 24" fill="currentColor">
              <path d="M6 18l8.5-6L6 6v12zM16 6v12h2V6h-2z"/>
            </svg>
          </button>
          
          <button class="control-btn" id="np-btn-repeat">
            <svg width="20" height="20" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">
              <polyline points="17 1 21 5 17 9"/>
              <path d="M3 11V9a4 4 0 0 1 4-4h14"/>
              <polyline points="7 23 3 19 7 15"/>
              <path d="M21 13v2a4 4 0 0 1-4 4H3"/>
            </svg>
          </button>
        </div>
      </div>
      
      <button class="btn btn-ghost" id="np-btn-queue" style="position: absolute; top: var(--space-4); right: var(--space-4); z-index: 10;">
        <svg width="20" height="20" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">
          <line x1="8" y1="6" x2="21" y2="6"/>
          <line x1="8" y1="12" x2="21" y2="12"/>
          <line x1="8" y1="18" x2="21" y2="18"/>
          <line x1="3" y1="6" x2="3.01" y2="6"/>
          <line x1="3" y1="12" x2="3.01" y2="12"/>
          <line x1="3" y1="18" x2="3.01" y2="18"/>
        </svg>
        Queue
      </button>
      
      <div class="queue-panel" id="np-queue-panel">
        <div class="flex justify-between items-center mb-4">
          <h3>Up Next</h3>
          <button class="btn btn-icon btn-ghost" id="np-btn-close-queue">×</button>
        </div>
        <div id="np-queue-list" class="flex flex-col gap-1"></div>
      </div>
    </div>
  `;
  
  containerEl.innerHTML = viewHtml;
  
  setupEventListeners();
  setupSubscriptions();
  
  // Initial render
  updateUIFromState(getState('player'));
}

export function destroy() {
  unsubscribeFns.forEach(fn => fn());
  unsubscribeFns = [];
  
  if (progressInterval) {
    clearInterval(progressInterval);
    progressInterval = null;
  }
}

function setupEventListeners() {
  document.getElementById('np-btn-play')?.addEventListener('click', () => {
    const state = getState('player');
    if (state.isPlaying) api.playerPause();
    else if (state.currentTrack) api.playerResume();
  });
  
  document.getElementById('np-btn-prev')?.addEventListener('click', () => api.playerPrev());
  document.getElementById('np-btn-next')?.addEventListener('click', () => api.playerNext());
  document.getElementById('np-btn-shuffle')?.addEventListener('click', () => api.playerToggleShuffle());
  
  document.getElementById('np-btn-repeat')?.addEventListener('click', () => {
    const currentMode = getState('player').repeatMode;
    let nextMode = 'off';
    if (currentMode === 'off') nextMode = 'all';
    else if (currentMode === 'all') nextMode = 'one';
    api.playerSetRepeat(nextMode);
  });
  
  const seekBar = document.getElementById('np-seek-bar');
  if (seekBar) {
    seekBar.addEventListener('change', (e) => {
      const state = getState('player');
      if (state.durationMs > 0) {
        const percent = parseInt(e.target.value, 10);
        const positionMs = Math.floor((percent / 100) * state.durationMs);
        api.playerSeek(positionMs);
      }
    });
  }
  
  document.getElementById('np-btn-queue')?.addEventListener('click', () => {
    const panel = document.getElementById('np-queue-panel');
    const isOpen = panel.classList.toggle('open');
    setState('ui.queueOpen', isOpen);
    if (isOpen) renderQueue();
  });
  
  document.getElementById('np-btn-close-queue')?.addEventListener('click', () => {
    document.getElementById('np-queue-panel').classList.remove('open');
    setState('ui.queueOpen', false);
  });
}

function setupSubscriptions() {
  // Rather than subscribing to every state slice individually, 
  // we use a single interval to poll state from our local store for the progress bar,
  // and subscribe to track changes for the heavy DOM updates.
  
  unsubscribeFns.push(
    subscribe('player.currentTrack', async (track) => {
      updateUIFromState(getState('player'));
      if (getState('ui.queueOpen')) renderQueue();
    }),
    
    subscribe('player.isPlaying', (isPlaying) => {
      const icon = document.getElementById('np-play-icon');
      const art = document.getElementById('np-art');
      
      if (icon) {
        icon.innerHTML = isPlaying
          ? `<rect x="6" y="4" width="4" height="16"/><rect x="14" y="4" width="4" height="16"/>`
          : `<polygon points="5 3 19 12 5 21 5 3"/>`;
      }
      
      if (art) {
        if (isPlaying) art.classList.add('is-playing');
        else art.classList.remove('is-playing');
      }
    }),
    
    subscribe('player.queue', () => {
      if (getState('ui.queueOpen')) renderQueue();
    }),
    
    subscribe('player.shuffle', (val) => {
      const btn = document.getElementById('np-btn-shuffle');
      if (btn) btn.classList.toggle('active', val);
    })
  );
  
  // Local polling for progress bar (smoother than relying on IPC events which might be 250ms)
  // We just read the local state which is updated by events.js
  progressInterval = setInterval(() => {
    const state = getState('player');
    const currentEl = document.getElementById('np-time-current');
    const barEl = document.getElementById('np-seek-fill');
    const inputEl = document.getElementById('np-seek-bar');
    
    if (currentEl) currentEl.textContent = formatTime(state.positionMs);
    
    if (state.durationMs > 0 && barEl && inputEl && document.activeElement !== inputEl) {
      const percent = (state.positionMs / state.durationMs) * 100;
      barEl.style.width = `${percent}%`;
      inputEl.value = percent;
    }
  }, 1000); // 1s is enough since events.js updates the local state
}

async function updateUIFromState(state) {
  const title = document.getElementById('np-title');
  const artist = document.getElementById('np-artist');
  const album = document.getElementById('np-album');
  const art = document.getElementById('np-art');
  const bg = document.getElementById('now-playing-bg');
  const total = document.getElementById('np-time-total');
  
  if (!title) return;
  
  if (!state.currentTrack) {
    title.textContent = 'No track playing';
    artist.textContent = '—';
    album.textContent = '';
    bg.style.backgroundImage = 'none';
    art.innerHTML = `
      <svg class="placeholder-icon" width="64" height="64" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.5">
        <path d="M9 18V5l12-2v13"/>
        <circle cx="6" cy="18" r="3"/>
        <circle cx="18" cy="16" r="3"/>
      </svg>
    `;
    return;
  }
  
  const t = state.currentTrack;
  
  // Title with marquee if too long
  const displayTitle = t.title || getFilename(t.file_path);
  if (displayTitle.length > 30) {
    title.innerHTML = `<div class="marquee"><span class="marquee-text">${displayTitle}</span></div>`;
  } else {
    title.textContent = displayTitle;
  }
  
  artist.textContent = t.artist || 'Unknown Artist';
  album.textContent = t.album || '';
  total.textContent = formatTime(t.duration_ms);
  
  if (t.has_album_art) {
    try {
      const artBase64 = await api.getAlbumArt(t.file_path);
      if (artBase64) {
        art.innerHTML = `<img src="${artBase64}" alt="Album Art" />`;
        bg.style.backgroundImage = `url(${artBase64})`;
      }
    } catch (e) {}
  } else {
    art.innerHTML = `
      <svg class="placeholder-icon" width="64" height="64" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.5">
        <path d="M9 18V5l12-2v13"/>
        <circle cx="6" cy="18" r="3"/>
        <circle cx="18" cy="16" r="3"/>
      </svg>
    `;
    bg.style.backgroundImage = 'none';
  }
}

function renderQueue() {
  const queue = getState('player.queue') || [];
  const currentIndex = getState('player.queueIndex') || 0;
  const listEl = document.getElementById('np-queue-list');
  
  if (!listEl) return;
  
  listEl.innerHTML = '';
  
  if (queue.length === 0) {
    listEl.innerHTML = '<div class="text-sm text-secondary p-2">Queue is empty</div>';
    return;
  }
  
  // Show a slice of the queue around current track
  const start = Math.max(0, currentIndex - 5);
  const end = Math.min(queue.length, currentIndex + 20);
  
  for (let i = start; i < end; i++) {
    const track = queue[i];
    const isCurrent = i === currentIndex;
    
    const displayTitle = track.title || getFilename(track.file_path);
    
    const item = document.createElement('div');
    item.className = `queue-item ${isCurrent ? 'active' : ''}`;
    item.innerHTML = `
      ${isCurrent ? '<span style="color: var(--accent); font-size: 10px;">▶</span>' : `<span class="text-xs text-tertiary w-4 text-right">${i + 1}</span>`}
      <div class="queue-item-info">
        <div class="queue-item-title">${displayTitle}</div>
        <div class="queue-item-artist">${track.artist || 'Unknown Artist'}</div>
      </div>
      <div class="text-xs text-tertiary">${formatTime(track.duration_ms)}</div>
    `;
    
    item.addEventListener('dblclick', () => {
      api.playerPlayTracks(queue.map(t => t.id), i);
    });
    
    listEl.appendChild(item);
  }
}

function getFilename(path) {
  if (!path) return 'Unknown';
  const parts = path.split(/[/\\]/);
  return parts[parts.length - 1];
}
