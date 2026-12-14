import { act, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { beforeEach, describe, expect, it, vi } from "vitest";
import type { AudexUpdate } from "../services/updater";
import { createMockAudexClient } from "./mocks/audexClientMock";

const mockClient = createMockAudexClient();
const checkForAppUpdateMock = vi.hoisted(() => vi.fn());
const relaunchForUpdateMock = vi.hoisted(() => vi.fn());

vi.mock("../services/audexClient", () => ({
  audexClient: mockClient
}));

vi.mock("../services/updater", async () => {
  const actual = await vi.importActual<typeof import("../services/updater")>("../services/updater");
  return {
    ...actual,
    checkForAppUpdate: checkForAppUpdateMock,
    relaunchForUpdate: relaunchForUpdateMock
  };
});

const { App } = await import("../App");

function createMockUpdate(): AudexUpdate {
  return {
    version: "0.5.0",
    notes: "Nueva versión estable.",
    download: vi.fn().mockResolvedValue(undefined),
    install: vi.fn().mockResolvedValue(undefined),
    close: vi.fn().mockResolvedValue(undefined)
  };
}

describe("Flujo completo de Toast de actualización y guardia con descarga de audio", () => {
  beforeEach(() => {
    vi.clearAllMocks();
    mockClient.getDefaultDestination.mockResolvedValue("C:\\Users\\Test\\Downloads");
    mockClient.listFolderTracks.mockResolvedValue([]);
    checkForAppUpdateMock.mockReset();
    relaunchForUpdateMock.mockReset();
    relaunchForUpdateMock.mockResolvedValue(undefined);
  });

  it("abre AboutModal desde Revisar en ToastBanner y protege el reinicio tanto en Toast como en AboutModal si hay audio descargando", async () => {
    vi.useFakeTimers({ toFake: ["setTimeout", "clearTimeout", "Date", "performance"] });

    const update = createMockUpdate();
    let resolveAudioExport!: (val: {
      trackId: string;
      title: string;
      artist: string | null;
      formatLabel: string;
      sizeBytes: number;
      coverUrl: string | null;
    }) => void;
    let resolveUpdateDownload!: () => void;

    checkForAppUpdateMock.mockResolvedValue(update);
    vi.mocked(update.download).mockImplementation(
      () =>
        new Promise<void>((resolve) => {
          resolveUpdateDownload = resolve;
        })
    );
    mockClient.startExport.mockImplementation(
      () =>
        new Promise((resolve) => {
          resolveAudioExport = resolve;
        })
    );

    render(<App />);

    await act(async () => {
      await vi.advanceTimersByTimeAsync(2500);
      await Promise.resolve();
    });

    const updateToast = screen.getByTestId("update-toast");
    expect(updateToast).toHaveTextContent("Nueva versión disponible");

    fireEvent.click(screen.getByRole("button", { name: "Revisar" }));
    vi.useRealTimers();

    expect(await screen.findByRole("dialog", { name: "Audex Studio" })).toBeInTheDocument();
    expect(screen.getByText("Nueva versión 0.5.0 disponible")).toBeInTheDocument();

    fireEvent.click(screen.getByRole("button", { name: "Descargar actualización" }));
    fireEvent.click(screen.getByRole("button", { name: "Cerrar ventana" }));
    await waitFor(() => {
      expect(screen.queryByRole("dialog", { name: "Audex Studio" })).not.toBeInTheDocument();
    });

    const urlInput = screen.getByPlaceholderText(/Pega un enlace/i);
    fireEvent.change(urlInput, { target: { value: "https://example.com/media/audio-sample" } });
    fireEvent.click(screen.getByRole("button", { name: /Descargar OPUS/i }));
    expect(await screen.findByTestId("progress-dock")).toBeInTheDocument();

    await act(async () => {
      resolveUpdateDownload();
      await Promise.resolve();
    });

    const readyToast = await screen.findByTestId("update-toast");
    expect(readyToast).toHaveTextContent("Actualización lista");
    expect(readyToast).toHaveTextContent("Espera a que termine la descarga de audio");

    const toastRestartBtn = screen.getByRole("button", { name: "Reiniciar" });
    expect(toastRestartBtn).toBeDisabled();
    fireEvent.click(toastRestartBtn);
    expect(update.install).not.toHaveBeenCalled();
    expect(relaunchForUpdateMock).not.toHaveBeenCalled();

    fireEvent.click(screen.getByTitle("Acerca de Audex Studio"));
    expect(await screen.findByRole("dialog", { name: "Audex Studio" })).toBeInTheDocument();
    const modalRestartBtn = screen.getByRole("button", { name: "Reiniciar y actualizar" });
    expect(modalRestartBtn).toBeDisabled();
    expect(
      screen.getByText("Espera a que termine la descarga de audio para reiniciar.")
    ).toBeInTheDocument();

    await act(async () => {
      resolveAudioExport({
        trackId: "C:\\Users\\Test\\Downloads\\Estudio Acustico.opus",
        title: "Estudio Acústico",
        artist: "Archivo Sonoro",
        formatLabel: "OPUS",
        sizeBytes: 3_145_728,
        coverUrl: null
      });
      await Promise.resolve();
    });

    await waitFor(() => {
      expect(modalRestartBtn).toBeEnabled();
    });

    fireEvent.click(modalRestartBtn);
    expect(update.install).toHaveBeenCalledTimes(1);
    await waitFor(() => {
      expect(relaunchForUpdateMock).toHaveBeenCalledTimes(1);
    });
  });
});
