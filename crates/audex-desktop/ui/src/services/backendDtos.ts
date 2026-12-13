export type InputSourceDto =
  | { kind: "url"; value: string }
  | { kind: "local_file"; value: string };

export type OutputFormatDto = "Opus" | "M4a" | "Mp3" | "Flac" | "Wav";
export type AudioCodecDto = "Copy" | "Opus" | "Aac" | "Mp3" | "Flac" | "Pcm";

export type AudioQualityDto =
  | "BestQuality"
  | "Lossless"
  | { Bitrate: number }
  | { Vbr: number };

export type LoudnessProfileDto =
  | "Off"
  | "Streaming"
  | "Portable"
  | "Broadcast"
  | "Club"
  | "ReplayGain"
  | { Custom: { target_lufs: number; true_peak: number } };

export interface ChapterInfoDto {
  title: string;
  start_time: number;
  end_time: number;
}

export interface TrackMetadataDto {
  id: string;
  title: string;
  artist: string | null;
  album: string | null;
  year: number | null;
  track_number: number | null;
  total_tracks: number | null;
  duration_seconds: number | null;
  source_codec: string | null;
  source_ext: string | null;
  source_bitrate_kbps: number | null;
  source_sample_rate: number | null;
  is_lossy_source: boolean;
  replaygain_track_gain: string | null;
  replaygain_track_peak: string | null;
  thumbnail_url: string | null;
  cover_url: string | null;
  cover_candidates: string[];
  chapters: ChapterInfoDto[];
}

export interface AudioQualityReportDto {
  peak_level_db: number | null;
  rms_level_db: number | null;
  crest_factor_db: number | null;
  clipping_samples: number;
  has_clipping: boolean;
  low_dynamic_range: boolean;
}

export interface PipelineOutputDto {
  output_path: string;
  chapter_paths: string[];
  file_size_bytes: number;
  elapsed_ms: number;
  metadata: TrackMetadataDto;
  quality_report: AudioQualityReportDto | null;
  applied_codec: AudioCodecDto;
  was_smart_remux: boolean;
}

export type PipelineProgressDto =
  | { event: "starting"; data: { url: string } }
  | { event: "metadata_extracted"; data: TrackMetadataDto }
  | { event: "streaming_bytes"; data: number }
  | { event: "normalizing_loudness"; data: { pass: number } }
  | { event: "injecting_metadata" }
  | { event: "quality_analyzed"; data: AudioQualityReportDto }
  | { event: "transcoding_chapter"; data: { current: number; total: number; title: string } }
  | { event: "finished"; data: { output_path: string } };

export type InstallProgressDto =
  | {
      event: "downloading";
      data: { tool: string; downloaded_bytes: number; total_bytes: number | null };
    }
  | { event: "extracting"; data: { tool: string } }
  | { event: "updating"; data: { tool: string } }
  | { event: "completed"; data: { tool: string; path: string; message: string } }
  | { event: "skipped"; data: { tool: string; reason: string } };

export type CheckStateDto = "ok" | "warn" | "fail";

export interface CheckEntryDto {
  label: string;
  state: CheckStateDto;
  detail: string;
}

export interface SectionReportDto {
  title: string;
  key: string;
  location: string | null;
  source: string;
  version: string | null;
  checks: CheckEntryDto[];
  hints: string[];
}

export interface DoctorReportDto {
  ready: boolean;
  status: string;
  warnings: number;
  failures: number;
  summary: string;
  sections: SectionReportDto[];
  can_auto_repair: boolean;
}

export interface AudexErrorDto {
  kind: string;
  summary: string;
  remediation: string | null;
  retryable: boolean;
  detail: string | null;
}

export interface ConversionRequestDto {
  job_id: string;
  input: InputSourceDto;
  output_dir: string;
  output_format: OutputFormatDto;
  audio_quality: AudioQualityDto;
  loudness_profile: LoudnessProfileDto;
  analyze_quality: boolean;
  split_chapters: boolean;
  cookies_path: string | null;
  custom_filename: string | null;
  preloaded_metadata: TrackMetadataDto | null;
}

export interface FolderAudioEntryDto {
  path: string;
  filename: string;
  ext: string;
  size_bytes: number;
  title: string;
  artist: string | null;
  duration_secs: number | null;
}
