import { initTheme } from './theme.js';
import { initEventListeners } from './events.js';
import { initRouter } from './router.js';
import { initMenuBar } from './components/menu-bar.js';
import { initMiniPlayer } from './components/mini-player.js';
import { api } from './api.js';

/**
 * Main application entry point.
 */
async function bootstrap() {
  try {
    // 1. Initialize Theme
    await initTheme();
    
    // 2. Setup Tauri Backend Listeners
    await initEventListeners();
    
    // 3. Initialize Shared Components
    initMenuBar();
    await initMiniPlayer();
    
    // 4. Initialize Router (loads initial view)
    initRouter();
    
    // Remove loading class if we had one on body
    document.body.classList.remove('loading');
    
    console.log('SimpleMusicSync Initialized Successfully');
  } catch (e) {
    console.error('Failed to initialize application:', e);
    
    // Show fatal error
    document.getElementById('app').innerHTML = `
      <div class="empty-state h-full">
        <h3 class="text-error mb-2">Failed to start SimpleMusicSync</h3>
        <p class="text-secondary mb-4">${e.message || e}</p>
        <button class="btn btn-secondary" onclick="window.location.reload()">Reload</button>
      </div>
    `;
  }
}

// Start application when DOM is ready
if (document.readyState === 'loading') {
  document.addEventListener('DOMContentLoaded', bootstrap);
} else {
  bootstrap();
}

// Handle unhandled errors to prevent app crash silently
window.addEventListener('unhandledrejection', (e) => {
  console.error('Unhandled Promise Rejection:', e.reason);
});
