// Download a generated text file without any server round-trip.

let downloadCounter = 0;

export function downloadText(
  filename: string,
  text: string,
  mimeType = "text/plain;charset=utf-8",
): void {
  const blob = new Blob([text], { type: mimeType });
  const url = URL.createObjectURL(blob);
  const anchor = document.createElement("a");
  anchor.href = url;
  anchor.download = filename;
  anchor.rel = "noopener";
  anchor.style.display = "none";
  document.body.append(anchor);
  anchor.click();
  anchor.remove();
  downloadCounter += 1;
  window.setTimeout(() => URL.revokeObjectURL(url), 1000 + downloadCounter * 100);
}
