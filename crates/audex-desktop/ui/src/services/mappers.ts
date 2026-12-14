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
  QualityNote,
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

  let qualityNote: QualityNote | null = null;
  if (out.quality_report) {
    if (out.quality_report.has_clipping) {
      qualityNote = {
        label: "Calidad revisada: saturación leve detectada",
        tone: "warn"
      };
    } else if (out.quality_report.low_dynamic_range) {
      qualityNote = {
        label: "Calidad revisada: rango dinámico reducido",
        tone: "warn"
      };
    } else {
      qualityNote = {
        label: "Calidad revisada: audio limpio y equilibrado",
        tone: "ok"
      };
    }
  }

  return {
    trackId: out.output_path,
    title: out.metadata.title?.trim() || filename.replace(/\.[^/.]+$/, ""),
    artist: out.metadata.artist?.trim() || null,
    formatLabel: extFromPath,
    sizeBytes: out.file_size_bytes,
    coverUrl:
      coverUrl && (coverUrl.startsWith("https://") || coverUrl.startsWith("http://"))
        ? coverUrl
        : null,
    qualityNote
  };
}

const TECHNICAL_JARGON_PATTERN =
  /\b(ffmpeg|yt-dlp|lofty|deno|tauri|ipc|panic|stack backtrace|os error|stderr|stdout|audex doctor|--cookies|--output-dir)\b/i;

const PATH_OR_TRACE_PATTERN =
  /(?:[A-Za-z]:\\[^\s'"]+|\/(?:Users|home|var|tmp|etc|opt|mnt)\/[^\s'"]+|\n\s*at\s+[^\n]+)/;

function sanitizeUserText(raw: string): string {
  return raw
    .replace(/\r?\n\s*at\s+.*$/gms, "")
    .replace(/[A-Za-z]:\\[^\s'"]+/g, "")
    .replace(/\/(?:Users|home|var|tmp|etc|opt|mnt)\/[^\s'"]+/g, "")
    .replace(/\(os error \d+\)/gi, "")
    .replace(/\s{2,}/g, " ")
    .trim();
}

function containsTechnicalJargon(text: string): boolean {
  return TECHNICAL_JARGON_PATTERN.test(text) || PATH_OR_TRACE_PATTERN.test(text);
}

function humanizeByKind(kind: AudexErrorDto["kind"]): {
  summary: string;
  remediation: string | null;
} | null {
  switch (kind) {
    case "http_forbidden403":
      return {
        summary: "El sitio rechazó el acceso al recurso.",
        remediation:
          "Abre Estado del motor para actualizar las herramientas o verifica que el enlace sea público."
      };
    case "rate_limited429":
      return {
        summary: "El sitio limitó temporalmente las solicitudes.",
        remediation: "Espera unos minutos y vuelve a intentarlo."
      };
    case "js_runtime_missing":
      return {
        summary: "Falta un componente del sistema para leer este enlace.",
        remediation: "Abre Estado del motor o comprueba tu entorno e inténtalo de nuevo."
      };
    case "age_restricted":
      return {
        summary: "Este recurso requiere verificación de cuenta y no puede procesarse aquí.",
        remediation: null
      };
    case "geo_blocked":
      return {
        summary: "Este contenido no está disponible en tu región.",
        remediation: null
      };
    case "private_or_unavailable":
      return {
        summary: "El recurso no está disponible, es privado o fue eliminado.",
        remediation: "Verifica que el enlace siga activo y sea público."
      };
    case "network_unreachable":
      return {
        summary: "No se pudo conectar. Verifica tu conexión a internet.",
        remediation: "Comprueba tu red, VPN o firewall y vuelve a intentarlo."
      };
    case "invalid_stream":
      return {
        summary: "No se encontró una pista de audio compatible en este enlace.",
        remediation: "Comprueba que el enlace tenga audio y vuelve a intentarlo."
      };
    case "unknown":
    default:
      return null;
  }
}

function humanizeUnknownMessage(rawText: string): {
  summary: string;
  remediation: string | null;
} {
  const lower = rawText.toLowerCase();
  if (/cancelad|abortad/.test(lower)) {
    return { summary: "Operación cancelada.", remediation: null };
  }
  if (/no encontrado|not found|enoent/.test(lower)) {
    return { summary: "No se encontró el archivo o la carpeta indicada.", remediation: null };
  }
  if (/permiso|permission denied|acceso denegado/.test(lower)) {
    return {
      summary: "No tienes permisos de escritura en la carpeta elegida.",
      remediation: "Elige otra carpeta de destino e inténtalo de nuevo."
    };
  }
  if (/dependencia|no encontrado en path/.test(lower)) {
    return {
      summary: "Falta una herramienta necesaria para procesar el audio.",
      remediation: "Abre Estado del motor para repararlo automáticamente."
    };
  }
  if (/metadatos|contenedor|lofty/.test(lower)) {
    return { summary: "No se pudo leer o guardar el archivo de audio.", remediation: null };
  }
  if (/\burl\b|enlace/.test(lower)) {
    return {
      summary: "El enlace ingresado no es válido.",
      remediation: "Usa un enlace web válido (http:// o https://)."
    };
  }
  const cleaned = sanitizeUserText(rawText);
  if (cleaned && !containsTechnicalJargon(cleaned)) {
    return { summary: cleaned, remediation: null };
  }
  return {
    summary: "Ocurrió un problema inesperado al procesar el audio.",
    remediation: "Inténtalo de nuevo o revisa el Estado del motor."
  };
}

const DESTINATION_PERMISSION_PATTERN =
  /permiso|permission denied|acceso denegado|carpeta de salida|no tienes permisos|solo lectura|read-only|carpeta elegida/i;

function resolveErrorAction(
  summary: string,
  remediation: string | null
): UserFacingError["action"] {
  const combined = `${summary} ${remediation ?? ""}`;
  return DESTINATION_PERMISSION_PATTERN.test(combined) ? "pickDestination" : undefined;
}

export function mapError(err: unknown): UserFacingError {
  if (err && typeof err === "object" && "summary" in err) {
    const dto = err as AudexErrorDto;
    const rawSummary = typeof dto.summary === "string" ? dto.summary : "";
    const rawRemediation = typeof dto.remediation === "string" ? dto.remediation : null;
    const headline = dto.retryable ? "Error temporal" : "No se pudo completar";

    const byKind = dto.kind ? humanizeByKind(dto.kind) : null;
    if (byKind) {
      const cleanRaw = sanitizeUserText(rawSummary);
      const summary =
        cleanRaw && !containsTechnicalJargon(rawSummary) ? cleanRaw : byKind.summary;
      const cleanRem = rawRemediation ? sanitizeUserText(rawRemediation) : "";
      const remediation =
        cleanRem && rawRemediation && !containsTechnicalJargon(rawRemediation)
          ? cleanRem
          : byKind.remediation;
      return {
        headline,
        summary,
        remediation,
        retryable: Boolean(dto.retryable),
        action: resolveErrorAction(summary, remediation)
      };
    }

    const fallback = humanizeUnknownMessage(rawSummary);
    const cleanRem = rawRemediation ? sanitizeUserText(rawRemediation) : "";
    const remediation =
      cleanRem && rawRemediation && !containsTechnicalJargon(rawRemediation)
        ? cleanRem
        : fallback.remediation;
    return {
      headline,
      summary: fallback.summary,
      remediation,
      retryable: Boolean(dto.retryable),
      action: resolveErrorAction(fallback.summary, remediation)
    };
  }

  const rawMessage =
    err instanceof Error ? err.message : typeof err === "string" ? err : "";
  const humanized = humanizeUnknownMessage(rawMessage);
  return {
    headline: "No se pudo completar",
    summary: humanized.summary,
    remediation: humanized.remediation,
    retryable: false,
    action: resolveErrorAction(humanized.summary, humanized.remediation)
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
