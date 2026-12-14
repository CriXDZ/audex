import type { DownloadEvent } from "@tauri-apps/plugin-updater";
import { beforeEach, describe, expect, it, vi } from "vitest";
import {
  checkForAppUpdate,
  classifyUpdaterError,
  relaunchForUpdate,
  sanitizeUpdateNotes,
  UpdaterError,
  type UpdateDownloadProgress
} from "../services/updater";

const isTauriMock = vi.hoisted(() => vi.fn(() => true));
const checkMock = vi.hoisted(() => vi.fn());
const relaunchMock = vi.hoisted(() => vi.fn());

vi.mock("@tauri-apps/api/core", () => ({
  isTauri: isTauriMock
}));

vi.mock("@tauri-apps/plugin-process", () => ({
  relaunch: relaunchMock
}));

vi.mock("@tauri-apps/plugin-updater", () => ({
  check: checkMock
}));

beforeEach(() => {
  isTauriMock.mockReset();
  isTauriMock.mockReturnValue(true);
  checkMock.mockReset();
  relaunchMock.mockReset();
});

describe("updater service", () => {
  it.each([
    { contentLength: 0, expectedTotal: 0 },
    { contentLength: undefined, expectedTotal: null }
  ])(
    "mantiene progreso finito y bytes reales con contentLength=$contentLength",
    async ({ contentLength, expectedTotal }) => {
      const download = vi.fn<(onEvent: (event: DownloadEvent) => void) => Promise<void>>();
      download.mockImplementation(async (onEvent) => {
        onEvent({ event: "Started", data: { contentLength } });
        onEvent({ event: "Progress", data: { chunkLength: 50 } });
        onEvent({ event: "Finished" });
      });
      checkMock.mockResolvedValue({
        version: "0.5.0",
        body: null,
        download,
        install: vi.fn()
      });

      const update = await checkForAppUpdate();
      const events: UpdateDownloadProgress[] = [];
      await update?.download((progress) => events.push(progress));

      expect(events).toHaveLength(3);
      expect(events.map((event) => event.percent)).toEqual([null, null, null]);
      expect(events.at(-1)?.downloadedBytes).toBe(50);
      expect(events.at(-1)?.totalBytes).toBe(expectedTotal);
      for (const event of events) {
        expect(Number.isFinite(event.downloadedBytes)).toBe(true);
        expect(event.percent).not.toBe(Number.NaN);
        expect(event.percent).not.toBe(Number.POSITIVE_INFINITY);
      }
    }
  );

  it("calcula y completa el porcentaje cuando el tamaño total es válido", async () => {
    const download = vi.fn<(onEvent: (event: DownloadEvent) => void) => Promise<void>>();
    download.mockImplementation(async (onEvent) => {
      onEvent({ event: "Started", data: { contentLength: 200 } });
      onEvent({ event: "Progress", data: { chunkLength: 50 } });
      onEvent({ event: "Finished" });
    });
    checkMock.mockResolvedValue({
      version: "0.5.0",
      body: null,
      download,
      install: vi.fn()
    });

    const update = await checkForAppUpdate();
    const events: UpdateDownloadProgress[] = [];
    await update?.download((progress) => events.push(progress));

    expect(events.map((event) => event.percent)).toEqual([0, 25, 100]);
    expect(events.at(-1)?.downloadedBytes).toBe(200);
  });

  it("corta limpiamente cuando isTauri() retorna false", async () => {
    isTauriMock.mockReturnValue(false);

    const update = await checkForAppUpdate();
    await relaunchForUpdate();

    expect(update).toBeNull();
    expect(checkMock).not.toHaveBeenCalled();
    expect(relaunchMock).not.toHaveBeenCalled();
  });

  it("diferencia error 404 de publicación pendiente frente a fallo sin conexión sin jerga técnica", async () => {
    checkMock.mockRejectedValueOnce(
      new Error("Could not fetch a valid release JSON from the remote: 404 Not Found")
    );
    await expect(checkForAppUpdate()).rejects.toMatchObject({
      kind: "noReleasePublished",
      userMessage: "Aún no hay publicaciones de actualización disponibles."
    });

    checkMock.mockRejectedValueOnce(
      new Error("error sending request for url: failed to lookup address information")
    );
    await expect(checkForAppUpdate()).rejects.toMatchObject({
      kind: "offline",
      userMessage: "Sin conexión a internet. Comprueba tu red e inténtalo de nuevo."
    });

    const signatureErr = classifyUpdaterError(
      new Error("minisign signature verification failed"),
      "download"
    );
    expect(signatureErr).toBeInstanceOf(UpdaterError);
    expect(signatureErr.kind).toBe("downloadFailed");
    expect(signatureErr.userMessage).toBe(
      "El paquete descargado no pudo verificarse. Inténtalo de nuevo."
    );
    expect(signatureErr.userMessage).not.toMatch(/404|JSON|MSI|WiX|endpoint|minisign/i);
  });

  it("clasifica corte de conexión en download y delega close() al recurso nativo", async () => {
    const close = vi.fn().mockResolvedValue(undefined);
    const download = vi.fn().mockRejectedValue(new Error("connection reset by peer"));
    checkMock.mockResolvedValue({
      version: "0.5.0",
      body: "Notas",
      download,
      install: vi.fn(),
      close
    });

    const update = await checkForAppUpdate();
    expect(update).not.toBeNull();

    await expect(update!.download(vi.fn())).rejects.toMatchObject({
      kind: "offline",
      userMessage:
        "Se interrumpió la conexión durante la descarga. Comprueba tu red e inténtalo de nuevo."
    });

    await update?.close?.();
    expect(close).toHaveBeenCalledTimes(1);
  });

  it("limpia notas técnicas o con hashes y conserva notas humanas", () => {
    expect(
      sanitizeUpdateNotes("Instaladores de Audex Studio y artefactos para actualizaciones automáticas.")
    ).toBeNull();
    expect(sanitizeUpdateNotes("fix(desktop): 1a2b3c4d")).toBeNull();
    expect(sanitizeUpdateNotes("   ")).toBeNull();
    expect(
      sanitizeUpdateNotes("Mejoras de estabilidad, diseño y experiencia en Audex Studio.")
    ).toBe("Mejoras de estabilidad, diseño y experiencia en Audex Studio.");
  });
});
