/**
 * Lightweight reactive state manager with pub/sub.
 * Each state slice can have multiple subscribers that are notified on change.
 */

const state = {
  library: {
    tracks: [],
    filteredTracks: [],
    searchQuery: '',
    sortBy: 'title',
    sortDir: 'asc',
    activeTab: 'all', // all | artists | albums | genres
    folders: [],
    isScanning: false,
  },
  player: {
    currentTrack: null,
    queue: [],
    queueIndex: 0,
    positionMs: 0,
    durationMs: 0,
    volume: 0.7,
    isPlaying: false,
    shuffle: false,
    repeatMode: 'off', // off | one | all
  },
  duplicates: {
    groups: [],
    globalPreference: null,
  },
  playlists: {
    list: [],
    activePlaylist: null,
  },
  devices: {
    list: [],
    selectedDevice: null,
    syncInProgress: false,
    syncProgress: null,
    syncHistory: [],
  },
  theme: localStorage.getItem('theme') || 'dark',
  ui: {
    activeView: 'library',
    sidebarCollapsed: false,
    queueOpen: false,
  },
};

const subscribers = new Map();

/**
 * Subscribe to changes on a state path.
 * @param {string} path - Dot-separated path, e.g. "player.isPlaying"
 * @param {Function} callback - Called with (newValue, path)
 * @returns {Function} unsubscribe function
 */
export function subscribe(path, callback) {
  if (!subscribers.has(path)) {
    subscribers.set(path, new Set());
  }
  subscribers.get(path).add(callback);
  return () => subscribers.get(path)?.delete(callback);
}

/**
 * Get a value from state by dot-path.
 * @param {string} path
 */
export function getState(path) {
  return path.split('.').reduce((obj, key) => obj?.[key], state);
}

/**
 * Set a value in state by dot-path and notify subscribers.
 * @param {string} path
 * @param {*} value
 */
export function setState(path, value) {
  const keys = path.split('.');
  let obj = state;

  for (let i = 0; i < keys.length - 1; i++) {
    obj = obj[keys[i]];
  }

  const lastKey = keys[keys.length - 1];
  const oldValue = obj[lastKey];

  if (oldValue === value) return;

  obj[lastKey] = value;

  // Notify subscribers at this path and all parent paths
  let currentPath = '';
  for (const key of keys) {
    currentPath = currentPath ? `${currentPath}.${key}` : key;
    const subs = subscribers.get(currentPath);
    if (subs) {
      const val = getState(currentPath);
      subs.forEach(cb => {
        try {
          cb(val, currentPath);
        } catch (e) {
          console.error('State subscriber error:', e);
        }
      });
    }
  }
}

/**
 * Batch update multiple state values.
 * @param {Object} updates - { path: value, ... }
 */
export function batchUpdate(updates) {
  const affectedPaths = new Set();

  for (const [path, value] of Object.entries(updates)) {
    const keys = path.split('.');
    let obj = state;

    for (let i = 0; i < keys.length - 1; i++) {
      obj = obj[keys[i]];
    }

    obj[keys[keys.length - 1]] = value;

    // Collect all affected paths
    let currentPath = '';
    for (const key of keys) {
      currentPath = currentPath ? `${currentPath}.${key}` : key;
      affectedPaths.add(currentPath);
    }
  }

  // Notify all affected subscribers
  for (const path of affectedPaths) {
    const subs = subscribers.get(path);
    if (subs) {
      const val = getState(path);
      subs.forEach(cb => {
        try {
          cb(val, path);
        } catch (e) {
          console.error('State subscriber error:', e);
        }
      });
    }
  }
}

export default state;
