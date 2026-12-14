import { Channel, convertFileSrc, invoke } from "@tauri-apps/api/core";
import { desktopDir, downloadDir } from "@tauri-apps/api/path";
import { getCurrentWebview } from "@tauri-apps/api/webview";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { open } from "@tauri-apps/plugin-dialog";
import { openUrl, revealItemInDir } from "@tauri-apps/plugin-opener";
import type {
  ConversionRequestDto,
  DoctorReportDto,
  FolderAudioEntryDto,
  InputSourceDto,
  InstallProgressDto,
  PipelineOutputDto,
  PipelineProgressDto,
  TrackMetadataDto
} from "./backendDtos";
import type {
  CompletedTrack,
  ExportSettings,
  FolderTrack,
  InspectedTrack,
  JobProgress,
  RepairUpdate,
  SourceKind,
  SystemHealth,
  WindowStateActions
} from "./contracts";
import {
  mapDoctorReport,
  mapError,
  mapFolderEntry,
  mapInstallProgress,
  mapPipelineOutput,
  mapPipelineProgress,
  mapTrackMetadata,
  toAudioQualityDto,
  toLoudnessProfileDto
} from "./mappers";
import { BoundedMetadataCache } from "./metadataCache";

const rawMetadataCache = new BoundedMetadataCache<TrackMetadataDto>(30);

function toInputDto(kind: SourceKind, rawValue: string): InputSourceDto {
  return kind === "url"
    ? { kind: "url", value: rawValue.trim() }
    : { kind: "local_file", value: rawValue.trim() };
}

function makeSourceKey(kind: SourceKind, rawValue: string): string {
  return `${kind}:${rawValue.trim()}`;
}

export const audexClient = {
  async getDefaultDestination(): Promise<string> {
    try {
      const dir = await downloadDir();
      if (dir.trim()) return dir;
    } catch {
      // Fallback a backend nativo
    }
    try {
      const rustDir = await invoke<string | null>("cmd_default_output_dir");
      if (rustDir && rustDir.trim()) return rustDir;
    } catch {
      // Fallback a escritorio
    }
    try {
      const desk = await desktopDir();
      if (desk.trim()) return desk;
    } catch {
      // Fallback al directorio actual
    }
    return ".";
  },

  async pickAudioFile(): Promise<string | null> {
    const selected = await open({
      multiple: false,
      directory: false,
      filters: [
        {
          name: "Audio y Multimedia",
          extensions: ["mp3", "m4a", "opus", "ogg", "flac", "wav", "webm", "mp4", "mkv"]
        }
      ]
    });
    return typeof selected === "string" ? selected : null;
  },

  async pickDestinationFolder(): Promise<string | null> {
    const selected = await open({
      multiple: false,
      directory: true
    });
    return typeof selected === "string" ? selected : null;
  },

  async openFolder(folderPath: string): Promise<void> {
    try {
      await invoke<void>("open_folder", { path: folderPath || "." });
    } catch (err) {
      throw mapError(err);
    }
  },

  async openRepository(): Promise<void> {
    await openUrl("https://github.com/CriXDZ/audex");
  },

  async revealTrack(trackId: string, fallbackDir: string): Promise<void> {
    try {
      await revealItemInDir(trackId);
    } catch {
      await invoke<void>("open_folder", { path: fallbackDir || "." }).catch(() => undefined);
    }
  },

  async inspectSource(kind: SourceKind, rawValue: string): Promise<InspectedTrack> {
    const input = toInputDto(kind, rawValue);
    const key = makeSourceKey(kind, rawValue);
    try {
      const dto = await invoke<TrackMetadataDto>("cmd_probe_media", {
        input,
        cookiesPath: null
      });
      rawMetadataCache.set(key, dto);
      const mapped = mapTrackMetadata(dto, key);
      if (kind === "localFile" && mapped.coverCandidates.length === 0) {
        const localCover = await audexClient.getTrackCover(rawValue.trim());
        if (localCover) {
          return { ...mapped, coverCandidates: [localCover] };
        }
      }
      return mapped;
    } catch (err) {
      throw mapError(err);
    }
  },

  async isDirectCopyAvailable(checkKey: string, settings: ExportSettings): Promise<boolean> {
    const dto = rawMetadataCache.get(checkKey);
    if (!dto) return false;
    try {
      return await invoke<boolean>("cmd_can_smart_remux", {
        sourceCodec: dto.source_codec,
        outputFormat: settings.format,
        audioQuality: toAudioQualityDto(settings),
        loudnessProfile: toLoudnessProfileDto(settings)
      });
    } catch {
      return false;
    }
  },

  async startExport(
    jobId: string,
    kind: SourceKind,
    rawValue: string,
    settings: ExportSettings,
    onProgress: (progress: JobProgress) => void,
    onMetadataDiscovered: (track: InspectedTrack) => void
  ): Promise<CompletedTrack> {
    const input = toInputDto(kind, rawValue);
    const key = makeSourceKey(kind, rawValue);
    const preloaded = rawMetadataCache.get(key) ?? null;
    const localCover =
      kind === "localFile" ? await audexClient.getTrackCover(rawValue.trim()) : null;

    let currentProgress: JobProgress = {
      stageLabel: "Conectando...",
      downloadedBytes: 0,
      percent: null
    };

    const channel = new Channel<PipelineProgressDto>();
    channel.onmessage = (evt) => {
      if (evt.event === "metadata_extracted") {
        rawMetadataCache.set(key, evt.data);
        const discovered = mapTrackMetadata(evt.data, key);
        onMetadataDiscovered(
          localCover && discovered.coverCandidates.length === 0
            ? { ...discovered, coverCandidates: [localCover] }
            : discovered
        );
      }
      currentProgress = mapPipelineProgress(evt, kind, settings.volume, currentProgress);
      onProgress(currentProgress);
    };

    const request: ConversionRequestDto = {
      job_id: jobId,
      input,
      output_dir: settings.destinationDir.trim() || ".",
      output_format: settings.format,
      audio_quality: toAudioQualityDto(settings),
      loudness_profile: toLoudnessProfileDto(settings),
      analyze_quality: settings.checkQualityAfter,
      split_chapters: settings.splitChapters,
      cookies_path: null,
      custom_filename: null,
      preloaded_metadata: preloaded
    };

    try {
      const output = await invoke<PipelineOutputDto>("cmd_start_conversion", {
        request,
        onProgress: channel
      });
      return mapPipelineOutput(output, settings.format);
    } catch (err) {
      if (kind === "url") {
        rawMetadataCache.delete(key);
      }
      throw mapError(err);
    }
  },

  async cancelExport(jobId: string): Promise<void> {
    try {
      await invoke<boolean>("cmd_cancel_job", { jobId });
    } catch (err) {
      throw mapError(err);
    }
  },

  async listFolderTracks(destinationDir: string): Promise<FolderTrack[]> {
    try {
      const entries = await invoke<FolderAudioEntryDto[]>("list_folder_audio", {
        dir: destinationDir.trim() || "."
      });
      return entries.map((entry) => mapFolderEntry(entry, (filePath) => convertFileSrc(filePath)));
    } catch {
      return [];
    }
  },

  async getTrackCover(trackId: string): Promise<string | null> {
    try {
      const dataUrl = await invoke<string | null>("get_audio_cover", { path: trackId });
      return dataUrl && dataUrl.startsWith("data:image/") ? dataUrl : null;
    } catch {
      return null;
    }
  },

  async deleteTrack(trackId: string, destinationDir: string): Promise<void> {
    try {
      await invoke<void>("delete_audio_file", {
        path: trackId,
        dir: destinationDir.trim() || "."
      });
    } catch (err) {
      throw mapError(err);
    }
  },

  async checkSystemHealth(outputDir?: string): Promise<SystemHealth> {
    try {
      const report = await invoke<DoctorReportDto>("cmd_diagnose", {
        outputDir: outputDir?.trim() || null
      });
      return mapDoctorReport(report);
    } catch (err) {
      throw mapError(err);
    }
  },

  async repairSystem(
    onUpdate: (update: RepairUpdate) => void,
    outputDir?: string
  ): Promise<SystemHealth> {
    const channel = new Channel<InstallProgressDto>();
    channel.onmessage = (evt) => {
      onUpdate(mapInstallProgress(evt));
    };
    try {
      const report = await invoke<DoctorReportDto>("cmd_repair", {
        outputDir: outputDir?.trim() || null,
        onProgress: channel
      });
      return mapDoctorReport(report);
    } catch (err) {
      throw mapError(err);
    }
  },

  async subscribeFileDrop(callbacks: {
    onDragStateChange: (dragging: boolean) => void;
    onFileDrop: (filePath: string) => void;
  }): Promise<() => void> {
    try {
      const unlisten = await getCurrentWebview().onDragDropEvent((event) => {
        if (event.payload.type === "over" || event.payload.type === "enter") {
          callbacks.onDragStateChange(true);
        } else if (event.payload.type === "leave") {
          callbacks.onDragStateChange(false);
        } else if (event.payload.type === "drop") {
          callbacks.onDragStateChange(false);
          const firstPath = event.payload.paths[0];
          if (firstPath) {
            callbacks.onFileDrop(firstPath);
          }
        }
      });
      return unlisten;
    } catch {
      return () => undefined;
    }
  },

  getWindowActions(): WindowStateActions | null {
    try {
      const appWindow = getCurrentWindow();
      return {
        minimize: () => appWindow.minimize(),
        toggleMaximize: () => appWindow.toggleMaximize(),
        close: () => appWindow.close(),
        isMaximized: () => appWindow.isMaximized(),
        onResize: (cb) => appWindow.onResized(cb)
      };
    } catch {
      return null;
    }
  }
};
