/**
 * Format a time in milliseconds to MM:SS or H:MM:SS.
 */
export function formatTime(ms) {
  if (!ms || isNaN(ms)) return '0:00';
  
  const totalSeconds = Math.floor(ms / 1000);
  const hours = Math.floor(totalSeconds / 3600);
  const minutes = Math.floor((totalSeconds % 3600) / 60);
  const seconds = totalSeconds % 60;
  
  if (hours > 0) {
    return `${hours}:${minutes.toString().padStart(2, '0')}:${seconds.toString().padStart(2, '0')}`;
  }
  
  return `${minutes}:${seconds.toString().padStart(2, '0')}`;
}

/**
 * Format bytes into a human-readable string.
 */
export function formatBytes(bytes, decimals = 1) {
  if (!bytes || isNaN(bytes) || bytes === 0) return '0 B';
  
  const k = 1024;
  const dm = decimals < 0 ? 0 : decimals;
  const sizes = ['B', 'KB', 'MB', 'GB', 'TB'];
  
  const i = Math.floor(Math.log(bytes) / Math.log(k));
  
  return parseFloat((bytes / Math.pow(k, i)).toFixed(dm)) + ' ' + sizes[i];
}

/**
 * Debounce a function call.
 */
export function debounce(func, wait) {
  let timeout;
  return function executedFunction(...args) {
    const later = () => {
      clearTimeout(timeout);
      func(...args);
    };
    clearTimeout(timeout);
    timeout = setTimeout(later, wait);
  };
}

/**
 * Create a DOM element with classes and attributes.
 */
export function createElement(tag, { classes = [], attrs = {}, text = '', html = '' } = {}) {
  const el = document.createElement(tag);
  
  if (classes.length) {
    el.classList.add(...classes);
  }
  
  for (const [key, value] of Object.entries(attrs)) {
    if (key.startsWith('on') && typeof value === 'function') {
      el.addEventListener(key.substring(2).toLowerCase(), value);
    } else {
      el.setAttribute(key, value);
    }
  }
  
  if (html) {
    el.innerHTML = html;
  } else if (text) {
    el.textContent = text;
  }
  
  return el;
}

/**
 * Show a simple custom modal alert or confirm.
 */
export function showModal(title, content, type = 'alert', onConfirm = null) {
  const overlay = document.getElementById('modal-overlay');
  const container = document.getElementById('modal-content');
  
  if (!overlay || !container) return;
  
  let buttonsHtml = '';
  
  if (type === 'confirm') {
    buttonsHtml = `
      <div style="display: flex; justify-content: flex-end; gap: 8px; margin-top: 24px;">
        <button class="btn btn-ghost" id="modal-btn-cancel">Cancel</button>
        <button class="btn btn-primary" id="modal-btn-confirm">Confirm</button>
      </div>
    `;
  } else {
    buttonsHtml = `
      <div style="display: flex; justify-content: flex-end; margin-top: 24px;">
        <button class="btn btn-primary" id="modal-btn-ok">OK</button>
      </div>
    `;
  }
  
  container.innerHTML = `
    <h2>${title}</h2>
    <div>${content}</div>
    ${buttonsHtml}
  `;
  
  overlay.classList.remove('hidden');
  
  const close = () => {
    overlay.classList.add('hidden');
    container.innerHTML = '';
  };
  
  if (type === 'confirm') {
    document.getElementById('modal-btn-cancel').addEventListener('click', close);
    document.getElementById('modal-btn-confirm').addEventListener('click', () => {
      close();
      if (onConfirm) onConfirm();
    });
  } else {
    document.getElementById('modal-btn-ok').addEventListener('click', close);
  }
  
  // Close on background click
  overlay.addEventListener('click', (e) => {
    if (e.target === overlay) close();
  }, { once: true });
}
