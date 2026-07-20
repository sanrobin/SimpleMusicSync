import { api } from '../api.js';
import { getState, setState, subscribe } from '../state.js';
import { showModal } from '../utils.js';

let containerEl;
let unsubscribeFns = [];

export async function render(container) {
  containerEl = container;
  
  const viewHtml = `
    <div class="playlists-view h-full">
      <div class="playlists-header">
        <h2>Playlists</h2>
        <button class="btn btn-primary" id="btn-create-playlist">
          + Create Playlist
        </button>
      </div>
      
      <div id="playlists-grid" class="playlists-grid flex-1 overflow-y-auto pb-8 mt-6">
        <!-- Rendered playlists go here -->
      </div>
    </div>
  `;
  
  containerEl.innerHTML = viewHtml;
  
  setupEventListeners();
  await loadPlaylists();
}

export function destroy() {
  unsubscribeFns.forEach(fn => fn());
  unsubscribeFns = [];
}

function setupEventListeners() {
  document.getElementById('btn-create-playlist')?.addEventListener('click', () => {
    showModal('Coming Soon', 'Playlist creation and management will be available in the next update.');
  });
}

async function loadPlaylists() {
  try {
    const playlists = await api.getPlaylists();
    setState('playlists.list', playlists);
    renderPlaylists();
  } catch (e) {
    console.error('Failed to load playlists:', e);
  }
}

function renderPlaylists() {
  const playlists = getState('playlists.list') || [];
  const gridEl = document.getElementById('playlists-grid');
  
  if (!gridEl) return;
  
  if (playlists.length === 0) {
    gridEl.innerHTML = `
      <div class="empty-state" style="grid-column: 1 / -1;">
        <svg class="empty-state-icon" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.5">
          <line x1="8" y1="6" x2="21" y2="6"/>
          <line x1="8" y1="12" x2="21" y2="12"/>
          <line x1="8" y1="18" x2="21" y2="18"/>
          <line x1="3" y1="6" x2="3.01" y2="6"/>
          <line x1="3" y1="12" x2="3.01" y2="12"/>
          <line x1="3" y1="18" x2="3.01" y2="18"/>
        </svg>
        <h3>No playlists yet</h3>
        <p>Create your first playlist to start organizing your music.</p>
        <button class="btn btn-primary mt-4" onclick="document.getElementById('btn-create-playlist').click()">Create Playlist</button>
      </div>
    `;
    return;
  }
  
  // Render playlist cards
  gridEl.innerHTML = '';
  
  playlists.forEach(playlist => {
    const card = document.createElement('div');
    card.className = 'playlist-card hover-lift';
    card.innerHTML = `
      <div class="playlist-card-icon">
        <svg width="24" height="24" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2">
          <polygon points="5 3 19 12 5 21 5 3"/>
        </svg>
      </div>
      <div class="playlist-card-name">${playlist.name}</div>
      <div class="playlist-card-meta">${playlist.track_ids.length} tracks</div>
    `;
    
    card.addEventListener('click', () => {
      showModal('Playlist Details', `Viewing and editing playlists will be supported in the next update. Playlist: ${playlist.name}`);
    });
    
    gridEl.appendChild(card);
  });
}
