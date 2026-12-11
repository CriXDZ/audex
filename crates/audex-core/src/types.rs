use serde::{Deserialize, Serialize};
use std::fmt;
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};
use std::path::{Path, PathBuf};

use crate::error::{AudexError, Result};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
pub enum ConflictPolicy {
    #[default]
    RenameAuto,
    Overwrite,
    Skip,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, Default)]
pub enum LoudnessProfile {
    #[default]
    Off,
    Streaming,
    Portable,
    Broadcast,
    Club,
    ReplayGain,
    Custom {
        target_lufs: f32,
        true_peak: f32,
    },
}

impl LoudnessProfile {
    pub fn is_enabled(&self) -> bool {
        !matches!(self, Self::Off)
    }

    pub fn is_replay_gain(&self) -> bool {
        matches!(self, Self::ReplayGain)
    }

    pub fn requires_reencode(&self) -> bool {
        !matches!(self, Self::Off | Self::ReplayGain)
    }

    pub fn target_lufs(&self) -> f32 {
        match self {
            Self::Off | Self::Portable => -16.0,
            Self::Streaming => -14.0,
            Self::Broadcast => -23.0,
            Self::Club => -10.5,
            Self::ReplayGain => -18.0,
            Self::Custom { target_lufs, .. } => {
                if target_lufs.is_finite() {
                    target_lufs.clamp(-70.0, -5.0)
                } else {
                    -16.0
                }
            }
        }
    }

    pub fn true_peak(&self) -> f32 {
        match self {
            Self::Off | Self::Streaming | Self::Portable => -1.5,
            Self::Broadcast | Self::Club | Self::ReplayGain => -1.0,
            Self::Custom { true_peak, .. } => {
                if true_peak.is_finite() {
                    true_peak.clamp(-9.0, 0.0)
                } else {
                    -1.5
                }
            }
        }
    }

    pub fn lra(&self) -> f32 {
        match self {
            Self::Broadcast => 7.0,
            Self::Club => 9.0,
            _ => 11.0,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct AudioQualityReport {
    pub peak_level_db: Option<f64>,
    pub rms_level_db: Option<f64>,
    pub crest_factor_db: Option<f64>,
    pub clipping_samples: u64,
    pub has_clipping: bool,
    pub low_dynamic_range: bool,
}

pub fn is_lossy_codec_name(codec: &str) -> bool {
    let lower = codec.trim().to_ascii_lowercase();
    if lower.is_empty() || lower == "none" {
        return false;
    }
    !matches!(
        lower.as_str(),
        "flac" | "alac" | "wav" | "aiff" | "ape" | "wavpack" | "dsd"
    ) && !lower.starts_with("pcm_")
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
pub enum OutputFormat {
    #[default]
    Opus,
    M4a,
    Mp3,
    Flac,
    Wav,
}

impl OutputFormat {
    pub fn extension(&self) -> &'static str {
        match self {
            Self::Opus => "opus",
            Self::M4a => "m4a",
            Self::Mp3 => "mp3",
            Self::Flac => "flac",
            Self::Wav => "wav",
        }
    }

    pub fn default_codec(&self) -> AudioCodec {
        match self {
            Self::Opus => AudioCodec::Opus,
            Self::M4a => AudioCodec::Aac,
            Self::Mp3 => AudioCodec::Mp3,
            Self::Flac => AudioCodec::Flac,
            Self::Wav => AudioCodec::Pcm,
        }
    }
}

impl fmt::Display for OutputFormat {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.extension())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum AudioCodec {
    Copy,
    Opus,
    Aac,
    Mp3,
    Flac,
    Pcm,
}

impl AudioCodec {
    pub fn ffmpeg_codec_name(&self) -> &'static str {
        match self {
            Self::Copy => "copy",
            Self::Opus => "libopus",
            Self::Aac => "aac",
            Self::Mp3 => "libmp3lame",
            Self::Flac => "flac",
            Self::Pcm => "pcm_s16le",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
pub enum AudioQuality {
    #[default]
    BestQuality,
    Lossless,
    Bitrate(u32),
    Vbr(u8),
}

impl AudioQuality {
    pub fn to_ffmpeg_args(&self, codec: AudioCodec) -> Vec<String> {
        match (self, codec) {
            (_, AudioCodec::Copy) => vec!["-c:a".into(), "copy".into()],
            (_, AudioCodec::Flac) => vec!["-c:a".into(), "flac".into()],
            (Self::Lossless, AudioCodec::Pcm) => vec!["-c:a".into(), "pcm_s24le".into()],
            (_, AudioCodec::Pcm) => vec!["-c:a".into(), "pcm_s16le".into()],
            (Self::BestQuality, AudioCodec::Opus) => vec![
                "-c:a".into(),
                "libopus".into(),
                "-b:a".into(),
                "160k".into(),
            ],
            (Self::BestQuality, AudioCodec::Aac) => {
                vec!["-c:a".into(), "aac".into(), "-b:a".into(), "256k".into()]
            }
            (Self::BestQuality, AudioCodec::Mp3) => vec![
                "-c:a".into(),
                "libmp3lame".into(),
                "-q:a".into(),
                "0".into(),
            ],
            (Self::Lossless, other) => Self::BestQuality.to_ffmpeg_args(other),
            (Self::Bitrate(kbps), c) => {
                let safe_kbps = (*kbps).clamp(32, 1411);
                vec![
                    "-c:a".into(),
                    c.ffmpeg_codec_name().into(),
                    "-b:a".into(),
                    format!("{}k", safe_kbps),
                ]
            }
            (Self::Vbr(q), AudioCodec::Mp3) => vec![
                "-c:a".into(),
                "libmp3lame".into(),
                "-q:a".into(),
                q.to_string(),
            ],
            (Self::Vbr(q), AudioCodec::Opus) => {
                let bitrate = if *q <= 1 {
                    "192k"
                } else if *q <= 3 {
                    "160k"
                } else {
                    "128k"
                };
                vec![
                    "-c:a".into(),
                    "libopus".into(),
                    "-vbr".into(),
                    "on".into(),
                    "-b:a".into(),
                    bitrate.into(),
                ]
            }
            (Self::Vbr(q), AudioCodec::Aac) => vec![
                "-c:a".into(),
                "aac".into(),
                "-q:a".into(),
                (*q).clamp(1, 5).to_string(),
            ],
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", content = "value", rename_all = "snake_case")]
pub enum InputSource {
    Url(String),
    LocalFile(PathBuf),
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PipelineOutput {
    pub output_path: PathBuf,
    pub chapter_paths: Vec<PathBuf>,
    pub file_size_bytes: u64,
    pub elapsed_ms: u64,
    pub metadata: TrackMetadata,
    pub quality_report: Option<AudioQualityReport>,
    pub applied_codec: AudioCodec,
    pub was_smart_remux: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ChapterInfo {
    pub title: String,
    pub start_time: f64,
    pub end_time: f64,
}

#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct TrackMetadata {
    pub id: String,
    pub title: String,
    pub artist: Option<String>,
    pub album: Option<String>,
    pub year: Option<u32>,
    pub track_number: Option<u32>,
    #[serde(default)]
    pub total_tracks: Option<u32>,
    pub duration_seconds: Option<f64>,
    pub source_codec: Option<String>,
    pub source_ext: Option<String>,
    #[serde(default)]
    pub source_bitrate_kbps: Option<u32>,
    #[serde(default)]
    pub source_sample_rate: Option<u32>,
    #[serde(default)]
    pub is_lossy_source: bool,
    #[serde(default)]
    pub replaygain_track_gain: Option<String>,
    #[serde(default)]
    pub replaygain_track_peak: Option<String>,
    pub thumbnail_url: Option<String>,
    pub cover_url: Option<String>,
    #[serde(default)]
    pub cover_candidates: Vec<String>,
    #[serde(default)]
    pub chapters: Vec<ChapterInfo>,
}

const WINDOWS_RESERVED_NAMES: &[&str] = &[
    "CON", "PRN", "AUX", "NUL", "COM1", "COM2", "COM3", "COM4", "COM5", "COM6", "COM7", "COM8",
    "COM9", "LPT1", "LPT2", "LPT3", "LPT4", "LPT5", "LPT6", "LPT7", "LPT8", "LPT9",
];

pub fn is_windows_reserved_name(stem: &str) -> bool {
    let upper = stem.to_ascii_uppercase();
    WINDOWS_RESERVED_NAMES.contains(&upper.as_str())
}

pub fn sanitize_youtube_url(parsed: &url::Url) -> Option<String> {
    let host = parsed.host_str()?.to_lowercase();
    let host_clean = host.strip_prefix("www.").unwrap_or(&host);

    if host_clean == "youtube.com"
        || host_clean == "m.youtube.com"
        || host_clean == "music.youtube.com"
    {
        if parsed.path() == "/watch" {
            let video_id = parsed
                .query_pairs()
                .find(|(k, _)| k == "v")
                .map(|(_, v)| v.to_string())?;
            if !video_id.is_empty() {
                return Some(format!("https://www.youtube.com/watch?v={video_id}"));
            }
        }
    } else if host_clean == "youtu.be" {
        let path = parsed.path().trim_start_matches('/');
        let video_id = path.split('/').next().unwrap_or("");
        if !video_id.is_empty() {
            return Some(format!("https://www.youtube.com/watch?v={video_id}"));
        }
    }

    None
}

fn is_disallowed_ipv4(ip: Ipv4Addr) -> bool {
    let octets = ip.octets();
    let is_cgnat = octets[0] == 100 && (octets[1] & 0b1100_0000) == 64;
    let is_benchmark = octets[0] == 198 && (octets[1] == 18 || octets[1] == 19);
    octets[0] == 0
        || ip.is_loopback()
        || ip.is_private()
        || ip.is_link_local()
        || ip.is_unspecified()
        || ip.is_broadcast()
        || ip.is_documentation()
        || ip.is_multicast()
        || is_cgnat
        || is_benchmark
}

fn is_disallowed_ipv6(ip: Ipv6Addr) -> bool {
    let segs = ip.segments();
    let is_unique_local = (segs[0] & 0xfe00) == 0xfc00;
    let is_link_local = (segs[0] & 0xffc0) == 0xfe80;
    let is_discard_only = segs[0] == 0x0100 && segs[1] == 0 && segs[2] == 0 && segs[3] == 0;
    if let Some(mapped) = ip.to_ipv4_mapped() {
        return is_disallowed_ipv4(mapped);
    }
    if segs[0] == 0x0064 && segs[1] == 0xff9b && segs[2..6] == [0; 4] {
        let nat64_v4 = Ipv4Addr::new(
            (segs[6] >> 8) as u8,
            segs[6] as u8,
            (segs[7] >> 8) as u8,
            segs[7] as u8,
        );
        return is_disallowed_ipv4(nat64_v4);
    }
    if segs[0..6] == [0; 6] && (segs[6] != 0 || segs[7] > 1) {
        let compat = Ipv4Addr::new(
            (segs[6] >> 8) as u8,
            segs[6] as u8,
            (segs[7] >> 8) as u8,
            segs[7] as u8,
        );
        return is_disallowed_ipv4(compat);
    }
    ip.is_loopback()
        || ip.is_unspecified()
        || ip.is_multicast()
        || is_unique_local
        || is_link_local
        || is_discard_only
}

pub fn is_private_or_local_host(host: &str) -> bool {
    let lower = host
        .trim()
        .trim_start_matches('[')
        .trim_end_matches(']')
        .trim_end_matches('.')
        .to_ascii_lowercase();
    if lower == "localhost"
        || lower.ends_with(".localhost")
        || lower.ends_with(".local")
        || lower.ends_with(".internal")
    {
        return true;
    }

    if let Ok(ip) = lower.parse::<IpAddr>() {
        return match ip {
            IpAddr::V4(v4) => is_disallowed_ipv4(v4),
            IpAddr::V6(v6) => is_disallowed_ipv6(v6),
        };
    }

    false
}

/// Valida y normaliza una URL HTTP/HTTPS para su uso seguro en el pipeline.
///
/// # Errors
/// Retorna un mensaje descriptivo si la URL está vacía, inicia con `-`, contiene
/// caracteres de control, usa un esquema distinto de `http`/`https`, carece de host
/// válido o (en modo estricto) apunta a un host o IP privada/local.
pub fn validate_url_with_mode(
    val: &str,
    strict_server_mode: bool,
) -> std::result::Result<String, String> {
    if val.chars().any(char::is_control) {
        return Err("URL inválida: contiene caracteres de control no permitidos".into());
    }

    let trimmed = val.trim();
    if trimmed.is_empty() {
        return Err("URL no puede estar vacía ni contener solo espacios".into());
    }

    if trimmed.starts_with('-') {
        return Err("URL inválida: no puede comenzar con '-'".into());
    }

    if let Ok(parsed) = url::Url::parse(trimmed) {
        match parsed.scheme() {
            "http" | "https" => {
                let host = match parsed.host_str() {
                    Some(h) if !h.is_empty() => h,
                    _ => {
                        return Err(format!(
                            "URL inválida o malformada sin host válido: {}",
                            val
                        ));
                    }
                };

                if strict_server_mode && is_private_or_local_host(host) {
                    return Err(format!(
                        "Host o dirección IP privada/local no permitida en modo estricto: {}",
                        host
                    ));
                }

                if let Some(clean_yt) = sanitize_youtube_url(&parsed) {
                    return Ok(clean_yt);
                }

                Ok(trimmed.to_string())
            }
            scheme => Err(format!(
                "Esquema de URL no soportado '{}'. Audex solo soporta http:// y https://",
                scheme
            )),
        }
    } else {
        Err(format!("URL inválida o malformada: {}", val))
    }
}

/// Valida y normaliza una URL HTTP/HTTPS en modo estándar.
///
/// # Errors
/// Retorna un mensaje descriptivo si la URL no cumple el contrato de seguridad.
pub fn validate_url(val: &str) -> std::result::Result<String, String> {
    validate_url_with_mode(val, false)
}

/// Valida un bitrate personalizado en kbps dentro del rango operativo permitido.
///
/// # Errors
/// Retorna un mensaje descriptivo si el valor no es un entero válido entre 32 y 1411.
pub fn validate_bitrate_kbps(val: &str) -> std::result::Result<u32, String> {
    val.trim()
        .parse::<u32>()
        .ok()
        .filter(|&v| (32..=1411).contains(&v))
        .ok_or_else(|| "Ingrese un bitrate válido entre 32 y 1411 kbps".to_string())
}

/// Valida un directorio de salida frente a path traversal, caracteres ilegales
/// y nombres reservados de dispositivo en Windows.
///
/// # Errors
/// Retorna un mensaje descriptivo si la ruta es inválida o insegura.
pub fn validate_output_dir(val: &str) -> std::result::Result<PathBuf, String> {
    if val.chars().any(char::is_control) {
        return Err("Ruta de salida contiene caracteres de control no permitidos".into());
    }

    if val.trim().is_empty() {
        return Err("Ruta de salida no puede estar vacía".into());
    }

    if val.chars().count() > 240 {
        return Err(
            "Ruta de salida excede el máximo seguro de 240 caracteres para compatibilidad con Windows"
                .into(),
        );
    }

    for comp in Path::new(val).components() {
        if let std::path::Component::ParentDir = comp {
            return Err("Path traversal ('..') no permitido en el directorio de salida".into());
        }
    }

    let forbidden_chars = ['<', '>', '"', '|', '?', '*'];
    if val.chars().any(|c| forbidden_chars.contains(&c)) {
        return Err(format!(
            "Ruta contiene caracteres no permitidos (<, >, \", |, ?, *): {}",
            val
        ));
    }

    let path = PathBuf::from(val);
    for component in path.components() {
        let name_os = component.as_os_str().to_string_lossy();
        let stem = name_os.split('.').next().unwrap_or(&name_os).trim_end();
        if is_windows_reserved_name(stem) {
            return Err(format!(
                "El componente '{}' es un nombre reservado de dispositivo del sistema en Windows",
                name_os
            ));
        }
        if matches!(component, std::path::Component::Normal(_)) {
            if name_os.contains(':') {
                return Err(format!(
                    "El componente '{}' contiene ':' no permitido en rutas normales",
                    name_os
                ));
            }
            if name_os.ends_with(' ') || name_os.ends_with('.') {
                return Err(format!(
                    "El componente '{}' no puede terminar en espacio o punto en Windows",
                    name_os
                ));
            }
        }
    }

    Ok(path)
}

/// Verifica que el archivo de cookies exista, sea un archivo regular y sea legible.
///
/// # Errors
/// Retorna `AudexError::FileNotFound` si no existe o `AudexError::InvalidConfiguration`
/// si no es un archivo regular o no puede abrirse para lectura.
pub fn validate_cookies_path(path: &Path) -> Result<()> {
    if !path.exists() {
        return Err(AudexError::FileNotFound(path.to_path_buf()));
    }
    if !path.is_file() {
        return Err(AudexError::InvalidConfiguration(format!(
            "La ruta de cookies no corresponde a un archivo válido: {}",
            path.display()
        )));
    }
    std::fs::File::open(path).map_err(|e| {
        AudexError::InvalidConfiguration(format!(
            "No se puede leer el archivo de cookies '{}': {}",
            path.display(),
            e
        ))
    })?;
    Ok(())
}
