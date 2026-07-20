import { api } from '../api.js';
import { getState, setState, subscribe } from '../state.js';
import { VirtualScroller } from '../virtual-scroll.js';
import { formatTime, createElement, debounce } from '../utils.js';

let containerEl;
let virtualScroller;
let unsubscribeFns = [];

export async function render(container) {
  containerEl = container;
  
  // Create view structure
  const viewHtml = `
    <div class="library-view h-full">
      <div class="library-header">
        <h2>Library</h2>
        <div class="library-toolbar">
          <input type="text" id="library-search" class="input search-input library-search" placeholder="Search tracks, artists, albums..." />
          <div class="library-stats" id="library-stats">0 tracks</div>
        </div>
      </div>
      
      <div class="tabs" id="library-tabs">
        <button class="tab active" data-tab="tracks">Tracks</button>
        <button class="tab" data-tab="albums">Albums</button>
        <button class="tab" data-tab="artists">Artists</button>
      </div>
      
      <div class="library-table-container flex-1 relative" id="library-content-area">
        <table class="track-table w-full">
          <thead>
            <tr>
              <th data-sort="title" class="w-1/3">Title</th>
              <th data-sort="artist" class="w-1/4">Artist</th>
              <th data-sort="album" class="w-1/4">Album</th>
              <th data-sort="duration_ms" class="w-24 text-right">Time</th>
              <th data-sort="format" class="w-20">Format</th>
            </tr>
          </thead>
          <tbody id="track-list-body">
            <!-- Virtual scroller injects here -->
          </tbody>
        </table>
      </div>
    </div>
  `;
  
  containerEl.innerHTML = viewHtml;
  
  // Setup event listeners
  setupEventListeners();
  
  // Load data
  await loadData();
  
  // Setup subscriptions
  setupSubscriptions();
}

export function destroy() {
  if (virtualScroller) {
    virtualScroller.destroy();
    virtualScroller = null;
  }
  
  unsubscribeFns.forEach(fn => fn());
  unsubscribeFns = [];
}

async function loadData() {
  try {
    const tracks = await api.getAllTracks();
    setState('library.tracks', tracks);
    applyFiltersAndSort();
  } catch (e) {
    console.error('Failed to load library:', e);
  }
}

function setupEventListeners() {
  // Search
  const searchInput = document.getElementById('library-search');
  if (searchInput) {
    searchInput.value = getState('library.searchQuery') || '';
    
    searchInput.addEventListener('input', debounce((e) => {
      setState('library.searchQuery', e.target.value.trim());
      applyFiltersAndSort();
    }, 300));
  }
  
  // Sort headers
  document.querySelectorAll('th[data-sort]').forEach(th => {
    th.addEventListener('click', (e) => {
      const sortBy = e.currentTarget.dataset.sort;
      const currentSortBy = getState('library.sortBy');
      let sortDir = getState('library.sortDir');
      
      if (currentSortBy === sortBy) {
        sortDir = sortDir === 'asc' ? 'desc' : 'asc';
      } else {
        sortDir = 'asc';
      }
      
      setState('library.sortBy', sortBy);
      setState('library.sortDir', sortDir);
      
      // Update UI
      document.querySelectorAll('th[data-sort]').forEach(el => {
        el.classList.remove('sorted');
        el.textContent = el.textContent.replace(/ [↑↓]$/, '');
      });
      
      e.currentTarget.classList.add('sorted');
      e.currentTarget.textContent += sortDir === 'asc' ? ' ↑' : ' ↓';
      
      applyFiltersAndSort();
    });
  });
  
  // Global refresh event from menu
  document.addEventListener('library-needs-refresh', () => {
    loadData();
  });
}

function setupSubscriptions() {
  unsubscribeFns.push(
    subscribe('player.currentTrack', (track) => {
      // Re-render visible items to update "playing" highlight
      if (virtualScroller) {
        virtualScroller.render(true);
      }
    })
  );
}

function applyFiltersAndSort() {
  const allTracks = getState('library.tracks') || [];
  const query = (getState('library.searchQuery') || '').toLowerCase();
  const sortBy = getState('library.sortBy') || 'title';
  const sortDir = getState('library.sortDir') || 'asc';
  
  // Filter
  let filtered = allTracks;
  if (query) {
    filtered = allTracks.filter(t => 
      (t.title && t.title.toLowerCase().includes(query)) ||
      (t.artist && t.artist.toLowerCase().includes(query)) ||
      (t.album && t.album.toLowerCase().includes(query))
    );
  }
  
  // Sort
  filtered.sort((a, b) => {
    let valA = a[sortBy];
    let valB = b[sortBy];
    
    // Handle nulls
    if (valA === null || valA === undefined) valA = '';
    if (valB === null || valB === undefined) valB = '';
    
    // Case insensitive string comparison
    if (typeof valA === 'string') valA = valA.toLowerCase();
    if (typeof valB === 'string') valB = valB.toLowerCase();
    
    if (valA < valB) return sortDir === 'asc' ? -1 : 1;
    if (valA > valB) return sortDir === 'asc' ? 1 : -1;
    return 0;
  });
  
  setState('library.filteredTracks', filtered);
  
  // Update stats
  const statsEl = document.getElementById('library-stats');
  if (statsEl) {
    statsEl.textContent = `${filtered.length} tracks`;
  }
  
  // Render Virtual Scroller
  const tbody = document.getElementById('track-list-body');
  if (tbody) {
    if (!virtualScroller) {
      virtualScroller = new VirtualScroller(document.getElementById('library-content-area'), {
        items: filtered,
        itemHeight: 36,
        renderRow: createTrackRow
      });
      // Append the virtual scroller wrapper to the tbody
      tbody.appendChild(virtualScroller.wrapper);
    } else {
      virtualScroller.setItems(filtered);
    }
  }
}

function createTrackRow(track, index) {
  const tr = document.createElement('tr');
  const currentTrackId = getState('player.currentTrack')?.id;
  
  if (track.id === currentTrackId) {
    tr.classList.add('playing');
  }
  
  // Get filename as fallback for title
  let displayTitle = track.title;
  if (!displayTitle) {
    const parts = track.file_path.split(/[/\\]/);
    displayTitle = parts[parts.length - 1];
  }
  
  tr.innerHTML = `
    <td>
      <div style="display: flex; align-items: center; gap: 8px;">
        ${track.id === currentTrackId ? '<span style="color: var(--accent);">▶</span>' : ''}
        <span style="overflow: hidden; text-overflow: ellipsis;">${displayTitle}</span>
      </div>
    </td>
    <td>${track.artist || 'Unknown Artist'}</td>
    <td>${track.album || 'Unknown Album'}</td>
    <td style="text-align: right; font-family: var(--font-mono);">${formatTime(track.duration_ms)}</td>
    <td>
      <span class="badge badge-format badge-${track.format}">${track.format.toUpperCase()}</span>
    </td>
  `;
  
  // Double click to play
  tr.addEventListener('dblclick', () => {
    const filteredTracks = getState('library.filteredTracks');
    const trackIds = filteredTracks.map(t => t.id);
    api.playerPlayTracks(trackIds, index);
  });
  
  return tr;
}
