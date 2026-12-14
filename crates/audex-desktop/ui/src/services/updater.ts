import { isTauri } from "@tauri-apps/api/core";
import { relaunch } from "@tauri-apps/plugin-process";
import { check } from "@tauri-apps/plugin-updater";

const CHECK_TIMEOUT_MS = 10_000;
const DOWNLOAD_TIMEOUT_MS = 120_000;

export type UpdaterErrorKind =
  | "offline"
  | "noReleasePublished"
  | "downloadFailed"
  | "installFailed"
  | "checkFailed";

export class UpdaterError extends Error {
  readonly kind: UpdaterErrorKind;
  readonly userMessage: string;

  constructor(kind: UpdaterErrorKind, userMessage: string) {
    super(userMessage);
    this.name = "UpdaterError";
    this.kind = kind;
    this.userMessage = userMessage;
  }
}

export interface AvailableUpdate {
  version: string;
  notes: string | null;
}

export interface UpdateDownloadProgress {
  downloadedBytes: number;
  totalBytes: number | null;
  percent: number | null;
}

export interface AudexUpdate extends AvailableUpdate {
  download: (onProgress: (progress: UpdateDownloadProgress) => void) => Promise<void>;
  install: () => Promise<void>;
  close?: () => Promise<void>;
}

const OFFLINE_ERROR_PATTERN =
  /\b(offline|no internet|dns|enotfound|econnrefused|econnreset|enetunreach|ehostunreach|timed?\s*out|timeout|error sending request|failed to connect|failed to lookup|connection (?:refused|reset|aborted|closed)|network is unreachable)\b/i;

const NO_RELEASE_ERROR_PATTERN =
  /\b(404|204|not found|valid release json|release json|no release|missing release|does not exist|empty response)\b/i;

const INTEGRITY_ERROR_PATTERN =
  /\b(signature|minisign|verify|verification|checksum|corrupt|invalid archive)\b/i;

const TECHNICAL_NOTES_PATTERN =
  /(?:artefactos|instaladores de audex studio|actualizaciones automáticas|latest\.json|minisign|checksum|sha256|\b(?:msi|nsis|wix)\b|^(?:feat|fix|chore|refactor|docs|style|ci|build|test)(?:\([^)]+\))?:|\b[0-9a-f]{7,40}\b)/i;

export function sanitizeUpdateNotes(rawNotes: string | null | undefined): string | null {
  const trimmed = rawNotes?.trim() ?? "";
  if (!trimmed) return null;

  const cleanLines = trimmed
    .split(/\r?\n/)
    .map((line) => line.trim())
    .filter((line) => line.length > 0 && !TECHNICAL_NOTES_PATTERN.test(line));

  if (cleanLines.length === 0) {
    return null;
  }

  return cleanLines.join("\n");
}

function isRunningInTauri(): boolean {
  const candidate: unknown = isTauri;
  if (typeof candidate === "function") {
    return Boolean((candidate as () => boolean)());
  }
  return Boolean(candidate);
}

function makeProgress(
  downloadedBytes: number,
  totalBytes: number | null
): UpdateDownloadProgress {
  const safeDownloaded =
    Number.isFinite(downloadedBytes) && downloadedBytes > 0 ? downloadedBytes : 0;
  const percent =
    totalBytes !== null && Number.isFinite(totalBytes) && totalBytes > 0
      ? Math.min(100, Math.max(0, Math.round((safeDownloaded / totalBytes) * 100)))
      : null;
  return { downloadedBytes: safeDownloaded, totalBytes, percent };
}

export function classifyUpdaterError(
  rawError: unknown,
  phase: "check" | "download" | "install"
): UpdaterError {
  if (rawError instanceof UpdaterError) {
    return rawError;
  }

  const rawMessage = rawError instanceof Error ? rawError.message : String(rawError ?? "");
  const isNavigatorOffline = typeof navigator !== "undefined" && navigator.onLine === false;
  const isOffline = isNavigatorOffline || OFFLINE_ERROR_PATTERN.test(rawMessage);

  if (phase === "check") {
    if (isOffline) {
      return new UpdaterError(
        "offline",
        "Sin conexión a internet. Comprueba tu red e inténtalo de nuevo."
      );
    }
    if (NO_RELEASE_ERROR_PATTERN.test(rawMessage)) {
      return new UpdaterError(
        "noReleasePublished",
        "Aún no hay publicaciones de actualización disponibles."
      );
    }
    return new UpdaterError(
      "checkFailed",
      "No se pudo comprobar la actualización. Inténtalo de nuevo."
    );
  }

  if (phase === "download") {
    if (isOffline) {
      return new UpdaterError(
        "offline",
        "Se interrumpió la conexión durante la descarga. Comprueba tu red e inténtalo de nuevo."
      );
    }
    if (INTEGRITY_ERROR_PATTERN.test(rawMessage)) {
      return new UpdaterError(
        "downloadFailed",
        "El paquete descargado no pudo verificarse. Inténtalo de nuevo."
      );
    }
    return new UpdaterError(
      "downloadFailed",
      "No se pudo descargar la actualización. Inténtalo de nuevo."
    );
  }

  return new UpdaterError(
    "installFailed",
    "No se pudo completar la instalación. Inténtalo de nuevo."
  );
}

export async function checkForAppUpdate(): Promise<AudexUpdate | null> {
  if (!isRunningInTauri()) return null;

  let update;
  try {
    update = await check({ timeout: CHECK_TIMEOUT_MS });
  } catch (err) {
    throw classifyUpdaterError(err, "check");
  }
  if (!update) return null;

  const notes = sanitizeUpdateNotes(update.body);
  return {
    version: update.version,
    notes,
    download: async (onProgress) => {
      let downloadedBytes = 0;
      let totalBytes: number | null = null;

      try {
        await update.download((event) => {
          if (event.event === "Started") {
            totalBytes = event.data.contentLength ?? null;
            onProgress(makeProgress(downloadedBytes, totalBytes));
            return;
          }
          if (event.event === "Progress") {
            downloadedBytes += event.data.chunkLength;
            onProgress(makeProgress(downloadedBytes, totalBytes));
            return;
          }
          if (totalBytes && totalBytes > 0) {
            downloadedBytes = totalBytes;
          }
          onProgress(makeProgress(downloadedBytes, totalBytes));
        }, { timeout: DOWNLOAD_TIMEOUT_MS });
      } catch (err) {
        throw classifyUpdaterError(err, "download");
      }
    },
    install: async () => {
      try {
        await update.install();
      } catch (err) {
        throw classifyUpdaterError(err, "install");
      }
    },
    close: async () => {
      if (typeof update.close === "function") {
        await update.close().catch(() => undefined);
      }
    }
  };
}

export async function relaunchForUpdate(): Promise<void> {
  if (!isRunningInTauri()) return;
  try {
    await relaunch();
  } catch (err) {
    throw classifyUpdaterError(err, "install");
  }
}
