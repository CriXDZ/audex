export type SourceKind = "url" | "localFile";
export type ActiveTab = SourceKind | "downloads";
export type AudioFormat = "Opus" | "Mp3" | "M4a" | "Flac" | "Wav";
export type QualityPreset = "best" | "lossless" | "high" | "manual";
export type VolumePreset =
  | "original"
  | "preserveDynamics"
  | "balanced"
  | "punchy"
  | "portable"
  | "broadcast"
  | "custom";

export interface ExportSettings {
  format: AudioFormat;
  quality: QualityPreset;
  manualBitrateKbps: number;
  volume: VolumePreset;
  customLufs: number;
  customTruePeak: number;
  checkQualityAfter: boolean;
  splitChapters: boolean;
  destinationDir: string;
}

export interface InspectedTrack {
  id: string;
  title: string;
  artist: string;
  durationSeconds: number | null;
  specsSummary: string;
  chaptersCount: number;
  coverCandidates: string[];
  alreadyCompressed: boolean;
  canDirectCopyCheckKey: string;
}

export interface FolderTrack {
  id: string;
  title: string;
  artist: string | null;
  formatLabel: string;
  sizeBytes: number;
  durationSeconds: number | null;
  streamUrl: string;
}

export interface JobProgress {
  stageLabel: string;
  downloadedBytes: number;
  percent: number | null;
}

export interface QualityNote {
  label: string;
  tone: "ok" | "warn";
}

export interface CompletedTrack {
  trackId: string;
  title: string;
  artist: string | null;
  formatLabel: string;
  sizeBytes: number;
  coverUrl: string | null;
  qualityNote?: QualityNote | null;
}

export interface UserFacingError {
  headline: string;
  summary: string;
  remediation: string | null;
  retryable: boolean;
  action?: "pickDestination";
}

export type HealthSeverity = "ready" | "attention" | "missing";

export interface HealthItem {
  key: string;
  title: string;
  description: string;
  badge: string;
  severity: HealthSeverity;
  detailsTitle: string;
  detailsVersion: string;
  checks: Array<{
    label: string;
    detail: string;
    severity: HealthSeverity;
  }>;
  hints: string[];
}

export interface SystemHealth {
  severity: HealthSeverity;
  statusTooltip: string;
  summary: string;
  items: HealthItem[];
  canAutoRepair: boolean;
  plainSummaryText: string;
}

export interface RepairUpdate {
  stageLabel: string;
  percent: number;
  metricLabel: string;
}

export interface WindowStateActions {
  minimize: () => Promise<void>;
  toggleMaximize: () => Promise<void>;
  close: () => Promise<void>;
  isMaximized: () => Promise<boolean>;
  onResize: (cb: () => void) => Promise<() => void>;
}
