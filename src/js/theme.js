import { setState, getState, subscribe } from './state.js';
import { api } from './api.js';

/**
 * Initialize theme management.
 */
export async function initTheme() {
  // Try to get theme from backend settings first
  try {
    const savedTheme = await api.getSetting('theme');
    if (savedTheme) {
      setState('theme', savedTheme);
      applyTheme(savedTheme);
    } else {
      // Fallback to localStorage or OS preference
      const localTheme = localStorage.getItem('theme');
      if (localTheme) {
        setState('theme', localTheme);
        applyTheme(localTheme);
      } else if (window.matchMedia && window.matchMedia('(prefers-color-scheme: light)').matches) {
        setState('theme', 'light');
        applyTheme('light');
      } else {
        // Default to dark
        applyTheme('dark');
      }
    }
  } catch (e) {
    console.error('Failed to init theme:', e);
  }

  // Subscribe to theme state changes
  subscribe('theme', (newTheme) => {
    applyTheme(newTheme);
    localStorage.setItem('theme', newTheme);
    api.setSetting('theme', newTheme).catch(console.error);
  });
}

/**
 * Apply theme to the DOM.
 */
function applyTheme(theme) {
  document.documentElement.setAttribute('data-theme', theme);
}

/**
 * Toggle between light and dark modes.
 */
export function toggleTheme() {
  const currentTheme = getState('theme');
  const newTheme = currentTheme === 'dark' ? 'light' : 'dark';
  setState('theme', newTheme);
}
