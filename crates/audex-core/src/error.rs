use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use thiserror::Error;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ProcessFailureKind {
    HttpForbidden403,
    RateLimited429,
    JsRuntimeMissing,
    AgeRestricted,
    GeoBlocked,
    PrivateOrUnavailable,
    NetworkUnreachable,
    InvalidStream,
    Unknown,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProcessFailureDiagnosis {
    pub kind: ProcessFailureKind,
    pub summary: String,
    pub remediation: Option<String>,
    pub detail: String,
    pub raw_stderr: String,
}

#[derive(Error, Debug)]
pub enum AudexError {
    #[error("Dependencia externa requerida no encontrada: {0}")]
    MissingDependency(String),

    #[error("Fallo al ejecutar el proceso '{command}': {source}")]
    ProcessExecution {
        command: String,
        #[source]
        source: std::io::Error,
    },

    #[error("El proceso '{command}' finalizó con código de error {exit_code}: {stderr}")]
    ProcessFailed {
        command: String,
        exit_code: i32,
        stderr: String,
    },

    #[error("Error de E/S: {0}")]
    Io(#[from] std::io::Error),

    #[error("Error al procesar metadatos con lofty: {0}")]
    Metadata(String),

    #[error("Fallo al deserializar metadatos JSON de yt-dlp: {0}")]
    MetadataDeserialization(#[from] serde_json::Error),

    #[error("Formato de URL no soportado o inválido: {0}")]
    InvalidUrl(String),

    #[error("Stream de audio no encontrado o incompatible para la URL: {0}")]
    NoCompatibleStream(String),

    #[error("Operación abortada por señal del usuario o del sistema")]
    Aborted,

    #[error("Archivo no encontrado en ruta: {0}")]
    FileNotFound(PathBuf),

    #[error("Error de configuración o parámetros: {0}")]
    InvalidConfiguration(String),
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AudexErrorDto {
    pub kind: ProcessFailureKind,
    pub summary: String,
    pub remediation: Option<String>,
    pub retryable: bool,
    pub detail: Option<String>,
}

impl From<&AudexError> for AudexErrorDto {
    fn from(err: &AudexError) -> Self {
        match err {
            AudexError::ProcessFailed {
                command,
                exit_code: _,
                stderr,
            } => {
                let diag = crate::pipeline::AudioPipeline::classify_stderr(command, stderr);
                let retryable = matches!(
                    diag.kind,
                    ProcessFailureKind::RateLimited429 | ProcessFailureKind::NetworkUnreachable
                );
                let detail = if diag.detail.is_empty() {
                    None
                } else {
                    Some(diag.detail)
                };
                Self {
                    kind: diag.kind,
                    summary: diag.summary,
                    remediation: diag.remediation,
                    retryable,
                    detail,
                }
            }
            AudexError::MissingDependency(_) => Self {
                kind: ProcessFailureKind::Unknown,
                summary: err.to_string(),
                remediation: Some(
                    "Ejecuta 'audex doctor --fix' o instala las dependencias faltantes.".into(),
                ),
                retryable: false,
                detail: None,
            },
            AudexError::ProcessExecution { source, .. } => Self {
                kind: ProcessFailureKind::Unknown,
                summary: err.to_string(),
                remediation: Some(
                    "Verifica que el binario exista y cuente con permisos de ejecución.".into(),
                ),
                retryable: false,
                detail: Some(source.to_string()),
            },
            AudexError::NoCompatibleStream(_) => Self {
                kind: ProcessFailureKind::InvalidStream,
                summary: err.to_string(),
                remediation: Some(
                    "Verifica la URL o actualiza yt-dlp con 'audex doctor --fix'.".into(),
                ),
                retryable: false,
                detail: None,
            },
            AudexError::InvalidUrl(_) => Self {
                kind: ProcessFailureKind::Unknown,
                summary: err.to_string(),
                remediation: Some("Ingresa una URL http:// o https:// válida.".into()),
                retryable: false,
                detail: None,
            },
            AudexError::Aborted => Self {
                kind: ProcessFailureKind::Unknown,
                summary: err.to_string(),
                remediation: None,
                retryable: false,
                detail: None,
            },
            _ => Self {
                kind: ProcessFailureKind::Unknown,
                summary: err.to_string(),
                remediation: None,
                retryable: false,
                detail: None,
            },
        }
    }
}

impl From<AudexError> for AudexErrorDto {
    fn from(err: AudexError) -> Self {
        Self::from(&err)
    }
}

pub type Result<T> = std::result::Result<T, AudexError>;
