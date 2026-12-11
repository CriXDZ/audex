export function formatDuration(seconds: number | null): string {
  if (seconds === null || !Number.isFinite(seconds) || seconds < 0) {
    return "--:--";
  }
  const total = Math.floor(seconds);
  const hrs = Math.floor(total / 3600);
  const mins = Math.floor((total % 3600) / 60);
  const secs = total % 60;
  if (hrs > 0) {
    return `${hrs}:${String(mins).padStart(2, "0")}:${String(secs).padStart(2, "0")}`;
  }
  return `${mins}:${String(secs).padStart(2, "0")}`;
}

export function formatSizeBytes(bytes: number): string {
  if (bytes < 1024) return `${bytes} B`;
  const kib = bytes / 1024;
  if (kib < 1024) return `${kib.toFixed(1)} KiB`;
  const mib = kib / 1024;
  return `${mib.toFixed(2)} MiB`;
}

export function formatDownloadedMib(bytes: number): string {
  return `${(bytes / 1048576).toFixed(2)} MiB`;
}

export function shortenFolderLabel(fullPath: string): string {
  const clean = fullPath.trim();
  if (!clean || clean === ".") {
    return "Carpeta actual";
  }
  const sep = clean.includes("\\") ? "\\" : "/";
  const parts = clean.split(/[\\/]+/).filter(Boolean);
  if (parts.length <= 2) {
    return clean;
  }
  return `…${sep}${parts.slice(-2).join(sep)}`;
}

export function buildTrackSubtitle(
  artist: string | null,
  formatLabel: string,
  sizeBytes: number
): string {
  const sizeText = formatSizeBytes(sizeBytes);
  const cleanArtist = artist?.trim() || "";
  return cleanArtist ? `${cleanArtist} · ${formatLabel} · ${sizeText}` : `${formatLabel} · ${sizeText}`;
}
