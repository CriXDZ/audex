import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { ToastBanner } from "../components/ui/ToastBanner";
import { DownloadsView } from "../features/downloads/DownloadsView";
import { ErrorNotice } from "../features/stage/ErrorNotice";
import { ProgressDock } from "../features/stage/ProgressDock";
import { classifyInput, validateSourceInput } from "../lib/inputClassifier";
import type { PipelineOutputDto } from "../services/backendDtos";
import { mapError, mapPipelineOutput } from "../services/mappers";
import { BoundedMetadataCache } from "../services/metadataCache";
import {
  createMockAudexClient,
  SAMPLE_FOLDER_TRACKS
} from "./mocks/audexClientMock";

const mockClient = createMockAudexClient();
vi.mock("../services/audexClient", () => ({
  audexClient: mockClient
}));

const { App } = await import("../App");

function makePipelineOutput(
  qualityReport: PipelineOutputDto["quality_report"]
): PipelineOutputDto {
  return {
    output_path: "C:\\Users\\Test\\Downloads\\Cancion.mp3",
    chapter_paths: [],
    file_size_bytes: 4_200_000,
    elapsed_ms: 3100,
    metadata: {
      id: "track-1",
      title: "Cancion de prueba",
      artist: "Artista Demo",
      album: null,
      duration_seconds: 185,
      source_ext: "mp3",
      source_codec: "mp3",
      source_bitrate_kbps: 320,
      source_sample_rate: 44100,
      is_lossy_source: true,
      cover_url: null,
      thumbnail_url: null,
      cover_candidates: [],
      chapters: [],
      year: null,
      track_number: null,
      total_tracks: null,
      replaygain_track_gain: null,
      replaygain_track_peak: null
    },
    quality_report: qualityReport,
    applied_codec: "Mp3",
    was_smart_remux: false
  };
}

describe("v0.4.4 — Calidad al terminar, caché LRU, clasificador y UX", () => {
  beforeEach(() => {
    vi.clearAllMocks();
    mockClient.getDefaultDestination.mockResolvedValue("C:\\Users\\Test\\Downloads");
    mockClient.listFolderTracks.mockResolvedValue(SAMPLE_FOLDER_TRACKS);
  });

  it("mapea quality_report a mensajes humanos y los muestra en ToastBanner", () => {
    const clean = mapPipelineOutput(
      makePipelineOutput({
        peak_level_db: -1.2,
        rms_level_db: -14.0,
        crest_factor_db: 12.8,
        clipping_samples: 0,
        has_clipping: false,
        low_dynamic_range: false
      }),
      "Mp3"
    );
    expect(clean.qualityNote).toEqual({
      label: "Calidad revisada: audio limpio y equilibrado",
      tone: "ok"
    });

    const clipped = mapPipelineOutput(
      makePipelineOutput({
        peak_level_db: 0.0,
        rms_level_db: -9.0,
        crest_factor_db: 9.0,
        clipping_samples: 42,
        has_clipping: true,
        low_dynamic_range: false
      }),
      "Mp3"
    );
    expect(clipped.qualityNote).toEqual({
      label: "Calidad revisada: saturación leve detectada",
      tone: "warn"
    });

    const lowRange = mapPipelineOutput(
      makePipelineOutput({
        peak_level_db: -1.5,
        rms_level_db: -5.5,
        crest_factor_db: 4.0,
        clipping_samples: 0,
        has_clipping: false,
        low_dynamic_range: true
      }),
      "Mp3"
    );
    expect(lowRange.qualityNote).toEqual({
      label: "Calidad revisada: rango dinámico reducido",
      tone: "warn"
    });

    render(
      <ToastBanner
        toast={{ kind: "track", item: clean }}
        onOpen={vi.fn()}
        onReviewUpdate={vi.fn()}
        onDismiss={vi.fn()}
        onPause={vi.fn()}
        onResume={vi.fn()}
      />
    );
    expect(screen.getByTestId("toast-quality-note")).toHaveTextContent(
      "Calidad revisada: audio limpio y equilibrado"
    );
  });

  it("aplica expulsión LRU, refresco de recencia e invalidación en BoundedMetadataCache", () => {
    const cache = new BoundedMetadataCache<number>(2);
    cache.set("a", 1);
    cache.set("b", 2);
    expect(cache.size).toBe(2);

    // Refresca "a" para que "b" pase a ser la entrada más antigua
    expect(cache.get("a")).toBe(1);
    cache.set("c", 3);

    expect(cache.size).toBe(2);
    expect(cache.get("b")).toBeUndefined();
    expect(cache.get("a")).toBe(1);
    expect(cache.get("c")).toBe(3);

    expect(cache.delete("a")).toBe(true);
    expect(cache.get("a")).toBeUndefined();
    expect(cache.size).toBe(1);
  });

  it("clasifica entradas y previene cruces de pestaña antes de invocar al backend", () => {
    expect(classifyInput("   ")).toBe("empty");
    expect(classifyInput("https://example.com/audio")).toBe("url");
    expect(classifyInput('"C:\\Users\\Test\\tema.mp3"')).toBe("localPath");
    expect(classifyInput("\\\\NAS\\Musica\\tema.flac")).toBe("localPath");
    expect(classifyInput("/home/user/tema.opus")).toBe("localPath");
    expect(classifyInput("algun artista")).toBe("plainText");

    const localInUrl = validateSourceInput("url", "C:\\Music\\track.mp3");
    expect(localInUrl?.headline).toBe("Ruta de archivo detectada");

    const plainInUrl = validateSourceInput("url", "cancion sin enlace");
    expect(plainInUrl?.headline).toBe("Enlace no reconocido");

    const urlInLocal = validateSourceInput("localFile", "https://example.com/audio");
    expect(urlInLocal?.headline).toBe("Enlace web detectado");

    expect(validateSourceInput("url", "https://example.com/audio")).toBeNull();
    expect(validateSourceInput("localFile", "C:\\Music\\track.mp3")).toBeNull();
  });

  it("filtra en DownloadsView, muestra estado vacío al no coincidir y marca la pista activa", async () => {
    const user = userEvent.setup();
    render(
      <DownloadsView
        destinationDir="C:\\Users\\Test\\Downloads"
        tracks={SAMPLE_FOLDER_TRACKS}
        currentTrackId={SAMPLE_FOLDER_TRACKS[0].id}
        isPlaying={true}
        coverMap={{}}
        requestCover={vi.fn().mockResolvedValue(null)}
        onOpenFolder={vi.fn()}
        onPlayToggle={vi.fn()}
        onDeleteTrack={vi.fn().mockResolvedValue(undefined)}
      />
    );

    const rows = screen.getAllByRole("listitem");
    expect(rows[0]).toHaveAttribute("data-active", "true");
    expect(rows[1]).toHaveAttribute("data-active", "false");

    const searchInput = screen.getByRole("textbox", { name: "Buscar en descargas" });
    await user.type(searchInput, "Instrumental");

    expect(screen.getAllByRole("listitem")).toHaveLength(1);
    expect(screen.getByText("Sesión Instrumental")).toBeInTheDocument();

    await user.clear(searchInput);
    await user.type(searchInput, "InexistenteXYZ");
    expect(screen.getByText("Sin coincidencias")).toBeInTheDocument();

    const clearButtons = screen.getAllByRole("button", { name: "Limpiar búsqueda" });
    await user.click(clearButtons[clearButtons.length - 1]);
    expect(screen.getAllByRole("listitem")).toHaveLength(2);
  });

  it("muestra 'Cancelando…' en ProgressDock cuando cancelling está activo", () => {
    render(
      <ProgressDock
        progress={{ stageLabel: "Descargando audio...", downloadedBytes: 1024, percent: 45 }}
        cancelling={true}
        onCancel={vi.fn()}
      />
    );

    const dock = screen.getByTestId("progress-dock");
    expect(dock).toHaveTextContent("Cancelando…");
    expect(screen.getByRole("button", { name: "Cancelando…" })).toBeDisabled();
  });

  it("muestra botón contextual 'Cambiar carpeta' en ErrorNotice solo ante errores de permisos", async () => {
    const permissionError = mapError(new Error("Permission denied writing output folder"));
    expect(permissionError.action).toBe("pickDestination");

    const onPickDestination = vi.fn();
    const onDismiss = vi.fn();
    const user = userEvent.setup();

    const { rerender } = render(
      <ErrorNotice
        error={permissionError}
        onDismiss={onDismiss}
        onPickDestination={onPickDestination}
      />
    );

    const changeBtn = screen.getByRole("button", { name: "Cambiar carpeta" });
    await user.click(changeBtn);
    expect(onDismiss).toHaveBeenCalledTimes(1);
    expect(onPickDestination).toHaveBeenCalledTimes(1);

    const networkError = mapError({
      kind: "network_unreachable",
      summary: "Sin red",
      remediation: null,
      retryable: true
    });
    expect(networkError.action).toBeUndefined();

    rerender(
      <ErrorNotice
        error={networkError}
        onDismiss={onDismiss}
        onPickDestination={onPickDestination}
      />
    );
    expect(screen.queryByRole("button", { name: "Cambiar carpeta" })).toBeNull();
  });

  it("ejecuta atajos globales (Space, Ctrl+L/K, Ctrl+O) sin interferir con inputs ni botones", async () => {
    const playMock = vi.spyOn(HTMLMediaElement.prototype, "play").mockResolvedValue(undefined);
    const pauseMock = vi.spyOn(HTMLMediaElement.prototype, "pause").mockImplementation(() => {});

    const user = userEvent.setup();
    render(<App />);

    expect(await screen.findByTestId("mini-player")).toBeInTheDocument();

    const urlInput = screen.getByPlaceholderText(/Pega un enlace/i);
    await user.click(urlInput);
    expect(urlInput).toHaveFocus();

    // Espacio dentro de input NO debe disparar play
    fireEvent.keyDown(urlInput, { key: " ", code: "Space" });
    expect(playMock).not.toHaveBeenCalled();

    // Espacio sobre un botón tampoco debe disparar play global
    const inspectBtn = screen.getByRole("button", { name: /Inspeccionar/i });
    inspectBtn.focus();
    fireEvent.keyDown(inspectBtn, { key: " ", code: "Space" });
    expect(playMock).not.toHaveBeenCalled();

    // Espacio con foco en document.body sí dispara Play
    (document.activeElement as HTMLElement | null)?.blur();
    fireEvent.keyDown(window, { key: " ", code: "Space" });
    await waitFor(() => {
      expect(playMock).toHaveBeenCalledTimes(1);
    });

    // Ctrl+K enfoca el input de URL
    fireEvent.keyDown(window, { key: "k", ctrlKey: true });
    await waitFor(() => {
      expect(urlInput).toHaveFocus();
    });

    // Cambiar a Archivo local y usar Ctrl+O
    await user.click(screen.getByRole("tab", { name: "Archivo local" }));
    fireEvent.keyDown(window, { key: "o", ctrlKey: true });
    await waitFor(() => {
      expect(mockClient.pickAudioFile).toHaveBeenCalledTimes(1);
    });

    playMock.mockRestore();
    pauseMock.mockRestore();
  });
});
