use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::pin::Pin;
use std::process::Stdio;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, OnceLock};
use std::task::{Context, Poll};
use std::time::{Duration, Instant};
use tokio::io::{AsyncRead, AsyncWrite, AsyncWriteExt, BufReader};
use tokio::process::Child;
use tokio::sync::{mpsc, Semaphore};
use tokio::task::JoinSet;
use tokio_util::sync::CancellationToken;
use tracing::{debug, error, info, instrument, warn};

use crate::error::{AudexError, ProcessFailureDiagnosis, ProcessFailureKind, Result};
use crate::metadata::MetadataEngine;
use crate::process::{BinaryLocation, ProcessCommand};
use crate::types::{
    is_lossy_codec_name, is_windows_reserved_name, validate_cookies_path, validate_output_dir,
    validate_url_with_mode, AudioCodec, AudioQuality, AudioQualityReport, ChapterInfo,
    ConflictPolicy, InputSource, LoudnessProfile, OutputFormat, PipelineOutput, TrackMetadata,
};

static SOXR_SUPPORTED: OnceLock<bool> = OnceLock::new();
static PART_SEQ: AtomicU64 = AtomicU64::new(0);

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct LoudnormMeasurements {
    pub input_i: String,
    pub input_tp: String,
    pub input_lra: String,
    pub input_thresh: String,
    #[serde(default)]
    pub target_offset: String,
}

#[derive(Debug, Clone, Copy)]
pub struct LoudnormPass2Params<'a> {
    pub input_file: &'a Path,
    pub output_file: &'a Path,
    pub codec: AudioCodec,
    pub quality: AudioQuality,
    pub profile: LoudnessProfile,
    pub measured: Option<&'a LoudnormMeasurements>,
    pub aresample_filter: Option<&'a str>,
    pub target_sample_rate: Option<u32>,
    pub source_sample_rate: Option<u32>,
}

struct ChapterTranscodeTask {
    source_file: PathBuf,
    out_dir: PathBuf,
    ext: String,
    chapter_num: usize,
    chapter_title: String,
    start_time: f64,
    end_time: f64,
    conflict_policy: ConflictPolicy,
    chapter_meta: TrackMetadata,
    local_cover: Option<(Vec<u8>, lofty::picture::MimeType)>,
    cancel_token: CancellationToken,
    metadata_engine: Option<MetadataEngine>,
}

struct LoudnessStageParams<'a> {
    ffmpeg_path: &'a Path,
    stage1_path: Option<&'a Path>,
    part_path: &'a Path,
    codec: AudioCodec,
    loudness_profile: LoudnessProfile,
    aresample_filter: Option<&'a str>,
}

const PIPE_BUFFER_BYTES: usize = 128 * 1024;
const PROGRESS_BYTE_THRESHOLD: u64 = 256 * 1024;
const PROGRESS_TIME_THRESHOLD: Duration = Duration::from_millis(100);

struct ProgressPipeWriter<W> {
    inner: W,
    progress_tx: Option<mpsc::Sender<PipelineProgress>>,
    total_bytes: u64,
    last_emitted_bytes: u64,
    last_signal: Instant,
}

impl<W> ProgressPipeWriter<W> {
    fn new(inner: W, progress_tx: Option<mpsc::Sender<PipelineProgress>>) -> Self {
        Self {
            inner,
            progress_tx,
            total_bytes: 0,
            last_emitted_bytes: 0,
            last_signal: Instant::now(),
        }
    }

    fn record_written(&mut self, bytes: usize) {
        self.total_bytes = self.total_bytes.saturating_add(bytes as u64);
        let byte_delta = self.total_bytes.saturating_sub(self.last_emitted_bytes);
        if byte_delta >= PROGRESS_BYTE_THRESHOLD
            || self.last_signal.elapsed() >= PROGRESS_TIME_THRESHOLD
        {
            if let Some(ref tx) = self.progress_tx {
                let _ = tx.try_send(PipelineProgress::StreamingBytes(self.total_bytes));
            }
            self.last_emitted_bytes = self.total_bytes;
            self.last_signal = Instant::now();
        }
    }
}

impl<W: AsyncWrite + Unpin> AsyncWrite for ProgressPipeWriter<W> {
    fn poll_write(
        mut self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        buf: &[u8],
    ) -> Poll<std::io::Result<usize>> {
        let res = Pin::new(&mut self.inner).poll_write(cx, buf);
        if let Poll::Ready(Ok(n)) = &res {
            if *n > 0 {
                self.record_written(*n);
            }
        }
        res
    }

    fn poll_flush(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<std::io::Result<()>> {
        Pin::new(&mut self.inner).poll_flush(cx)
    }

    fn poll_shutdown(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<std::io::Result<()>> {
        Pin::new(&mut self.inner).poll_shutdown(cx)
    }
}

pub struct PartFileGuard {
    path: PathBuf,
    active: bool,
}

impl PartFileGuard {
    pub fn new(path: PathBuf) -> Self {
        Self { path, active: true }
    }

    pub fn disarm(&mut self) {
        self.active = false;
    }
}

impl Drop for PartFileGuard {
    fn drop(&mut self) {
        if self.active && self.path.exists() {
            let _ = std::fs::remove_file(&self.path);
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "event", content = "data", rename_all = "snake_case")]
pub enum PipelineProgress {
    Starting {
        url: String,
    },
    MetadataExtracted(Box<TrackMetadata>),
    StreamingBytes(u64),
    NormalizingLoudness {
        pass: u8,
    },
    InjectingMetadata,
    QualityAnalyzed(AudioQualityReport),
    TranscodingChapter {
        current: usize,
        total: usize,
        title: String,
    },
    Finished {
        output_path: PathBuf,
    },
}

fn default_output_dir() -> PathBuf {
    PathBuf::from(".")
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PipelineOptions {
    #[serde(default)]
    pub url: String,
    #[serde(default)]
    pub input: Option<InputSource>,
    #[serde(default = "default_output_dir")]
    pub output_dir: PathBuf,
    #[serde(default)]
    pub output_format: OutputFormat,
    #[serde(default)]
    pub audio_quality: AudioQuality,
    #[serde(default)]
    pub normalize_loudness: bool,
    #[serde(default)]
    pub loudness_profile: LoudnessProfile,
    #[serde(default)]
    pub target_sample_rate: Option<u32>,
    #[serde(default)]
    pub target_bit_depth: Option<u8>,
    #[serde(default)]
    pub custom_filename: Option<String>,
    #[serde(default)]
    pub cookies_path: Option<PathBuf>,
    #[serde(default)]
    pub conflict_policy: ConflictPolicy,
    #[serde(default)]
    pub strict_server_mode: bool,
    #[serde(default)]
    pub split_chapters: bool,
    #[serde(default)]
    pub analyze_quality: bool,
    #[serde(default)]
    pub preloaded_metadata: Option<TrackMetadata>,
    #[serde(skip)]
    pub cancel_token: CancellationToken,
}

impl PipelineOptions {
    pub fn new(url: impl Into<String>, output_dir: impl Into<PathBuf>) -> Self {
        Self {
            url: url.into(),
            input: None,
            output_dir: output_dir.into(),
            output_format: OutputFormat::default(),
            audio_quality: AudioQuality::default(),
            normalize_loudness: false,
            loudness_profile: LoudnessProfile::default(),
            target_sample_rate: None,
            target_bit_depth: None,
            custom_filename: None,
            cookies_path: None,
            conflict_policy: ConflictPolicy::default(),
            strict_server_mode: false,
            split_chapters: false,
            analyze_quality: false,
            preloaded_metadata: None,
            cancel_token: CancellationToken::new(),
        }
    }

    pub fn from_input(input: InputSource, output_dir: impl Into<PathBuf>) -> Self {
        let url_str = match &input {
            InputSource::Url(u) => u.clone(),
            InputSource::LocalFile(p) => p.to_string_lossy().to_string(),
        };
        let mut opts = Self::new(url_str, output_dir);
        opts.input = Some(input);
        opts
    }

    pub fn effective_input(&self) -> InputSource {
        match &self.input {
            Some(src) => src.clone(),
            None => InputSource::Url(self.url.clone()),
        }
    }

    pub fn effective_loudness_profile(&self) -> LoudnessProfile {
        if self.loudness_profile.is_enabled() {
            self.loudness_profile
        } else if self.normalize_loudness {
            LoudnessProfile::Portable
        } else {
            LoudnessProfile::Off
        }
    }
}

pub struct AudioPipeline {
    options: PipelineOptions,
    progress_tx: Option<mpsc::Sender<PipelineProgress>>,
    metadata_engine: Option<MetadataEngine>,
}

impl AudioPipeline {
    pub fn new(options: PipelineOptions) -> Self {
        Self {
            options,
            progress_tx: None,
            metadata_engine: None,
        }
    }

    pub fn with_progress_sender(mut self, tx: mpsc::Sender<PipelineProgress>) -> Self {
        self.progress_tx = Some(tx);
        self
    }

    pub fn with_cancel_token(mut self, token: CancellationToken) -> Self {
        self.options.cancel_token = token;
        self
    }

    pub fn with_metadata_engine(mut self, engine: MetadataEngine) -> Self {
        self.metadata_engine = Some(engine);
        self
    }

    /// Valida entrada (URL o archivo local), directorio de salida y archivo de cookies.
    ///
    /// # Errors
    /// Retorna `AudexError::InvalidUrl`, `AudexError::InvalidConfiguration` o
    /// `AudexError::FileNotFound` si algún parámetro incumple los controles de seguridad.
    pub fn validate(&self) -> Result<InputSource> {
        validate_output_dir(&self.options.output_dir.to_string_lossy())
            .map_err(AudexError::InvalidConfiguration)?;

        if let Some(ref cookies) = self.options.cookies_path {
            validate_cookies_path(cookies)?;
        }

        match self.options.effective_input() {
            InputSource::Url(u) => {
                let validated_url = validate_url_with_mode(&u, self.options.strict_server_mode)
                    .map_err(AudexError::InvalidUrl)?;
                Ok(InputSource::Url(validated_url))
            }
            InputSource::LocalFile(path) => {
                if !path.exists() {
                    return Err(AudexError::FileNotFound(path));
                }
                if !path.is_file() {
                    return Err(AudexError::InvalidConfiguration(format!(
                        "La ruta de entrada no corresponde a un archivo válido: {}",
                        path.display()
                    )));
                }
                Ok(InputSource::LocalFile(path))
            }
        }
    }

    async fn notify(&self, progress: PipelineProgress) {
        if let Some(ref tx) = self.progress_tx {
            let _ = tx.send(progress).await;
        }
    }

    pub fn build_ytdlp_metadata_cmd(url: &str) -> ProcessCommand {
        Self::build_ytdlp_metadata_cmd_with_cookies(url, None)
    }

    pub fn build_ytdlp_metadata_cmd_with_cookies(
        url: &str,
        cookies_path: Option<&Path>,
    ) -> ProcessCommand {
        let ytdlp_path = ProcessCommand::find_executable("yt-dlp");
        let mut cmd = ProcessCommand::new(ytdlp_path.to_string_lossy())
            .arg("--no-config")
            .arg("-J")
            .arg("--flat-playlist")
            .arg("--no-playlist")
            .arg("--no-warnings");
        if let Some(cookies) = cookies_path {
            cmd = cmd
                .arg("--cookies")
                .arg(cookies.to_string_lossy().to_string());
        }
        cmd.arg("--").arg(url)
    }

    pub fn build_ytdlp_stream_cmd(url: &str) -> ProcessCommand {
        Self::build_ytdlp_stream_cmd_with_cookies(url, None)
    }

    pub fn build_ytdlp_stream_cmd_with_cookies(
        url: &str,
        cookies_path: Option<&Path>,
    ) -> ProcessCommand {
        let ytdlp_path = ProcessCommand::find_executable("yt-dlp");
        let mut cmd = ProcessCommand::new(ytdlp_path.to_string_lossy())
            .arg("--no-config")
            .arg("-f")
            .arg("ba[protocol^=http][ext=webm]/251/ba[protocol^=http]/ba")
            .arg("--no-playlist")
            .arg("-o")
            .arg("-")
            .arg("--no-part")
            .arg("--no-warnings");
        if let Some(cookies) = cookies_path {
            cmd = cmd
                .arg("--cookies")
                .arg(cookies.to_string_lossy().to_string());
        }
        cmd.arg("--").arg(url)
    }

    fn codec_from_extension(output_file: &Path) -> AudioCodec {
        match output_file
            .extension()
            .and_then(|e| e.to_str())
            .unwrap_or("")
            .to_ascii_lowercase()
            .as_str()
        {
            "m4a" => AudioCodec::Aac,
            "mp3" => AudioCodec::Mp3,
            "flac" => AudioCodec::Flac,
            "wav" => AudioCodec::Pcm,
            _ => AudioCodec::Opus,
        }
    }

    pub fn build_ffmpeg_args(
        output_file: &Path,
        codec: AudioCodec,
        quality: AudioQuality,
        normalize_loudness: bool,
    ) -> Vec<String> {
        let mut args = vec![
            "-hide_banner".to_string(),
            "-loglevel".to_string(),
            "error".to_string(),
            "-i".to_string(),
            "pipe:0".to_string(),
            "-map".to_string(),
            "0:a:0".to_string(),
            "-vn".to_string(),
        ];

        let effective_codec = if normalize_loudness && codec == AudioCodec::Copy {
            Self::codec_from_extension(output_file)
        } else {
            codec
        };

        if normalize_loudness && effective_codec != AudioCodec::Copy {
            args.push("-af".to_string());
            args.push("loudnorm=I=-16:TP=-1.5:LRA=11:linear=false".to_string());
        }

        args.extend(quality.to_ffmpeg_args(effective_codec));

        args.push("-y".to_string());
        args.push(output_file.to_string_lossy().to_string());

        args
    }

    pub fn resolve_codec_strategy(
        source_codec: Option<&str>,
        target_format: OutputFormat,
        requested_quality: AudioQuality,
        normalize_loudness: bool,
    ) -> AudioCodec {
        if normalize_loudness {
            return target_format.default_codec();
        }

        let src = source_codec.unwrap_or("").to_lowercase();

        match (src.as_str(), target_format, requested_quality) {
            ("opus", OutputFormat::Opus, AudioQuality::BestQuality) => AudioCodec::Copy,
            ("aac" | "mp4a.40.2", OutputFormat::M4a, AudioQuality::BestQuality) => AudioCodec::Copy,
            (_, format, _) => format.default_codec(),
        }
    }

    pub fn detect_soxr_support() -> bool {
        *SOXR_SUPPORTED.get_or_init(|| {
            let ffmpeg_path = ProcessCommand::find_executable("ffmpeg");
            let mut cmd = ProcessCommand::new(ffmpeg_path.to_string_lossy())
                .args(["-hide_banner", "-buildconf"])
                .to_std_command();
            match cmd.output() {
                Ok(out) => {
                    let stdout = String::from_utf8_lossy(&out.stdout);
                    stdout.contains("enable-libsoxr")
                }
                Err(_) => false,
            }
        })
    }

    pub fn build_aresample_filter(
        source_sr: Option<u32>,
        target_sr: Option<u32>,
        target_bit_depth: Option<u8>,
        target_format: OutputFormat,
        use_soxr: bool,
    ) -> Option<String> {
        let sample_rate_changed = match (source_sr, target_sr) {
            (Some(s), Some(t)) => s != t,
            (None, Some(_)) => true,
            (_, None) => false,
        };

        let needs_16bit_dither = target_bit_depth == Some(16)
            && matches!(target_format, OutputFormat::Wav | OutputFormat::Flac);

        if !sample_rate_changed && !needs_16bit_dither {
            return None;
        }

        if use_soxr {
            Some("aresample=resampler=soxr:precision=28:dither_method=shibata".to_string())
        } else {
            Some("aresample=resampler=swr:dither_method=shibata".to_string())
        }
    }

    pub fn parse_loudnorm_json(stderr: &str) -> Option<LoudnormMeasurements> {
        let start = stderr.rfind('{')?;
        let end = stderr[start..].find('}')? + start;
        let json_slice = &stderr[start..=end];
        serde_json::from_str::<LoudnormMeasurements>(json_slice).ok()
    }

    pub fn build_loudnorm_pass1_args(input_file: &Path, profile: LoudnessProfile) -> Vec<String> {
        let filter = format!(
            "loudnorm=I={}:TP={}:LRA={}:print_format=json",
            profile.target_lufs(),
            profile.true_peak(),
            profile.lra()
        );
        vec![
            "-hide_banner".to_string(),
            "-loglevel".to_string(),
            "info".to_string(),
            "-i".to_string(),
            input_file.to_string_lossy().to_string(),
            "-map".to_string(),
            "0:a:0".to_string(),
            "-vn".to_string(),
            "-af".to_string(),
            filter,
            "-f".to_string(),
            "null".to_string(),
            "-".to_string(),
        ]
    }

    pub fn compute_replay_gain_tags(input_i_db: f64, input_tp_db: f64) -> (String, String) {
        let gain_db = if input_i_db.is_finite() {
            -18.0 - input_i_db
        } else {
            0.0
        };
        let peak_linear = if input_tp_db.is_finite() {
            10f64.powf(input_tp_db / 20.0).max(0.0)
        } else {
            0.0
        };
        (format!("{:+.2} dB", gain_db), format!("{:.6}", peak_linear))
    }

    fn parse_finite_metric(line: &str, key: &str) -> Option<f64> {
        line.split(key)
            .nth(1)?
            .trim()
            .parse::<f64>()
            .ok()
            .filter(|v| v.is_finite())
    }

    pub fn parse_astats_output(stderr: &str) -> AudioQualityReport {
        let mut peak_level_db: Option<f64> = None;
        let mut rms_level_db: Option<f64> = None;
        let mut crest_factor_db: Option<f64> = None;
        let mut clipping_samples: u64 = 0;

        for line in stderr.lines() {
            let trimmed = line.trim();
            if let Some(v) = Self::parse_finite_metric(trimmed, "Peak level dB:") {
                peak_level_db = Some(v);
            } else if let Some(v) = Self::parse_finite_metric(trimmed, "RMS level dB:") {
                rms_level_db = Some(v);
            } else if let Some(v) = Self::parse_finite_metric(trimmed, "Crest factor:") {
                crest_factor_db = Some(v);
            } else if let Some(val_str) = trimmed.split("Number of samples clipped:").nth(1) {
                if let Ok(v) = val_str.trim().parse::<u64>() {
                    clipping_samples = clipping_samples.saturating_add(v);
                }
            }
        }

        if crest_factor_db.is_none() {
            if let (Some(p), Some(r)) = (peak_level_db, rms_level_db) {
                crest_factor_db = Some((p - r).abs());
            }
        }

        let has_clipping = clipping_samples > 0 || peak_level_db.is_some_and(|p| p >= -0.05);
        let low_dynamic_range = crest_factor_db.is_some_and(|c| c < 6.0);

        AudioQualityReport {
            peak_level_db,
            rms_level_db,
            crest_factor_db,
            clipping_samples,
            has_clipping,
            low_dynamic_range,
        }
    }

    pub async fn analyze_audio_quality(file_path: &Path) -> Result<AudioQualityReport> {
        Self::analyze_audio_quality_cancelable(file_path, &CancellationToken::new()).await
    }

    pub async fn analyze_audio_quality_cancelable(
        file_path: &Path,
        cancel_token: &CancellationToken,
    ) -> Result<AudioQualityReport> {
        if cancel_token.is_cancelled() {
            return Err(AudexError::Aborted);
        }
        let ffmpeg_path = ProcessCommand::find_executable("ffmpeg");
        let mut cmd = ProcessCommand::new(ffmpeg_path.to_string_lossy())
            .args([
                "-hide_banner",
                "-loglevel",
                "info",
                "-i",
                &file_path.to_string_lossy(),
                "-map",
                "0:a:0",
                "-vn",
                "-af",
                "astats=metadata=1:reset=0",
                "-f",
                "null",
                "-",
            ])
            .to_tokio_command();
        cmd.stdout(Stdio::null());
        cmd.stderr(Stdio::piped());

        let child = cmd.spawn().map_err(|e| AudexError::ProcessExecution {
            command: "ffmpeg".into(),
            source: e,
        })?;
        let output = Self::wait_child_cancelable(child, "ffmpeg", cancel_token).await?;
        let stderr = String::from_utf8_lossy(&output.stderr);
        Ok(Self::parse_astats_output(&stderr))
    }

    pub fn resolve_loudnorm_sample_rate(
        codec: AudioCodec,
        target_sr: Option<u32>,
        source_sr: Option<u32>,
    ) -> Option<u32> {
        let chosen = target_sr.or(source_sr);
        match codec {
            AudioCodec::Opus => match chosen {
                Some(sr @ (8_000 | 12_000 | 16_000 | 24_000 | 48_000)) => Some(sr),
                _ => Some(48_000),
            },
            AudioCodec::Mp3 | AudioCodec::Aac => Some(chosen.unwrap_or(48_000).min(48_000)),
            AudioCodec::Flac | AudioCodec::Pcm | AudioCodec::Copy => Some(chosen.unwrap_or(48_000)),
        }
    }

    pub fn build_loudnorm_pass2_args(params: &LoudnormPass2Params<'_>) -> Vec<String> {
        let effective_codec = if params.codec == AudioCodec::Copy {
            Self::codec_from_extension(params.output_file)
        } else {
            params.codec
        };

        let loudnorm_filter = match params.measured {
            Some(m) => format!(
                "loudnorm=I={}:TP={}:LRA={}:linear=true:measured_I={}:measured_TP={}:measured_LRA={}:measured_thresh={}:offset={}",
                params.profile.target_lufs(),
                params.profile.true_peak(),
                params.profile.lra(),
                m.input_i,
                m.input_tp,
                m.input_lra,
                m.input_thresh,
                if m.target_offset.is_empty() {
                    "0.0"
                } else {
                    &m.target_offset
                }
            ),
            None => format!(
                "loudnorm=I={}:TP={}:LRA={}:linear=false",
                params.profile.target_lufs(),
                params.profile.true_peak(),
                params.profile.lra()
            ),
        };

        let mut filters = vec![loudnorm_filter];
        if params.profile == LoudnessProfile::Club {
            filters.push("alimiter=limit=-1.0dB:attack=5:release=50".to_string());
        }
        if let Some(aresample) = params.aresample_filter {
            filters.push(aresample.to_string());
        }
        let af_chain = filters.join(",");

        let mut args = vec![
            "-hide_banner".to_string(),
            "-loglevel".to_string(),
            "error".to_string(),
            "-i".to_string(),
            params.input_file.to_string_lossy().to_string(),
            "-map".to_string(),
            "0:a:0".to_string(),
            "-vn".to_string(),
            "-af".to_string(),
            af_chain,
        ];

        if let Some(sr) = Self::resolve_loudnorm_sample_rate(
            effective_codec,
            params.target_sample_rate,
            params.source_sample_rate,
        ) {
            args.push("-ar".to_string());
            args.push(sr.to_string());
        }

        args.extend(params.quality.to_ffmpeg_args(effective_codec));
        args.push("-y".to_string());
        args.push(params.output_file.to_string_lossy().to_string());
        args
    }

    fn extract_relevant_error_line(stderr: &str) -> String {
        let lines: Vec<&str> = stderr
            .lines()
            .map(str::trim)
            .filter(|l| !l.is_empty())
            .collect();

        if let Some(err_line) = lines
            .iter()
            .rev()
            .find(|l| l.to_ascii_lowercase().contains("error:"))
        {
            return (*err_line).to_string();
        }

        if let Some(non_noise) = lines.iter().rev().find(|l| {
            let lower = l.to_ascii_lowercase();
            !lower.starts_with("[youtube]")
                && !lower.starts_with("[info]")
                && !lower.starts_with("[download]")
                && !lower.starts_with("warning:")
        }) {
            return (*non_noise).to_string();
        }

        lines
            .last()
            .map(|l| (*l).to_string())
            .unwrap_or_else(|| stderr.trim().to_string())
    }

    pub fn classify_stderr(command: &str, stderr: &str) -> ProcessFailureDiagnosis {
        let ytdlp_loc = if command == "yt-dlp" {
            ProcessCommand::resolve_binary_location("yt-dlp")
        } else {
            None
        };
        Self::classify_stderr_with_binary(command, stderr, ytdlp_loc.as_ref())
    }

    fn forbidden_remediation(command: &str, ytdlp_location: Option<&BinaryLocation>) -> String {
        if command != "yt-dlp" {
            return "Actualiza yt-dlp con 'yt-dlp -U' o verifica el acceso al origen".to_string();
        }
        match ytdlp_location {
            Some(BinaryLocation::LocalData(path)) => format!(
                "Actualiza yt-dlp ejecutando '\"{}\" -U', instala deno en el PATH o usa --cookies <archivo>",
                path.display()
            ),
            _ => "Actualiza yt-dlp con 'yt-dlp -U', instala deno en el PATH o usa --cookies <archivo>".to_string(),
        }
    }

    fn classify_http_or_access(
        lower: &str,
        command: &str,
        ytdlp_location: Option<&BinaryLocation>,
    ) -> Option<(ProcessFailureKind, String, Option<String>)> {
        if lower.contains("http error 403")
            || lower.contains("403: forbidden")
            || lower.contains("error 403")
        {
            return Some((
                ProcessFailureKind::HttpForbidden403,
                "El origen rechazó la descarga con HTTP 403 Forbidden (acceso denegado o extractor desactualizado)".to_string(),
                Some(Self::forbidden_remediation(command, ytdlp_location)),
            ));
        }
        if lower.contains("http error 429")
            || lower.contains("429: too many requests")
            || lower.contains("too many requests")
        {
            return Some((
                ProcessFailureKind::RateLimited429,
                "El origen limitó temporalmente las solicitudes (HTTP 429 Too Many Requests)"
                    .to_string(),
                Some(
                    "Espera unos minutos antes de reintentar o autentica la sesión con --cookies <archivo>"
                        .to_string(),
                ),
            ));
        }
        if lower.contains("private video")
            || lower.contains("members-only")
            || lower.contains("join this channel")
        {
            return Some((
                ProcessFailureKind::PrivateOrUnavailable,
                "El video es privado o exclusivo para miembros del canal y no puede ser accedido"
                    .to_string(),
                Some(
                    "Verifica los permisos o usa --cookies <archivo> con una cuenta autorizada"
                        .to_string(),
                ),
            ));
        }
        if lower.contains("video unavailable")
            || lower.contains("has been removed")
            || lower.contains("http error 404")
            || lower.contains("http error 410")
        {
            return Some((
                ProcessFailureKind::PrivateOrUnavailable,
                "El video no está disponible o fue eliminado del origen".to_string(),
                Some("Verifica que la URL siga activa en el navegador".to_string()),
            ));
        }
        if lower.contains("sign in to confirm your age")
            || lower.contains("age-restricted")
            || lower.contains("sign in to confirm")
        {
            return Some((
                ProcessFailureKind::AgeRestricted,
                "El video tiene restricción de edad o requiere verificación de cuenta".to_string(),
                Some(
                    "Exporta cookies de sesión desde tu navegador y pásalas con --cookies <archivo>"
                        .to_string(),
                ),
            ));
        }
        if lower.contains("not available in your country")
            || lower.contains("geo-restricted")
            || lower.contains("blocked it in your country")
        {
            return Some((
                ProcessFailureKind::GeoBlocked,
                "El contenido está bloqueado geográficamente para esta región".to_string(),
                Some(
                    "El recurso no está disponible desde tu ubicación geográfica actual"
                        .to_string(),
                ),
            ));
        }
        None
    }

    fn classify_stream_or_network(
        lower: &str,
    ) -> Option<(ProcessFailureKind, String, Option<String>)> {
        if lower.contains("no supported javascript runtime") || lower.contains("js runtime") {
            return Some((
                ProcessFailureKind::JsRuntimeMissing,
                "yt-dlp requiere un runtime JavaScript externo (deno) para extraer este recurso de YouTube".to_string(),
                Some("Instala deno (https://deno.com) en el PATH y actualiza yt-dlp".to_string()),
            ));
        }
        if lower.contains("output file is empty") || lower.contains("no generó bytes de audio") {
            return Some((
                ProcessFailureKind::InvalidStream,
                "El origen no entregó datos de audio: el recurso puede ser privado, restringido o el stream estar vacío".to_string(),
                Some("Ejecuta 'audex doctor' para verificar tus binarios o usa --cookies <archivo>".to_string()),
            ));
        }
        if lower.contains("requested format is not available") || lower.contains("no video formats")
        {
            return Some((
                ProcessFailureKind::InvalidStream,
                "El recurso no ofrece un formato de audio compatible con el selector de streaming"
                    .to_string(),
                Some(
                    "Actualiza yt-dlp o comprueba que el recurso tenga pista de audio".to_string(),
                ),
            ));
        }
        if lower.contains("unsupported url") {
            return Some((
                ProcessFailureKind::InvalidStream,
                "La URL no es reconocida como un recurso descargable por yt-dlp".to_string(),
                Some(
                    "Verifica que el enlace corresponda a un recurso multimedia soportado"
                        .to_string(),
                ),
            ));
        }
        if lower.contains("invalid data found") || lower.contains("moov atom") {
            return Some((
                ProcessFailureKind::InvalidStream,
                "Los datos recibidos están corruptos o en un formato incompatible".to_string(),
                Some("Ejecuta con -vv para inspeccionar el flujo recibido del origen".to_string()),
            ));
        }
        let is_network = lower.contains("getaddrinfo")
            || lower.contains("could not resolve")
            || lower.contains("failed to resolve")
            || lower.contains("name resolution")
            || lower.contains("timed out")
            || lower.contains("connection")
            || lower.contains("network")
            || lower.contains("ssl")
            || lower.contains("urlopen error")
            || lower.contains("unable to download");
        if is_network {
            return Some((
                ProcessFailureKind::NetworkUnreachable,
                "Fallo de conexión de red al contactar el origen: verifique su acceso a Internet"
                    .to_string(),
                Some(
                    "Verifica tu acceso a Internet, DNS, proxy o firewall y vuelve a intentarlo"
                        .to_string(),
                ),
            ));
        }
        None
    }

    pub fn classify_stderr_with_binary(
        command: &str,
        stderr: &str,
        ytdlp_location: Option<&BinaryLocation>,
    ) -> ProcessFailureDiagnosis {
        let lower = stderr.to_lowercase();
        let detail = Self::extract_relevant_error_line(stderr);
        let raw_stderr = stderr.to_string();

        let (kind, summary, remediation) =
            Self::classify_http_or_access(&lower, command, ytdlp_location)
                .or_else(|| Self::classify_stream_or_network(&lower))
                .unwrap_or_else(|| {
                    let fallback_summary = if detail.is_empty() {
                        stderr.trim().to_string()
                    } else {
                        detail.clone()
                    };
                    (ProcessFailureKind::Unknown, fallback_summary, None)
                });

        ProcessFailureDiagnosis {
            kind,
            summary,
            remediation,
            detail,
            raw_stderr,
        }
    }

    pub fn humanize_stderr(stderr: &str) -> String {
        let diag = Self::classify_stderr("", stderr);
        if diag.kind == ProcessFailureKind::Unknown {
            return stderr.to_string();
        }
        if stderr.trim().is_empty() {
            diag.summary
        } else {
            format!("{}\nDetalle técnico: {}", diag.summary, stderr.trim())
        }
    }

    pub fn resolve_conflict_path(target: &Path, policy: ConflictPolicy) -> Option<PathBuf> {
        if !target.exists() {
            return Some(target.to_path_buf());
        }

        match policy {
            ConflictPolicy::Overwrite => Some(target.to_path_buf()),
            ConflictPolicy::Skip => None,
            ConflictPolicy::RenameAuto => {
                let parent = target.parent().unwrap_or_else(|| Path::new("."));
                let stem = target
                    .file_stem()
                    .and_then(|s| s.to_str())
                    .unwrap_or("audio_output");
                let ext = target.extension().and_then(|e| e.to_str()).unwrap_or("");

                for idx in 1u32..=9999 {
                    let candidate_name = if ext.is_empty() {
                        format!("{} ({})", stem, idx)
                    } else {
                        format!("{} ({}).{}", stem, idx, ext)
                    };
                    let candidate = parent.join(candidate_name);
                    if !candidate.exists() {
                        return Some(candidate);
                    }
                }
                Some(target.to_path_buf())
            }
        }
    }

    fn build_part_path(final_path: &Path, ext: &str) -> PathBuf {
        let parent = final_path.parent().unwrap_or_else(|| Path::new("."));
        let stem = final_path
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("audio_output");
        let seq = PART_SEQ.fetch_add(1, Ordering::Relaxed);
        parent.join(format!(
            "{}.audex.part.{}_{}.{}",
            stem,
            std::process::id(),
            seq,
            ext
        ))
    }

    fn build_stage1_path(final_path: &Path) -> PathBuf {
        let parent = final_path.parent().unwrap_or_else(|| Path::new("."));
        let stem = final_path
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("audio_output");
        let seq = PART_SEQ.fetch_add(1, Ordering::Relaxed);
        parent.join(format!(
            "{}.audex.stage1.{}_{}.part.flac",
            stem,
            std::process::id(),
            seq
        ))
    }

    /// Extrae metadatos del recurso sin iniciar el streaming de audio.
    ///
    /// # Errors
    /// Retorna error si la validación falla, el proceso `yt-dlp` falla o la operación es cancelada.
    pub async fn extract_metadata(&self) -> Result<TrackMetadata> {
        let cancel_token = self.options.cancel_token.clone();
        if cancel_token.is_cancelled() {
            return Err(AudexError::Aborted);
        }

        let validated_input = self.validate()?;
        let started = Instant::now();
        let meta = match validated_input {
            InputSource::Url(validated_url) => {
                let meta_cmd = Self::build_ytdlp_metadata_cmd_with_cookies(
                    &validated_url,
                    self.options.cookies_path.as_deref(),
                );
                let meta_json = meta_cmd.output_string_cancelable(&cancel_token).await?;
                let val: serde_json::Value = serde_json::from_str(&meta_json)?;
                let parsed = Self::parse_ytdlp_json(&val);
                drop(val);
                parsed
            }
            InputSource::LocalFile(local_path) => {
                let mut local_meta = MetadataEngine::read_metadata(&local_path)?;
                if local_meta.title.is_empty() {
                    local_meta.title = local_path
                        .file_stem()
                        .map(|s| s.to_string_lossy().to_string())
                        .unwrap_or_default();
                }
                local_meta.source_ext = local_path
                    .extension()
                    .and_then(|e| e.to_str())
                    .map(|s| s.to_ascii_lowercase());
                local_meta
            }
        };
        info!(
            metadata_ms = started.elapsed().as_millis() as u64,
            "Metadatos extraídos"
        );
        Ok(meta)
    }

    pub fn build_chapter_split_args(
        source_file: &Path,
        chapter_part_file: &Path,
        start_time: f64,
        end_time: f64,
    ) -> Vec<String> {
        vec![
            "-hide_banner".to_string(),
            "-loglevel".to_string(),
            "error".to_string(),
            "-ss".to_string(),
            format!("{:.3}", start_time),
            "-to".to_string(),
            format!("{:.3}", end_time),
            "-i".to_string(),
            source_file.to_string_lossy().to_string(),
            "-c".to_string(),
            "copy".to_string(),
            "-avoid_negative_ts".to_string(),
            "make_zero".to_string(),
            "-y".to_string(),
            chapter_part_file.to_string_lossy().to_string(),
        ]
    }

    async fn transcode_single_chapter(
        task: ChapterTranscodeTask,
    ) -> Result<(usize, String, PathBuf)> {
        if task.cancel_token.is_cancelled() {
            return Err(AudexError::Aborted);
        }

        let sanitized =
            Self::sanitize_filename(&format!("{:02} - {}", task.chapter_num, task.chapter_title));
        let file_stem = if sanitized.is_empty() {
            format!("chapter_{:02}", task.chapter_num)
        } else {
            sanitized
        };
        let candidate =
            Self::fit_path_within_limit(&task.out_dir, &format!("{}.{}", file_stem, task.ext), 240);
        let final_path = match Self::resolve_conflict_path(&candidate, task.conflict_policy) {
            Some(p) => p,
            None => return Ok((task.chapter_num, task.chapter_title, candidate)),
        };

        let part_path = Self::build_part_path(&final_path, &task.ext);
        let mut part_guard = PartFileGuard::new(part_path.clone());

        let args = Self::build_chapter_split_args(
            &task.source_file,
            &part_path,
            task.start_time,
            task.end_time,
        );
        let ffmpeg_path = ProcessCommand::find_executable("ffmpeg");
        let mut cmd = ProcessCommand::new(ffmpeg_path.to_string_lossy())
            .args(args)
            .to_tokio_command();
        cmd.stdout(Stdio::null());
        cmd.stderr(Stdio::piped());

        let child = cmd.spawn().map_err(|e| AudexError::ProcessExecution {
            command: "ffmpeg".into(),
            source: e,
        })?;

        let output = Self::wait_child_cancelable(child, "ffmpeg", &task.cancel_token).await?;
        if !output.status.success() {
            let stderr = String::from_utf8_lossy(&output.stderr).to_string();
            return Err(AudexError::ProcessFailed {
                command: "ffmpeg".into(),
                exit_code: output.status.code().unwrap_or(-1),
                stderr,
            });
        }

        let write_res = match task.metadata_engine {
            Some(ref engine) => {
                engine
                    .write_metadata_with_cover(&part_path, &task.chapter_meta, task.local_cover)
                    .await
            }
            None => {
                MetadataEngine::shared()
                    .write_metadata_with_cover(&part_path, &task.chapter_meta, task.local_cover)
                    .await
            }
        };
        if let Err(err) = write_res {
            warn!("Fallo al inyectar metadatos de capítulo: {:?}", err);
        }

        tokio::fs::rename(&part_path, &final_path).await?;
        part_guard.disarm();
        Ok((task.chapter_num, task.chapter_title, final_path))
    }

    async fn drain_chapters_on_cancel(join_set: &mut JoinSet<Result<(usize, String, PathBuf)>>) {
        let drain_all = async { while join_set.join_next().await.is_some() {} };
        if tokio::time::timeout(Duration::from_secs(5), drain_all)
            .await
            .is_err()
        {
            join_set.abort_all();
            while join_set.join_next().await.is_some() {}
        }
    }

    pub async fn split_audio_by_chapters(
        &self,
        source_file: &Path,
        ext: &str,
        base_metadata: &TrackMetadata,
    ) -> Result<Vec<PathBuf>> {
        self.split_audio_by_chapters_with_cover(source_file, ext, base_metadata, None)
            .await
    }

    async fn split_audio_by_chapters_with_cover(
        &self,
        source_file: &Path,
        ext: &str,
        base_metadata: &TrackMetadata,
        local_cover: Option<(Vec<u8>, lofty::picture::MimeType)>,
    ) -> Result<Vec<PathBuf>> {
        let total = base_metadata.chapters.len();
        if total == 0 {
            return Ok(Vec::new());
        }

        let cancel_token = &self.options.cancel_token;
        if cancel_token.is_cancelled() {
            return Err(AudexError::Aborted);
        }
        let conflict_policy = self.options.conflict_policy;
        let max_workers = std::thread::available_parallelism()
            .map(|n| n.get())
            .unwrap_or(2);
        let semaphore = Arc::new(Semaphore::new(max_workers));
        let mut join_set: JoinSet<Result<(usize, String, PathBuf)>> = JoinSet::new();

        for (idx, chapter) in base_metadata.chapters.iter().enumerate() {
            let permit = tokio::select! {
                biased;
                _ = cancel_token.cancelled() => {
                    Self::drain_chapters_on_cancel(&mut join_set).await;
                    return Err(AudexError::Aborted);
                }
                res = semaphore.clone().acquire_owned() => {
                    res.map_err(|_| AudexError::InvalidConfiguration("Semáforo de capítulos cerrado".into()))?
                }
            };

            let chapter_num = idx + 1;
            let chapter_title = chapter.title.clone();
            let mut chapter_meta = base_metadata.clone();
            chapter_meta.title = chapter_title.clone();
            chapter_meta.track_number = Some(chapter_num as u32);
            chapter_meta.total_tracks = Some(total as u32);
            if chapter_meta.album.is_none() && !base_metadata.title.is_empty() {
                chapter_meta.album = Some(base_metadata.title.clone());
            }
            chapter_meta.chapters.clear();

            let task = ChapterTranscodeTask {
                source_file: source_file.to_path_buf(),
                out_dir: self.options.output_dir.clone(),
                ext: ext.to_string(),
                chapter_num,
                chapter_title,
                start_time: chapter.start_time,
                end_time: chapter.end_time,
                conflict_policy,
                chapter_meta,
                local_cover: local_cover.clone(),
                cancel_token: cancel_token.clone(),
                metadata_engine: self.metadata_engine.clone(),
            };

            join_set.spawn(async move {
                let _permit = permit;
                Self::transcode_single_chapter(task).await
            });
        }

        let mut results = Vec::with_capacity(total);
        let mut completed = 0usize;

        while let Some(res) = tokio::select! {
            biased;
            _ = cancel_token.cancelled() => {
                Self::drain_chapters_on_cancel(&mut join_set).await;
                return Err(AudexError::Aborted);
            }
            next = join_set.join_next() => next,
        } {
            let (idx_num, title, path) = res.map_err(|e| {
                AudexError::InvalidConfiguration(format!("Fallo en tarea de capítulo: {}", e))
            })??;
            completed += 1;
            if let Some(ref tx) = self.progress_tx {
                let _ = tx
                    .send(PipelineProgress::TranscodingChapter {
                        current: completed,
                        total,
                        title,
                    })
                    .await;
            }
            results.push((idx_num, path));
        }

        results.sort_by_key(|(idx, _)| *idx);
        Ok(results.into_iter().map(|(_, p)| p).collect())
    }

    async fn wait_child_cancelable(
        mut child: Child,
        command: &str,
        cancel_token: &CancellationToken,
    ) -> Result<std::process::Output> {
        let mut stdout_pipe = child.stdout.take();
        let mut stderr_pipe = child.stderr.take();

        let stdout_task = tokio::spawn(async move {
            let mut buf = Vec::new();
            if let Some(ref mut out) = stdout_pipe {
                let _ = tokio::io::copy(out, &mut buf).await;
            }
            buf
        });
        let stderr_task = tokio::spawn(async move {
            let mut buf = Vec::new();
            if let Some(ref mut err) = stderr_pipe {
                let _ = tokio::io::copy(err, &mut buf).await;
            }
            buf
        });

        let status = tokio::select! {
            biased;
            _ = cancel_token.cancelled() => {
                Self::kill_process(&mut child).await;
                let _ = child.wait().await;
                stdout_task.abort();
                stderr_task.abort();
                return Err(AudexError::Aborted);
            }
            res = child.wait() => res.map_err(|e| AudexError::ProcessExecution {
                command: command.into(),
                source: e,
            })?,
        };

        let stdout = stdout_task.await.unwrap_or_default();
        let stderr = stderr_task.await.unwrap_or_default();
        Ok(std::process::Output {
            status,
            stdout,
            stderr,
        })
    }

    pub async fn pipe_stream_cancelable<R, W>(
        reader_stream: R,
        writer_stream: W,
        progress_tx: Option<mpsc::Sender<PipelineProgress>>,
        cancel_token: &CancellationToken,
    ) -> Result<u64>
    where
        R: AsyncRead + Unpin,
        W: AsyncWrite + Unpin,
    {
        let mut reader = BufReader::with_capacity(PIPE_BUFFER_BYTES, reader_stream);
        let mut writer = ProgressPipeWriter::new(writer_stream, progress_tx.clone());

        let copy_fut = async {
            let copy_result = tokio::io::copy_buf(&mut reader, &mut writer).await;
            let total = writer.total_bytes;
            let _ = writer.inner.shutdown().await;
            drop(writer);

            match copy_result {
                Ok(_) => {
                    if let Some(ref tx) = progress_tx {
                        let _ = tx.try_send(PipelineProgress::StreamingBytes(total));
                    }
                    Ok(total)
                }
                Err(err) if err.kind() == std::io::ErrorKind::BrokenPipe => {
                    warn!("BrokenPipe detectado: FFmpeg cerró stdin antes de terminar el stream");
                    Ok(total)
                }
                Err(err) => Err(AudexError::from(err)),
            }
        };

        tokio::select! {
            biased;
            _ = cancel_token.cancelled() => Err(AudexError::Aborted),
            res = copy_fut => res,
        }
    }

    fn custom_output_filename(custom: &str, ext: &str) -> String {
        let sanitized = Self::sanitize_filename(custom);
        let base = if sanitized.is_empty() {
            "audio_output".to_string()
        } else {
            sanitized
        };
        if base.ends_with(&format!(".{}", ext)) {
            base
        } else {
            format!("{}.{}", base, ext)
        }
    }

    async fn try_skip_existing_output(
        &self,
        candidate: &Path,
        meta: TrackMetadata,
        pipeline_start: Instant,
    ) -> PipelineOutput {
        let file_size_bytes = tokio::fs::metadata(candidate)
            .await
            .map(|m| m.len())
            .unwrap_or(0);
        self.notify(PipelineProgress::Finished {
            output_path: candidate.to_path_buf(),
        })
        .await;
        PipelineOutput {
            output_path: candidate.to_path_buf(),
            chapter_paths: Vec::new(),
            file_size_bytes,
            elapsed_ms: pipeline_start.elapsed().as_millis() as u64,
            metadata: meta,
            quality_report: None,
            applied_codec: self.options.output_format.default_codec(),
            was_smart_remux: false,
        }
    }

    async fn resolve_execution_metadata(
        &self,
        validated_input: &InputSource,
        cancel_token: &CancellationToken,
    ) -> Result<TrackMetadata> {
        if let Some(ref cached) = self.options.preloaded_metadata {
            self.notify(PipelineProgress::MetadataExtracted(Box::new(
                cached.clone(),
            )))
            .await;
            return Ok(cached.clone());
        }

        let meta_start = Instant::now();
        let mut meta = TrackMetadata::default();
        match validated_input {
            InputSource::Url(validated_url) => {
                let meta_cmd = Self::build_ytdlp_metadata_cmd_with_cookies(
                    validated_url,
                    self.options.cookies_path.as_deref(),
                );
                let meta_res = match meta_cmd.output_string_cancelable(cancel_token).await {
                    Ok(json) => Some(Ok(json)),
                    Err(AudexError::Aborted) => return Err(AudexError::Aborted),
                    Err(other) => Some(Err(other)),
                };

                if let Some(Ok(meta_json)) = meta_res {
                    if let Ok(val) = serde_json::from_str::<serde_json::Value>(&meta_json) {
                        meta = Self::parse_ytdlp_json(&val);
                        drop(val);
                        info!(
                            metadata_ms = meta_start.elapsed().as_millis() as u64,
                            "Metadatos extraídos"
                        );
                        self.notify(PipelineProgress::MetadataExtracted(Box::new(meta.clone())))
                            .await;
                    }
                }
            }
            InputSource::LocalFile(local_path) => {
                let fallback_stem = local_path
                    .file_stem()
                    .map(|s| s.to_string_lossy().to_string())
                    .unwrap_or_default();
                let mut local_meta =
                    MetadataEngine::read_metadata(local_path).unwrap_or_else(|_| TrackMetadata {
                        id: fallback_stem.clone(),
                        title: fallback_stem.clone(),
                        ..Default::default()
                    });
                if local_meta.title.is_empty() {
                    local_meta.title = fallback_stem;
                }
                local_meta.source_ext = local_path
                    .extension()
                    .and_then(|e| e.to_str())
                    .map(|s| s.to_ascii_lowercase());
                meta = local_meta;
                self.notify(PipelineProgress::MetadataExtracted(Box::new(meta.clone())))
                    .await;
            }
        }
        Ok(meta)
    }

    async fn run_url_stream_to_ffmpeg(
        &self,
        validated_url: &str,
        ffmpeg_path: &Path,
        ffmpeg_args: Vec<String>,
        cancel_token: &CancellationToken,
    ) -> Result<()> {
        if cancel_token.is_cancelled() {
            return Err(AudexError::Aborted);
        }
        let mut ytdlp_cmd = Self::build_ytdlp_stream_cmd_with_cookies(
            validated_url,
            self.options.cookies_path.as_deref(),
        )
        .to_tokio_command();
        ytdlp_cmd.stdout(Stdio::piped());
        ytdlp_cmd.stderr(Stdio::piped());

        let mut ffmpeg_cmd = ProcessCommand::new(ffmpeg_path.to_string_lossy())
            .args(ffmpeg_args)
            .to_tokio_command();
        ffmpeg_cmd.stdin(Stdio::piped());
        ffmpeg_cmd.stderr(Stdio::piped());

        info!("Iniciando procesos de streaming yt-dlp y ffmpeg");
        let mut child_ytdlp = ytdlp_cmd
            .spawn()
            .map_err(|e| AudexError::ProcessExecution {
                command: "yt-dlp".into(),
                source: e,
            })?;
        let mut child_ffmpeg = ffmpeg_cmd
            .spawn()
            .map_err(|e| AudexError::ProcessExecution {
                command: "ffmpeg".into(),
                source: e,
            })?;

        let ytdlp_stdout =
            child_ytdlp
                .stdout
                .take()
                .ok_or_else(|| AudexError::ProcessExecution {
                    command: "yt-dlp".into(),
                    source: std::io::Error::other("No se pudo capturar stdout de yt-dlp"),
                })?;
        let ffmpeg_stdin =
            child_ffmpeg
                .stdin
                .take()
                .ok_or_else(|| AudexError::ProcessExecution {
                    command: "ffmpeg".into(),
                    source: std::io::Error::other("No se pudo capturar stdin de ffmpeg"),
                })?;

        let ytdlp_stderr = child_ytdlp.stderr.take();
        let ffmpeg_stderr = child_ffmpeg.stderr.take();
        let ytdlp_stderr_task = tokio::spawn(async move {
            let mut buf = Vec::new();
            if let Some(mut err) = ytdlp_stderr {
                let _ = tokio::io::copy(&mut err, &mut buf).await;
            }
            String::from_utf8_lossy(&buf).to_string()
        });
        let ffmpeg_stderr_task = tokio::spawn(async move {
            let mut buf = Vec::new();
            if let Some(mut err) = ffmpeg_stderr {
                let _ = tokio::io::copy(&mut err, &mut buf).await;
            }
            String::from_utf8_lossy(&buf).to_string()
        });

        let copy_res = Self::pipe_stream_cancelable(
            ytdlp_stdout,
            ffmpeg_stdin,
            self.progress_tx.clone(),
            cancel_token,
        )
        .await;

        let bytes_copied = match copy_res {
            Ok(n) => n,
            Err(e) => {
                if !matches!(e, AudexError::Aborted) {
                    error!("Fallo en copia de streaming: {:?}", e);
                } else {
                    warn!("Token de cancelación activado. Terminando procesos secundarios");
                }
                Self::kill_process(&mut child_ytdlp).await;
                Self::kill_process(&mut child_ffmpeg).await;
                let _ = tokio::join!(child_ytdlp.wait(), child_ffmpeg.wait());
                ytdlp_stderr_task.abort();
                ffmpeg_stderr_task.abort();
                return Err(e);
            }
        };

        let (ytdlp_res, ffmpeg_res) = tokio::select! {
            res = async { tokio::join!(child_ytdlp.wait(), child_ffmpeg.wait()) } => res,
            _ = cancel_token.cancelled() => {
                warn!("Token de cancelación activado durante cierre de procesos");
                Self::kill_process(&mut child_ytdlp).await;
                Self::kill_process(&mut child_ffmpeg).await;
                let _ = tokio::join!(child_ytdlp.wait(), child_ffmpeg.wait());
                ytdlp_stderr_task.abort();
                ffmpeg_stderr_task.abort();
                return Err(AudexError::Aborted);
            }
        };
        let ffmpeg_status = ffmpeg_res.map_err(AudexError::from)?;
        let ytdlp_status = ytdlp_res.map_err(AudexError::from)?;
        let ffmpeg_err_output = ffmpeg_stderr_task.await.unwrap_or_default();
        let ytdlp_err_output = ytdlp_stderr_task.await.unwrap_or_default();

        if !ytdlp_status.success() {
            return Err(AudexError::ProcessFailed {
                command: "yt-dlp".into(),
                exit_code: ytdlp_status.code().unwrap_or(-1),
                stderr: if ytdlp_err_output.trim().is_empty() {
                    "Fallo en extracción de stream yt-dlp".to_string()
                } else {
                    ytdlp_err_output
                },
            });
        }

        if bytes_copied == 0 {
            let detail = if ytdlp_err_output.trim().is_empty() {
                "yt-dlp no generó bytes de audio en stdout".to_string()
            } else {
                format!(
                    "yt-dlp no generó bytes de audio en stdout\n{}",
                    ytdlp_err_output.trim()
                )
            };
            return Err(AudexError::ProcessFailed {
                command: "yt-dlp".into(),
                exit_code: ytdlp_status.code().unwrap_or(0),
                stderr: detail,
            });
        }

        if !ffmpeg_status.success() {
            return Err(AudexError::ProcessFailed {
                command: "ffmpeg".into(),
                exit_code: ffmpeg_status.code().unwrap_or(-1),
                stderr: ffmpeg_err_output,
            });
        }

        Ok(())
    }

    async fn run_ffmpeg_args_cancelable(
        ffmpeg_path: &Path,
        args: Vec<String>,
        cancel_token: &CancellationToken,
    ) -> Result<std::process::Output> {
        if cancel_token.is_cancelled() {
            return Err(AudexError::Aborted);
        }
        let mut cmd = ProcessCommand::new(ffmpeg_path.to_string_lossy())
            .args(args)
            .to_tokio_command();
        cmd.stdin(Stdio::null());
        cmd.stderr(Stdio::piped());

        let child = cmd.spawn().map_err(|e| AudexError::ProcessExecution {
            command: "ffmpeg".into(),
            source: e,
        })?;
        let out = Self::wait_child_cancelable(child, "ffmpeg", cancel_token).await?;
        if !out.status.success() {
            return Err(AudexError::ProcessFailed {
                command: "ffmpeg".into(),
                exit_code: out.status.code().unwrap_or(-1),
                stderr: String::from_utf8_lossy(&out.stderr).to_string(),
            });
        }
        Ok(out)
    }

    fn resolve_output_path(&self, meta: &TrackMetadata, ext: &str) -> Option<PathBuf> {
        let output_filename = match self.options.custom_filename {
            Some(ref custom) => Self::custom_output_filename(custom, ext),
            None => Self::generate_dynamic_filename(meta, ext),
        };
        let candidate_path =
            Self::fit_path_within_limit(&self.options.output_dir, &output_filename, 240);
        Self::resolve_conflict_path(&candidate_path, self.options.conflict_policy)
    }

    fn build_stage_ffmpeg_args(
        &self,
        stream_target: &Path,
        codec: AudioCodec,
        loudness_reencode: bool,
        aresample_filter: Option<&str>,
    ) -> Vec<String> {
        let mut ffmpeg_args = if loudness_reencode {
            Self::build_ffmpeg_args(
                stream_target,
                AudioCodec::Flac,
                AudioQuality::Lossless,
                false,
            )
        } else {
            Self::build_ffmpeg_args(stream_target, codec, self.options.audio_quality, false)
        };

        if !loudness_reencode && codec != AudioCodec::Copy {
            if self.options.target_bit_depth == Some(16) && codec == AudioCodec::Flac {
                let insert_pos = ffmpeg_args.len().saturating_sub(2);
                ffmpeg_args.insert(insert_pos, "s16".to_string());
                ffmpeg_args.insert(insert_pos, "-sample_fmt".to_string());
            }
            if let Some(af) = aresample_filter {
                let insert_pos = ffmpeg_args.len().saturating_sub(2);
                ffmpeg_args.insert(insert_pos, af.to_string());
                ffmpeg_args.insert(insert_pos, "-af".to_string());
            }
            if let Some(sr) = self.options.target_sample_rate {
                let insert_pos = ffmpeg_args.len().saturating_sub(2);
                ffmpeg_args.insert(insert_pos, sr.to_string());
                ffmpeg_args.insert(insert_pos, "-ar".to_string());
            }
        }
        ffmpeg_args
    }

    async fn run_ingestion_stage(
        &self,
        validated_input: &InputSource,
        ffmpeg_path: &Path,
        mut ffmpeg_args: Vec<String>,
        cancel_token: &CancellationToken,
    ) -> Result<()> {
        match validated_input {
            InputSource::Url(validated_url) => {
                self.run_url_stream_to_ffmpeg(validated_url, ffmpeg_path, ffmpeg_args, cancel_token)
                    .await
            }
            InputSource::LocalFile(local_path) => {
                for arg in &mut ffmpeg_args {
                    if arg == "pipe:0" {
                        *arg = local_path.to_string_lossy().to_string();
                        break;
                    }
                }
                Self::run_ffmpeg_args_cancelable(ffmpeg_path, ffmpeg_args, cancel_token).await?;
                Ok(())
            }
        }
    }

    async fn run_loudness_stage(
        &self,
        params: &LoudnessStageParams<'_>,
        extracted_meta: &mut TrackMetadata,
        cancel_token: &CancellationToken,
    ) -> Result<()> {
        if let Some(stage1) = params.stage1_path {
            self.notify(PipelineProgress::NormalizingLoudness { pass: 1 })
                .await;
            let pass1_args = Self::build_loudnorm_pass1_args(stage1, params.loudness_profile);
            let pass1_out =
                Self::run_ffmpeg_args_cancelable(params.ffmpeg_path, pass1_args, cancel_token)
                    .await?;
            let pass1_stderr = String::from_utf8_lossy(&pass1_out.stderr);
            let measured = Self::parse_loudnorm_json(&pass1_stderr);

            self.notify(PipelineProgress::NormalizingLoudness { pass: 2 })
                .await;
            let mut pass2_args = Self::build_loudnorm_pass2_args(&LoudnormPass2Params {
                input_file: stage1,
                output_file: params.part_path,
                codec: params.codec,
                quality: self.options.audio_quality,
                profile: params.loudness_profile,
                measured: measured.as_ref(),
                aresample_filter: params.aresample_filter,
                target_sample_rate: self.options.target_sample_rate,
                source_sample_rate: extracted_meta.source_sample_rate,
            });
            if self.options.target_bit_depth == Some(16) && params.codec == AudioCodec::Flac {
                let insert_pos = pass2_args.len().saturating_sub(2);
                pass2_args.insert(insert_pos, "s16".to_string());
                pass2_args.insert(insert_pos, "-sample_fmt".to_string());
            }
            Self::run_ffmpeg_args_cancelable(params.ffmpeg_path, pass2_args, cancel_token).await?;
            return Ok(());
        }

        if params.loudness_profile.is_replay_gain() {
            self.notify(PipelineProgress::NormalizingLoudness { pass: 1 })
                .await;
            let pass1_args =
                Self::build_loudnorm_pass1_args(params.part_path, params.loudness_profile);
            match Self::run_ffmpeg_args_cancelable(params.ffmpeg_path, pass1_args, cancel_token)
                .await
            {
                Ok(pass1_out) => {
                    let pass1_stderr = String::from_utf8_lossy(&pass1_out.stderr);
                    if let Some(measured) = Self::parse_loudnorm_json(&pass1_stderr) {
                        let input_i = measured.input_i.trim().parse::<f64>().unwrap_or(-18.0);
                        let input_tp = measured.input_tp.trim().parse::<f64>().unwrap_or(0.0);
                        let (gain_tag, peak_tag) =
                            Self::compute_replay_gain_tags(input_i, input_tp);
                        extracted_meta.replaygain_track_gain = Some(gain_tag);
                        extracted_meta.replaygain_track_peak = Some(peak_tag);
                    }
                }
                Err(AudexError::Aborted) => return Err(AudexError::Aborted),
                Err(err) => {
                    warn!("Fallo calculando medición ReplayGain: {:?}", err);
                }
            }
        }
        Ok(())
    }

    async fn inject_metadata_if_needed(
        &self,
        part_path: &Path,
        extracted_meta: &TrackMetadata,
        local_cover: Option<(Vec<u8>, lofty::picture::MimeType)>,
    ) {
        let has_metadata = !extracted_meta.title.is_empty()
            || extracted_meta.artist.is_some()
            || extracted_meta.album.is_some()
            || extracted_meta.replaygain_track_gain.is_some()
            || local_cover.is_some();
        if !has_metadata {
            return;
        }
        self.notify(PipelineProgress::InjectingMetadata).await;
        let write_res = match self.metadata_engine {
            Some(ref engine) => {
                engine
                    .write_metadata_with_cover(part_path, extracted_meta, local_cover)
                    .await
            }
            None => {
                MetadataEngine::shared()
                    .write_metadata_with_cover(part_path, extracted_meta, local_cover)
                    .await
            }
        };
        if let Err(err) = write_res {
            warn!("Fallo al inyectar metadatos en el contenedor: {:?}", err);
        }
    }

    async fn run_optional_quality_analysis(
        &self,
        output_path: &Path,
        cancel_token: &CancellationToken,
    ) -> Result<Option<AudioQualityReport>> {
        if !self.options.analyze_quality {
            return Ok(None);
        }
        match Self::analyze_audio_quality_cancelable(output_path, cancel_token).await {
            Ok(report) => {
                self.notify(PipelineProgress::QualityAnalyzed(report.clone()))
                    .await;
                Ok(Some(report))
            }
            Err(AudexError::Aborted) => Err(AudexError::Aborted),
            Err(err) => {
                warn!("Fallo en análisis acústico de calidad: {:?}", err);
                Ok(None)
            }
        }
    }

    #[instrument(skip(self), fields(url = %self.options.url))]
    pub async fn execute(&self) -> Result<PipelineOutput> {
        let pipeline_start = Instant::now();
        let cancel_token = self.options.cancel_token.clone();
        if cancel_token.is_cancelled() {
            return Err(AudexError::Aborted);
        }

        let validated_input = self.validate()?;
        let ext = self.options.output_format.extension();

        if let Some(ref custom) = self.options.custom_filename {
            if self.options.conflict_policy == ConflictPolicy::Skip {
                let filename = Self::custom_output_filename(custom, ext);
                let candidate =
                    Self::fit_path_within_limit(&self.options.output_dir, &filename, 240);
                if candidate.exists() {
                    let meta = self.options.preloaded_metadata.clone().unwrap_or_default();
                    return Ok(self
                        .try_skip_existing_output(&candidate, meta, pipeline_start)
                        .await);
                }
            }
        }

        let starting_label = match &validated_input {
            InputSource::Url(u) => u.clone(),
            InputSource::LocalFile(p) => p.to_string_lossy().to_string(),
        };
        self.notify(PipelineProgress::Starting {
            url: starting_label,
        })
        .await;

        let mut extracted_meta = self
            .resolve_execution_metadata(&validated_input, &cancel_token)
            .await?;

        let output_path = match self.resolve_output_path(&extracted_meta, ext) {
            Some(path) => path,
            None => {
                let candidate_name = match self.options.custom_filename {
                    Some(ref custom) => Self::custom_output_filename(custom, ext),
                    None => Self::generate_dynamic_filename(&extracted_meta, ext),
                };
                let candidate_path =
                    Self::fit_path_within_limit(&self.options.output_dir, &candidate_name, 240);
                info!(
                    "Archivo ya existe y política es Skip; omitiendo: {}",
                    candidate_path.display()
                );
                return Ok(self
                    .try_skip_existing_output(&candidate_path, extracted_meta, pipeline_start)
                    .await);
            }
        };

        let part_path = Self::build_part_path(&output_path, ext);
        let mut part_guard = PartFileGuard::new(part_path.clone());

        let loudness_profile = self.options.effective_loudness_profile();
        let loudness_reencode = loudness_profile.requires_reencode();
        let codec = Self::resolve_codec_strategy(
            extracted_meta.source_codec.as_deref(),
            self.options.output_format,
            self.options.audio_quality,
            loudness_reencode,
        );
        let aresample_filter = if codec != AudioCodec::Copy {
            Self::build_aresample_filter(
                extracted_meta.source_sample_rate,
                self.options.target_sample_rate,
                self.options.target_bit_depth,
                self.options.output_format,
                Self::detect_soxr_support(),
            )
        } else {
            None
        };

        let stage1_path = if loudness_reencode {
            Some(Self::build_stage1_path(&output_path))
        } else {
            None
        };
        let mut stage1_guard = stage1_path.clone().map(PartFileGuard::new);

        let stream_target = stage1_path.as_deref().unwrap_or(&part_path);
        let ffmpeg_args = self.build_stage_ffmpeg_args(
            stream_target,
            codec,
            loudness_reencode,
            aresample_filter.as_deref(),
        );

        let ffmpeg_path = ProcessCommand::find_executable("ffmpeg");
        self.run_ingestion_stage(&validated_input, &ffmpeg_path, ffmpeg_args, &cancel_token)
            .await?;

        self.run_loudness_stage(
            &LoudnessStageParams {
                ffmpeg_path: &ffmpeg_path,
                stage1_path: stage1_path.as_deref(),
                part_path: &part_path,
                codec,
                loudness_profile,
                aresample_filter: aresample_filter.as_deref(),
            },
            &mut extracted_meta,
            &cancel_token,
        )
        .await?;
        drop(stage1_guard.take());

        if cancel_token.is_cancelled() {
            return Err(AudexError::Aborted);
        }

        let local_cover = match &validated_input {
            InputSource::LocalFile(local_path) => MetadataEngine::read_embedded_cover(local_path),
            InputSource::Url(_) => None,
        };

        self.inject_metadata_if_needed(&part_path, &extracted_meta, local_cover.clone())
            .await;

        if cancel_token.is_cancelled() {
            return Err(AudexError::Aborted);
        }

        MetadataEngine::verify_audio_container(&part_path)?;
        tokio::fs::rename(&part_path, &output_path).await?;
        part_guard.disarm();

        let quality_report = self
            .run_optional_quality_analysis(&output_path, &cancel_token)
            .await?;

        let chapter_paths = if self.options.split_chapters && !extracted_meta.chapters.is_empty() {
            self.split_audio_by_chapters_with_cover(&output_path, ext, &extracted_meta, local_cover)
                .await?
        } else {
            Vec::new()
        };

        let file_size_bytes = tokio::fs::metadata(&output_path)
            .await
            .map(|m| m.len())
            .unwrap_or(0);
        let elapsed_ms = pipeline_start.elapsed().as_millis() as u64;

        info!(total_ms = elapsed_ms, "Pipeline completado");

        self.notify(PipelineProgress::Finished {
            output_path: output_path.clone(),
        })
        .await;

        Ok(PipelineOutput {
            output_path,
            chapter_paths,
            file_size_bytes,
            elapsed_ms,
            metadata: extracted_meta,
            quality_report,
            applied_codec: codec,
            was_smart_remux: codec == AudioCodec::Copy,
        })
    }

    pub fn fit_path_within_limit(
        output_dir: &Path,
        filename: &str,
        max_path_chars: usize,
    ) -> PathBuf {
        let joined = output_dir.join(filename);
        if joined.to_string_lossy().chars().count() <= max_path_chars {
            return joined;
        }

        let dir_str = output_dir.to_string_lossy();
        let dir_len = dir_str.chars().count();
        let needs_sep = !dir_str.is_empty() && !dir_str.ends_with('/') && !dir_str.ends_with('\\');
        let sep_len = usize::from(needs_sep);
        let path_obj = Path::new(filename);
        let ext = path_obj.extension().and_then(|e| e.to_str()).unwrap_or("");
        let ext_len = if ext.is_empty() {
            0
        } else {
            1 + ext.chars().count()
        };
        let budget = max_path_chars
            .saturating_sub(dir_len + sep_len + ext_len)
            .max(1);
        let stem = path_obj
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or(filename);

        let mut trimmed_stem: String = stem.chars().take(budget).collect();
        trimmed_stem = trimmed_stem.trim_end_matches([' ', '.']).to_string();
        if trimmed_stem.is_empty() {
            trimmed_stem = "audio".to_string();
        }
        let reserved_head = trimmed_stem
            .split('.')
            .next()
            .unwrap_or(&trimmed_stem)
            .trim_end();
        if is_windows_reserved_name(reserved_head) {
            if budget > 1 {
                let shortened: String = trimmed_stem.chars().take(budget - 1).collect();
                trimmed_stem = format!("_{}", shortened.trim_end_matches([' ', '.']));
            } else {
                trimmed_stem = "_".to_string();
            }
        }

        let final_name = if ext.is_empty() {
            trimmed_stem
        } else {
            format!("{}.{}", trimmed_stem, ext)
        };
        output_dir.join(final_name)
    }

    pub fn sanitize_filename(name: &str) -> String {
        let mut sanitized: String = name
            .chars()
            .map(|c| match c {
                '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|' => '_',
                c if c.is_control() => '_',
                c => c,
            })
            .collect();

        sanitized = sanitized
            .trim_start()
            .trim_end_matches([' ', '.'])
            .to_string();

        if sanitized.chars().count() > 180 {
            sanitized = sanitized.chars().take(180).collect();
            sanitized = sanitized.trim_end_matches([' ', '.']).to_string();
        }

        let stem = sanitized.split('.').next().unwrap_or(&sanitized).trim_end();
        if !sanitized.is_empty() && is_windows_reserved_name(stem) {
            sanitized = format!("_{}", sanitized);
        }

        sanitized
    }

    fn strip_leading_artist_prefix<'a>(text: &'a str, artist: &str) -> Option<&'a str> {
        let mut text_iter = text.char_indices();
        let mut matched_bytes = 0usize;
        for art_ch in artist.chars() {
            let (idx, t_ch) = text_iter.next()?;
            if !t_ch.to_lowercase().eq(art_ch.to_lowercase()) {
                return None;
            }
            matched_bytes = idx + t_ch.len_utf8();
        }
        let rest_trimmed = text[matched_bytes..].trim_start();
        for sep in ["- ", "— ", "– ", ": "] {
            if let Some(after_sep) = rest_trimmed.strip_prefix(sep) {
                return Some(after_sep.trim_start());
            }
        }
        None
    }

    pub fn format_track_label(artist: Option<&str>, title: &str) -> String {
        let artist_trimmed = artist.map(str::trim).filter(|s| !s.is_empty());
        let title_trimmed = title.trim();

        match (artist_trimmed, title_trimmed.is_empty()) {
            (Some(art), false) => {
                if let Some(first_rest) = Self::strip_leading_artist_prefix(title_trimmed, art) {
                    let mut rest = first_rest;
                    let mut has_duplicate = false;
                    while let Some(next_rest) = Self::strip_leading_artist_prefix(rest, art) {
                        has_duplicate = true;
                        rest = next_rest;
                    }
                    if has_duplicate && !rest.is_empty() {
                        return format!("{} - {}", art, rest);
                    }
                    return title_trimmed.to_string();
                }
                format!("{} - {}", art, title_trimmed)
            }
            (None, false) => title_trimmed.to_string(),
            (Some(art), true) => art.to_string(),
            (None, true) => String::new(),
        }
    }

    pub fn generate_dynamic_filename(meta: &TrackMetadata, ext: &str) -> String {
        let label = Self::format_track_label(meta.artist.as_deref(), &meta.title);
        let base_name = if !label.is_empty() {
            label
        } else if !meta.id.is_empty() {
            meta.id.clone()
        } else {
            "audio_output".to_string()
        };

        let sanitized = Self::sanitize_filename(&base_name);
        let final_name = if sanitized.is_empty() {
            "audio_output".to_string()
        } else {
            sanitized
        };

        format!("{}.{}", final_name, ext)
    }

    fn extract_cover_candidates(
        val: &serde_json::Value,
        thumbnail_url: Option<&str>,
    ) -> Vec<String> {
        let mut ranked: Vec<(u8, u64, usize, String)> = Vec::new();
        if let Some(thumbnails) = val.get("thumbnails").and_then(|v| v.as_array()) {
            for (idx, thumb) in thumbnails.iter().enumerate() {
                if let Some(url) = thumb.get("url").and_then(|u| u.as_str()) {
                    let clean_url = url.split('?').next().unwrap_or(url).to_lowercase();
                    let tier = if clean_url.ends_with(".jpg") || clean_url.ends_with(".jpeg") {
                        0
                    } else if clean_url.ends_with(".png") {
                        1
                    } else {
                        2
                    };
                    let width = thumb.get("width").and_then(|v| v.as_u64()).unwrap_or(0);
                    let height = thumb.get("height").and_then(|v| v.as_u64()).unwrap_or(0);
                    let area = width.saturating_mul(height);
                    ranked.push((tier, area, idx, url.to_string()));
                }
            }
        }

        ranked.sort_by(|a, b| {
            a.0.cmp(&b.0)
                .then_with(|| b.1.cmp(&a.1))
                .then_with(|| b.2.cmp(&a.2))
        });

        let mut cover_candidates: Vec<String> = Vec::new();
        for (_, _, _, url) in ranked {
            if !cover_candidates.contains(&url) {
                cover_candidates.push(url);
            }
        }
        if let Some(thumb) = thumbnail_url {
            if !thumb.is_empty() && !cover_candidates.iter().any(|c| c == thumb) {
                cover_candidates.push(thumb.to_string());
            }
        }
        cover_candidates
    }

    fn extract_year(val: &serde_json::Value) -> Option<u32> {
        let upload_date = val.get("upload_date").and_then(|v| v.as_str())?;
        let prefix_4: String = upload_date.trim().chars().take(4).collect();
        prefix_4.parse::<u32>().ok()
    }

    fn extract_chapters(val: &serde_json::Value) -> Vec<ChapterInfo> {
        let Some(chapters) = val.get("chapters").and_then(|v| v.as_array()) else {
            return Vec::new();
        };
        let mut parsed = Vec::new();
        for ch in chapters {
            let title = ch
                .get("title")
                .and_then(|v| v.as_str())
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(ToString::to_string);
            let start = ch.get("start_time").and_then(|v| v.as_f64());
            let end = ch.get("end_time").and_then(|v| v.as_f64());

            if let (Some(title), Some(start_time), Some(end_time)) = (title, start, end) {
                if start_time.is_finite()
                    && end_time.is_finite()
                    && start_time >= 0.0
                    && end_time > start_time
                {
                    parsed.push(ChapterInfo {
                        title,
                        start_time,
                        end_time,
                    });
                }
            }
        }
        parsed
    }

    pub fn parse_ytdlp_json(val: &serde_json::Value) -> TrackMetadata {
        let thumbnail_url = val
            .get("thumbnail")
            .and_then(|v| v.as_str())
            .map(ToString::to_string);
        let cover_candidates = Self::extract_cover_candidates(val, thumbnail_url.as_deref());
        let cover_url = cover_candidates.first().cloned();

        let source_codec = val
            .get("acodec")
            .and_then(|v| v.as_str())
            .map(ToString::to_string);
        let is_lossy_source = source_codec
            .as_deref()
            .map(is_lossy_codec_name)
            .unwrap_or(false);
        let source_bitrate_kbps = val
            .get("abr")
            .or_else(|| val.get("tbr"))
            .and_then(|v| v.as_f64())
            .filter(|v| v.is_finite() && *v > 0.0)
            .map(|v| v.round() as u32);
        let source_sample_rate = val.get("asr").and_then(|v| v.as_u64()).map(|v| v as u32);

        TrackMetadata {
            id: val
                .get("id")
                .and_then(|v| v.as_str())
                .unwrap_or_default()
                .to_string(),
            title: val
                .get("title")
                .and_then(|v| v.as_str())
                .unwrap_or_default()
                .to_string(),
            artist: val
                .get("artist")
                .or_else(|| val.get("uploader"))
                .and_then(|v| v.as_str())
                .map(ToString::to_string),
            album: val
                .get("album")
                .and_then(|v| v.as_str())
                .map(ToString::to_string),
            year: Self::extract_year(val),
            duration_seconds: val.get("duration").and_then(|v| v.as_f64()),
            source_codec,
            source_ext: val
                .get("ext")
                .and_then(|v| v.as_str())
                .map(ToString::to_string),
            source_bitrate_kbps,
            source_sample_rate,
            is_lossy_source,
            thumbnail_url,
            cover_url,
            cover_candidates,
            chapters: Self::extract_chapters(val),
            ..Default::default()
        }
    }

    async fn kill_process(child: &mut Child) {
        if let Err(err) = child.kill().await {
            debug!("No se pudo enviar señal kill al proceso hijo: {:?}", err);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::PartFileGuard;

    #[test]
    fn part_file_guard_cleans_on_drop_and_preserves_when_disarmed() {
        let dir = tempfile::tempdir().expect("tempdir");
        let part_file = dir.path().join("track.audex.part.opus");
        let stage1_file = dir.path().join("track.audex.stage1.part.flac");

        std::fs::write(&part_file, b"partial").expect("write part");
        std::fs::write(&stage1_file, b"stage1").expect("write stage1");

        {
            let _g1 = PartFileGuard::new(part_file.clone());
            let _g2 = PartFileGuard::new(stage1_file.clone());
        }

        assert!(!part_file.exists());
        assert!(!stage1_file.exists());

        std::fs::write(&part_file, b"complete").expect("write complete");
        {
            let mut g = PartFileGuard::new(part_file.clone());
            g.disarm();
        }
        assert!(part_file.exists());
    }
}
