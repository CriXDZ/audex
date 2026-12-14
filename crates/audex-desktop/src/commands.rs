use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Mutex, MutexGuard};
use std::time::SystemTime;

use audex_core::{
    AudexEngine, AudexError, AudexErrorDto, AudioQuality, DoctorReport, InputSource,
    InstallProgress, LoudnessProfile, OutputFormat, PipelineOptions, PipelineOutput,
    PipelineProgress, TrackMetadata,
};
use lofty::config::ParseOptions;
use lofty::file::{AudioFile, TaggedFileExt};
use lofty::probe::Probe;
use lofty::tag::ItemKey;
use serde::{Deserialize, Serialize};
use tauri::ipc::Channel;
use tauri::{Manager, State};
use tauri_plugin_opener::OpenerExt;
use tokio::sync::mpsc;
use tokio_util::sync::CancellationToken;

pub struct AppState {
    pub engine: AudexEngine,
    active_jobs: Mutex<HashMap<String, CancellationToken>>,
    active_probe: Mutex<Option<(u64, CancellationToken)>>,
    probe_seq: AtomicU64,
}

impl Default for AppState {
    fn default() -> Self {
        Self::new()
    }
}

pub struct ActiveJobGuard<'a> {
    state: &'a AppState,
    job_id: String,
    token: CancellationToken,
}

impl<'a> ActiveJobGuard<'a> {
    pub fn token(&self) -> CancellationToken {
        self.token.clone()
    }
}

impl Drop for ActiveJobGuard<'_> {
    fn drop(&mut self) {
        self.token.cancel();
        let mut jobs = self.state.lock_jobs();
        jobs.remove(&self.job_id);
    }
}

pub struct ProbeGuard<'a> {
    state: &'a AppState,
    seq: u64,
    token: CancellationToken,
}

impl<'a> ProbeGuard<'a> {
    pub fn token(&self) -> CancellationToken {
        self.token.clone()
    }
}

impl Drop for ProbeGuard<'_> {
    fn drop(&mut self) {
        self.token.cancel();
        let mut probe = self.state.lock_probe();
        if let Some((active_seq, _)) = probe.as_ref() {
            if *active_seq == self.seq {
                *probe = None;
            }
        }
    }
}

impl AppState {
    pub fn new() -> Self {
        Self {
            engine: AudexEngine::new(),
            active_jobs: Mutex::new(HashMap::new()),
            active_probe: Mutex::new(None),
            probe_seq: AtomicU64::new(0),
        }
    }

    fn lock_jobs(&self) -> MutexGuard<'_, HashMap<String, CancellationToken>> {
        self.active_jobs
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    fn lock_probe(&self) -> MutexGuard<'_, Option<(u64, CancellationToken)>> {
        self.active_probe
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    pub fn begin_probe(&self) -> ProbeGuard<'_> {
        let seq = self.probe_seq.fetch_add(1, Ordering::Relaxed) + 1;
        let token = CancellationToken::new();
        let mut probe = self.lock_probe();
        if let Some((_, prev_token)) = probe.replace((seq, token.clone())) {
            prev_token.cancel();
        }
        ProbeGuard {
            state: self,
            seq,
            token,
        }
    }

    pub fn register_job(&self, job_id: &str) -> Result<ActiveJobGuard<'_>, AudexErrorDto> {
        let trimmed = job_id.trim();
        if trimmed.is_empty() {
            return Err(AudexErrorDto::from(AudexError::InvalidConfiguration(
                "El identificador del trabajo no puede estar vacío.".into(),
            )));
        }

        let mut jobs = self.lock_jobs();
        if jobs.contains_key(trimmed) {
            return Err(AudexErrorDto::from(AudexError::InvalidConfiguration(
                format!(
                    "Ya existe una tarea activa con el identificador '{}'.",
                    trimmed
                ),
            )));
        }

        let token = CancellationToken::new();
        jobs.insert(trimmed.to_string(), token.clone());
        Ok(ActiveJobGuard {
            state: self,
            job_id: trimmed.to_string(),
            token,
        })
    }

    pub fn cancel_job(&self, job_id: &str) -> bool {
        let jobs = self.lock_jobs();
        if let Some(token) = jobs.get(job_id.trim()) {
            token.cancel();
            true
        } else {
            false
        }
    }

    pub fn cancel_all(&self) {
        {
            let jobs = self.lock_jobs();
            for token in jobs.values() {
                token.cancel();
            }
        }
        let probe = self.lock_probe();
        if let Some((_, ref token)) = *probe {
            token.cancel();
        }
    }

    #[cfg(test)]
    pub fn active_job_count(&self) -> usize {
        self.lock_jobs().len()
    }

    #[cfg(test)]
    pub fn is_job_active(&self, job_id: &str) -> bool {
        self.lock_jobs().contains_key(job_id.trim())
    }
}

#[derive(Debug, Deserialize)]
pub struct ConversionRequest {
    pub job_id: String,
    pub input: InputSource,
    pub output_dir: PathBuf,
    pub output_format: OutputFormat,
    pub audio_quality: AudioQuality,
    pub loudness_profile: LoudnessProfile,
    pub analyze_quality: bool,
    pub split_chapters: bool,
    pub cookies_path: Option<PathBuf>,
    pub custom_filename: Option<String>,
    pub preloaded_metadata: Option<TrackMetadata>,
}

impl ConversionRequest {
    fn into_pipeline_options(self) -> PipelineOptions {
        let mut options = PipelineOptions::from_input(self.input, self.output_dir);
        options.output_format = self.output_format;
        options.audio_quality = self.audio_quality;
        options.loudness_profile = self.loudness_profile;
        options.normalize_loudness = self.loudness_profile.requires_reencode();
        options.analyze_quality = self.analyze_quality;
        options.split_chapters = self.split_chapters;
        options.cookies_path = self.cookies_path;
        options.custom_filename = self.custom_filename;
        options.preloaded_metadata = self.preloaded_metadata;
        options
    }
}

fn spawn_channel_forwarder<T: Serialize + Send + 'static>(
    channel: Channel<T>,
) -> (mpsc::Sender<T>, tokio::task::JoinHandle<()>) {
    let (tx, mut rx) = mpsc::channel::<T>(64);
    let forwarder = tokio::spawn(async move {
        while let Some(evt) = rx.recv().await {
            let _ = channel.send(evt);
        }
    });
    (tx, forwarder)
}

pub fn resolve_doctor_output_dir(output_dir: Option<&str>) -> PathBuf {
    if let Some(trimmed) = output_dir
        .map(str::trim)
        .filter(|s| !s.is_empty() && *s != ".")
    {
        return PathBuf::from(trimmed);
    }
    dirs::download_dir().unwrap_or_else(|| PathBuf::from("."))
}

#[tauri::command]
pub async fn cmd_diagnose(
    state: State<'_, AppState>,
    output_dir: Option<String>,
) -> Result<DoctorReport, AudexErrorDto> {
    let target_dir = resolve_doctor_output_dir(output_dir.as_deref());
    state
        .engine
        .diagnose_for_dir(Some(&target_dir))
        .await
        .map_err(|err| AudexErrorDto::from(&err))
}

#[tauri::command]
pub async fn cmd_repair(
    state: State<'_, AppState>,
    output_dir: Option<String>,
    on_progress: Channel<InstallProgress>,
) -> Result<DoctorReport, AudexErrorDto> {
    let target_dir = resolve_doctor_output_dir(output_dir.as_deref());
    let (tx, forwarder) = spawn_channel_forwarder(on_progress);

    let result = state
        .engine
        .repair_for_dir(Some(&target_dir), Some(tx))
        .await
        .map_err(|err| AudexErrorDto::from(&err));

    let _ = forwarder.await;
    result
}

#[tauri::command]
pub async fn cmd_probe_media(
    state: State<'_, AppState>,
    input: InputSource,
    cookies_path: Option<PathBuf>,
) -> Result<TrackMetadata, AudexErrorDto> {
    let probe_guard = state.begin_probe();
    state
        .engine
        .probe(&input, cookies_path.as_deref(), probe_guard.token())
        .await
        .map_err(|err| AudexErrorDto::from(&err))
}

#[tauri::command]
pub fn cmd_can_smart_remux(
    source_codec: Option<String>,
    output_format: OutputFormat,
    audio_quality: AudioQuality,
    loudness_profile: LoudnessProfile,
) -> bool {
    AudexEngine::can_smart_remux(
        source_codec.as_deref(),
        output_format,
        audio_quality,
        loudness_profile,
    )
}

#[tauri::command]
pub async fn cmd_start_conversion(
    state: State<'_, AppState>,
    request: ConversionRequest,
    on_progress: Channel<PipelineProgress>,
) -> Result<PipelineOutput, AudexErrorDto> {
    let job_guard = state.register_job(&request.job_id)?;
    let token = job_guard.token();
    let options = request.into_pipeline_options();

    let (tx, forwarder) = spawn_channel_forwarder(on_progress);

    let result = state
        .engine
        .process(options, tx, token)
        .await
        .map_err(|err| AudexErrorDto::from(&err));

    let _ = forwarder.await;
    drop(job_guard);
    result
}

#[tauri::command]
pub async fn cmd_cancel_job(
    state: State<'_, AppState>,
    job_id: String,
) -> Result<bool, AudexErrorDto> {
    Ok(state.cancel_job(&job_id))
}

const MAX_EMBEDDED_COVER_BYTES: usize = 8 * 1024 * 1024;

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct FolderAudioEntry {
    pub path: String,
    pub filename: String,
    pub ext: String,
    pub size_bytes: u64,
    pub title: String,
    pub artist: Option<String>,
    pub duration_secs: Option<f64>,
}

fn is_supported_audio_ext(ext: &str) -> bool {
    matches!(ext, "mp3" | "m4a" | "opus" | "flac" | "wav" | "ogg" | "aac")
}

fn fallback_title_from_filename(filename: &str) -> String {
    match filename.rfind('.') {
        Some(idx) if idx > 0 => filename[..idx].to_string(),
        _ => filename.to_string(),
    }
}

fn read_audio_summary(path: &Path, filename: &str) -> (String, Option<String>, Option<f64>) {
    let fallback_title = fallback_title_from_filename(filename);
    let Ok(probe) = Probe::open(path) else {
        return (fallback_title, None, None);
    };
    let Ok(tagged) = probe
        .options(ParseOptions::new().read_cover_art(false))
        .read()
    else {
        return (fallback_title, None, None);
    };

    let mut title = None;
    let mut artist = None;
    if let Some(tag) = tagged.primary_tag().or_else(|| tagged.first_tag()) {
        title = tag
            .get_string(&ItemKey::TrackTitle)
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_string);
        artist = tag
            .get_string(&ItemKey::TrackArtist)
            .or_else(|| tag.get_string(&ItemKey::AlbumArtist))
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_string);
    }

    let secs = tagged.properties().duration().as_secs_f64();
    let duration_secs = if secs.is_finite() && secs > 0.0 {
        Some(secs)
    } else {
        None
    };

    (title.unwrap_or(fallback_title), artist, duration_secs)
}

fn encode_base64(input: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(input.len().div_ceil(3) * 4);
    for chunk in input.chunks(3) {
        let b0 = chunk[0];
        let b1 = chunk.get(1).copied().unwrap_or(0);
        let b2 = chunk.get(2).copied().unwrap_or(0);
        let triple = ((b0 as u32) << 16) | ((b1 as u32) << 8) | (b2 as u32);

        out.push(TABLE[((triple >> 18) & 0x3F) as usize] as char);
        out.push(TABLE[((triple >> 12) & 0x3F) as usize] as char);
        if chunk.len() > 1 {
            out.push(TABLE[((triple >> 6) & 0x3F) as usize] as char);
        } else {
            out.push('=');
        }
        if chunk.len() > 2 {
            out.push(TABLE[(triple & 0x3F) as usize] as char);
        } else {
            out.push('=');
        }
    }
    out
}

fn detect_cover_mime(bytes: &[u8]) -> &'static str {
    if bytes.starts_with(&[0xFF, 0xD8, 0xFF]) {
        "image/jpeg"
    } else if bytes.starts_with(&[0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A]) {
        "image/png"
    } else if bytes.len() >= 12 && &bytes[0..4] == b"RIFF" && &bytes[8..12] == b"WEBP" {
        "image/webp"
    } else if bytes.starts_with(b"GIF8") {
        "image/gif"
    } else {
        "image/jpeg"
    }
}

pub fn extract_audio_cover(path: &Path) -> Option<String> {
    if !path.is_file() {
        return None;
    }
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .map(str::to_ascii_lowercase)?;
    if !is_supported_audio_ext(&ext) {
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
        .find_map(|tag| tag.pictures().first())?;

    let data = picture.data();
    if data.is_empty() || data.len() > MAX_EMBEDDED_COVER_BYTES {
        return None;
    }

    let mime = picture
        .mime_type()
        .map(|m| m.as_str())
        .filter(|s| s.starts_with("image/"))
        .unwrap_or_else(|| detect_cover_mime(data));

    Some(format!("data:{};base64,{}", mime, encode_base64(data)))
}

pub fn scan_folder_audio(dir: &Path) -> Result<Vec<FolderAudioEntry>, String> {
    if !dir.exists() || !dir.is_dir() {
        return Ok(Vec::new());
    }

    let read_dir = std::fs::read_dir(dir)
        .map_err(|err| format!("No se pudo leer la carpeta '{}': {}", dir.display(), err))?;

    let mut entries: Vec<(SystemTime, FolderAudioEntry)> = Vec::new();
    for item in read_dir {
        let Ok(entry) = item else {
            continue;
        };
        let Ok(meta) = entry.metadata() else {
            continue;
        };
        if !meta.is_file() {
            continue;
        }

        let filename = entry.file_name().to_string_lossy().into_owned();
        if filename.starts_with('.')
            || filename.contains(".audex.part.")
            || filename.contains(".stage1.")
            || filename.ends_with(".part")
        {
            continue;
        }

        let entry_path = entry.path();
        let Some(ext) = entry_path
            .extension()
            .and_then(|e| e.to_str())
            .map(str::to_ascii_lowercase)
        else {
            continue;
        };
        if !is_supported_audio_ext(&ext) {
            continue;
        }

        let (title, artist, duration_secs) = read_audio_summary(&entry_path, &filename);
        let modified = meta.modified().unwrap_or(SystemTime::UNIX_EPOCH);
        entries.push((
            modified,
            FolderAudioEntry {
                path: entry_path.to_string_lossy().into_owned(),
                filename,
                ext,
                size_bytes: meta.len(),
                title,
                artist,
                duration_secs,
            },
        ));
    }

    entries.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.filename.cmp(&b.1.filename)));
    Ok(entries.into_iter().map(|(_, item)| item).collect())
}

#[tauri::command]
pub async fn list_folder_audio(
    app: tauri::AppHandle,
    dir: String,
) -> Result<Vec<FolderAudioEntry>, String> {
    let trimmed = dir.trim();
    let target = if trimmed.is_empty() {
        PathBuf::from(".")
    } else {
        PathBuf::from(trimmed)
    };

    if target.is_dir() {
        let _ = app.asset_protocol_scope().allow_directory(&target, false);
    }

    tokio::task::spawn_blocking(move || scan_folder_audio(&target))
        .await
        .map_err(|err| format!("Fallo interno al inspeccionar carpeta de audio: {}", err))?
}

#[tauri::command]
pub async fn get_audio_cover(path: String) -> Option<String> {
    let trimmed = path.trim();
    if trimmed.is_empty() {
        return None;
    }
    let target = PathBuf::from(trimmed);
    tokio::task::spawn_blocking(move || extract_audio_cover(&target))
        .await
        .ok()
        .flatten()
}

#[tauri::command]
pub fn cmd_default_output_dir() -> Option<String> {
    dirs::download_dir().map(|p| p.to_string_lossy().into_owned())
}

fn strip_windows_verbatim_prefix(path: &Path) -> PathBuf {
    let raw = path.to_string_lossy();
    if let Some(unc) = raw.strip_prefix(r"\\?\UNC\") {
        return PathBuf::from(format!(r"\\{}", unc));
    }
    if let Some(trimmed) = raw.strip_prefix(r"\\?\") {
        return PathBuf::from(trimmed);
    }
    path.to_path_buf()
}

pub fn resolve_existing_folder(raw_dir: &str) -> Result<PathBuf, String> {
    let trimmed = raw_dir.trim();
    let candidate = if trimmed.is_empty() {
        dirs::download_dir().unwrap_or_else(|| PathBuf::from("."))
    } else {
        PathBuf::from(trimmed)
    };

    if !candidate.exists() || !candidate.is_dir() {
        return Err("La carpeta seleccionada no existe o no está disponible.".into());
    }

    std::fs::canonicalize(&candidate)
        .map(|p| strip_windows_verbatim_prefix(&p))
        .map_err(|_| "No se pudo acceder a la carpeta seleccionada.".into())
}

#[tauri::command]
pub async fn open_folder(app: tauri::AppHandle, path: String) -> Result<(), String> {
    let folder = resolve_existing_folder(&path)?;
    let folder_str = folder.to_string_lossy().into_owned();
    app.opener()
        .open_path(folder_str, None::<&str>)
        .map_err(|_| "No se pudo abrir la carpeta en el explorador de archivos.".to_string())
}

pub fn delete_audio_in_dir<F>(
    file_path: &Path,
    allowed_dir: &Path,
    deleter: F,
) -> Result<(), String>
where
    F: FnOnce(&Path) -> Result<(), String>,
{
    if !allowed_dir.exists() || !allowed_dir.is_dir() {
        return Err("La carpeta de destino no está disponible.".into());
    }
    let canon_dir = std::fs::canonicalize(allowed_dir)
        .map_err(|_| "No se pudo verificar la carpeta de destino.".to_string())?;

    let sym_meta = std::fs::symlink_metadata(file_path)
        .map_err(|_| "El archivo ya no existe en la carpeta.".to_string())?;
    if sym_meta.file_type().is_symlink() || !sym_meta.is_file() {
        return Err("Solo se pueden eliminar archivos de audio válidos.".into());
    }

    let filename = file_path
        .file_name()
        .and_then(|n| n.to_str())
        .ok_or_else(|| "Nombre de archivo no válido.".to_string())?;
    if filename.starts_with('.')
        || filename.contains(".audex.part.")
        || filename.contains(".stage1.")
        || filename.ends_with(".part")
    {
        return Err("No se pueden eliminar archivos temporales o protegidos.".into());
    }

    let ext = file_path
        .extension()
        .and_then(|e| e.to_str())
        .map(str::to_ascii_lowercase)
        .ok_or_else(|| "El archivo no tiene una extensión de audio válida.".to_string())?;
    if !is_supported_audio_ext(&ext) {
        return Err("Solo se pueden eliminar pistas de audio compatibles.".into());
    }

    let canon_file = std::fs::canonicalize(file_path)
        .map_err(|_| "No se pudo verificar la ubicación del archivo.".to_string())?;
    if canon_file.parent() != Some(canon_dir.as_path()) {
        return Err(
            "Solo se pueden eliminar pistas dentro de la carpeta de descargas activa.".into(),
        );
    }

    let clean = strip_windows_verbatim_prefix(&canon_file);
    deleter(&clean)
}

#[tauri::command]
pub async fn delete_audio_file(path: String, dir: String) -> Result<(), String> {
    let trimmed_path = path.trim();
    if trimmed_path.is_empty() {
        return Err("No se indicó ninguna pista para eliminar.".into());
    }
    let target = PathBuf::from(trimmed_path);
    let allowed = resolve_existing_folder(&dir)?;
    tokio::task::spawn_blocking(move || {
        delete_audio_in_dir(&target, &allowed, |clean_path| {
            trash::delete(clean_path)
                .map_err(|_| "No se pudo mover la pista a la papelera de reciclaje.".to_string())
        })
    })
    .await
    .map_err(|_| "No se pudo completar la operación de borrado.".to_string())?
}

#[cfg(test)]
mod tests {
    use super::AppState;

    #[test]
    fn register_and_cleanup_on_drop() {
        let state = AppState::new();
        assert_eq!(state.active_job_count(), 0);

        let token_copy;
        {
            let guard = state.register_job("job-1").expect("registro valido");
            token_copy = guard.token();
            assert_eq!(state.active_job_count(), 1);
            assert!(state.is_job_active("job-1"));
            assert!(!token_copy.is_cancelled());
        }

        assert_eq!(state.active_job_count(), 0);
        assert!(!state.is_job_active("job-1"));
        assert!(token_copy.is_cancelled());
    }

    #[test]
    fn reject_empty_and_duplicate_job_id() {
        let state = AppState::new();
        assert!(state.register_job("   ").is_err());

        let _guard = state.register_job("job-dup").expect("primer registro");
        let dup = state.register_job("job-dup");
        assert!(dup.is_err());
        assert_eq!(state.active_job_count(), 1);
    }

    #[test]
    fn cancel_active_and_missing_job() {
        let state = AppState::new();
        assert!(!state.cancel_job("inexistente"));

        let guard = state.register_job("job-cancel").expect("registro valido");
        let token = guard.token();
        assert!(state.cancel_job("job-cancel"));
        assert!(token.is_cancelled());

        drop(guard);
        assert!(!state.cancel_job("job-cancel"));
    }

    #[tokio::test]
    async fn concurrent_jobs_lifecycle() {
        let state = std::sync::Arc::new(AppState::new());
        let mut handles = Vec::new();

        for idx in 0..16 {
            let state_ref = state.clone();
            handles.push(tokio::spawn(async move {
                let job_id = format!("job-{}", idx);
                let guard = state_ref.register_job(&job_id).expect("registro unico");
                let tok = guard.token();
                if idx % 2 == 0 {
                    assert!(state_ref.cancel_job(&job_id));
                    assert!(tok.is_cancelled());
                } else {
                    tokio::task::yield_now().await;
                }
                drop(guard);
            }));
        }

        for h in handles {
            h.await.expect("join ok");
        }

        assert_eq!(state.active_job_count(), 0);
    }

    #[test]
    fn reregister_same_job_after_drop_and_cancel_all() {
        let state = AppState::new();
        {
            let _g1 = state.register_job("reusable").expect("primer registro");
            assert!(state.is_job_active("reusable"));
        }
        assert!(!state.is_job_active("reusable"));

        let g2 = state.register_job("reusable").expect("segundo registro");
        let g3 = state.register_job("other-job").expect("tercer registro");
        let probe_guard = state.begin_probe();
        let t2 = g2.token();
        let t3 = g3.token();
        let tp = probe_guard.token();

        state.cancel_all();
        assert!(t2.is_cancelled());
        assert!(t3.is_cancelled());
        assert!(tp.is_cancelled());
    }

    #[test]
    fn begin_probe_cancels_previous_and_preserves_newest_on_old_drop() {
        let state = AppState::new();
        let p1 = state.begin_probe();
        let t1 = p1.token();
        let p2 = state.begin_probe();
        let t2 = p2.token();

        assert!(t1.is_cancelled());
        assert!(!t2.is_cancelled());

        drop(p1);
        assert!(!t2.is_cancelled());

        state.cancel_all();
        assert!(t2.is_cancelled());
    }

    #[test]
    fn conversion_request_deserializes_frontend_contract() {
        let json = serde_json::json!({
            "job_id": "550e8400-e29b-41d4-a716-446655440000",
            "input": { "kind": "url", "value": "https://www.youtube.com/watch?v=dQw4w9WgXcQ" },
            "output_dir": "C:/Users/Test/Desktop",
            "output_format": "Opus",
            "audio_quality": { "Vbr": 0 },
            "loudness_profile": "Streaming",
            "analyze_quality": true,
            "split_chapters": false,
            "cookies_path": null,
            "custom_filename": null,
            "preloaded_metadata": {
                "id": "dQw4w9WgXcQ",
                "title": "Test Song",
                "artist": "Test Artist",
                "album": null,
                "year": 2026,
                "track_number": null,
                "total_tracks": null,
                "duration_seconds": 212.0,
                "source_codec": "opus",
                "source_ext": "webm",
                "source_bitrate_kbps": 160,
                "source_sample_rate": 48000,
                "is_lossy_source": true,
                "replaygain_track_gain": null,
                "replaygain_track_peak": null,
                "thumbnail_url": null,
                "cover_url": null,
                "cover_candidates": [],
                "chapters": []
            }
        });
        let req: super::ConversionRequest =
            serde_json::from_value(json).expect("deserializacion ConversionRequest");
        let opts = req.into_pipeline_options();
        assert!(opts.preloaded_metadata.is_some());
        assert!(opts.normalize_loudness);
        assert!(opts.analyze_quality);
        assert_eq!(opts.output_format, audex_core::OutputFormat::Opus);
    }

    #[test]
    fn trimmed_job_id_blocks_duplicates_and_allows_cancel() {
        let state = AppState::new();
        let guard = state
            .register_job("  job-trimmed  ")
            .expect("registro con espacios");
        assert!(state.is_job_active("job-trimmed"));
        assert!(state.register_job("job-trimmed").is_err());
        assert!(state.cancel_job("  job-trimmed "));
        assert!(guard.token().is_cancelled());
        drop(guard);
        assert_eq!(state.active_job_count(), 0);
    }

    #[test]
    fn conversion_request_local_file_replaygain_and_custom_loudness() {
        let json_local = serde_json::json!({
            "job_id": "local-1",
            "input": { "kind": "local_file", "value": "C:/Audio/master.wav" },
            "output_dir": "C:/Users/Test/Music",
            "output_format": "Flac",
            "audio_quality": "Lossless",
            "loudness_profile": "ReplayGain",
            "analyze_quality": false,
            "split_chapters": true,
            "cookies_path": null,
            "custom_filename": "mi_pista",
            "preloaded_metadata": null
        });
        let req_local: super::ConversionRequest =
            serde_json::from_value(json_local).expect("deserializacion local");
        let opts_local = req_local.into_pipeline_options();
        assert!(!opts_local.normalize_loudness);
        assert!(opts_local.split_chapters);
        assert_eq!(opts_local.output_format, audex_core::OutputFormat::Flac);

        let json_custom = serde_json::json!({
            "job_id": "custom-1",
            "input": { "kind": "url", "value": "https://example.com/stream.opus" },
            "output_dir": ".",
            "output_format": "Mp3",
            "audio_quality": { "Bitrate": 320 },
            "loudness_profile": { "Custom": { "target_lufs": -15.0, "true_peak": -1.5 } },
            "analyze_quality": true,
            "split_chapters": false,
            "cookies_path": null,
            "custom_filename": null,
            "preloaded_metadata": null
        });
        let req_custom: super::ConversionRequest =
            serde_json::from_value(json_custom).expect("deserializacion custom");
        let opts_custom = req_custom.into_pipeline_options();
        assert!(opts_custom.normalize_loudness);
        assert_eq!(opts_custom.output_format, audex_core::OutputFormat::Mp3);
    }

    struct TempScanDir {
        path: std::path::PathBuf,
    }

    impl TempScanDir {
        fn new(suffix: &str) -> Self {
            static SEQ: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
            let n = SEQ.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            let path = std::env::temp_dir().join(format!(
                "audex_test_scan_{}_{}_{}",
                std::process::id(),
                n,
                suffix
            ));
            let _ = std::fs::remove_dir_all(&path);
            std::fs::create_dir_all(&path).expect("crear temp dir de prueba");
            Self { path }
        }
    }

    impl Drop for TempScanDir {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.path);
        }
    }

    #[test]
    fn scan_folder_audio_filters_extensions_and_ignores_temp_and_subdirs() {
        let tmp = TempScanDir::new("filters");
        let dir = &tmp.path;

        std::fs::write(dir.join("pista_uno.mp3"), b"abc").expect("mp3");
        std::fs::write(dir.join("Pista_Dos.M4A"), b"abcd").expect("m4a");
        std::fs::write(dir.join("master.flac"), b"12345").expect("flac");
        std::fs::write(dir.join("voz.opus"), b"12").expect("opus");
        std::fs::write(dir.join("crudo.wav"), b"123456").expect("wav");
        std::fs::write(dir.join("stream.ogg"), b"1").expect("ogg");
        std::fs::write(dir.join("clip.aac"), b"1234567").expect("aac");

        std::fs::write(dir.join("notas.txt"), b"ignorar").expect("txt");
        std::fs::write(dir.join("portada.jpg"), b"ignorar").expect("jpg");
        std::fs::write(dir.join("pista.audex.part.123_1.mp3"), b"temp").expect("part audex");
        std::fs::write(dir.join(".oculto.mp3"), b"hidden").expect("hidden");
        std::fs::create_dir_all(dir.join("subcarpeta.mp3")).expect("subdir");

        let found = super::scan_folder_audio(dir).expect("scan ok");
        assert_eq!(found.len(), 7);

        let names: Vec<(&str, &str, u64)> = found
            .iter()
            .map(|e| (e.filename.as_str(), e.ext.as_str(), e.size_bytes))
            .collect();
        assert!(names.contains(&("pista_uno.mp3", "mp3", 3)));
        assert!(names.contains(&("Pista_Dos.M4A", "m4a", 4)));
        assert!(names.contains(&("master.flac", "flac", 5)));
        assert!(names.contains(&("voz.opus", "opus", 2)));
        assert!(names.contains(&("crudo.wav", "wav", 6)));
        assert!(names.contains(&("stream.ogg", "ogg", 1)));
        assert!(names.contains(&("clip.aac", "aac", 7)));
    }

    #[test]
    fn scan_folder_audio_sorts_most_recent_first_and_handles_missing_dir() {
        let missing = std::env::temp_dir().join("audex_nonexistent_dir_scan_check");
        let _ = std::fs::remove_dir_all(&missing);
        let empty = super::scan_folder_audio(&missing).expect("missing dir returns empty vec");
        assert!(empty.is_empty());

        let tmp = TempScanDir::new("sort");
        let dir = &tmp.path;

        let base =
            std::time::SystemTime::UNIX_EPOCH + std::time::Duration::from_secs(1_700_000_000);
        let older_file = std::fs::File::create(dir.join("antigua.mp3")).expect("create old");
        older_file.set_modified(base).expect("set old mtime");

        let mid_file = std::fs::File::create(dir.join("media.flac")).expect("create mid");
        mid_file
            .set_modified(base + std::time::Duration::from_secs(60))
            .expect("set mid mtime");

        let newer_file = std::fs::File::create(dir.join("reciente.opus")).expect("create new");
        newer_file
            .set_modified(base + std::time::Duration::from_secs(120))
            .expect("set new mtime");

        let found = super::scan_folder_audio(dir).expect("scan sorted");
        let ordered: Vec<&str> = found.iter().map(|e| e.filename.as_str()).collect();
        assert_eq!(ordered, vec!["reciente.opus", "media.flac", "antigua.mp3"]);
    }

    #[test]
    fn encode_base64_matches_rfc4648_vectors() {
        assert_eq!(super::encode_base64(b""), "");
        assert_eq!(super::encode_base64(b"f"), "Zg==");
        assert_eq!(super::encode_base64(b"fo"), "Zm8=");
        assert_eq!(super::encode_base64(b"foo"), "Zm9v");
        assert_eq!(super::encode_base64(b"foob"), "Zm9vYg==");
        assert_eq!(super::encode_base64(b"fooba"), "Zm9vYmE=");
        assert_eq!(super::encode_base64(b"foobar"), "Zm9vYmFy");
        assert_eq!(super::encode_base64(&[0xFF, 0xD8, 0xFF]), "/9j/");
    }

    fn build_synthetic_pcm_wav(duration_secs: u32) -> Vec<u8> {
        let sample_rate: u32 = 8000;
        let num_channels: u16 = 1;
        let bits_per_sample: u16 = 16;
        let data_size = sample_rate * duration_secs * u32::from(num_channels) * 2;
        let byte_rate = sample_rate * u32::from(num_channels) * u32::from(bits_per_sample / 8);
        let block_align = num_channels * (bits_per_sample / 8);
        let mut buf = Vec::with_capacity(44 + data_size as usize);
        buf.extend_from_slice(b"RIFF");
        buf.extend_from_slice(&(36 + data_size).to_le_bytes());
        buf.extend_from_slice(b"WAVE");
        buf.extend_from_slice(b"fmt ");
        buf.extend_from_slice(&16u32.to_le_bytes());
        buf.extend_from_slice(&1u16.to_le_bytes());
        buf.extend_from_slice(&num_channels.to_le_bytes());
        buf.extend_from_slice(&sample_rate.to_le_bytes());
        buf.extend_from_slice(&byte_rate.to_le_bytes());
        buf.extend_from_slice(&block_align.to_le_bytes());
        buf.extend_from_slice(&bits_per_sample.to_le_bytes());
        buf.extend_from_slice(b"data");
        buf.extend_from_slice(&data_size.to_le_bytes());
        buf.resize(44 + data_size as usize, 0);
        buf
    }

    #[test]
    fn scan_folder_audio_reads_lofty_tags_and_extracts_embedded_cover() {
        use lofty::config::WriteOptions;
        use lofty::picture::{MimeType, Picture, PictureType};
        use lofty::tag::{ItemKey, Tag, TagExt, TagType};

        let tmp = TempScanDir::new("lofty");
        let wav_path = tmp.path.join("nombre_archivo_crudo.wav");
        let bare_path = tmp.path.join("sin_portada.wav");
        std::fs::write(&wav_path, build_synthetic_pcm_wav(2)).expect("write tagged wav");
        std::fs::write(&bare_path, build_synthetic_pcm_wav(1)).expect("write bare wav");

        let png_bytes = vec![
            0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A, 0x00, 0x00, 0x00, 0x0D, 0x49, 0x48,
            0x44, 0x52, 0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x01, 0x08, 0x02, 0x00, 0x00,
            0x00, 0x90, 0x77, 0x53, 0xDE,
        ];
        let expected_b64 = super::encode_base64(&png_bytes);

        let mut tag = Tag::new(TagType::Id3v2);
        tag.insert_text(ItemKey::TrackTitle, "Noche en Sequoia".into());
        tag.insert_text(ItemKey::TrackArtist, "Cuarteto Studio".into());
        tag.push_picture(Picture::new_unchecked(
            PictureType::CoverFront,
            Some(MimeType::Png),
            None,
            png_bytes,
        ));
        tag.save_to_path(&wav_path, WriteOptions::default())
            .expect("save lofty id3v2 tag to wav");

        let found = super::scan_folder_audio(&tmp.path).expect("scan lofty folder");
        assert_eq!(found.len(), 2);

        let tagged_entry = found
            .iter()
            .find(|e| e.filename == "nombre_archivo_crudo.wav")
            .expect("tagged entry present");
        assert_eq!(tagged_entry.title, "Noche en Sequoia");
        assert_eq!(tagged_entry.artist.as_deref(), Some("Cuarteto Studio"));
        let dur = tagged_entry.duration_secs.expect("duration present");
        assert!((dur - 2.0).abs() < 0.05);

        let bare_entry = found
            .iter()
            .find(|e| e.filename == "sin_portada.wav")
            .expect("bare entry present");
        assert_eq!(bare_entry.title, "sin_portada");
        assert_eq!(bare_entry.artist, None);

        let cover_uri = super::extract_audio_cover(&wav_path).expect("embedded cover extracted");
        assert_eq!(cover_uri, format!("data:image/png;base64,{}", expected_b64));
        assert_eq!(super::extract_audio_cover(&bare_path), None);
    }

    #[test]
    fn resolve_existing_folder_returns_clean_absolute_path_and_rejects_invalid() {
        let tmp = TempScanDir::new("openfolder");
        let file_inside = tmp.path.join("no_es_carpeta.mp3");
        std::fs::write(&file_inside, b"mp3").expect("write file");

        let resolved = super::resolve_existing_folder(&tmp.path.to_string_lossy())
            .expect("valid dir resolves");
        assert!(resolved.is_absolute());
        assert!(!resolved.to_string_lossy().starts_with(r"\\?\"));

        let file_err = super::resolve_existing_folder(&file_inside.to_string_lossy());
        assert!(file_err.is_err());

        let missing = tmp.path.join("carpeta_inexistente");
        assert!(super::resolve_existing_folder(&missing.to_string_lossy()).is_err());
    }

    #[test]
    fn delete_audio_in_dir_enforces_sandbox_extensions_and_temp_files() {
        let tmp = TempScanDir::new("delete");
        let outside = TempScanDir::new("outside");

        let valid_mp3 = tmp.path.join("pista.mp3");
        let txt_file = tmp.path.join("notas.txt");
        let part_file = tmp.path.join("pista.audex.part.1_1.mp3");
        let hidden_file = tmp.path.join(".oculto.mp3");
        let sub_dir = tmp.path.join("carpeta.mp3");
        let external_mp3 = outside.path.join("ajena.mp3");

        std::fs::write(&valid_mp3, b"audio").expect("mp3");
        std::fs::write(&txt_file, b"text").expect("txt");
        std::fs::write(&part_file, b"part").expect("part");
        std::fs::write(&hidden_file, b"hidden").expect("hidden");
        std::fs::create_dir_all(&sub_dir).expect("subdir");
        std::fs::write(&external_mp3, b"ext").expect("external");

        let fs_delete = |p: &std::path::Path| std::fs::remove_file(p).map_err(|e| e.to_string());

        assert!(super::delete_audio_in_dir(&txt_file, &tmp.path, fs_delete).is_err());
        assert!(super::delete_audio_in_dir(&part_file, &tmp.path, fs_delete).is_err());
        assert!(super::delete_audio_in_dir(&hidden_file, &tmp.path, fs_delete).is_err());
        assert!(super::delete_audio_in_dir(&sub_dir, &tmp.path, fs_delete).is_err());
        assert!(super::delete_audio_in_dir(&external_mp3, &tmp.path, fs_delete).is_err());

        assert!(valid_mp3.exists());
        super::delete_audio_in_dir(&valid_mp3, &tmp.path, fs_delete)
            .expect("valid audio inside folder deleted");
        assert!(!valid_mp3.exists());
        assert!(external_mp3.exists());
    }

    #[test]
    fn resolve_doctor_output_dir_prefers_explicit_and_falls_back_to_downloads() {
        assert_eq!(
            super::resolve_doctor_output_dir(Some("D:/Audio")),
            std::path::PathBuf::from("D:/Audio")
        );
        let expected_fallback =
            dirs::download_dir().unwrap_or_else(|| std::path::PathBuf::from("."));
        assert_eq!(super::resolve_doctor_output_dir(None), expected_fallback);
        assert_eq!(
            super::resolve_doctor_output_dir(Some("")),
            expected_fallback
        );
        assert_eq!(
            super::resolve_doctor_output_dir(Some(".")),
            expected_fallback
        );
    }

    #[test]
    fn active_job_guard_releases_slot_even_after_panic_and_blocks_parallel_same_id() {
        let state = AppState::new();
        let res = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            let guard = state.register_job("job-panic").expect("registro inicial");
            assert!(state.register_job("job-panic").is_err());
            assert_eq!(state.active_job_count(), 1);
            let _tok = guard.token();
            panic!("fallo simulado en tarea");
        }));
        assert!(res.is_err());
        assert_eq!(state.active_job_count(), 0);
        assert!(!state.is_job_active("job-panic"));

        let re_registered = state
            .register_job("job-panic")
            .expect("slot liberado tras panic");
        assert_eq!(state.active_job_count(), 1);
        drop(re_registered);
        assert_eq!(state.active_job_count(), 0);
    }
}
