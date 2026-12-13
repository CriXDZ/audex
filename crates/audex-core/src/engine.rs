use std::path::Path;
use std::time::Duration;
use tokio::sync::mpsc;
use tokio_util::sync::CancellationToken;

use crate::doctor::{Doctor, DoctorReport, InstallProgress, YtdlpFixAction};
use crate::error::Result;
use crate::metadata::MetadataEngine;
use crate::pipeline::{AudioPipeline, PipelineOptions, PipelineProgress};
use crate::types::{
    AudioCodec, AudioQuality, InputSource, LoudnessProfile, OutputFormat, PipelineOutput,
    TrackMetadata,
};

const HTTP_CLIENT_TIMEOUT_SECS: u64 = 15;

#[derive(Debug, Clone)]
pub struct AudexEngine {
    http_client: reqwest::Client,
    metadata_engine: MetadataEngine,
}

impl Default for AudexEngine {
    fn default() -> Self {
        Self::new()
    }
}

impl AudexEngine {
    pub fn new() -> Self {
        let http_client =
            MetadataEngine::build_secure_client(Duration::from_secs(HTTP_CLIENT_TIMEOUT_SECS));
        let metadata_engine = MetadataEngine::from_client(http_client.clone());
        Self {
            http_client,
            metadata_engine,
        }
    }

    pub async fn probe(
        &self,
        input: &InputSource,
        cookies: Option<&Path>,
        cancel: CancellationToken,
    ) -> Result<TrackMetadata> {
        let mut options = PipelineOptions::from_input(input.clone(), ".");
        options.cookies_path = cookies.map(Path::to_path_buf);
        options.cancel_token = cancel;

        AudioPipeline::new(options)
            .with_metadata_engine(self.metadata_engine.clone())
            .extract_metadata()
            .await
    }

    pub async fn process(
        &self,
        mut options: PipelineOptions,
        progress_tx: mpsc::Sender<PipelineProgress>,
        cancel: CancellationToken,
    ) -> Result<PipelineOutput> {
        options.cancel_token = cancel;
        AudioPipeline::new(options)
            .with_progress_sender(progress_tx)
            .with_metadata_engine(self.metadata_engine.clone())
            .execute()
            .await
    }

    pub async fn diagnose(&self) -> Result<DoctorReport> {
        self.diagnose_for_dir(None).await
    }

    pub async fn diagnose_for_dir(&self, output_dir: Option<&Path>) -> Result<DoctorReport> {
        Doctor::check_all_for_dir(output_dir).await
    }

    pub async fn repair(
        &self,
        progress_tx: Option<mpsc::Sender<InstallProgress>>,
    ) -> Result<DoctorReport> {
        self.repair_for_dir(None, progress_tx).await
    }

    pub async fn repair_for_dir(
        &self,
        output_dir: Option<&Path>,
        progress_tx: Option<mpsc::Sender<InstallProgress>>,
    ) -> Result<DoctorReport> {
        Doctor::repair_with_client_for_dir(&self.http_client, output_dir, progress_tx.as_ref())
            .await
    }

    pub async fn apply_ytdlp_fix(
        &self,
        action: &YtdlpFixAction,
        progress_tx: Option<mpsc::Sender<InstallProgress>>,
    ) -> Result<String> {
        Doctor::apply_ytdlp_fix_with_client(&self.http_client, action, progress_tx.as_ref()).await
    }

    pub async fn install_ffmpeg(
        &self,
        progress_tx: Option<mpsc::Sender<InstallProgress>>,
    ) -> Result<String> {
        Doctor::install_ffmpeg_with_client(&self.http_client, progress_tx.as_ref()).await
    }

    pub fn can_smart_remux(
        source_codec: Option<&str>,
        format: OutputFormat,
        quality: AudioQuality,
        loudness: LoudnessProfile,
    ) -> bool {
        AudioPipeline::resolve_codec_strategy(
            source_codec,
            format,
            quality,
            loudness.requires_reencode(),
        ) == AudioCodec::Copy
    }

    pub fn http_client(&self) -> &reqwest::Client {
        &self.http_client
    }
}
