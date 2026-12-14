import { act, fireEvent, render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it, vi } from "vitest";
import {
  createMockAudexClient,
  SAMPLE_FOLDER_TRACKS
} from "./mocks/audexClientMock";

const mockClient = createMockAudexClient();
vi.mock("../services/audexClient", () => ({
  audexClient: mockClient
}));

const { App } = await import("../App");

describe("Relevo StageDock, progreso limpio sin MiB/s y Toast macOS", () => {
  beforeEach(() => {
    vi.clearAllMocks();
    mockClient.getDefaultDestination.mockResolvedValue("C:\\Users\\Test\\Downloads");
    mockClient.listFolderTracks.mockResolvedValue(SAMPLE_FOLDER_TRACKS);
  });

  it("releva MiniPlayer -> ProgressDock -> MiniPlayer, muestra MiB sin MiB/s y permite cancelar", async () => {
    let rejectExport!: (err: unknown) => void;
    let emitProgress!: (p: {
      stageLabel: string;
      downloadedBytes: number;
      percent: number | null;
    }) => void;

    mockClient.startExport.mockImplementation(
      (_jobId, _kind, _val, _settings, onProgress) => {
        emitProgress = onProgress;
        return new Promise((_, rej) => {
          rejectExport = rej;
        });
      }
    );

    const user = userEvent.setup();
    render(<App />);

    expect(await screen.findByTestId("mini-player")).toBeInTheDocument();

    const input = screen.getByPlaceholderText(/Pega un enlace/i);
    await user.click(input);
    await user.paste("https://example.com/media/audio-sample");
    await user.click(screen.getByRole("button", { name: /Descargar OPUS/i }));

    expect(await screen.findByTestId("progress-dock")).toBeInTheDocument();
    await waitFor(
      () => {
        expect(screen.queryByTestId("mini-player")).not.toBeInTheDocument();
      },
      { timeout: 2000 }
    );

    act(() => {
      emitProgress({
        stageLabel: "Descargando audio...",
        downloadedBytes: 3_670_016,
        percent: null
      });
    });

    const dock = screen.getByTestId("progress-dock");
    expect(dock).toHaveTextContent("Descargando audio...");
    expect(dock).toHaveTextContent("3.50 MiB");
    expect(dock.textContent).not.toMatch(/MiB\/s/i);

    const cancelBtn = screen.getByRole("button", { name: "Cancelar" });
    await user.click(cancelBtn);

    expect(mockClient.cancelExport).toHaveBeenCalledTimes(1);
    const [jobId] = mockClient.startExport.mock.calls[0];
    expect(mockClient.cancelExport).toHaveBeenCalledWith(jobId);

    act(() => {
      rejectExport({
        headline: "No se pudo completar",
        summary: "Descarga cancelada.",
        remediation: null,
        retryable: false
      });
    });

    expect(await screen.findByText("Descarga cancelada.")).toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "Cerrar aviso" }));
    expect(await screen.findByTestId("mini-player")).toBeInTheDocument();
  });

  it("muestra el Toast macOS al completar, pausa en hover y se auto-cierra tras 3.5s", async () => {
    vi.useFakeTimers({ toFake: ["setTimeout", "clearTimeout", "Date", "performance"] });

    let resolveExport!: (val: {
      trackId: string;
      title: string;
      artist: string | null;
      formatLabel: string;
      sizeBytes: number;
      coverUrl: string | null;
    }) => void;

    mockClient.startExport.mockImplementation(
      () =>
        new Promise((res) => {
          resolveExport = res;
        })
    );

    render(<App />);

    await act(async () => {
      await Promise.resolve();
      await Promise.resolve();
    });

    const input = screen.getByPlaceholderText(/Pega un enlace/i);
    fireEvent.change(input, { target: { value: "https://example.com/media/audio-sample" } });
    fireEvent.click(screen.getByRole("button", { name: /Descargar OPUS/i }));

    await act(async () => {
      resolveExport({
        trackId: SAMPLE_FOLDER_TRACKS[0].id,
        title: "Estudio Acústico",
        artist: "Archivo Sonoro",
        formatLabel: "MP3",
        sizeBytes: 8_493_465,
        coverUrl: null
      });
      await Promise.resolve();
      await Promise.resolve();
    });

    const toast = screen.getByTestId("result-toast");
    expect(toast).toHaveTextContent("Estudio Acústico");
    expect(toast).toHaveTextContent("Archivo Sonoro · MP3 · 8.10 MiB");

    act(() => {
      vi.advanceTimersByTime(2000);
    });
    expect(screen.getByTestId("result-toast")).toBeInTheDocument();

    act(() => {
      fireEvent.mouseEnter(screen.getByTestId("result-toast"));
    });
    act(() => {
      vi.advanceTimersByTime(4000);
    });
    expect(screen.getByTestId("result-toast")).toBeInTheDocument();

    act(() => {
      fireEvent.mouseLeave(screen.getByTestId("result-toast"));
    });
    await act(async () => {
      vi.advanceTimersByTime(1600);
    });

    vi.useRealTimers();
    await waitFor(
      () => {
        expect(screen.queryByTestId("result-toast")).not.toBeInTheDocument();
      },
      { timeout: 2000 }
    );
  });
});
