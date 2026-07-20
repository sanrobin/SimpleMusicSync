import { api } from '../api.js';
import { getState, subscribe } from '../state.js';
import { navigate } from '../router.js';

export async function initMiniPlayer() {
  const elements = {
    playPauseBtn: document.getElementById('btn-play-pause'),
    playPauseIcon: document.getElementById('play-pause-icon'),
    prevBtn: document.getElementById('btn-prev'),
    nextBtn: document.getElementById('btn-next'),
    shuffleBtn: document.getElementById('btn-shuffle'),
    repeatBtn: document.getElementById('btn-repeat'),
    volumeBtn: document.getElementById('btn-volume'),
    volumeIcon: document.getElementById('volume-icon'),
    volumeSlider: document.getElementById('volume-slider'),
    seekBar: document.getElementById('seek-bar'),
    title: document.getElementById('mini-player-title'),
    artist: document.getElementById('mini-player-artist'),
    art: document.getElementById('mini-player-art'),
  };

  if (!elements.playPauseBtn) return;

  // ── Initialization from State ─────────────────────────────────
  
  try {
    const initialState = await api.playerGetState();
    
    // Set initial volume
    if (initialState.volume !== undefined) {
      elements.volumeSlider.value = initialState.volume * 100;
      updateVolumeIcon(initialState.volume, elements.volumeIcon);
    }
    
    // Set initial repeat/shuffle modes
    updateShuffleBtn(initialState.shuffle, elements.shuffleBtn);
    updateRepeatBtn(initialState.repeat_mode, elements.repeatBtn);
    
  } catch (e) {
    console.error('Failed to get initial player state:', e);
  }

  // ── Event Listeners ──────────────────────────────────────────

  elements.playPauseBtn.addEventListener('click', () => {
    const state = getState('player');
    if (state.isPlaying) {
      api.playerPause();
    } else if (state.currentTrack) {
      api.playerResume();
    }
  });

  elements.prevBtn.addEventListener('click', () => {
    api.playerPrev();
  });

  elements.nextBtn.addEventListener('click', () => {
    api.playerNext();
  });

  elements.shuffleBtn.addEventListener('click', () => {
    api.playerToggleShuffle();
  });

  elements.repeatBtn.addEventListener('click', () => {
    const currentMode = getState('player').repeatMode;
    let nextMode = 'off';
    if (currentMode === 'off') nextMode = 'all';
    else if (currentMode === 'all') nextMode = 'one';
    
    api.playerSetRepeat(nextMode);
  });

  elements.volumeSlider.addEventListener('input', (e) => {
    const val = parseInt(e.target.value, 10);
    const volume = val / 100;
    api.playerSetVolume(volume);
    updateVolumeIcon(volume, elements.volumeIcon);
  });

  elements.seekBar.addEventListener('change', (e) => {
    const state = getState('player');
    if (state.durationMs > 0) {
      const percent = parseInt(e.target.value, 10);
      const positionMs = Math.floor((percent / 100) * state.durationMs);
      api.playerSeek(positionMs);
    }
  });
  
  // Navigate to now playing on art click
  elements.art.parentElement.addEventListener('click', () => {
    navigate('now-playing');
  });

  // ── State Subscriptions ──────────────────────────────────────

  subscribe('player.isPlaying', (isPlaying) => {
    updatePlayPauseIcon(isPlaying, elements.playPauseIcon);
  });

  subscribe('player.currentTrack', async (track) => {
    if (!track) {
      elements.title.textContent = 'No track playing';
      elements.artist.textContent = '—';
      elements.art.innerHTML = `
        <svg width="24" height="24" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.5" opacity="0.4">
          <path d="M9 18V5l12-2v13"/>
          <circle cx="6" cy="18" r="3"/>
          <circle cx="18" cy="16" r="3"/>
        </svg>
      `;
      return;
    }

    elements.title.textContent = track.title || getFilename(track.file_path);
    elements.artist.textContent = track.artist || 'Unknown Artist';

    if (track.has_album_art) {
      try {
        const artBase64 = await api.getAlbumArt(track.file_path);
        if (artBase64) {
          elements.art.innerHTML = `<img src="${artBase64}" alt="Album Art" />`;
        }
      } catch (e) {
        console.warn('Failed to load album art:', e);
      }
    } else {
      elements.art.innerHTML = `
        <svg width="24" height="24" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.5" opacity="0.4">
          <path d="M9 18V5l12-2v13"/>
          <circle cx="6" cy="18" r="3"/>
          <circle cx="18" cy="16" r="3"/>
        </svg>
      `;
    }
  });

  subscribe('player.shuffle', (shuffle) => {
    updateShuffleBtn(shuffle, elements.shuffleBtn);
  });

  subscribe('player.repeatMode', (mode) => {
    updateRepeatBtn(mode, elements.repeatBtn);
  });
}

// ── Helpers ────────────────────────────────────────────────────

function updatePlayPauseIcon(isPlaying, iconEl) {
  if (isPlaying) {
    iconEl.innerHTML = `
      <rect x="6" y="4" width="4" height="16" />
      <rect x="14" y="4" width="4" height="16" />
    `;
  } else {
    iconEl.innerHTML = `<polygon points="5 3 19 12 5 21 5 3" />`;
  }
}

function updateVolumeIcon(volume, iconEl) {
  if (volume === 0) {
    iconEl.innerHTML = `
      <polygon points="11 5 6 9 2 9 2 15 6 15 11 19 11 5"/>
      <line x1="23" y1="9" x2="17" y2="15"/>
      <line x1="17" y1="9" x2="23" y2="15"/>
    `;
  } else if (volume < 0.5) {
    iconEl.innerHTML = `
      <polygon points="11 5 6 9 2 9 2 15 6 15 11 19 11 5"/>
      <path d="M15.54 8.46a5 5 0 0 1 0 7.07"/>
    `;
  } else {
    iconEl.innerHTML = `
      <polygon points="11 5 6 9 2 9 2 15 6 15 11 19 11 5"/>
      <path d="M19.07 4.93a10 10 0 0 1 0 14.14"/>
      <path d="M15.54 8.46a5 5 0 0 1 0 7.07"/>
    `;
  }
}

function updateShuffleBtn(shuffle, btnEl) {
  if (shuffle) {
    btnEl.classList.add('active');
  } else {
    btnEl.classList.remove('active');
  }
}

function updateRepeatBtn(mode, btnEl) {
  if (mode === 'off') {
    btnEl.classList.remove('active');
    btnEl.innerHTML = `
      <polyline points="17 1 21 5 17 9"/>
      <path d="M3 11V9a4 4 0 0 1 4-4h14"/>
      <polyline points="7 23 3 19 7 15"/>
      <path d="M21 13v2a4 4 0 0 1-4 4H3"/>
    `;
  } else if (mode === 'all') {
    btnEl.classList.add('active');
    btnEl.innerHTML = `
      <polyline points="17 1 21 5 17 9"/>
      <path d="M3 11V9a4 4 0 0 1 4-4h14"/>
      <polyline points="7 23 3 19 7 15"/>
      <path d="M21 13v2a4 4 0 0 1-4 4H3"/>
    `;
  } else if (mode === 'one') {
    btnEl.classList.add('active');
    btnEl.innerHTML = `
      <polyline points="17 1 21 5 17 9"/>
      <path d="M3 11V9a4 4 0 0 1 4-4h14"/>
      <polyline points="7 23 3 19 7 15"/>
      <path d="M21 13v2a4 4 0 0 1-4 4H3"/>
      <text x="12" y="15" font-size="8" font-family="monospace" text-anchor="middle" fill="currentColor">1</text>
    `;
  }
}

function getFilename(path) {
  if (!path) return 'Unknown';
  const parts = path.split(/[/\\]/);
  return parts[parts.length - 1];
}
