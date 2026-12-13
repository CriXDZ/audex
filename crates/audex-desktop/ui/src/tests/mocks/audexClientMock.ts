import { vi } from "vitest";
import type { FolderTrack, InspectedTrack, SystemHealth } from "../../services/contracts";

export const DEFAULT_DOWNLOADS_DIR = "C:\\Users\\Test\\Downloads";

export const SAMPLE_INSPECTED: InspectedTrack = {
  id: "track-abc",
  title: "Estudio Acústico",
  artist: "Archivo Sonoro",
  durationSeconds: 221,
  specsSummary: "OPUS · 138 kbps · 48 kHz",
  chaptersCount: 0,
  coverCandidates: ["https://example.com/cover.jpg"],
  alreadyCompressed: true,
  canDirectCopyCheckKey: "url:https://example.com/media/audio-sample"
};

export const SAMPLE_FOLDER_TRACKS: FolderTrack[] = [
  {
    id: "C:\\Users\\Test\\Downloads\\Estudio Acustico.mp3",
    title: "Estudio Acústico",
    artist: "Archivo Sonoro",
    formatLabel: "MP3",
    sizeBytes: 8_493_465,
    durationSeconds: 221,
    streamUrl: "asset://localhost/Estudio%20Acustico.mp3"
  },
  {
    id: "C:\\Users\\Test\\Downloads\\Sesion Instrumental.opus",
    title: "Sesión Instrumental",
    artist: "Ensamble Local",
    formatLabel: "OPUS",
    sizeBytes: 5_120_000,
    durationSeconds: 243,
    streamUrl: "asset://localhost/Sesion%20Instrumental.opus"
  }
];

const SAMPLE_HEALTH: SystemHealth = {
  severity: "ready",
  statusTooltip: "Estado del motor: 100% listo",
  summary: "Todo está listo para descargar y convertir.",
  canAutoRepair: false,
  plainSummaryText: "Procesador de audio: Listo\nExtractor web: Al día",
  items: [
    {
      key: "ffmpeg",
      title: "Procesador de audio",
      description: "Calidad de estudio disponible",
      badge: "Listo",
      severity: "ready",
      detailsTitle: "Procesador de audio",
      detailsVersion: "7.1",
      checks: [{ label: "Calidad", detail: "Estudio", severity: "ready" }],
      hints: []
    },
    {
      key: "yt-dlp",
      title: "Extractor web",
      description: "Actualizado hoy",
      badge: "Al día",
      severity: "ready",
      detailsTitle: "Extractor web",
      detailsVersion: "2026.12.01",
      checks: [{ label: "Versión", detail: "Al día", severity: "ready" }],
      hints: []
    }
  ]
};

export function createMockAudexClient() {
  return {
    getDefaultDestination: vi.fn().mockResolvedValue(DEFAULT_DOWNLOADS_DIR),
    pickAudioFile: vi.fn().mockResolvedValue(null),
    pickDestinationFolder: vi.fn().mockResolvedValue(null),
    openFolder: vi.fn().mockResolvedValue(undefined),
    revealTrack: vi.fn().mockResolvedValue(undefined),
    openRepository: vi.fn().mockResolvedValue(undefined),
    inspectSource: vi.fn().mockResolvedValue(SAMPLE_INSPECTED),
    isDirectCopyAvailable: vi.fn().mockResolvedValue(false),
    startExport: vi.fn().mockResolvedValue({
      trackId: "C:\\Users\\Test\\Downloads\\Estudio Acustico.mp3",
      title: "Estudio Acústico",
      artist: "Archivo Sonoro",
      formatLabel: "MP3",
      sizeBytes: 8_493_465,
      coverUrl: "https://example.com/cover.jpg"
    }),
    cancelExport: vi.fn().mockResolvedValue(undefined),
    listFolderTracks: vi.fn().mockResolvedValue([] as FolderTrack[]),
    getTrackCover: vi.fn().mockResolvedValue(null as string | null),
    deleteTrack: vi.fn().mockResolvedValue(undefined),
    checkSystemHealth: vi.fn().mockResolvedValue(SAMPLE_HEALTH),
    repairSystem: vi.fn().mockResolvedValue(SAMPLE_HEALTH),
    subscribeFileDrop: vi.fn().mockResolvedValue(() => undefined),
    getWindowActions: vi.fn().mockReturnValue(null)
  };
}
