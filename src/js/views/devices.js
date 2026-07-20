import { api } from '../api.js';
import { getState, setState, subscribe } from '../state.js';
import { formatBytes, createElement, showModal } from '../utils.js';

let containerEl;
let unsubscribeFns = [];

export async function render(container) {
  containerEl = container;
  
  const viewHtml = `
    <div class="devices-view h-full">
      <div class="devices-header">
        <div>
          <h2>Devices & Sync</h2>
          <p class="text-secondary mt-1 text-sm">Sync your library to USB and MTP devices</p>
        </div>
        <button class="btn btn-secondary" id="btn-refresh-devices">
          <span class="menu-icon">🔄</span> Refresh Devices
        </button>
      </div>
      
      <div class="grid grid-cols-1 md:grid-cols-2 lg:grid-cols-3 gap-6">
        <!-- Devices Panel -->
        <div class="col-span-1 lg:col-span-2">
          <h3 class="mb-4">Available Devices</h3>
          <div id="devices-list" class="devices-grid">
            <!-- Rendered device cards go here -->
          </div>
          
          <div class="sync-history" id="sync-history-container">
            <h3>Recent Syncs</h3>
            <div id="sync-history-list"></div>
          </div>
        </div>
        
        <!-- Sync Panel -->
        <div class="col-span-1">
          <div class="sync-panel">
            <h3>Sync Settings</h3>
            
            <div id="sync-setup-area">
              <div class="text-sm text-secondary mb-4" id="sync-device-name">
                Select a device to configure sync.
              </div>
              
              <div class="mb-4">
                <label class="block text-sm mb-1">Destination Folder</label>
                <input type="text" id="sync-dest-folder" class="input" value="Music" disabled />
              </div>
              
              <div class="mb-4">
                <label class="block text-sm mb-1">What to sync?</label>
                <div class="sync-selection">
                  <label class="checkbox-wrapper">
                    <input type="radio" name="sync-source" value="entire_library" checked disabled />
                    Entire Library
                  </label>
                  <label class="checkbox-wrapper">
                    <input type="radio" name="sync-source" value="playlists" disabled />
                    Selected Playlists
                  </label>
                </div>
              </div>
              
              <div class="sync-summary" id="sync-summary" style="display: none;">
                <div>
                  <div class="font-medium" id="sync-tracks-count">0 tracks</div>
                  <div class="text-xs text-secondary">Ready to sync</div>
                </div>
                <div class="font-mono text-right" id="sync-total-size">0 B</div>
              </div>
              
              <button class="btn btn-primary w-full" id="btn-start-sync" disabled>
                Start Sync
              </button>
            </div>
            
            <div id="sync-progress-area" class="sync-progress-section" style="display: none;">
              <h4 class="mb-2">Syncing to <span id="syncing-device-name"></span></h4>
              
              <div class="progress-bar mb-2">
                <div class="progress-fill" id="sync-progress-fill"></div>
              </div>
              
              <div class="flex justify-between text-xs mb-1">
                <span id="sync-progress-text">0%</span>
                <span id="sync-progress-bytes">0 B / 0 B</span>
              </div>
              
              <div class="sync-file-status" id="sync-file-status">Preparing...</div>
            </div>
          </div>
        </div>
      </div>
    </div>
  `;
  
  containerEl.innerHTML = viewHtml;
  
  setupEventListeners();
  setupSubscriptions();
  
  await Promise.all([
    loadDevices(),
    loadSyncHistory()
  ]);
}

export function destroy() {
  unsubscribeFns.forEach(fn => fn());
  unsubscribeFns = [];
}

function setupEventListeners() {
  document.getElementById('btn-refresh-devices')?.addEventListener('click', () => {
    loadDevices();
  });
  
  document.getElementById('btn-start-sync')?.addEventListener('click', async () => {
    const device = getState('devices.selectedDevice');
    const destFolder = document.getElementById('sync-dest-folder').value || 'Music';
    
    if (!device) return;
    
    // For V1, we sync the entire library
    const tracks = getState('library.tracks') || [];
    if (tracks.length === 0) {
      showModal('Cannot Sync', 'Your library is empty.');
      return;
    }
    
    const trackIds = tracks.map(t => t.id);
    
    // UI transition
    document.getElementById('sync-setup-area').style.display = 'none';
    document.getElementById('sync-progress-area').style.display = 'block';
    document.getElementById('syncing-device-name').textContent = device.name;
    
    try {
      await api.syncToDevice(device, trackIds, destFolder);
      // Wait a moment for events to finish before resetting UI
      setTimeout(() => {
        document.getElementById('sync-setup-area').style.display = 'block';
        document.getElementById('sync-progress-area').style.display = 'none';
        loadSyncHistory();
      }, 2000);
    } catch (e) {
      console.error('Sync failed:', e);
      showModal('Sync Error', `Sync failed: ${e}`);
      
      document.getElementById('sync-setup-area').style.display = 'block';
      document.getElementById('sync-progress-area').style.display = 'none';
    }
  });
  
  // Refresh library tracks to know how many to sync
  if (!getState('library.tracks')?.length) {
    api.getAllTracks().then(tracks => {
      setState('library.tracks', tracks);
      updateSyncSummary();
    });
  }
}

function setupSubscriptions() {
  unsubscribeFns.push(
    subscribe('devices.selectedDevice', (device) => {
      updateSyncPanel(device);
      renderDevices(); // To update selection visual
    }),
    
    subscribe('devices.syncProgress', (progress) => {
      if (!progress) return;
      
      const fill = document.getElementById('sync-progress-fill');
      const text = document.getElementById('sync-progress-text');
      const bytes = document.getElementById('sync-progress-bytes');
      const file = document.getElementById('sync-file-status');
      
      if (!fill || !text || !bytes || !file) return;
      
      let percent = 0;
      if (progress.bytes_total > 0) {
        percent = (progress.bytes_done / progress.bytes_total) * 100;
      } else if (progress.files_total > 0) {
        percent = (progress.files_done / progress.files_total) * 100;
      }
      
      fill.style.width = `${percent}%`;
      text.textContent = `${Math.round(percent)}% (${progress.files_done}/${progress.files_total})`;
      bytes.textContent = `${formatBytes(progress.bytes_done)} / ${formatBytes(progress.bytes_total)}`;
      
      if (progress.error) {
        file.textContent = `Error: ${progress.error}`;
        file.style.color = 'var(--error)';
        fill.style.background = 'var(--error)';
      } else if (progress.is_complete) {
        file.textContent = 'Sync complete!';
        file.style.color = 'var(--success)';
      } else {
        file.textContent = progress.current_file;
      }
    })
  );
}

async function loadDevices() {
  try {
    const listEl = document.getElementById('devices-list');
    if (listEl) listEl.innerHTML = '<div class="text-sm text-secondary">Scanning for devices...</div>';
    
    const devices = await api.listDevices();
    setState('devices.list', devices);
    
    // Auto-select first device if none selected
    const currentSelection = getState('devices.selectedDevice');
    if (devices.length > 0 && !currentSelection) {
      setState('devices.selectedDevice', devices[0]);
    } else if (devices.length === 0) {
      setState('devices.selectedDevice', null);
    }
    
    renderDevices();
  } catch (e) {
    console.error('Failed to load devices:', e);
  }
}

async function loadSyncHistory() {
  try {
    const history = await api.getSyncHistory();
    setState('devices.syncHistory', history);
    renderSyncHistory();
  } catch (e) {
    console.error('Failed to load sync history:', e);
  }
}

function renderDevices() {
  const devices = getState('devices.list') || [];
  const selected = getState('devices.selectedDevice');
  const listEl = document.getElementById('devices-list');
  
  if (!listEl) return;
  
  if (devices.length === 0) {
    listEl.innerHTML = `
      <div class="empty-state" style="padding: 24px; text-align: left; align-items: flex-start;">
        <h3>No devices found</h3>
        <p>Connect a USB drive or MTP device (like an Android phone) to sync your music.</p>
      </div>
    `;
    return;
  }
  
  listEl.innerHTML = '';
  
  devices.forEach(device => {
    const isSelected = selected && selected.id === device.id;
    const isMtp = device.device_type === 'Mtp';
    
    const percentUsed = device.total_space > 0 
      ? ((device.total_space - device.free_space) / device.total_space) * 100 
      : 0;
      
    const cardHtml = `
      <div class="device-card ${isSelected ? 'selected' : ''}" data-id="${device.id}">
        <div class="device-icon">
          ${isMtp ? '📱' : '💾'}
        </div>
        <div class="device-info">
          <div class="device-name">${device.name}</div>
          <div class="device-meta mb-1">${isMtp ? 'MTP Device' : 'USB Drive'} • ${device.mount_path || 'Not mounted'}</div>
          ${device.total_space > 0 ? `
            <div class="space-bar">
              <div class="space-bar-fill" style="width: ${percentUsed}%"></div>
            </div>
            <div class="text-xs text-secondary mt-1 flex justify-between">
              <span>${formatBytes(device.free_space)} free</span>
              <span>${formatBytes(device.total_space)}</span>
            </div>
          ` : '<div class="text-xs text-secondary">Capacity unknown</div>'}
        </div>
      </div>
    `;
    
    const div = document.createElement('div');
    div.innerHTML = cardHtml;
    const card = div.firstElementChild;
    
    card.addEventListener('click', () => {
      setState('devices.selectedDevice', device);
    });
    
    listEl.appendChild(card);
  });
}

function renderSyncHistory() {
  const history = getState('devices.syncHistory') || [];
  const listEl = document.getElementById('sync-history-list');
  
  if (!listEl) return;
  
  if (history.length === 0) {
    listEl.innerHTML = '<div class="text-sm text-secondary">No sync history.</div>';
    return;
  }
  
  listEl.innerHTML = '';
  
  // Show top 5
  history.slice(0, 5).forEach(record => {
    const date = new Date(record.synced_at).toLocaleString();
    const statusClass = `status-${record.status}`;
    
    const item = document.createElement('div');
    item.className = 'sync-history-item';
    item.innerHTML = `
      <div>
        <div class="font-medium">${record.device_name}</div>
        <div class="text-xs text-secondary">${date} • ${record.track_count} tracks (${formatBytes(record.total_bytes)})</div>
      </div>
      <div class="${statusClass} text-xs font-medium uppercase">${record.status}</div>
    `;
    listEl.appendChild(item);
  });
}

function updateSyncPanel(device) {
  const nameEl = document.getElementById('sync-device-name');
  const btnEl = document.getElementById('btn-start-sync');
  const destEl = document.getElementById('sync-dest-folder');
  const sourceRadios = document.querySelectorAll('input[name="sync-source"]');
  const summaryEl = document.getElementById('sync-summary');
  
  if (!nameEl || !btnEl) return;
  
  if (device) {
    nameEl.textContent = `Target: ${device.name}`;
    btnEl.disabled = false;
    destEl.disabled = false;
    sourceRadios.forEach(r => r.disabled = false);
    summaryEl.style.display = 'flex';
    
    updateSyncSummary();
  } else {
    nameEl.textContent = 'Select a device to configure sync.';
    btnEl.disabled = true;
    destEl.disabled = true;
    sourceRadios.forEach(r => r.disabled = true);
    summaryEl.style.display = 'none';
  }
}

function updateSyncSummary() {
  const tracks = getState('library.tracks') || [];
  const countEl = document.getElementById('sync-tracks-count');
  const sizeEl = document.getElementById('sync-total-size');
  
  if (countEl && sizeEl) {
    countEl.textContent = `${tracks.length} tracks`;
    const totalBytes = tracks.reduce((acc, t) => acc + (t.file_size || 0), 0);
    sizeEl.textContent = formatBytes(totalBytes);
    
    const device = getState('devices.selectedDevice');
    const btnEl = document.getElementById('btn-start-sync');
    
    if (device && device.free_space > 0 && totalBytes > device.free_space) {
      sizeEl.style.color = 'var(--error)';
      sizeEl.title = 'Not enough space on device';
      if (btnEl) btnEl.textContent = 'Insufficient Space';
    } else {
      sizeEl.style.color = '';
      sizeEl.title = '';
      if (btnEl) btnEl.textContent = 'Start Sync';
    }
  }
}
