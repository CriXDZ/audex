import { formatSizeBytes } from "../lib/format";
import type {
  AudexErrorDto,
  AudioQualityDto,
  CheckStateDto,
  DoctorReportDto,
  FolderAudioEntryDto,
  InstallProgressDto,
  LoudnessProfileDto,
  PipelineOutputDto,
  PipelineProgressDto,
  SectionReportDto,
  TrackMetadataDto
} from "./backendDtos";
import type {
  AudioFormat,
  CompletedTrack,
  ExportSettings,
  FolderTrack,
  HealthItem,
  HealthSeverity,
  InspectedTrack,
  JobProgress,
  RepairUpdate,
  SourceKind,
  SystemHealth,
  UserFacingError,
  VolumePreset
} from "./contracts";

export function toAudioQualityDto(settings: ExportSettings): AudioQualityDto {
  if (settings.quality === "lossless") return "Lossless";
  if (settings.quality === "high") {
    return settings.format === "Mp3" ? { Vbr: 0 } : { Bitrate: 320 };
  }
  if (settings.quality === "manual") {
    const clamped = Math.min(1411, Math.max(32, Math.round(settings.manualBitrateKbps)));
    return { Bitrate: Number.isFinite(clamped) ? clamped : 192 };
  }
  return "BestQuality";
}

export function toLoudnessProfileDto(settings: ExportSettings): LoudnessProfileDto {
  const map: Record<Exclude<VolumePreset, "custom">, LoudnessProfileDto> = {
    original: "Off",
    preserveDynamics: "ReplayGain",
    balanced: "Streaming",
    punchy: "Club",
    portable: "Portable",
    broadcast: "Broadcast"
  };

  if (settings.volume === "custom") {
    const target = Math.min(-5, Math.max(-70, settings.customLufs));
    const peak = Math.min(0, Math.max(-9, settings.customTruePeak));
    return {
      Custom: {
        target_lufs: Number.isFinite(target) ? target : -15.0,
        true_peak: Number.isFinite(peak) ? peak : -1.5
      }
    };
  }

  return map[settings.volume];
}

function buildSpecsSummary(meta: TrackMetadataDto): string {
  const parts: string[] = [];
  const codec = (meta.source_codec ?? meta.source_ext ?? "").trim().toUpperCase();
  if (codec) parts.push(codec);
  if (meta.source_bitrate_kbps !== null && meta.source_bitrate_kbps > 0) {
    parts.push(`${meta.source_bitrate_kbps} kbps`);
  }
  if (meta.source_sample_rate !== null && meta.source_sample_rate > 0) {
    const khz = meta.source_sample_rate / 1000;
    parts.push(Number.isInteger(khz) ? `${khz} kHz` : `${khz.toFixed(1)} kHz`);
  }
  return parts.length > 0 ? parts.join(" · ") : "Audio";
}

export function mapTrackMetadata(meta: TrackMetadataDto, key: string): InspectedTrack {
  const rawUrls =
    meta.cover_candidates.length > 0
      ? meta.cover_candidates
      : meta.cover_url
        ? [meta.cover_url]
        : meta.thumbnail_url
          ? [meta.thumbnail_url]
          : [];
  const coverCandidates = rawUrls.filter(
    (url) =>
      url.startsWith("https://") ||
      url.startsWith("http://") ||
      url.startsWith("data:image/")
  );

  return {
    id: meta.id,
    title: meta.title.trim() || "Sin título",
    artist: meta.artist?.trim() || "Artista desconocido",
    durationSeconds: meta.duration_seconds,
    specsSummary: buildSpecsSummary(meta),
    chaptersCount: meta.chapters.length,
    coverCandidates,
    alreadyCompressed: meta.is_lossy_source,
    canDirectCopyCheckKey: key
  };
}

export function mapFolderEntry(
  entry: FolderAudioEntryDto,
  toStreamUrl: (path: string) => string
): FolderTrack {
  return {
    id: entry.path,
    title: entry.title.trim() || entry.filename.replace(/\.[^/.]+$/, ""),
    artist: entry.artist?.trim() || null,
    formatLabel: entry.ext.toUpperCase(),
    sizeBytes: entry.size_bytes,
    durationSeconds: entry.duration_secs,
    streamUrl: toStreamUrl(entry.path)
  };
}

export function mapPipelineProgress(
  evt: PipelineProgressDto,
  sourceKind: SourceKind,
  volume: VolumePreset,
  previous: JobProgress
): JobProgress {
  switch (evt.event) {
    case "starting":
      return { stageLabel: "Conectando...", downloadedBytes: 0, percent: null };
    case "metadata_extracted":
      return {
        stageLabel: sourceKind === "url" ? "Conectando..." : "Procesando audio...",
        downloadedBytes: previous.downloadedBytes,
        percent: null
      };
    case "streaming_bytes":
      if (evt.data <= 0) {
        return { stageLabel: "Conectando...", downloadedBytes: 0, percent: null };
      }
      return {
        stageLabel: "Descargando audio...",
        downloadedBytes: evt.data,
        percent: null
      };
    case "normalizing_loudness":
      return {
        ...previous,
        stageLabel:
          volume === "preserveDynamics"
            ? "Calculando ganancia sin recomprimir..."
            : `Equilibrando volumen (Pasada ${evt.data.pass} de 2)...`
      };
    case "injecting_metadata":
      return { ...previous, stageLabel: "Guardando portada y datos..." };
    case "quality_analyzed":
      return { ...previous, stageLabel: "Revisando calidad del audio..." };
    case "transcoding_chapter":
      return {
        ...previous,
        stageLabel: `Separando capítulo ${evt.data.current} de ${evt.data.total}: ${evt.data.title}`,
        percent: Math.round((evt.data.current / Math.max(1, evt.data.total)) * 100)
      };
    case "finished":
      return { ...previous, stageLabel: "Listo", percent: 100 };
  }
}

export function mapPipelineOutput(
  out: PipelineOutputDto,
  fallbackFormat: AudioFormat
): CompletedTrack {
  const normalized = out.output_path.replace(/\\/g, "/");
  const filename = normalized.slice(normalized.lastIndexOf("/") + 1);
  const dotIdx = filename.lastIndexOf(".");
  const extFromPath =
    dotIdx >= 0 && dotIdx < filename.length - 1
      ? filename.slice(dotIdx + 1).toUpperCase()
      : fallbackFormat.toUpperCase();

  const coverUrl =
    out.metadata.cover_url ??
    out.metadata.thumbnail_url ??
    out.metadata.cover_candidates[0] ??
    null;

  return {
    trackId: out.output_path,
    title: out.metadata.title?.trim() || filename.replace(/\.[^/.]+$/, ""),
    artist: out.metadata.artist?.trim() || null,
    formatLabel: extFromPath,
    sizeBytes: out.file_size_bytes,
    coverUrl:
      coverUrl && (coverUrl.startsWith("https://") || coverUrl.startsWith("http://"))
        ? coverUrl
        : null
  };
}

export function mapError(err: unknown): UserFacingError {
  if (err && typeof err === "object" && "summary" in err) {
    const dto = err as AudexErrorDto;
    return {
      headline: dto.retryable ? "Error temporal" : "No se pudo completar",
      summary: dto.summary,
      remediation: dto.remediation,
      retryable: dto.retryable
    };
  }
  const message =
    err instanceof Error ? err.message : typeof err === "string" ? err : "Ocurrió un problema inesperado.";
  return {
    headline: "No se pudo completar",
    summary: message,
    remediation: null,
    retryable: false
  };
}

function mapCheckState(state: CheckStateDto): HealthSeverity {
  if (state === "fail") return "missing";
  if (state === "warn") return "attention";
  return "ready";
}

function worstSeverity(states: CheckStateDto[]): HealthSeverity {
  if (states.some((s) => s === "fail")) return "missing";
  if (states.some((s) => s === "warn")) return "attention";
  return "ready";
}

function humanizeHealthItem(section: SectionReportDto): HealthItem {
  const severity = worstSeverity(section.checks.map((c) => c.state));
  let title = "Permisos de carpeta";
  let description =
    severity === "ready"
      ? "Carpeta de descargas y herramientas listas"
      : severity === "attention"
        ? "Revisa los permisos de la carpeta"
        : "Sin acceso de escritura en la carpeta";
  let badge = severity === "ready" ? "Correctos" : severity === "attention" ? "Aviso" : "Sin acceso";

  if (section.key === "ffmpeg") {
    const hasHighQuality = section.checks.some((c) => c.label === "Resampler" && c.state === "ok");
    title = "Procesador de audio";
    description =
      severity === "ready"
        ? hasHighQuality
          ? "Calidad de estudio disponible"
          : "Codificadores listos"
        : severity === "attention"
          ? "Faltan extras opcionales"
          : "No encontrado en el equipo";
    badge = severity === "ready" ? "Listo" : severity === "attention" ? "Con avisos" : "Falta";
  } else if (section.key === "yt-dlp") {
    const verCheck = section.checks.find((c) => c.label === "Versión");
    const daysMatch = verCheck?.detail.match(/\((\d+)\s*d[ií]as/i);
    const days = daysMatch ? Number.parseInt(daysMatch[1], 10) : null;
    title = "Extractor web";
    if (severity === "ready") {
      description =
        days === 0
          ? "Actualizado hoy"
          : days === 1
            ? "Actualizado hace 1 día"
            : days !== null
              ? `Actualizado hace ${days} días`
              : "Al día";
    } else if (severity === "attention") {
      description = days !== null ? `Actualizado hace ${days} días` : "Conviene actualizar";
    } else {
      description = "No encontrado en el equipo";
    }
    badge = severity === "ready" ? "Al día" : severity === "attention" ? "Actualizar" : "Falta";
  }

  return {
    key: section.key,
    title,
    description,
    badge,
    severity,
    detailsTitle: section.title,
    detailsVersion: section.version ?? section.source,
    checks: section.checks.map((c) => ({
      label: c.label,
      detail: c.detail,
      severity: mapCheckState(c.state)
    })),
    hints: section.hints
  };
}

export function mapDoctorReport(report: DoctorReportDto): SystemHealth {
  const severity: HealthSeverity =
    report.failures > 0 ? "missing" : report.warnings > 0 ? "attention" : "ready";
  const statusTooltip =
    severity === "missing"
      ? "Estado del motor: Requiere reparación"
      : severity === "attention"
        ? `Estado del motor: ${report.warnings} aviso${report.warnings > 1 ? "s" : ""}`
        : "Estado del motor: 100% listo";

  const items = report.sections.map(humanizeHealthItem);
  const lines = [report.summary];
  for (const item of items) {
    lines.push("", `${item.title} (${item.detailsVersion})`);
    for (const check of item.checks) {
      lines.push(`  - ${check.label}: ${check.detail}`);
    }
  }

  return {
    severity,
    statusTooltip,
    summary: report.summary,
    items,
    canAutoRepair: report.can_auto_repair,
    plainSummaryText: lines.join("\n")
  };
}

export function mapInstallProgress(evt: InstallProgressDto): RepairUpdate {
  switch (evt.event) {
    case "downloading": {
      const pct = evt.data.total_bytes
        ? Math.min(100, Math.round((evt.data.downloaded_bytes / evt.data.total_bytes) * 100))
        : 0;
      return {
        stageLabel: "Descargando componente...",
        percent: pct,
        metricLabel: evt.data.total_bytes ? `${pct}%` : formatSizeBytes(evt.data.downloaded_bytes)
      };
    }
    case "extracting":
      return { stageLabel: "Instalando componente...", percent: 92, metricLabel: "92%" };
    case "updating":
      return { stageLabel: "Actualizando componente...", percent: 50, metricLabel: "50%" };
    case "completed":
      return { stageLabel: evt.data.message, percent: 100, metricLabel: "100%" };
    case "skipped":
      return { stageLabel: evt.data.reason, percent: 100, metricLabel: "100%" };
  }
}
