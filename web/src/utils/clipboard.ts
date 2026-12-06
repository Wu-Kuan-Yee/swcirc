// Clipboard helpers with a fallback for browsers or contexts where the async
// clipboard API is unavailable (for example plain HTTP origins).

export async function copyText(text: string): Promise<boolean> {
  try {
    if (navigator.clipboard && window.isSecureContext) {
      await navigator.clipboard.writeText(text);
      return true;
    }
  } catch {
    // Fall through to the legacy path.
  }
  return legacyCopy(text);
}

function legacyCopy(text: string): boolean {
  const area = document.createElement("textarea");
  area.value = text;
  area.setAttribute("readonly", "");
  area.setAttribute("aria-hidden", "true");
  area.style.position = "fixed";
  area.style.top = "-1000px";
  area.style.left = "-1000px";
  area.style.opacity = "0";
  document.body.append(area);

  const selection = document.getSelection();
  const previousRange =
    selection && selection.rangeCount > 0 ? selection.getRangeAt(0) : null;

  let copied = false;
  try {
    area.select();
    area.setSelectionRange(0, text.length);
    copied = document.execCommand("copy");
  } catch {
    copied = false;
  } finally {
    area.remove();
    if (selection && previousRange) {
      selection.removeAllRanges();
      selection.addRange(previousRange);
    }
  }
  return copied;
}

/**
 * Copy `text` and briefly show a confirmation on `button`.
 *
 * `button` is expected to contain an element marked with `data-copy-label`
 * whose text is replaced by `copiedLabel` before being restored.
 */
export async function copyWithFeedback(
  button: HTMLButtonElement,
  text: string,
  copiedLabel: string,
  announce: (message: string) => void,
): Promise<boolean> {
  const label =
    button.querySelector<HTMLElement>("[data-copy-label]") ?? button;
  const original = label.textContent ?? "";
  const copied = await copyText(text);
  if (!copied) return false;

  label.textContent = copiedLabel;
  button.classList.add("is-copied");
  announce(copiedLabel);
  window.setTimeout(() => {
    label.textContent = original;
    button.classList.remove("is-copied");
  }, 1600);
  return true;
}
