import { api } from '../api.js';
import { getState, setState, subscribe } from '../state.js';
import { toggleTheme } from '../theme.js';
import { navigate } from '../router.js';
import { showModal, createElement } from '../utils.js';

export function initMenuBar() {
  // Dropdown toggles
  document.querySelectorAll('.menu-item').forEach(item => {
    item.addEventListener('click', (e) => {
      // Don't close if clicking inside the dropdown
      if (e.target.closest('.menu-dropdown')) return;
      
      const wasOpen = item.classList.contains('open');
      
      // Close all other dropdowns
      document.querySelectorAll('.menu-item').forEach(i => i.classList.remove('open'));
      
      if (!wasOpen) {
        item.classList.add('open');
      }
    });
  });

  // Close dropdowns on outside click
  document.addEventListener('click', (e) => {
    if (!e.target.closest('.menu-item')) {
      document.querySelectorAll('.menu-item').forEach(i => i.classList.remove('open'));
    }
  });

  // ── File Menu Actions ────────────────────────────────────────

  document.getElementById('menu-add-folder')?.addEventListener('click', async () => {
    try {
      const { open } = await import('@tauri-apps/plugin-dialog');
      const selectedPath = await open({
        directory: true,
        multiple: false,
        title: 'Select Music Folder',
      });
      
      if (selectedPath) {
        // Show scan overlay is handled by Rust emitting events
        await api.addLibraryFolder(selectedPath);
        loadLibraryFolders();
      }
    } catch (e) {
      console.error('Failed to add folder:', e);
      showModal('Error', `Failed to add folder: ${e}`);
    }
  });

  document.getElementById('menu-rescan')?.addEventListener('click', async () => {
    try {
      await api.rescanLibrary();
    } catch (e) {
      console.error('Failed to rescan library:', e);
      showModal('Error', `Failed to rescan library: ${e}`);
    }
  });

  document.getElementById('menu-exit')?.addEventListener('click', async () => {
    try {
      const { exit } = await import('@tauri-apps/plugin-process');
      await exit(0);
    } catch (e) {
      // Fallback if plugin not available
      window.close();
    }
  });

  // ── Tools Menu Actions ───────────────────────────────────────

  document.getElementById('menu-duplicates')?.addEventListener('click', () => {
    navigate('duplicates');
  });

  document.getElementById('menu-detect-duplicates')?.addEventListener('click', async () => {
    navigate('duplicates');
    document.dispatchEvent(new CustomEvent('run-duplicate-detection'));
  });

  // ── View Menu Actions ────────────────────────────────────────

  document.getElementById('menu-toggle-theme')?.addEventListener('click', () => {
    toggleTheme();
  });

  document.getElementById('menu-toggle-sidebar')?.addEventListener('click', () => {
    const sidebar = document.getElementById('sidebar');
    const isCollapsed = sidebar.classList.toggle('collapsed');
    setState('ui.sidebarCollapsed', isCollapsed);
  });

  // ── Help Menu Actions ────────────────────────────────────────

  document.getElementById('menu-about')?.addEventListener('click', () => {
    showModal('About SimpleMusicSync', `
      <div style="display: flex; flex-direction: column; align-items: center; gap: 16px; margin-bottom: 16px;">
        <svg width="48" height="48" viewBox="0 0 24 24" fill="none" stroke="var(--accent)" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">
          <path d="M9 18V5l12-2v13"/>
          <circle cx="6" cy="18" r="3"/>
          <circle cx="18" cy="16" r="3"/>
        </svg>
        <div style="text-align: center;">
          <h3 style="margin-bottom: 4px;">SimpleMusicSync v1.0.0</h3>
          <p style="color: var(--text-secondary); font-size: 13px;">A cross-platform music player and library-to-device syncer.</p>
        </div>
      </div>
      <p style="font-size: 13px; color: var(--text-tertiary);">Powered by Tauri, Rust, and Vanilla JS.</p>
    `);
  });

  document.getElementById('menu-shortcuts')?.addEventListener('click', () => {
    showModal('Keyboard Shortcuts', `
      <table style="width: 100%; border-collapse: collapse; margin-top: 16px;">
        <tbody>
          <tr>
            <td style="padding: 8px 0; border-bottom: 1px solid var(--border-subtle);">Play/Pause</td>
            <td style="padding: 8px 0; text-align: right; border-bottom: 1px solid var(--border-subtle);"><kbd style="background: var(--bg-tertiary); padding: 2px 6px; border-radius: 4px; font-family: var(--font-mono); font-size: 11px;">Space</kbd></td>
          </tr>
          <tr>
            <td style="padding: 8px 0; border-bottom: 1px solid var(--border-subtle);">Next Track</td>
            <td style="padding: 8px 0; text-align: right; border-bottom: 1px solid var(--border-subtle);"><kbd style="background: var(--bg-tertiary); padding: 2px 6px; border-radius: 4px; font-family: var(--font-mono); font-size: 11px;">Ctrl</kbd> + <kbd style="background: var(--bg-tertiary); padding: 2px 6px; border-radius: 4px; font-family: var(--font-mono); font-size: 11px;">Right</kbd></td>
          </tr>
          <tr>
            <td style="padding: 8px 0; border-bottom: 1px solid var(--border-subtle);">Previous Track</td>
            <td style="padding: 8px 0; text-align: right; border-bottom: 1px solid var(--border-subtle);"><kbd style="background: var(--bg-tertiary); padding: 2px 6px; border-radius: 4px; font-family: var(--font-mono); font-size: 11px;">Ctrl</kbd> + <kbd style="background: var(--bg-tertiary); padding: 2px 6px; border-radius: 4px; font-family: var(--font-mono); font-size: 11px;">Left</kbd></td>
          </tr>
          <tr>
            <td style="padding: 8px 0; border-bottom: 1px solid var(--border-subtle);">Volume Up/Down</td>
            <td style="padding: 8px 0; text-align: right; border-bottom: 1px solid var(--border-subtle);"><kbd style="background: var(--bg-tertiary); padding: 2px 6px; border-radius: 4px; font-family: var(--font-mono); font-size: 11px;">Ctrl</kbd> + <kbd style="background: var(--bg-tertiary); padding: 2px 6px; border-radius: 4px; font-family: var(--font-mono); font-size: 11px;">Up/Down</kbd></td>
          </tr>
        </tbody>
      </table>
    `);
  });

  // ── Global Keyboard Shortcuts ─────────────────────────────────
  
  window.addEventListener('keydown', (e) => {
    // Don't trigger shortcuts when typing in inputs
    if (e.target.tagName === 'INPUT' || e.target.tagName === 'TEXTAREA') {
      return;
    }
    
    // Space: Play/Pause
    if (e.code === 'Space') {
      e.preventDefault();
      const state = getState('player');
      if (state.isPlaying) {
        api.playerPause();
      } else if (state.currentTrack) {
        api.playerResume();
      }
    }
    
    // Media Keys (usually handled by OS, but good fallback)
    if (e.code === 'MediaPlayPause') {
      const state = getState('player');
      if (state.isPlaying) api.playerPause(); else api.playerResume();
    }
    
    if (e.code === 'MediaTrackNext') {
      api.playerNext();
    }
    
    if (e.code === 'MediaTrackPrevious') {
      api.playerPrev();
    }
  });

  // Initialize library folders on start
  loadLibraryFolders();
  
  // Add sidebar "Add Folder" button
  document.getElementById('btn-add-folder')?.addEventListener('click', () => {
    document.getElementById('menu-add-folder').click();
  });
}

/**
 * Load and display library folders in the sidebar.
 */
export async function loadLibraryFolders() {
  try {
    const folders = await api.getLibraryFolders();
    setState('library.folders', folders);
    
    const listEl = document.getElementById('library-folders-list');
    if (!listEl) return;
    
    listEl.innerHTML = '';
    
    if (folders.length === 0) {
      listEl.innerHTML = '<div style="font-size: 11px; color: var(--text-tertiary); padding: 4px 8px;">No folders added</div>';
      return;
    }
    
    folders.forEach(folder => {
      // Get the last directory name for display
      const parts = folder.split(/[/\\]/);
      const name = parts[parts.length - 1] || folder;
      
      const itemEl = createElement('div', {
        classes: ['folder-item'],
        attrs: { title: folder }
      });
      
      const iconEl = createElement('span', { text: '📁' });
      const nameEl = createElement('span', { text: name, attrs: { style: 'flex: 1; overflow: hidden; text-overflow: ellipsis;' } });
      
      const removeBtn = createElement('button', {
        classes: ['remove-folder'],
        attrs: { title: 'Remove Folder' },
        text: '×',
        onlick: async (e) => {
          e.stopPropagation();
          showModal('Remove Folder', `Are you sure you want to remove ${name} from your library? (Files will not be deleted)`, 'confirm', async () => {
            await api.removeLibraryFolder(folder);
            loadLibraryFolders();
            // Trigger a refresh of the library view
            document.dispatchEvent(new CustomEvent('library-needs-refresh'));
          });
        }
      });
      
      itemEl.appendChild(iconEl);
      itemEl.appendChild(nameEl);
      itemEl.appendChild(removeBtn);
      
      listEl.appendChild(itemEl);
    });
  } catch (e) {
    console.error('Failed to load library folders:', e);
  }
}
