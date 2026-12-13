import { act, render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it, vi } from "vitest";
import {
  createMockAudexClient,
  DEFAULT_DOWNLOADS_DIR,
  SAMPLE_FOLDER_TRACKS
} from "./mocks/audexClientMock";
import { observedCovers } from "./setup";

const mockClient = createMockAudexClient();
vi.mock("../services/audexClient", () => ({
  audexClient: mockClient
}));

const { App } = await import("../App");

describe("Pestaña Descargas: Abrir carpeta, lazy covers y eliminacion segura a Papelera", () => {
  beforeEach(() => {
    vi.clearAllMocks();
    mockClient.getDefaultDestination.mockResolvedValue(DEFAULT_DOWNLOADS_DIR);
    mockClient.listFolderTracks.mockResolvedValue(SAMPLE_FOLDER_TRACKS);
    mockClient.getTrackCover.mockResolvedValue("data:image/png;base64,iVBORw0KGgo=");
  });

  it("abre la ruta absoluta real, no muestra boton de carpeta por fila y carga portadas al intersectar", async () => {
    const user = userEvent.setup();
    render(<App />);

    await waitFor(() => expect(mockClient.listFolderTracks).toHaveBeenCalled());

    await user.click(screen.getByRole("tab", { name: /Descargas/i }));

    expect(screen.queryByRole("button", { name: /Mostrar en carpeta/i })).not.toBeInTheDocument();

    await user.click(screen.getByRole("button", { name: "Abrir carpeta" }));
    expect(mockClient.openFolder).toHaveBeenCalledTimes(1);
    expect(mockClient.openFolder).toHaveBeenCalledWith(DEFAULT_DOWNLOADS_DIR);

    await act(async () => {
      for (const item of observedCovers) {
        item.trigger();
      }
      await Promise.resolve();
    });

    await waitFor(() => {
      expect(mockClient.getTrackCover).toHaveBeenCalled();
    });
  });

  it("reproduce desde fila y mueve pista a Papelera tras confirmar en popover actualizando MiniPlayer", async () => {
    mockClient.listFolderTracks
      .mockResolvedValueOnce(SAMPLE_FOLDER_TRACKS)
      .mockResolvedValueOnce([SAMPLE_FOLDER_TRACKS[1]]);

    const user = userEvent.setup();
    render(<App />);

    await waitFor(() => expect(mockClient.listFolderTracks).toHaveBeenCalledTimes(1));
    await user.click(screen.getByRole("tab", { name: /Descargas/i }));

    await user.click(screen.getByRole("button", { name: "Reproducir Sesión Instrumental" }));
    expect(screen.getByTestId("mini-player")).toHaveTextContent("Sesión Instrumental");

    await user.click(screen.getByRole("button", { name: "Eliminar Estudio Acústico" }));
    expect(screen.getByRole("dialog", { name: "Mover a la papelera" })).toBeInTheDocument();

    await user.click(screen.getByRole("button", { name: "Mover a la papelera" }));

    await waitFor(() => {
      expect(mockClient.deleteTrack).toHaveBeenCalledWith(
        SAMPLE_FOLDER_TRACKS[0].id,
        DEFAULT_DOWNLOADS_DIR
      );
    });

    await waitFor(() => {
      expect(screen.queryByText("Estudio Acústico")).not.toBeInTheDocument();
    });

    expect(screen.getByTestId("mini-player")).toHaveTextContent("Sesión Instrumental");
    expect(screen.getByTestId("mini-player")).toHaveTextContent("1 / 1");
  });

  it("regresion: renderiza miniaturas <img> en Descargas dentro de Stage con AnimatePresence (12 eager + lazy scroll)", async () => {
    const fifteenTracks = Array.from({ length: 15 }, (_, idx) => ({
      id: `C:\\Users\\Test\\Downloads\\track-${idx + 1}.mp3`,
      filename: `track-${idx + 1}.mp3`,
      title: `Pista ${idx + 1}`,
      artist: `Artista ${idx + 1}`,
      formatLabel: "MP3",
      durationSeconds: 180 + idx,
      sizeBytes: 4_000_000 + idx * 1024,
      streamUrl: `asset://localhost/track-${idx + 1}.mp3`
    }));

    mockClient.listFolderTracks.mockResolvedValue(fifteenTracks);
    mockClient.getTrackCover.mockImplementation(
      async (trackId) => `data:image/png;base64,cover-${trackId}`
    );

    const user = userEvent.setup();
    render(<App />);

    await waitFor(() => expect(mockClient.listFolderTracks).toHaveBeenCalledTimes(1));
    await user.click(screen.getByRole("tab", { name: /Descargas/i }));

    await waitFor(() => {
      const imgs = screen.getAllByTestId("download-row-cover");
      expect(imgs.length).toBeGreaterThanOrEqual(12);
    });

    for (let i = 0; i < 12; i++) {
      expect(mockClient.getTrackCover).toHaveBeenCalledWith(fifteenTracks[i].id);
    }
    expect(observedCovers.length).toBeGreaterThanOrEqual(3);

    await act(async () => {
      for (const item of observedCovers) {
        item.trigger();
      }
      await Promise.resolve();
    });

    await waitFor(() => {
      expect(screen.getAllByTestId("download-row-cover")).toHaveLength(15);
    });
    for (let i = 12; i < 15; i++) {
      expect(mockClient.getTrackCover).toHaveBeenCalledWith(fifteenTracks[i].id);
    }
  });
});
