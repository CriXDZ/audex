use lofty::config::{ParseOptions, WriteOptions};
use lofty::file::{AudioFile, FileType, TaggedFileExt};
use lofty::picture::MimeType;
use lofty::probe::Probe;
use lofty::tag::{ItemKey, Tag, TagExt};
use std::path::Path;
use std::process::Stdio;
use std::sync::OnceLock;
use std::time::Duration;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tracing::{debug, info, instrument, warn};

use crate::error::{AudexError, Result};
use crate::process::ProcessCommand;
use crate::types::{is_lossy_codec_name, is_private_or_local_host, TrackMetadata};

const MAX_COVER_BYTES: usize = 10 * 1024 * 1024;
const COVER_TIMEOUT_SECS: u64 = 15;
const MAX_REDIRECT_HOPS: usize = 5;

static SHARED_ENGINE: OnceLock<MetadataEngine> = OnceLock::new();

#[derive(Debug, Clone)]
pub struct MetadataEngine {
    client: reqwest::Client,
}

impl Default for MetadataEngine {
    fn default() -> Self {
        Self::new()
    }
}

impl MetadataEngine {
    pub fn build_secure_client(timeout: Duration) -> reqwest::Client {
        let redirect_policy = reqwest::redirect::Policy::custom(|attempt| {
            if attempt.previous().len() >= MAX_REDIRECT_HOPS {
                return attempt.error("Demasiadas redirecciones HTTP al descargar carátula");
            }
            let url = attempt.url();
            if !matches!(url.scheme(), "http" | "https") {
                return attempt.error("Esquema de redirección no permitido");
            }
            match url.host_str() {
                Some(host) if !host.is_empty() && !is_private_or_local_host(host) => {
                    attempt.follow()
                }
                _ => attempt.error("Redirección bloqueada hacia host o IP privada/local (SSRF)"),
            }
        });

        reqwest::Client::builder()
            .timeout(timeout)
            .redirect(redirect_policy)
            .build()
            .unwrap_or_else(|_| reqwest::Client::new())
    }

    pub fn from_client(client: reqwest::Client) -> Self {
        Self { client }
    }

    pub fn new() -> Self {
        Self::with_timeout(Duration::from_secs(COVER_TIMEOUT_SECS))
    }

    pub fn with_timeout(timeout: Duration) -> Self {
        Self {
            client: Self::build_secure_client(timeout),
        }
    }

    pub fn shared() -> &'static Self {
        SHARED_ENGINE.get_or_init(Self::new)
    }

    pub fn verify_audio_container(path: &Path) -> Result<()> {
        let meta =
            std::fs::metadata(path).map_err(|_| AudexError::FileNotFound(path.to_path_buf()))?;
        if meta.len() == 0 {
            return Err(AudexError::ProcessFailed {
                command: "ffmpeg".into(),
                exit_code: 0,
                stderr: "El archivo de audio generado está vacío (0 bytes)".into(),
            });
        }
        Probe::open(path)
            .map_err(|e| {
                AudexError::Metadata(format!("Error abriendo contenedor con lofty: {}", e))
            })?
            .read()
            .map_err(|e| AudexError::Metadata(format!("Contenedor truncado o ilegible: {}", e)))?;
        Ok(())
    }

    pub async fn convert_webp_to_jpeg(webp_bytes: &[u8]) -> Option<Vec<u8>> {
        let ffmpeg_path = ProcessCommand::find_executable("ffmpeg");
        let mut cmd = ProcessCommand::new(ffmpeg_path.to_string_lossy())
            .args([
                "-hide_banner",
                "-loglevel",
                "error",
                "-i",
                "pipe:0",
                "-vf",
                "format=yuvj420p",
                "-frames:v",
                "1",
                "-f",
                "image2pipe",
                "-vcodec",
                "mjpeg",
                "pipe:1",
            ])
            .to_tokio_command();
        cmd.stdin(Stdio::piped());
        cmd.stdout(Stdio::piped());
        cmd.stderr(Stdio::piped());

        let mut child = cmd.spawn().ok()?;
        let mut stdin = child.stdin.take()?;
        let mut stdout = child.stdout.take()?;

        let input = webp_bytes.to_vec();
        let write_task = tokio::spawn(async move {
            let _ = stdin.write_all(&input).await;
            let _ = stdin.shutdown().await;
        });

        let read_future = async move {
            let mut jpeg_buf = Vec::new();
            let _ = stdout.read_to_end(&mut jpeg_buf).await;
            let status = child.wait().await.ok()?;
            if status.success() && !jpeg_buf.is_empty() {
                Some(jpeg_buf)
            } else {
                None
            }
        };

        let res = tokio::time::timeout(Duration::from_secs(10), read_future)
            .await
            .ok()
            .flatten();
        if res.is_none() {
            write_task.abort();
        }
        let _ = write_task.await;
        res
    }

    pub fn detect_image_mime(bytes: &[u8]) -> Option<MimeType> {
        if bytes.starts_with(&[0xFF, 0xD8, 0xFF]) {
            Some(MimeType::Jpeg)
        } else if bytes.starts_with(&[0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A]) {
            Some(MimeType::Png)
        } else if bytes.len() >= 12 && &bytes[0..4] == b"RIFF" && &bytes[8..12] == b"WEBP" {
            Some(MimeType::from_str("image/webp"))
        } else {
            None
        }
    }

    fn container_supports_webp(path: &Path) -> bool {
        matches!(
            path.extension()
                .and_then(|e| e.to_str())
                .map(|s| s.to_ascii_lowercase())
                .as_deref(),
            Some("opus" | "ogg" | "flac")
        )
    }

    pub async fn fetch_cover(&self, cover_url: &str) -> Option<(Vec<u8>, MimeType)> {
        self.download_cover(cover_url).await
    }

    pub async fn fetch_cover_from_candidates(
        &self,
        candidates: &[String],
    ) -> Option<(Vec<u8>, MimeType)> {
        for url in candidates {
            if let Some(res) = self.download_cover(url).await {
                return Some(res);
            }
        }
        None
    }

    async fn download_cover(&self, cover_url: &str) -> Option<(Vec<u8>, MimeType)> {
        if cover_url.chars().any(char::is_control) {
            warn!("URL de carátula contiene caracteres de control; omitiendo");
            return None;
        }
        let trimmed = cover_url.trim();
        if trimmed.is_empty() {
            warn!("URL de carátula vacía; omitiendo");
            return None;
        }
        let parsed = match url::Url::parse(trimmed) {
            Ok(u) if matches!(u.scheme(), "http" | "https") => u,
            _ => {
                warn!("URL de carátula con esquema no permitido o inválida; omitiendo");
                return None;
            }
        };
        debug!("Descargando carátula desde: {}", parsed);
        let mut response = match self.client.get(parsed).send().await {
            Ok(resp) => resp,
            Err(err) => {
                warn!("Error al descargar carátula desde {}: {:?}", trimmed, err);
                return None;
            }
        };

        if !response.status().is_success() {
            warn!(
                "Respuesta HTTP no exitosa ({}) al descargar carátula desde {}",
                response.status(),
                trimmed
            );
            return None;
        }

        if let Some(len) = response.content_length() {
            if len > MAX_COVER_BYTES as u64 {
                warn!(
                    "Carátula excede el límite máximo de {} bytes ({} bytes reportados); omitiendo",
                    MAX_COVER_BYTES, len
                );
                return None;
            }
        }

        let initial_cap = response
            .content_length()
            .and_then(|l| usize::try_from(l).ok())
            .map(|l| l.min(MAX_COVER_BYTES))
            .unwrap_or(0);
        let mut buffer = Vec::with_capacity(initial_cap);

        loop {
            match response.chunk().await {
                Ok(Some(chunk)) => {
                    if buffer.len().saturating_add(chunk.len()) > MAX_COVER_BYTES {
                        warn!(
                            "Carátula superó el límite máximo de {} bytes durante la descarga; abortando",
                            MAX_COVER_BYTES
                        );
                        return None;
                    }
                    buffer.extend_from_slice(&chunk);
                }
                Ok(None) => break,
                Err(err) => {
                    warn!("Error leyendo stream de carátula: {:?}", err);
                    return None;
                }
            }
        }

        let mime = match Self::detect_image_mime(&buffer) {
            Some(m) => m,
            None => {
                warn!("Formato de imagen no reconocido por magic bytes; omitiendo carátula");
                return None;
            }
        };

        Some((buffer, mime))
    }

    #[instrument(skip(self, file_path, metadata), fields(path = %file_path.as_ref().display()))]
    pub async fn write_metadata_with_client(
        &self,
        file_path: impl AsRef<Path>,
        metadata: &TrackMetadata,
    ) -> Result<()> {
        self.write_metadata_with_cover(file_path, metadata, None)
            .await
    }

    #[instrument(skip(self, file_path, metadata, local_cover), fields(path = %file_path.as_ref().display()))]
    pub async fn write_metadata_with_cover(
        &self,
        file_path: impl AsRef<Path>,
        metadata: &TrackMetadata,
        local_cover: Option<(Vec<u8>, MimeType)>,
    ) -> Result<()> {
        let path = file_path.as_ref();
        if !path.exists() {
            return Err(AudexError::FileNotFound(path.to_path_buf()));
        }

        let mut tagged_file = Probe::open(path)
            .map_err(|e| AudexError::Metadata(format!("Error abriendo archivo con lofty: {}", e)))?
            .read()
            .map_err(|e| AudexError::Metadata(format!("Error leyendo archivo con lofty: {}", e)))?;

        let tag = Self::ensure_primary_tag_mut(&mut tagged_file)?;

        if !metadata.title.is_empty() {
            tag.insert_text(ItemKey::TrackTitle, metadata.title.clone());
        }

        if let Some(ref artist) = metadata.artist {
            tag.insert_text(ItemKey::TrackArtist, artist.clone());
        }

        if let Some(ref album) = metadata.album {
            tag.insert_text(ItemKey::AlbumTitle, album.clone());
        }

        if let Some(year) = metadata.year {
            tag.insert_text(ItemKey::Year, year.to_string());
        }

        if let Some(track_num) = metadata.track_number {
            tag.insert_text(ItemKey::TrackNumber, track_num.to_string());
        }

        if let Some(total_tracks) = metadata.total_tracks {
            tag.insert_text(ItemKey::TrackTotal, total_tracks.to_string());
        }

        if let Some(ref rg_gain) = metadata.replaygain_track_gain {
            tag.insert_text(ItemKey::ReplayGainTrackGain, rg_gain.clone());
        }

        if let Some(ref rg_peak) = metadata.replaygain_track_peak {
            tag.insert_text(ItemKey::ReplayGainTrackPeak, rg_peak.clone());
        }

        self.attach_cover_art(path, metadata, local_cover, tag)
            .await;

        tag.save_to_path(path, WriteOptions::default())
            .map_err(|e| AudexError::Metadata(format!("Error guardando tags con lofty: {}", e)))?;

        info!("Metadatos inyectados exitosamente en {}", path.display());
        Ok(())
    }

    fn ensure_primary_tag_mut(tagged_file: &mut lofty::file::TaggedFile) -> Result<&mut Tag> {
        if tagged_file.primary_tag().is_none() {
            let tag_type = tagged_file.file_type().primary_tag_type();
            tagged_file.insert_tag(Tag::new(tag_type));
        }
        tagged_file.primary_tag_mut().ok_or_else(|| {
            AudexError::Metadata("No se pudo inicializar tag primario en el contenedor".into())
        })
    }

    pub fn read_embedded_cover(file_path: impl AsRef<Path>) -> Option<(Vec<u8>, MimeType)> {
        let path = file_path.as_ref();
        if !path.is_file() {
            return None;
        }
        let tagged = Probe::open(path)
            .ok()?
            .options(
                ParseOptions::new()
                    .read_properties(false)
                    .read_cover_art(true),
            )
            .read()
            .ok()?;

        let picture = tagged
            .primary_tag()
            .into_iter()
            .chain(tagged.tags())
            .find_map(|t| t.pictures().first())?;

        let data = picture.data();
        if data.is_empty() || data.len() > MAX_COVER_BYTES {
            return None;
        }

        let mime = Self::detect_image_mime(data)
            .or_else(|| picture.mime_type().cloned())
            .unwrap_or(MimeType::Jpeg);

        Some((data.to_vec(), mime))
    }

    async fn embed_picture_into_tag(
        path: &Path,
        image_bytes: Vec<u8>,
        mime: MimeType,
        tag: &mut Tag,
    ) {
        let is_webp = matches!(mime, MimeType::Unknown(ref s) if s == "image/webp");
        if !is_webp || Self::container_supports_webp(path) {
            let picture = lofty::picture::Picture::new_unchecked(
                lofty::picture::PictureType::CoverFront,
                Some(mime),
                None,
                image_bytes,
            );
            tag.push_picture(picture);
            info!("Carátula inyectada exitosamente en memoria");
            return;
        }

        if let Some(jpeg_bytes) = Self::convert_webp_to_jpeg(&image_bytes).await {
            let picture = lofty::picture::Picture::new_unchecked(
                lofty::picture::PictureType::CoverFront,
                Some(MimeType::Jpeg),
                None,
                jpeg_bytes,
            );
            tag.push_picture(picture);
            info!("Carátula WebP convertida a JPEG e inyectada exitosamente");
        } else {
            warn!(
                "No se pudo convertir carátula WebP a JPEG para contenedor: {}",
                path.display()
            );
        }
    }

    async fn attach_cover_art(
        &self,
        path: &Path,
        metadata: &TrackMetadata,
        local_cover: Option<(Vec<u8>, MimeType)>,
        tag: &mut Tag,
    ) {
        let is_wav = path
            .extension()
            .and_then(|e| e.to_str())
            .is_some_and(|e| e.eq_ignore_ascii_case("wav"));
        if is_wav {
            return;
        }

        if let Some((image_bytes, mime)) = local_cover {
            Self::embed_picture_into_tag(path, image_bytes, mime, tag).await;
            return;
        }

        let candidates: Vec<String> = if !metadata.cover_candidates.is_empty() {
            metadata.cover_candidates.clone()
        } else {
            metadata.cover_url.iter().cloned().collect()
        };
        if candidates.is_empty() {
            return;
        }

        let Some((image_bytes, mime)) = self.fetch_cover_from_candidates(&candidates).await else {
            return;
        };

        Self::embed_picture_into_tag(path, image_bytes, mime, tag).await;
    }

    #[instrument(skip(file_path, metadata), fields(path = %file_path.as_ref().display()))]
    pub async fn write_metadata(
        file_path: impl AsRef<Path>,
        metadata: &TrackMetadata,
    ) -> Result<()> {
        Self::shared()
            .write_metadata_with_client(file_path, metadata)
            .await
    }

    #[instrument(skip(file_path), fields(path = %file_path.as_ref().display()))]
    pub fn read_metadata(file_path: impl AsRef<Path>) -> Result<TrackMetadata> {
        let path = file_path.as_ref();
        if !path.exists() {
            return Err(AudexError::FileNotFound(path.to_path_buf()));
        }

        let tagged_file = Probe::open(path)
            .map_err(|e| AudexError::Metadata(format!("Error al abrir archivo: {}", e)))?
            .read()
            .map_err(|e| AudexError::Metadata(format!("Error al leer tags: {}", e)))?;

        let mut metadata = TrackMetadata {
            id: path
                .file_stem()
                .map(|s| s.to_string_lossy().to_string())
                .unwrap_or_default(),
            ..Default::default()
        };

        if let Some(tag) = tagged_file
            .primary_tag()
            .or_else(|| tagged_file.first_tag())
        {
            if let Some(title) = tag.get_string(&ItemKey::TrackTitle) {
                metadata.title = title.to_string();
            }
            if let Some(artist) = tag
                .get_string(&ItemKey::TrackArtist)
                .or_else(|| tag.get_string(&ItemKey::AlbumArtist))
            {
                metadata.artist = Some(artist.to_string());
            }
            if let Some(album) = tag.get_string(&ItemKey::AlbumTitle) {
                metadata.album = Some(album.to_string());
            }
            if let Some(year_str) = tag
                .get_string(&ItemKey::Year)
                .or_else(|| tag.get_string(&ItemKey::RecordingDate))
            {
                let prefix_4: String = year_str.trim().chars().take(4).collect();
                if let Ok(year) = prefix_4.parse::<u32>() {
                    metadata.year = Some(year);
                }
            }
            if let Some(track_str) = tag.get_string(&ItemKey::TrackNumber) {
                if let Ok(num) = track_str.parse::<u32>() {
                    metadata.track_number = Some(num);
                }
            }
            if let Some(total_str) = tag.get_string(&ItemKey::TrackTotal) {
                if let Ok(total) = total_str.parse::<u32>() {
                    metadata.total_tracks = Some(total);
                }
            }
            if let Some(rg_gain) = tag.get_string(&ItemKey::ReplayGainTrackGain) {
                metadata.replaygain_track_gain = Some(rg_gain.to_string());
            }
            if let Some(rg_peak) = tag.get_string(&ItemKey::ReplayGainTrackPeak) {
                metadata.replaygain_track_peak = Some(rg_peak.to_string());
            }
        }

        let properties = tagged_file.properties();
        metadata.duration_seconds = Some(properties.duration().as_secs_f64());
        metadata.source_bitrate_kbps = properties.audio_bitrate().filter(|&b| b > 0);
        metadata.source_sample_rate = properties.sample_rate().filter(|&sr| sr > 0);
        let source_codec = match tagged_file.file_type() {
            FileType::Mpeg => Some("mp3"),
            FileType::Flac => Some("flac"),
            FileType::Opus => Some("opus"),
            FileType::Mp4 => Some("aac"),
            FileType::Wav => Some("pcm_s16le"),
            FileType::Vorbis => Some("vorbis"),
            FileType::Aac => Some("aac"),
            FileType::Aiff => Some("aiff"),
            FileType::Ape => Some("ape"),
            FileType::WavPack => Some("wavpack"),
            _ => None,
        };
        if let Some(codec) = source_codec {
            metadata.source_codec = Some(codec.to_string());
            metadata.is_lossy_source = is_lossy_codec_name(codec);
        }

        debug!("Metadatos leídos exitosamente de {}", path.display());
        Ok(metadata)
    }

    #[instrument(skip(file_path, image_data), fields(path = %file_path.as_ref().display()))]
    pub fn embed_cover_art(
        file_path: impl AsRef<Path>,
        image_data: Vec<u8>,
        mime_type: Option<String>,
    ) -> Result<()> {
        let path = file_path.as_ref();
        if !path.exists() {
            return Err(AudexError::FileNotFound(path.to_path_buf()));
        }

        let mut tagged_file = Probe::open(path)
            .map_err(|e| AudexError::Metadata(format!("Error abriendo archivo: {}", e)))?
            .read()
            .map_err(|e| AudexError::Metadata(format!("Error leyendo tags: {}", e)))?;

        let tag = Self::ensure_primary_tag_mut(&mut tagged_file)?;

        let picture_type = lofty::picture::PictureType::CoverFront;
        let mime = mime_type.unwrap_or_else(|| "image/jpeg".to_string());

        let picture = lofty::picture::Picture::new_unchecked(
            picture_type,
            Some(lofty::picture::MimeType::from_str(&mime)),
            None,
            image_data,
        );

        tag.push_picture(picture);
        tag.save_to_path(path, WriteOptions::default())
            .map_err(|e| AudexError::Metadata(format!("Error guardando carátula: {}", e)))?;

        info!("Carátula incrustada exitosamente en {}", path.display());
        Ok(())
    }
}
