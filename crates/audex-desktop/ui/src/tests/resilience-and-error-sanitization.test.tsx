import { act, fireEvent, render, renderHook, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it, vi } from "vitest";
import {
  createMockAudexClient,
  SAMPLE_FOLDER_TRACKS,
  SAMPLE_INSPECTED
} from "./mocks/audexClientMock";

const mockClient = createMockAudexClient();
vi.mock("../services/audexClient", () => ({
  audexClient: mockClient
}));

const { App } = await import("../App");
const { TrackPreview } = await import("../features/stage/TrackPreview");
const { useAudioPlayer } = await import("../hooks/useAudioPlayer");
const { useDownloadsFolder } = await import("../hooks/useDownloadsFolder");
const { mapError } = await import("../services/mappers");

const FORBIDDEN_TECHNICAL_PATTERN =
  /C:\\|\/Users\/|\bffmpeg\b|\byt-dlp\b|\bloft?y\b|\bdeno\b|audex doctor|--cookies|os error|at Object\./i;

describe("Resiliencia de errores, concurrencia UI, TrackPreview y hooks", () => {
  beforeEach(() => {
    vi.clearAllMocks();
    mockClient.getDefaultDestination.mockResolvedValue("C:\\Users\\Test\\Downloads");
    mockClient.listFolderTracks.mockResolvedValue(SAMPLE_FOLDER_TRACKS);
  });

  it("mapError sanitiza rutas internas, jerga de herramientas y stack traces en todos los caminos", () => {
    const cases: unknown[] = [
      {
        kind: "http_forbidden403",
        summary: "HTTP 403 en C:\\Users\\Alice\\AppData\\Local\\audex\\bin\\yt-dlp.exe",
        remediation: "Ejecuta audex doctor --fix o pasa --cookies C:\\Users\\Alice\\cookies.txt",
        retryable: false,
        detail: null
      },
      {
        kind: "rate_limited429",
        summary: "yt-dlp HTTP 429 Too Many Requests",
        remediation: "Usa --cookies /Users/alice/cookies.txt",
        retryable: true,
        detail: null
      },
      {
        kind: "js_runtime_missing",
        summary: "yt-dlp requiere deno para este recurso",
        remediation: "Instala deno en C:\\Tools\\deno.exe",
        retryable: false,
        detail: null
      },
      {
        kind: "network_unreachable",
        summary: "connection refused at C:\\Users\\Alice\\net.rs (os error 10061)",
        remediation: null,
        retryable: true,
        detail: null
      },
      {
        kind: "unknown",
        summary: "Error al procesar metadatos con lofty en /Users/alice/Music/pista.mp3 (os error 5)",
        remediation: "Verifica ffmpeg en C:\\Program Files\\Audex\\ffmpeg.exe",
        retryable: false,
        detail: null
      },
      new Error(
        "Fallo interno en C:\\Users\\Alice\\App.tsx\n    at Object.<anonymous> (C:\\Users\\Alice\\test.ts:10:5)"
      )
    ];

    for (const raw of cases) {
      const mapped = mapError(raw);
      expect(mapped.summary.length).toBeGreaterThan(0);
      expect(mapped.headline).not.toMatch(FORBIDDEN_TECHNICAL_PATTERN);
      expect(mapped.summary).not.toMatch(FORBIDDEN_TECHNICAL_PATTERN);
      if (mapped.remediation) {
        expect(mapped.remediation).not.toMatch(FORBIDDEN_TECHNICAL_PATTERN);
      }
    }
  });

  it("bloquea doble clic rápido en Descargar/Inspeccionar y cambio de pestaña durante descarga activa", async () => {
    let resolveExport!: (val: {
      trackId: string;
      title: string;
      artist: string | null;
      formatLabel: string;
      sizeBytes: number;
      coverUrl: string | null;
    }) => void;
    let resolveInspect!: (val: typeof SAMPLE_INSPECTED) => void;

    mockClient.inspectSource.mockImplementation(
      () =>
        new Promise((res) => {
          resolveInspect = res;
        })
    );
    mockClient.startExport.mockImplementation(
      () =>
        new Promise((res) => {
          resolveExport = res;
        })
    );

    const user = userEvent.setup();
    render(<App />);

    const input = screen.getByPlaceholderText(/Pega un enlace/i);
    await user.click(input);
    await user.paste("https://example.com/media/audio-sample");

    const inspectBtn = screen.getByRole("button", { name: /Inspeccionar/i });
    fireEvent.click(inspectBtn);
    fireEvent.click(inspectBtn);
    expect(mockClient.inspectSource).toHaveBeenCalledTimes(1);

    await act(async () => {
      resolveInspect(SAMPLE_INSPECTED);
      await Promise.resolve();
    });
    expect(
      await screen.findByRole("heading", { name: "Estudio Acústico" })
    ).toBeInTheDocument();

    const downloadBtn = screen.getByRole("button", { name: /Descargar OPUS/i });
    fireEvent.click(downloadBtn);
    fireEvent.click(downloadBtn);
    expect(mockClient.startExport).toHaveBeenCalledTimes(1);
    expect(await screen.findByTestId("progress-dock")).toBeInTheDocument();

    await user.click(screen.getByRole("tab", { name: /Archivo local/i }));
    await user.click(screen.getByRole("tab", { name: /Descargas/i }));
    expect(screen.getByTestId("progress-dock")).toBeInTheDocument();
    expect(screen.queryByRole("region", { name: "Descargas de la carpeta" })).not.toBeInTheDocument();

    await act(async () => {
      resolveExport({
        trackId: SAMPLE_FOLDER_TRACKS[0].id,
        title: "Estudio Acústico",
        artist: "Archivo Sonoro",
        formatLabel: "OPUS",
        sizeBytes: 3_145_728,
        coverUrl: null
      });
      await Promise.resolve();
    });
  });

  it("TrackPreview avanza entre candidatos fallidos y limpia portada cuando todos fallan", () => {
    const onResolvedCover = vi.fn();
    render(
      <TrackPreview
        track={{
          ...SAMPLE_INSPECTED,
          coverCandidates: ["https://example.com/bad-1.jpg", "https://example.com/bad-2.jpg"]
        }}
        canDirectCopy={false}
        outputFormat="Mp3"
        onResolvedCover={onResolvedCover}
      />
    );

    const img = screen.getByAltText("Portada de la pista");
    expect(img).toHaveAttribute("src", "https://example.com/bad-1.jpg");

    fireEvent.error(img);
    expect(img).toHaveAttribute("src", "https://example.com/bad-2.jpg");

    fireEvent.error(img);
    expect(onResolvedCover).toHaveBeenCalledWith(null);
  });

  it("useDownloadsFolder resiste desmontaje durante carga y errores en getTrackCover", async () => {
    let resolveList!: (tracks: typeof SAMPLE_FOLDER_TRACKS) => void;
    mockClient.listFolderTracks.mockImplementationOnce(
      () =>
        new Promise((res) => {
          resolveList = res;
        })
    );
    mockClient.getTrackCover.mockRejectedValueOnce(new Error("fallo lectura portada"));

    const { result, unmount } = renderHook(() =>
      useDownloadsFolder("C:\\Users\\Test\\Downloads", true)
    );

    const coverRes = await result.current.requestCover(SAMPLE_FOLDER_TRACKS[0].id);
    expect(coverRes).toBeNull();

    unmount();
    await act(async () => {
      resolveList(SAMPLE_FOLDER_TRACKS);
      await Promise.resolve();
    });
    expect(result.current.tracks).toEqual([]);
  });

  it("useAudioPlayer ignora NaN en seek/volumen y limpia estado al vaciar la carpeta", async () => {
    const requestCover = vi.fn().mockResolvedValue(null);
    const { result, rerender } = renderHook(
      ({ tracks }) => useAudioPlayer(tracks, requestCover),
      { initialProps: { tracks: SAMPLE_FOLDER_TRACKS } }
    );

    await waitFor(() => {
      expect(result.current.currentTrack?.id).toBe(SAMPLE_FOLDER_TRACKS[0].id);
    });

    act(() => {
      result.current.previewSeek(Number.NaN);
      result.current.commitSeek(Number.POSITIVE_INFINITY);
      result.current.setVolume(Number.NaN);
    });
    expect(result.current.volume).toBe(0.9);
    expect(result.current.currentTime).toBe(0);

    rerender({ tracks: [] });
    await waitFor(() => {
      expect(result.current.currentTrack).toBeNull();
      expect(result.current.isPlaying).toBe(false);
    });
  });
});
