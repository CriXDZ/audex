use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use tokio::io::AsyncWriteExt;
use tokio::sync::mpsc;

use crate::error::{AudexError, Result};
use crate::pipeline::PartFileGuard;
use crate::process::{BinaryLocation, ProcessCommand};

const PROGRESS_BYTE_THRESHOLD: u64 = 256 * 1024;
const PROGRESS_TIME_THRESHOLD: Duration = Duration::from_millis(150);
static WRITE_PROBE_SEQ: AtomicU64 = AtomicU64::new(0);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CheckState {
    Ok,
    Warn,
    Fail,
}

impl CheckState {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Ok => "ok",
            Self::Warn => "warn",
            Self::Fail => "fail",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CheckEntry {
    pub label: String,
    pub state: CheckState,
    pub detail: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "action", content = "path", rename_all = "snake_case")]
pub enum YtdlpFixAction {
    Install,
    UpdateLocal(PathBuf),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", content = "count", rename_all = "snake_case")]
pub enum DoctorVerdict {
    Ready,
    ReadyWithWarnings(usize),
    MissingDependencies(usize),
}

impl DoctorVerdict {
    pub fn evaluate(sections: &[SectionReport]) -> Self {
        let mut fails = 0usize;
        let mut warns = 0usize;
        for section in sections {
            for entry in &section.checks {
                match entry.state {
                    CheckState::Fail => fails += 1,
                    CheckState::Warn => warns += 1,
                    CheckState::Ok => {}
                }
            }
        }
        if fails > 0 {
            Self::MissingDependencies(fails)
        } else if warns > 0 {
            Self::ReadyWithWarnings(warns)
        } else {
            Self::Ready
        }
    }

    pub fn is_operational(&self) -> bool {
        !matches!(self, Self::MissingDependencies(_))
    }

    pub fn status_key(&self) -> &'static str {
        match self {
            Self::Ready => "ready",
            Self::ReadyWithWarnings(_) => "ready_with_warnings",
            Self::MissingDependencies(_) => "missing_dependencies",
        }
    }

    pub fn summary_message(&self) -> String {
        match self {
            Self::Ready => {
                "Entorno 100% listo con calidad de estudio (SoXR + todos los filtros).".to_string()
            }
            Self::ReadyWithWarnings(1) => "Operativo con 1 advertencia opcional.".to_string(),
            Self::ReadyWithWarnings(n) => {
                format!("Operativo con {} advertencias opcionales.", n)
            }
            Self::MissingDependencies(_) => {
                "Entorno incompleto: faltan dependencias obligatorias.".to_string()
            }
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SectionReport {
    pub title: String,
    pub key: String,
    pub location: Option<String>,
    pub source: String,
    pub version: Option<String>,
    pub checks: Vec<CheckEntry>,
    pub hints: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DoctorReport {
    pub ready: bool,
    pub status: String,
    pub warnings: usize,
    pub failures: usize,
    pub summary: String,
    pub sections: Vec<SectionReport>,
    pub ytdlp_action: Option<YtdlpFixAction>,
    pub verdict: DoctorVerdict,
    #[serde(default)]
    pub ffmpeg_missing: bool,
    #[serde(default)]
    pub can_auto_repair: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "event", content = "data", rename_all = "snake_case")]
pub enum InstallProgress {
    Downloading {
        tool: String,
        downloaded_bytes: u64,
        total_bytes: Option<u64>,
    },
    Extracting {
        tool: String,
    },
    Updating {
        tool: String,
    },
    Completed {
        tool: String,
        path: PathBuf,
        message: String,
    },
    Skipped {
        tool: String,
        reason: String,
    },
}

pub struct Doctor;

impl Doctor {
    pub async fn check_all() -> Result<DoctorReport> {
        Self::check_all_for_dir(None).await
    }

    pub async fn check_all_for_dir(output_dir: Option<&Path>) -> Result<DoctorReport> {
        let (ffmpeg_section, (ytdlp_section, ytdlp_action)) =
            tokio::join!(Self::check_ffmpeg(), Self::check_ytdlp());
        let env_section = Self::check_environment_for_dir(output_dir);

        let ffmpeg_missing = ffmpeg_section.location.is_none();
        let can_auto_repair = ytdlp_action.is_some() || (cfg!(windows) && ffmpeg_missing);
        let sections = vec![ffmpeg_section, ytdlp_section, env_section];
        let verdict = DoctorVerdict::evaluate(&sections);
        let (warnings, failures) = match verdict {
            DoctorVerdict::Ready => (0usize, 0usize),
            DoctorVerdict::ReadyWithWarnings(w) => (w, 0usize),
            DoctorVerdict::MissingDependencies(f) => {
                let w = sections
                    .iter()
                    .flat_map(|s| s.checks.iter())
                    .filter(|c| c.state == CheckState::Warn)
                    .count();
                (w, f)
            }
        };

        Ok(DoctorReport {
            ready: verdict.is_operational(),
            status: verdict.status_key().to_string(),
            warnings,
            failures,
            summary: verdict.summary_message(),
            sections,
            ytdlp_action,
            verdict,
            ffmpeg_missing,
            can_auto_repair,
        })
    }

    async fn probe_ffmpeg_version(bin: &str) -> Option<(CheckEntry, String)> {
        let cmd = ProcessCommand::new(bin).args(["-version"]);
        let out = tokio::time::timeout(Duration::from_secs(3), cmd.output_string())
            .await
            .ok()?
            .ok()?;
        let first_line = out.lines().next()?;
        let parsed = Self::parse_ffmpeg_version(first_line);
        let entry = CheckEntry {
            label: "Versión".into(),
            state: CheckState::Ok,
            detail: parsed.clone(),
        };
        Some((entry, parsed))
    }

    async fn probe_ffmpeg_encoders(bin: &str) -> Option<CheckEntry> {
        let cmd = ProcessCommand::new(bin).args(["-hide_banner", "-encoders"]);
        let out = tokio::time::timeout(Duration::from_secs(3), cmd.output_string())
            .await
            .ok()?
            .ok()?;
        let missing = Self::missing_ffmpeg_encoders(&out);
        if missing.is_empty() {
            Some(CheckEntry {
                label: "Encoders".into(),
                state: CheckState::Ok,
                detail: "libopus, libmp3lame, aac, flac".into(),
            })
        } else {
            Some(CheckEntry {
                label: "Encoders".into(),
                state: CheckState::Warn,
                detail: format!("Faltantes: {}", missing.join(", ")),
            })
        }
    }

    async fn probe_ffmpeg_filters(bin: &str) -> Option<CheckEntry> {
        let cmd = ProcessCommand::new(bin).args(["-hide_banner", "-filters"]);
        let out = tokio::time::timeout(Duration::from_secs(3), cmd.output_string())
            .await
            .ok()?
            .ok()?;
        let missing = Self::missing_ffmpeg_filters(&out);
        if missing.is_empty() {
            Some(CheckEntry {
                label: "Filtros".into(),
                state: CheckState::Ok,
                detail: "loudnorm, alimiter, astats, aresample".into(),
            })
        } else {
            Some(CheckEntry {
                label: "Filtros".into(),
                state: CheckState::Warn,
                detail: format!("Faltantes: {}", missing.join(", ")),
            })
        }
    }

    async fn probe_ffmpeg_resampler(bin: &str) -> Option<(CheckEntry, bool)> {
        let cmd = ProcessCommand::new(bin).args(["-hide_banner", "-buildconf"]);
        let out = tokio::time::timeout(Duration::from_secs(3), cmd.output_string())
            .await
            .ok()?
            .ok()?;
        if out.contains("enable-libsoxr") {
            Some((
                CheckEntry {
                    label: "Resampler".into(),
                    state: CheckState::Ok,
                    detail: "soxr (libsoxr habilitado)".into(),
                },
                true,
            ))
        } else {
            Some((
                CheckEntry {
                    label: "Resampler".into(),
                    state: CheckState::Warn,
                    detail: "swr (sin libsoxr — usa ffmpeg-full para precisión de estudio)".into(),
                },
                false,
            ))
        }
    }

    async fn check_ffmpeg() -> SectionReport {
        let detected = ProcessCommand::resolve_binary_location("ffmpeg");
        let mut checks = Vec::new();
        let mut hints = Vec::new();
        let mut clean_version = None;

        if let Some(ref loc) = detected {
            checks.push(CheckEntry {
                label: "Origen".into(),
                state: CheckState::Ok,
                detail: Self::format_location(loc),
            });

            let bin = loc.path().to_string_lossy().to_string();
            let (ver_res, enc_res, flt_res, resampler_res) = tokio::join!(
                Self::probe_ffmpeg_version(&bin),
                Self::probe_ffmpeg_encoders(&bin),
                Self::probe_ffmpeg_filters(&bin),
                Self::probe_ffmpeg_resampler(&bin),
            );

            if let Some((entry, parsed)) = ver_res {
                clean_version = Some(parsed);
                checks.push(entry);
            }
            if let Some(entry) = enc_res {
                checks.push(entry);
            }
            if let Some(entry) = flt_res {
                checks.push(entry);
            }
            if let Some((entry, has_soxr)) = resampler_res {
                checks.push(entry);
                if !has_soxr {
                    hints.extend(Self::ffmpeg_install_hints(false));
                }
            }
        } else {
            checks.push(CheckEntry {
                label: "Origen".into(),
                state: CheckState::Fail,
                detail: "No encontrado en PATH ni en almacenamiento local".into(),
            });
            hints.extend(Self::ffmpeg_install_hints(true));
        }

        let (source, location) = Self::location_meta(detected.as_ref());
        SectionReport {
            title: "FFmpeg".into(),
            key: "ffmpeg".into(),
            location,
            source,
            version: clean_version,
            checks,
            hints,
        }
    }

    fn evaluate_ytdlp_version(
        version_line: &str,
        loc: &BinaryLocation,
    ) -> (CheckEntry, Option<YtdlpFixAction>, Option<String>) {
        let Some(days) = Self::ytdlp_age_days(version_line) else {
            return (
                CheckEntry {
                    label: "Versión".into(),
                    state: CheckState::Ok,
                    detail: version_line.to_string(),
                },
                None,
                None,
            );
        };

        if days <= 45 {
            return (
                CheckEntry {
                    label: "Versión".into(),
                    state: CheckState::Ok,
                    detail: format!("{} ({} días · al día)", version_line, days),
                },
                None,
                None,
            );
        }

        let entry = CheckEntry {
            label: "Versión".into(),
            state: CheckState::Warn,
            detail: format!("{} ({} días · >45 días)", version_line, days),
        };
        if loc.is_local_data() {
            let hint = format!(
                "Ejecuta 'audex doctor --fix' o '\"{}\" -U' para actualizar.",
                loc.path().display()
            );
            return (
                entry,
                Some(YtdlpFixAction::UpdateLocal(loc.path().to_path_buf())),
                Some(hint),
            );
        }
        (
            entry,
            None,
            Some("Actualiza con 'yt-dlp -U' o tu gestor de paquetes.".into()),
        )
    }

    async fn probe_ytdlp_version(bin: &str) -> Option<String> {
        let ver_cmd = ProcessCommand::new(bin).args(["--version"]);
        let ver_out = tokio::time::timeout(Duration::from_secs(3), ver_cmd.output_string())
            .await
            .ok()?
            .ok()?;
        ver_out
            .lines()
            .next()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(ToString::to_string)
    }

    async fn check_ytdlp() -> (SectionReport, Option<YtdlpFixAction>) {
        let detected = ProcessCommand::resolve_binary_location("yt-dlp");
        let mut checks = Vec::new();
        let mut hints = Vec::new();
        let mut raw_version = None;
        let mut action = None;

        if let Some(ref loc) = detected {
            checks.push(CheckEntry {
                label: "Origen".into(),
                state: CheckState::Ok,
                detail: Self::format_location(loc),
            });

            let bin = loc.path().to_string_lossy().to_string();
            if let Some(first_line) = Self::probe_ytdlp_version(&bin).await {
                let (entry, fix_action, hint) = Self::evaluate_ytdlp_version(&first_line, loc);
                raw_version = Some(first_line);
                checks.push(entry);
                action = fix_action;
                if let Some(h) = hint {
                    hints.push(h);
                }
            }
        } else {
            checks.push(CheckEntry {
                label: "Origen".into(),
                state: CheckState::Fail,
                detail: "No encontrado en PATH ni en almacenamiento local".into(),
            });
            action = Some(YtdlpFixAction::Install);
            hints.push(format!(
                "Ejecuta 'audex doctor --fix' para instalarlo en {}",
                Self::local_binary_target("yt-dlp").display()
            ));
        }

        let (source, location) = Self::location_meta(detected.as_ref());
        let section = SectionReport {
            title: "yt-dlp".into(),
            key: "yt-dlp".into(),
            location,
            source,
            version: raw_version,
            checks,
            hints,
        };

        (section, action)
    }

    pub fn check_environment_for_dir(output_dir: Option<&Path>) -> SectionReport {
        let target_dir = output_dir
            .filter(|p| !p.as_os_str().is_empty())
            .unwrap_or_else(|| Path::new("."));
        let is_custom =
            output_dir.is_some_and(|p| !p.as_os_str().is_empty() && p != Path::new("."));
        let output_ok = Self::check_dir_writable(target_dir);
        let local_ok = match ProcessCommand::local_bin_dir() {
            Some(dir) => Self::check_dir_writable(&dir),
            None => false,
        };

        let mut checks = Vec::new();
        let mut hints = Vec::new();

        match (output_ok, local_ok) {
            (true, true) => {
                let detail = if is_custom {
                    "Carpeta de salida y carpeta de binarios escribibles"
                } else {
                    "Directorio actual y carpeta de binarios escribibles"
                };
                checks.push(CheckEntry {
                    label: "Escritura".into(),
                    state: CheckState::Ok,
                    detail: detail.into(),
                });
            }
            (false, true) => {
                let detail = if is_custom {
                    format!(
                        "Carpeta de salida sin permisos de escritura ({})",
                        target_dir.display()
                    )
                } else {
                    "Directorio actual (.) sin permisos de escritura".into()
                };
                let hint = if is_custom {
                    "Elige otra carpeta de salida con permisos de escritura."
                } else {
                    "Usa --output-dir <carpeta> con permisos de escritura."
                };
                checks.push(CheckEntry {
                    label: "Escritura".into(),
                    state: CheckState::Warn,
                    detail,
                });
                hints.push(hint.into());
            }
            (true, false) => {
                checks.push(CheckEntry {
                    label: "Escritura".into(),
                    state: CheckState::Warn,
                    detail: "Carpeta local de binarios sin permisos de escritura".into(),
                });
            }
            (false, false) => {
                let detail = if is_custom {
                    "Sin permisos de escritura en la carpeta de salida ni en carpeta de binarios"
                } else {
                    "Sin permisos de escritura en (.) ni en carpeta de binarios"
                };
                checks.push(CheckEntry {
                    label: "Escritura".into(),
                    state: CheckState::Warn,
                    detail: detail.into(),
                });
            }
        }

        SectionReport {
            title: "Entorno".into(),
            key: "environment".into(),
            location: None,
            source: "system".into(),
            version: None,
            checks,
            hints,
        }
    }

    async fn emit_install_progress(
        tx: Option<&mpsc::Sender<InstallProgress>>,
        evt: InstallProgress,
    ) {
        if let Some(sender) = tx {
            let _ = sender.send(evt).await;
        }
    }

    async fn download_to_part_file(
        client: &reqwest::Client,
        url: &str,
        tool: &str,
        part_path: &Path,
        progress_tx: Option<&mpsc::Sender<InstallProgress>>,
    ) -> Result<u64> {
        let mut response = client
            .get(url)
            .timeout(Duration::from_secs(120))
            .send()
            .await
            .map_err(|e| AudexError::InvalidConfiguration(e.to_string()))?;
        if !response.status().is_success() {
            return Err(AudexError::InvalidConfiguration(format!(
                "No se pudo descargar {} desde GitHub (HTTP {})",
                tool,
                response.status()
            )));
        }

        let total_bytes = response.content_length();
        let mut file = tokio::fs::File::create(part_path).await?;
        let mut downloaded = 0u64;
        let mut last_bytes = 0u64;
        let mut last_tick = Instant::now();

        while let Some(chunk) = response
            .chunk()
            .await
            .map_err(|e| AudexError::InvalidConfiguration(e.to_string()))?
        {
            file.write_all(&chunk).await?;
            downloaded = downloaded.saturating_add(chunk.len() as u64);
            if downloaded.saturating_sub(last_bytes) >= PROGRESS_BYTE_THRESHOLD
                || last_tick.elapsed() >= PROGRESS_TIME_THRESHOLD
            {
                Self::emit_install_progress(
                    progress_tx,
                    InstallProgress::Downloading {
                        tool: tool.into(),
                        downloaded_bytes: downloaded,
                        total_bytes,
                    },
                )
                .await;
                last_bytes = downloaded;
                last_tick = Instant::now();
            }
        }

        file.flush().await?;
        if downloaded == 0 {
            return Err(AudexError::InvalidConfiguration(format!(
                "El archivo descargado de {} está vacío",
                tool
            )));
        }

        Ok(downloaded)
    }

    pub async fn apply_ytdlp_fix_with_client(
        client: &reqwest::Client,
        action: &YtdlpFixAction,
        progress_tx: Option<&mpsc::Sender<InstallProgress>>,
    ) -> Result<String> {
        match action {
            YtdlpFixAction::Install => {
                let bin_dir = ProcessCommand::local_bin_dir().ok_or_else(|| {
                    AudexError::InvalidConfiguration(
                        "No se pudo determinar la carpeta de datos local del usuario".into(),
                    )
                })?;
                tokio::fs::create_dir_all(&bin_dir).await?;

                let target_file_name = Self::local_binary_filename("yt-dlp");
                let target_path = bin_dir.join(&target_file_name);
                let part_path = bin_dir.join(format!("{}.part", target_file_name));
                let mut part_guard = PartFileGuard::new(part_path.clone());

                let url = Self::ytdlp_download_url(std::env::consts::OS);
                Self::download_to_part_file(client, &url, "yt-dlp", &part_path, progress_tx)
                    .await?;

                #[cfg(unix)]
                {
                    use std::os::unix::fs::PermissionsExt;
                    let perms = std::fs::Permissions::from_mode(0o755);
                    std::fs::set_permissions(&part_path, perms)?;
                }

                tokio::fs::rename(&part_path, &target_path).await?;
                part_guard.disarm();
                let msg = format!(
                    "yt-dlp instalado correctamente en {}",
                    target_path.display()
                );
                Self::emit_install_progress(
                    progress_tx,
                    InstallProgress::Completed {
                        tool: "yt-dlp".into(),
                        path: target_path,
                        message: msg.clone(),
                    },
                )
                .await;
                Ok(msg)
            }
            YtdlpFixAction::UpdateLocal(path) => {
                Self::emit_install_progress(
                    progress_tx,
                    InstallProgress::Updating {
                        tool: "yt-dlp".into(),
                    },
                )
                .await;
                let cmd = ProcessCommand::new(path.to_string_lossy()).arg("-U");
                let out = tokio::time::timeout(Duration::from_secs(60), cmd.output_string())
                    .await
                    .map_err(|_| {
                        AudexError::InvalidConfiguration(
                            "Tiempo de espera agotado al ejecutar 'yt-dlp -U'".into(),
                        )
                    })??;
                let summary = out
                    .lines()
                    .rev()
                    .find(|l| !l.trim().is_empty())
                    .map(str::trim)
                    .unwrap_or("yt-dlp actualizado")
                    .to_string();
                Self::emit_install_progress(
                    progress_tx,
                    InstallProgress::Completed {
                        tool: "yt-dlp".into(),
                        path: path.clone(),
                        message: summary.clone(),
                    },
                )
                .await;
                Ok(summary)
            }
        }
    }

    fn extract_ffmpeg_from_zip(zip_path: &Path, exe_part_path: &Path) -> Result<()> {
        let file = std::fs::File::open(zip_path)?;
        let mut archive = zip::ZipArchive::new(file).map_err(|e| {
            AudexError::InvalidConfiguration(format!("Archivo ZIP de FFmpeg inválido: {}", e))
        })?;

        for i in 0..archive.len() {
            let mut entry = archive.by_index(i).map_err(|e| {
                AudexError::InvalidConfiguration(format!(
                    "Error leyendo entrada ZIP de FFmpeg: {}",
                    e
                ))
            })?;
            let name = entry.name().replace('\\', "/");
            if name.ends_with("/bin/ffmpeg.exe") || name == "ffmpeg.exe" {
                let mut out_file = std::fs::File::create(exe_part_path)?;
                std::io::copy(&mut entry, &mut out_file)?;
                return Ok(());
            }
        }

        Err(AudexError::InvalidConfiguration(
            "No se encontró ffmpeg.exe dentro del archivo ZIP descargado".into(),
        ))
    }

    pub async fn install_ffmpeg_with_client(
        client: &reqwest::Client,
        progress_tx: Option<&mpsc::Sender<InstallProgress>>,
    ) -> Result<String> {
        if !cfg!(windows) {
            let reason = if cfg!(target_os = "macos") {
                "En macOS instala FFmpeg con 'brew install ffmpeg'.".to_string()
            } else {
                "En Linux instala FFmpeg con tu gestor de paquetes (apt/pacman/dnf).".to_string()
            };
            Self::emit_install_progress(
                progress_tx,
                InstallProgress::Skipped {
                    tool: "ffmpeg".into(),
                    reason: reason.clone(),
                },
            )
            .await;
            return Ok(reason);
        }

        let bin_dir = ProcessCommand::local_bin_dir().ok_or_else(|| {
            AudexError::InvalidConfiguration(
                "No se pudo determinar la carpeta de datos local del usuario".into(),
            )
        })?;
        tokio::fs::create_dir_all(&bin_dir).await?;

        let target_path = bin_dir.join("ffmpeg.exe");
        let part_zip = bin_dir.join("ffmpeg-download.zip.part");
        let part_exe = bin_dir.join("ffmpeg.exe.part");
        let zip_guard = PartFileGuard::new(part_zip.clone());
        let mut exe_guard = PartFileGuard::new(part_exe.clone());
        let url =
            "https://github.com/BtbN/FFmpeg-Builds/releases/download/latest/ffmpeg-master-latest-win64-gpl.zip";

        Self::download_to_part_file(client, url, "ffmpeg", &part_zip, progress_tx).await?;

        Self::emit_install_progress(
            progress_tx,
            InstallProgress::Extracting {
                tool: "ffmpeg".into(),
            },
        )
        .await;

        let zip_clone = part_zip.clone();
        let exe_part_clone = part_exe.clone();
        let extract_res = tokio::task::spawn_blocking(move || {
            Self::extract_ffmpeg_from_zip(&zip_clone, &exe_part_clone)
        })
        .await
        .map_err(|e| {
            AudexError::InvalidConfiguration(format!("Fallo en tarea de extracción: {}", e))
        })?;

        drop(zip_guard);
        extract_res?;

        tokio::fs::rename(&part_exe, &target_path).await?;
        exe_guard.disarm();
        let msg = format!(
            "FFmpeg instalado correctamente en {}",
            target_path.display()
        );
        Self::emit_install_progress(
            progress_tx,
            InstallProgress::Completed {
                tool: "ffmpeg".into(),
                path: target_path,
                message: msg.clone(),
            },
        )
        .await;
        Ok(msg)
    }

    pub async fn repair_with_client(
        client: &reqwest::Client,
        progress_tx: Option<&mpsc::Sender<InstallProgress>>,
    ) -> Result<DoctorReport> {
        Self::repair_with_client_for_dir(client, None, progress_tx).await
    }

    pub async fn repair_with_client_for_dir(
        client: &reqwest::Client,
        output_dir: Option<&Path>,
        progress_tx: Option<&mpsc::Sender<InstallProgress>>,
    ) -> Result<DoctorReport> {
        let initial = Self::check_all_for_dir(output_dir).await?;
        if let Some(ref action) = initial.ytdlp_action {
            Self::apply_ytdlp_fix_with_client(client, action, progress_tx).await?;
        }
        if initial.ffmpeg_missing {
            Self::install_ffmpeg_with_client(client, progress_tx).await?;
        }
        Self::check_all_for_dir(output_dir).await
    }

    pub fn parse_ffmpeg_version(first_line: &str) -> String {
        let trimmed = first_line.trim();
        let without_prefix = trimmed.strip_prefix("ffmpeg version ").unwrap_or(trimmed);
        let lower = without_prefix.to_ascii_lowercase();
        let before_copy = match lower.find("copyright") {
            Some(idx) => without_prefix[..idx].trim(),
            None => without_prefix.trim(),
        };

        for (tag, label) in [
            ("-essentials_build", "essentials_build"),
            ("-full_build", "full_build"),
        ] {
            if let Some(pos) = before_copy.find(tag) {
                let ver_core = before_copy[..pos].trim();
                return format!("{} ({})", ver_core, label);
            }
        }

        before_copy.to_string()
    }

    pub fn missing_ffmpeg_encoders(output: &str) -> Vec<&'static str> {
        let required = ["libopus", "libmp3lame", "aac", "flac"];
        required
            .iter()
            .copied()
            .filter(|enc| {
                !output
                    .lines()
                    .any(|line| line.split_whitespace().nth(1) == Some(*enc))
            })
            .collect()
    }

    pub fn missing_ffmpeg_filters(output: &str) -> Vec<&'static str> {
        let required = ["loudnorm", "alimiter", "astats", "aresample"];
        required
            .iter()
            .copied()
            .filter(|flt| {
                !output
                    .lines()
                    .any(|line| line.split_whitespace().nth(1) == Some(*flt))
            })
            .collect()
    }

    pub fn ytdlp_release_asset(target_os: &str) -> &'static str {
        match target_os {
            "windows" => "yt-dlp.exe",
            "macos" => "yt-dlp_macos",
            _ => "yt-dlp_linux",
        }
    }

    pub fn ytdlp_download_url(target_os: &str) -> String {
        format!(
            "https://github.com/yt-dlp/yt-dlp/releases/latest/download/{}",
            Self::ytdlp_release_asset(target_os)
        )
    }

    fn days_in_month(year: i64, month: u32) -> u32 {
        match month {
            1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
            4 | 6 | 9 | 11 => 30,
            2 => {
                let is_leap = (year % 4 == 0 && year % 100 != 0) || (year % 400 == 0);
                if is_leap {
                    29
                } else {
                    28
                }
            }
            _ => 0,
        }
    }

    pub fn ytdlp_age_days(version: &str) -> Option<u64> {
        let first_token = version.split_whitespace().next()?;
        let mut parts = first_token.split('.');
        let year: i64 = parts.next()?.parse().ok()?;
        let month: u32 = parts.next()?.parse().ok()?;
        let day: u32 = parts.next()?.parse().ok()?;
        if year < 1970 || !(1..=12).contains(&month) {
            return None;
        }
        let max_day = Self::days_in_month(year, month);
        if day < 1 || day > max_day {
            return None;
        }
        let ver_days = Self::days_from_civil(year, month, day);
        let now_days =
            (SystemTime::now().duration_since(UNIX_EPOCH).ok()?.as_secs() / 86_400) as i64;
        Some(now_days.saturating_sub(ver_days).max(0) as u64)
    }

    fn days_from_civil(y: i64, m: u32, d: u32) -> i64 {
        let m_i = m as i64;
        let d_i = d as i64;
        let y = y - if m_i <= 2 { 1 } else { 0 };
        let era = if y >= 0 { y } else { y - 399 } / 400;
        let yoe = y - era * 400;
        let doy = (153 * (m_i + if m_i > 2 { -3 } else { 9 }) + 2) / 5 + d_i - 1;
        let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
        era * 146_097 + doe - 719_468
    }

    fn check_dir_writable(dir: &Path) -> bool {
        let probe_dir = if dir.exists() {
            dir.to_path_buf()
        } else {
            let mut ancestor = dir.parent();
            while let Some(p) = ancestor {
                if p.exists() {
                    break;
                }
                ancestor = p.parent();
            }
            match ancestor {
                Some(p) => p.to_path_buf(),
                None => return false,
            }
        };

        let seq = WRITE_PROBE_SEQ.fetch_add(1, Ordering::Relaxed);
        let probe_file =
            probe_dir.join(format!(".audex_write_probe_{}_{}", std::process::id(), seq));
        match std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&probe_file)
        {
            Ok(file) => {
                drop(file);
                let _guard = PartFileGuard::new(probe_file);
                true
            }
            Err(_) => false,
        }
    }

    fn format_location(loc: &BinaryLocation) -> String {
        match loc {
            BinaryLocation::Path(p) => format!("PATH ({})", p.display()),
            BinaryLocation::LocalData(p) => format!("Local ({})", p.display()),
        }
    }

    fn location_meta(loc: Option<&BinaryLocation>) -> (String, Option<String>) {
        match loc {
            Some(BinaryLocation::Path(p)) => ("path".into(), Some(p.display().to_string())),
            Some(BinaryLocation::LocalData(p)) => {
                ("local_data".into(), Some(p.display().to_string()))
            }
            None => ("none".into(), None),
        }
    }

    fn local_binary_filename(binary_name: &str) -> String {
        if cfg!(windows) {
            format!("{}.exe", binary_name)
        } else {
            binary_name.to_string()
        }
    }

    fn local_binary_target(binary_name: &str) -> PathBuf {
        let file_name = Self::local_binary_filename(binary_name);
        match ProcessCommand::local_bin_dir() {
            Some(dir) => dir.join(file_name),
            None => PathBuf::from(file_name),
        }
    }

    fn ffmpeg_install_hints(missing_binary: bool) -> Vec<String> {
        let target = Self::local_binary_target("ffmpeg");
        if cfg!(windows) {
            if missing_binary {
                vec![
                    "Ejecuta 'audex doctor --fix' o instala con: winget install Gyan.FFmpeg"
                        .to_string(),
                    format!(
                        "O descarga ffmpeg-release-full.7z desde https://www.gyan.dev/ffmpeg/builds/ y copia ffmpeg.exe a: {}",
                        target.display()
                    ),
                ]
            } else {
                vec![format!(
                    "Descarga ffmpeg-release-full.7z desde https://www.gyan.dev/ffmpeg/builds/ y reemplaza: {}",
                    target.display()
                )]
            }
        } else if cfg!(target_os = "macos") {
            vec![
                "Instala con Homebrew: brew install ffmpeg".to_string(),
                format!("O coloca el binario ffmpeg en: {}", target.display()),
            ]
        } else {
            vec![
                "Instala con tu gestor de paquetes (ej. sudo apt install ffmpeg / sudo pacman -S ffmpeg)".to_string(),
                format!("O coloca el binario ffmpeg en: {}", target.display()),
            ]
        }
    }
}
