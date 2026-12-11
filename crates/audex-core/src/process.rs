use std::process::Stdio;
use tokio::process::Command;
use tracing::instrument;

use crate::error::{AudexError, Result};

#[derive(Debug, Clone)]
pub struct ProcessCommand {
    program: String,
    args: Vec<String>,
}

impl ProcessCommand {
    pub fn new(program: impl Into<String>) -> Self {
        Self {
            program: program.into(),
            args: Vec::new(),
        }
    }

    pub fn arg(mut self, arg: impl Into<String>) -> Self {
        self.args.push(arg.into());
        self
    }

    pub fn args<I, S>(mut self, args: I) -> Self
    where
        I: IntoIterator<Item = S>,
        S: Into<String>,
    {
        for a in args {
            self.args.push(a.into());
        }
        self
    }

    pub fn to_tokio_command(&self) -> Command {
        let mut cmd = Command::new(&self.program);
        cmd.args(&self.args);
        cmd.kill_on_drop(true);

        #[cfg(windows)]
        {
            const CREATE_NO_WINDOW: u32 = 0x08000000;
            cmd.creation_flags(CREATE_NO_WINDOW);
        }

        cmd
    }

    pub fn to_std_command(&self) -> std::process::Command {
        let mut cmd = std::process::Command::new(&self.program);
        cmd.args(&self.args);

        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            const CREATE_NO_WINDOW: u32 = 0x08000000;
            cmd.creation_flags(CREATE_NO_WINDOW);
        }

        cmd
    }

    #[instrument(skip(self), fields(program = %self.program))]
    pub async fn output_string(&self) -> Result<String> {
        self.output_string_cancelable(&tokio_util::sync::CancellationToken::new())
            .await
    }

    #[instrument(skip(self, cancel), fields(program = %self.program))]
    pub async fn output_string_cancelable(
        &self,
        cancel: &tokio_util::sync::CancellationToken,
    ) -> Result<String> {
        if cancel.is_cancelled() {
            return Err(AudexError::Aborted);
        }

        let mut cmd = self.to_tokio_command();
        cmd.stdout(Stdio::piped());
        cmd.stderr(Stdio::piped());

        let mut child = cmd.spawn().map_err(|e| AudexError::ProcessExecution {
            command: self.program.clone(),
            source: e,
        })?;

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
            res = child.wait() => res.map_err(|e| AudexError::ProcessExecution {
                command: self.program.clone(),
                source: e,
            })?,
            _ = cancel.cancelled() => {
                let _ = child.kill().await;
                let _ = child.wait().await;
                stdout_task.abort();
                stderr_task.abort();
                return Err(AudexError::Aborted);
            }
        };

        let stdout = stdout_task.await.unwrap_or_default();
        let stderr_bytes = stderr_task.await.unwrap_or_default();

        if !status.success() {
            let stderr = String::from_utf8_lossy(&stderr_bytes).to_string();
            let exit_code = status.code().unwrap_or(-1);
            return Err(AudexError::ProcessFailed {
                command: self.program.clone(),
                exit_code,
                stderr,
            });
        }

        String::from_utf8(stdout).map_err(|e| AudexError::ProcessFailed {
            command: self.program.clone(),
            exit_code: 0,
            stderr: format!("Salida estándar no es UTF-8 válido: {}", e),
        })
    }

    pub fn program(&self) -> &str {
        &self.program
    }

    pub fn get_args(&self) -> &[String] {
        &self.args
    }

    pub fn local_bin_dir() -> Option<std::path::PathBuf> {
        dirs::data_dir().map(|dir| dir.join("audex").join("bin"))
    }
    pub fn resolve_binary_location(binary_name: &str) -> Option<BinaryLocation> {
        if let Ok(path) = which::which(binary_name) {
            return Some(BinaryLocation::Path(path));
        }

        if let Some(local_dir) = Self::local_bin_dir() {
            let direct_candidate = local_dir.join(binary_name);
            if direct_candidate.is_file() {
                return Some(BinaryLocation::LocalData(direct_candidate));
            }

            #[cfg(windows)]
            {
                let exe_candidate = local_dir.join(format!("{}.exe", binary_name));
                if exe_candidate.is_file() {
                    return Some(BinaryLocation::LocalData(exe_candidate));
                }
            }
        }

        None
    }

    pub fn find_executable(binary_name: &str) -> std::path::PathBuf {
        match Self::resolve_binary_location(binary_name) {
            Some(loc) => loc.into_path(),
            None => std::path::PathBuf::from(binary_name),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BinaryLocation {
    Path(std::path::PathBuf),
    LocalData(std::path::PathBuf),
}

impl BinaryLocation {
    pub fn path(&self) -> &std::path::Path {
        match self {
            Self::Path(p) => p,
            Self::LocalData(p) => p,
        }
    }

    pub fn into_path(self) -> std::path::PathBuf {
        match self {
            Self::Path(p) => p,
            Self::LocalData(p) => p,
        }
    }

    pub fn is_path(&self) -> bool {
        matches!(self, Self::Path(_))
    }

    pub fn is_local_data(&self) -> bool {
        matches!(self, Self::LocalData(_))
    }
}
