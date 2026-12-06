// A single polite live region used for status announcements.

let statusRegion: HTMLElement | null = null;
let announcementTimer = 0;

export function registerStatusRegion(element: HTMLElement): void {
  statusRegion = element;
}

/** Announce a short message to assistive technology. */
export function announce(message: string): void {
  if (!statusRegion) return;
  window.clearTimeout(announcementTimer);
  statusRegion.textContent = "";
  announcementTimer = window.setTimeout(() => {
    if (statusRegion) statusRegion.textContent = message;
  }, 60);
}
