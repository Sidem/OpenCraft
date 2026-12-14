// The inventory screen's keys (inventory.ts): E closes and resumes play, Escape closes (a search box's first Escape
// only empties it and prevents the default), Enter or Space focuses the search box. To add a key: an arm below.

/** What the keys act on. */
export interface InventoryKeyTarget {
  isOpen(): boolean;
  close(resume: boolean): void;
  focusSearch(): void;
}

/** Listens for the inventory screen's keys on `window` for as long as the page lives. */
export function bindInventoryKeys(t: InventoryKeyTarget): void {
  window.addEventListener('keydown', (e) => {
    if (!t.isOpen() || e.repeat) return;
    const el = e.target;
    const inField = el instanceof HTMLInputElement || el instanceof HTMLTextAreaElement || el instanceof HTMLSelectElement;
    if (e.code === 'KeyE' && !inField) {
      e.preventDefault();
      t.close(true);
    } else if (e.key === 'Escape' && !e.defaultPrevented) {
      e.preventDefault();
      t.close(false);
    } else if (
      (e.key === 'Enter' || e.code === 'Space') &&
      !e.defaultPrevented &&
      !e.ctrlKey &&
      !e.metaKey &&
      !e.altKey &&
      !inField &&
      !(el instanceof HTMLButtonElement)
    ) {
      e.preventDefault();
      t.focusSearch();
    }
  });
}
