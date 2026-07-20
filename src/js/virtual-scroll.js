/**
 * A lightweight virtual scroller for rendering large lists efficiently.
 * Only renders the items currently visible in the scroll container.
 */
export class VirtualScroller {
  constructor(container, options = {}) {
    this.container = container;
    this.itemHeight = options.itemHeight || 40;
    this.items = options.items || [];
    this.renderRow = options.renderRow || (() => document.createElement('div'));
    this.overscan = options.overscan || 5;
    
    // Internal state
    this.visibleItems = new Map(); // rowIndex -> HTMLElement
    this.scrollTop = 0;
    this.containerHeight = 0;
    
    // Create inner wrapper to hold total height
    this.wrapper = document.createElement('div');
    this.wrapper.style.position = 'relative';
    this.container.appendChild(this.wrapper);
    
    // Bind event listeners
    this.handleScroll = this.handleScroll.bind(this);
    this.handleResize = this.handleResize.bind(this);
    
    this.container.addEventListener('scroll', this.handleScroll, { passive: true });
    window.addEventListener('resize', this.handleResize, { passive: true });
    
    this.init();
  }
  
  init() {
    this.containerHeight = this.container.clientHeight;
    this.updateTotalHeight();
    this.render();
  }
  
  setItems(items) {
    this.items = items;
    this.updateTotalHeight();
    this.render(true);
  }
  
  updateTotalHeight() {
    const totalHeight = this.items.length * this.itemHeight;
    this.wrapper.style.height = `${totalHeight}px`;
  }
  
  handleScroll() {
    const currentScrollTop = this.container.scrollTop;
    // Only re-render if we've scrolled enough to show new items
    if (Math.abs(currentScrollTop - this.scrollTop) > this.itemHeight) {
      this.scrollTop = currentScrollTop;
      // Use requestAnimationFrame for smoother scrolling
      requestAnimationFrame(() => this.render());
    }
  }
  
  handleResize() {
    this.containerHeight = this.container.clientHeight;
    this.render();
  }
  
  render(force = false) {
    if (!this.containerHeight) return;
    
    const startIndex = Math.max(0, Math.floor(this.scrollTop / this.itemHeight) - this.overscan);
    const visibleCount = Math.ceil(this.containerHeight / this.itemHeight) + (this.overscan * 2);
    const endIndex = Math.min(this.items.length - 1, startIndex + visibleCount);
    
    // Track which items are needed for this render
    const neededIndices = new Set();
    
    for (let i = startIndex; i <= endIndex; i++) {
      neededIndices.add(i);
      
      if (!this.visibleItems.has(i) || force) {
        // Create new row
        const row = this.renderRow(this.items[i], i);
        row.style.position = 'absolute';
        row.style.top = `${i * this.itemHeight}px`;
        row.style.left = '0';
        row.style.right = '0';
        row.style.height = `${this.itemHeight}px`;
        
        // If force is true and we already had this element, replace it
        if (force && this.visibleItems.has(i)) {
          const oldRow = this.visibleItems.get(i);
          this.wrapper.replaceChild(row, oldRow);
        } else {
          this.wrapper.appendChild(row);
        }
        
        this.visibleItems.set(i, row);
      }
    }
    
    // Remove items that are no longer visible
    for (const [index, element] of this.visibleItems.entries()) {
      if (!neededIndices.has(index)) {
        this.wrapper.removeChild(element);
        this.visibleItems.delete(index);
      }
    }
  }
  
  destroy() {
    this.container.removeEventListener('scroll', this.handleScroll);
    window.removeEventListener('resize', this.handleResize);
    this.wrapper.innerHTML = '';
    this.visibleItems.clear();
  }
}
