use audex_core::{
    validate_bitrate_kbps, validate_output_dir, validate_url, ConflictPolicy, LoudnessProfile,
};
use clap::{Parser, Subcommand, ValueEnum};
use std::path::PathBuf;

#[derive(Parser, Debug, Clone)]
#[command(
    name = "audex",
    version,
    about = "Herramienta de alto rendimiento para procesamiento, normalización acústica y conversión de audio",
    long_about = "Audex es un motor de terminal de alto rendimiento diseñado para el procesamiento acústico, normalización de sonoridad y transcodificación de audio desde fuentes multimedia públicas compatibles usando streaming en memoria y cero I/O temporal."
)]
pub struct Cli {
    #[command(subcommand)]
    pub command: Option<Commands>,

    #[arg(short, long, global = true, allow_hyphen_values = true, value_parser = validate_url)]
    pub url: Option<String>,

    #[arg(short, long, default_value = ".", global = true, value_parser = validate_output_dir)]
    pub output_dir: PathBuf,

    #[arg(short, long, value_enum, global = true)]
    pub format: Option<CliFormat>,

    #[arg(short, long, value_enum, global = true)]
    pub quality: Option<CliQuality>,

    #[arg(long, global = true, required_if_eq("quality", "bitrate"), value_parser = validate_bitrate_kbps)]
    pub bitrate: Option<u32>,

    #[arg(short = 'n', long, global = true)]
    pub normalize: bool,

    #[arg(long, value_enum, global = true)]
    pub loudness_profile: Option<CliLoudnessProfile>,

    #[arg(long, global = true, allow_hyphen_values = true)]
    pub target_lufs: Option<f32>,

    #[arg(long, global = true, conflicts_with_all = ["loudness_profile", "target_lufs"])]
    pub replay_gain: bool,

    #[arg(long, global = true)]
    pub analyze: bool,

    #[arg(long, global = true, value_name = "PATH")]
    pub cookies: Option<PathBuf>,

    #[arg(long, global = true, conflicts_with = "conflict")]
    pub overwrite: bool,

    #[arg(long, value_enum, global = true)]
    pub conflict: Option<CliConflictPolicy>,

    #[arg(long, global = true)]
    pub chapters: bool,

    #[arg(long, global = true)]
    pub name: Option<String>,

    #[arg(short, long, action = clap::ArgAction::Count, global = true, conflicts_with = "quiet")]
    pub verbose: u8,

    #[arg(long, global = true, conflicts_with = "json")]
    pub quiet: bool,

    #[arg(long, global = true, conflicts_with = "quiet")]
    pub json: bool,
}

#[derive(Subcommand, Debug, Clone)]
pub enum Commands {
    Convert {
        #[arg(allow_hyphen_values = true, value_parser = validate_url)]
        url: Option<String>,
    },
    Doctor {
        #[arg(long)]
        fix: bool,
    },
}

#[derive(ValueEnum, Clone, Copy, Debug, PartialEq, Eq)]
pub enum CliFormat {
    Opus,
    M4a,
    Mp3,
    Flac,
    Wav,
}

impl From<CliFormat> for audex_core::OutputFormat {
    fn from(f: CliFormat) -> Self {
        match f {
            CliFormat::Opus => audex_core::OutputFormat::Opus,
            CliFormat::M4a => audex_core::OutputFormat::M4a,
            CliFormat::Mp3 => audex_core::OutputFormat::Mp3,
            CliFormat::Flac => audex_core::OutputFormat::Flac,
            CliFormat::Wav => audex_core::OutputFormat::Wav,
        }
    }
}

#[derive(ValueEnum, Clone, Copy, Debug, PartialEq, Eq)]
pub enum CliQuality {
    Best,
    Lossless,
    Bitrate,
    Vbr0,
    Vbr2,
}

impl CliQuality {
    pub fn to_core_quality(self, custom_bitrate: Option<u32>) -> audex_core::AudioQuality {
        match self {
            Self::Best => audex_core::AudioQuality::BestQuality,
            Self::Lossless => audex_core::AudioQuality::Lossless,
            Self::Bitrate => audex_core::AudioQuality::Bitrate(custom_bitrate.unwrap_or(192)),
            Self::Vbr0 => audex_core::AudioQuality::Vbr(0),
            Self::Vbr2 => audex_core::AudioQuality::Vbr(2),
        }
    }
}

#[derive(ValueEnum, Clone, Copy, Debug, PartialEq, Eq)]
pub enum CliConflictPolicy {
    Rename,
    Overwrite,
    Skip,
}

impl From<CliConflictPolicy> for ConflictPolicy {
    fn from(p: CliConflictPolicy) -> Self {
        match p {
            CliConflictPolicy::Rename => ConflictPolicy::RenameAuto,
            CliConflictPolicy::Overwrite => ConflictPolicy::Overwrite,
            CliConflictPolicy::Skip => ConflictPolicy::Skip,
        }
    }
}

#[derive(ValueEnum, Clone, Copy, Debug, PartialEq, Eq)]
pub enum CliLoudnessProfile {
    Off,
    Streaming,
    Portable,
    Broadcast,
    Club,
    ReplayGain,
}

impl From<CliLoudnessProfile> for LoudnessProfile {
    fn from(p: CliLoudnessProfile) -> Self {
        match p {
            CliLoudnessProfile::Off => LoudnessProfile::Off,
            CliLoudnessProfile::Streaming => LoudnessProfile::Streaming,
            CliLoudnessProfile::Portable => LoudnessProfile::Portable,
            CliLoudnessProfile::Broadcast => LoudnessProfile::Broadcast,
            CliLoudnessProfile::Club => LoudnessProfile::Club,
            CliLoudnessProfile::ReplayGain => LoudnessProfile::ReplayGain,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sanitize() {
        let yt = validate_url(
            "https://www.youtube.com/watch?v=dQw4w9WgXcQ&list=PL12345&index=2&start_radio=1&si=tracking_id&t=42",
        )
        .unwrap();
        assert_eq!(yt, "https://www.youtube.com/watch?v=dQw4w9WgXcQ");

        let ytm = validate_url(
            "https://music.youtube.com/watch?v=dQw4w9WgXcQ&list=RDCLAK5uy&start_radio=1",
        )
        .unwrap();
        assert_eq!(ytm, "https://www.youtube.com/watch?v=dQw4w9WgXcQ");

        let short = validate_url("https://youtu.be/dQw4w9WgXcQ?si=abc123").unwrap();
        assert_eq!(short, "https://www.youtube.com/watch?v=dQw4w9WgXcQ");
    }
}
