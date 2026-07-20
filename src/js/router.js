import { setState, subscribe } from './state.js';

// Import views
import * as LibraryView from './views/library.js';
import * as PlaylistsView from './views/playlists.js';
import * as DevicesView from './views/devices.js';
import * as NowPlayingView from './views/now-playing.js';
import * as DuplicatesView from './views/duplicates.js';

const routes = {
  'library': LibraryView,
  'playlists': PlaylistsView,
  'devices': DevicesView,
  'now-playing': NowPlayingView,
  'duplicates': DuplicatesView,
};

let currentView = null;

/**
 * Initialize the simple hash-based router.
 */
export function initRouter() {
  // Handle navigation clicks in sidebar
  document.querySelectorAll('.nav-item').forEach(nav => {
    nav.addEventListener('click', (e) => {
      const view = e.currentTarget.dataset.view;
      navigate(view);
    });
  });

  // Handle browser back/forward
  window.addEventListener('hashchange', handleHashChange);

  // Subscribe to UI state changes to update active nav state
  subscribe('ui.activeView', (view) => {
    document.querySelectorAll('.nav-item').forEach(nav => {
      nav.classList.toggle('active', nav.dataset.view === view);
    });
  });

  // Trigger initial route
  handleHashChange();
}

/**
 * Navigate to a specific view.
 */
export function navigate(view) {
  window.location.hash = view;
}

/**
 * Handle URL hash changes.
 */
async function handleHashChange() {
  let view = window.location.hash.substring(1) || 'library';
  
  if (!routes[view]) {
    view = 'library';
  }
  
  // Clean up current view
  if (currentView && currentView.destroy) {
    currentView.destroy();
  }
  
  setState('ui.activeView', view);
  
  const contentEl = document.getElementById('content');
  
  // Add enter animation class
  contentEl.className = 'content view-enter';
  
  // Render new view
  const viewModule = routes[view];
  if (viewModule && viewModule.render) {
    contentEl.innerHTML = '';
    await viewModule.render(contentEl);
    currentView = viewModule;
  }
  
  // Remove animation class after it completes
  setTimeout(() => {
    contentEl.classList.remove('view-enter');
  }, 300);
}
