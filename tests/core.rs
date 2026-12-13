use audex_core::*;
use std::error::Error;
use std::path::PathBuf;

mod errors {
    use super::*;

    #[test]
    fn display() {
        let err_missing = AudexError::MissingDependency("ffmpeg".into());
        assert_eq!(
            format!("{}", err_missing),
            "Dependencia externa requerida no encontrada: ffmpeg"
        );
        assert!(format!("{:?}", err_missing).contains("MissingDependency"));

        let io_raw = std::io::Error::new(std::io::ErrorKind::PermissionDenied, "acceso denegado");
        let err_exec = AudexError::ProcessExecution {
            command: "yt-dlp".into(),
            source: io_raw,
        };
        let display_exec = format!("{}", err_exec);
        assert!(display_exec.contains("yt-dlp"));
        assert!(display_exec.contains("acceso denegado"));

        let err_failed = AudexError::ProcessFailed {
            command: "ffmpeg".into(),
            exit_code: 1,
            stderr: "Error desconocido en codec libopus: invalid stream".into(),
        };
        let display_failed = format!("{}", err_failed);
        assert!(display_failed.contains("código de error 1"));
        assert!(display_failed.contains("Error desconocido en codec libopus"));

        let err_io: AudexError = std::io::Error::from(std::io::ErrorKind::NotFound).into();
        assert!(format!("{}", err_io).contains("Error de E/S"));

        let err_meta = AudexError::Metadata("Formato de audio corrupto".into());
        assert_eq!(
            format!("{}", err_meta),
            "Error al procesar metadatos con lofty: Formato de audio corrupto"
        );

        let err_url = AudexError::InvalidUrl("ftp://invalid".into());
        assert_eq!(
            format!("{}", err_url),
            "Formato de URL no soportado o inválido: ftp://invalid"
        );

        let err_stream = AudexError::NoCompatibleStream("https://youtube.com/abc".into());
        assert_eq!(
            format!("{}", err_stream),
            "Stream de audio no encontrado o incompatible para la URL: https://youtube.com/abc"
        );

        let err_abort = AudexError::Aborted;
        assert_eq!(
            format!("{}", err_abort),
            "Operación abortada por señal del usuario o del sistema"
        );

        let err_fnf = AudexError::FileNotFound(PathBuf::from("audio.mp3"));
        assert_eq!(
            format!("{}", err_fnf),
            "Archivo no encontrado en ruta: audio.mp3"
        );

        let err_config = AudexError::InvalidConfiguration("bitrate negativo".into());
        assert_eq!(
            format!("{}", err_config),
            "Error de configuración o parámetros: bitrate negativo"
        );
    }

    #[test]
    fn source() {
        let io_inner =
            std::io::Error::new(std::io::ErrorKind::ConnectionReset, "conexion reiniciada");
        let err_exec = AudexError::ProcessExecution {
            command: "yt-dlp".into(),
            source: io_inner,
        };
        assert!(err_exec.source().is_some());
        assert_eq!(
            err_exec.source().unwrap().to_string(),
            "conexion reiniciada"
        );

        let io_from: AudexError = std::io::Error::from(std::io::ErrorKind::BrokenPipe).into();
        assert!(io_from.source().is_some());

        let json_err = serde_json::from_str::<serde_json::Value>("{invalid}").unwrap_err();
        let err_deser: AudexError = json_err.into();
        assert!(err_deser.source().is_some());
    }
}

mod formats {
    use super::*;

    #[test]
    fn matrix() {
        let formats = [
            OutputFormat::Opus,
            OutputFormat::M4a,
            OutputFormat::Mp3,
            OutputFormat::Flac,
            OutputFormat::Wav,
        ];

        let codecs = [
            AudioCodec::Copy,
            AudioCodec::Opus,
            AudioCodec::Aac,
            AudioCodec::Mp3,
            AudioCodec::Flac,
            AudioCodec::Pcm,
        ];

        let qualities = [
            AudioQuality::BestQuality,
            AudioQuality::Lossless,
            AudioQuality::Bitrate(128),
            AudioQuality::Bitrate(320),
            AudioQuality::Vbr(0),
            AudioQuality::Vbr(5),
        ];

        for format in &formats {
            assert!(!format.extension().is_empty());
            let default_codec = format.default_codec();
            assert!(!default_codec.ffmpeg_codec_name().is_empty());

            for quality in &qualities {
                for codec in &codecs {
                    let args = quality.to_ffmpeg_args(*codec);
                    assert!(!args.is_empty());
                    assert!(args.contains(&"-c:a".to_string()));
                }
            }
        }
    }

    #[test]
    fn extensions() {
        assert_eq!(OutputFormat::Opus.extension(), "opus");
        assert_eq!(OutputFormat::Mp3.extension(), "mp3");
        assert_eq!(OutputFormat::M4a.extension(), "m4a");
        assert_eq!(OutputFormat::Flac.extension(), "flac");
        assert_eq!(OutputFormat::Wav.extension(), "wav");

        assert_eq!(OutputFormat::Opus.default_codec(), AudioCodec::Opus);
        assert_eq!(OutputFormat::Mp3.default_codec(), AudioCodec::Mp3);
        assert_eq!(OutputFormat::M4a.default_codec(), AudioCodec::Aac);
    }

    #[test]
    fn quality() {
        let args_copy = AudioQuality::BestQuality.to_ffmpeg_args(AudioCodec::Copy);
        assert_eq!(args_copy, vec!["-c:a", "copy"]);

        let args_mp3_vbr = AudioQuality::Vbr(0).to_ffmpeg_args(AudioCodec::Mp3);
        assert_eq!(args_mp3_vbr, vec!["-c:a", "libmp3lame", "-q:a", "0"]);

        let args_bitrate = AudioQuality::Bitrate(192).to_ffmpeg_args(AudioCodec::Opus);
        assert_eq!(args_bitrate, vec!["-c:a", "libopus", "-b:a", "192k"]);

        let args_lossless = AudioQuality::Lossless.to_ffmpeg_args(AudioCodec::Pcm);
        assert_eq!(args_lossless, vec!["-c:a", "pcm_s24le"]);

        let args_lossless_flac = AudioQuality::Lossless.to_ffmpeg_args(AudioCodec::Flac);
        assert_eq!(args_lossless_flac, vec!["-c:a", "flac"]);
    }
}

mod metadata {
    use super::*;

    #[test]
    fn deserialization() {
        let min_json = r#"{"id":"test1234","title":"Título Mínimo"}"#;
        let val: serde_json::Value = serde_json::from_str(min_json).unwrap();
        let meta = AudioPipeline::parse_ytdlp_json(&val);
        assert_eq!(meta.id, "test1234");
        assert_eq!(meta.title, "Título Mínimo");
        assert!(meta.artist.is_none());
        assert!(meta.cover_url.is_none());

        let chaotic_json = r#"{
            "id": 9999,
            "title": null,
            "artist": true,
            "duration": "120s",
            "chapters": [
                {"title": "Cap 1", "start_time": 100.0, "end_time": 50.0},
                {"title": "Cap 2", "start_time": 0.0, "end_time": 60.0}
            ]
        }"#;
        let val_chaotic: serde_json::Value = serde_json::from_str(chaotic_json).unwrap();
        let meta_chaotic = AudioPipeline::parse_ytdlp_json(&val_chaotic);
        assert_eq!(meta_chaotic.id, "");
        assert_eq!(meta_chaotic.title, "");
        assert!(meta_chaotic.artist.is_none());
        assert!(meta_chaotic.duration_seconds.is_none());
        assert_eq!(meta_chaotic.chapters.len(), 1);
        assert_eq!(meta_chaotic.chapters[0].title, "Cap 2");
    }

    #[test]
    fn serialization() {
        let meta = TrackMetadata {
            id: "abc123xyz".into(),
            title: "Test Track".into(),
            artist: Some("Test Artist".into()),
            album: Some("Test Album".into()),
            year: Some(2026),
            track_number: Some(1),
            duration_seconds: Some(180.5),
            source_codec: Some("opus".into()),
            source_ext: Some("webm".into()),
            thumbnail_url: None,
            cover_url: Some("https://example.com/cover.jpg".into()),
            ..Default::default()
        };

        let json = serde_json::to_string(&meta).expect("serializacion fallida");
        let deserialized: TrackMetadata =
            serde_json::from_str(&json).expect("deserializacion fallida");
        assert_eq!(meta, deserialized);
    }

    #[test]
    fn cover() {
        let json_str = r#"{
            "id": "cover_test",
            "title": "Cancion con caratula",
            "uploader": "Canal Oficial",
            "thumbnails": [
                {"url": "https://i.ytimg.com/vi/abc/default.webp", "width": 120},
                {"url": "https://i.ytimg.com/vi/abc/hqdefault.jpg?sqp=-oaymw", "width": 480},
                {"url": "https://i.ytimg.com/vi/abc/maxresdefault.webp", "width": 1280}
            ],
            "thumbnail": "https://i.ytimg.com/vi/abc/fallback.png"
        }"#;

        let val: serde_json::Value = serde_json::from_str(json_str).unwrap();
        let meta = AudioPipeline::parse_ytdlp_json(&val);

        assert_eq!(
            meta.cover_url.as_deref(),
            Some("https://i.ytimg.com/vi/abc/hqdefault.jpg?sqp=-oaymw")
        );
    }

    #[test]
    fn source_transparency() {
        let json_lossy = r#"{
            "id": "lossy1",
            "title": "Track",
            "acodec": "opus",
            "abr": 128.4,
            "asr": 48000
        }"#;
        let val: serde_json::Value = serde_json::from_str(json_lossy).unwrap();
        let meta = AudioPipeline::parse_ytdlp_json(&val);
        assert_eq!(meta.source_codec.as_deref(), Some("opus"));
        assert_eq!(meta.source_bitrate_kbps, Some(128));
        assert_eq!(meta.source_sample_rate, Some(48000));
        assert!(meta.is_lossy_source);

        let json_lossless = r#"{
            "id": "lossless1",
            "title": "FLAC Track",
            "acodec": "flac",
            "asr": 96000
        }"#;
        let val2: serde_json::Value = serde_json::from_str(json_lossless).unwrap();
        let meta2 = AudioPipeline::parse_ytdlp_json(&val2);
        assert!(!meta2.is_lossy_source);
    }
}

mod process {
    use super::*;

    #[test]
    fn isolation() {
        let cmd = ProcessCommand::new("yt-dlp")
            .arg("--title")
            .arg("Cancion ' && rm -rf / ; echo \"hacked\"")
            .arg("https://example.com/watch?v=safe&list=123");

        let args = cmd.get_args();
        assert_eq!(args.len(), 3);
        assert_eq!(args[0], "--title");
        assert_eq!(args[1], "Cancion ' && rm -rf / ; echo \"hacked\"");
        assert_eq!(args[2], "https://example.com/watch?v=safe&list=123");

        let tokio_cmd = cmd.to_tokio_command();
        assert!(!format!("{:?}", tokio_cmd).is_empty());
    }

    #[test]
    fn resolution() {
        let local_dir = ProcessCommand::local_bin_dir();
        assert!(local_dir.is_some());
        let path = local_dir.unwrap();
        assert!(path.ends_with("audex/bin") || path.ends_with(r"audex\bin"));

        let non_existent = ProcessCommand::find_executable("non_existent_binary_xyz123");
        assert_eq!(
            non_existent,
            std::path::PathBuf::from("non_existent_binary_xyz123")
        );
    }
}

mod filename {
    use super::*;

    #[test]
    fn sanitize() {
        let meta = TrackMetadata {
            id: "123".into(),
            title: "Canción: Especial / Edición *Pro*?".into(),
            artist: Some("Artista <Test> | Rock".into()),
            ..Default::default()
        };

        let filename = AudioPipeline::generate_dynamic_filename(&meta, "mp3");
        assert_eq!(
            filename,
            "Artista _Test_ _ Rock - Canción_ Especial _ Edición _Pro__.mp3"
        );

        let meta_no_artist = TrackMetadata {
            id: "abc".into(),
            title: "Solo Título".into(),
            ..Default::default()
        };
        let filename_no_artist = AudioPipeline::generate_dynamic_filename(&meta_no_artist, "opus");
        assert_eq!(filename_no_artist, "Solo Título.opus");
    }

    #[test]
    fn windows_reserved_and_truncation() {
        assert_eq!(AudioPipeline::sanitize_filename("CON"), "_CON");
        assert_eq!(AudioPipeline::sanitize_filename("nul.txt"), "_nul.txt");
        assert_eq!(AudioPipeline::sanitize_filename("COM1"), "_COM1");
        assert_eq!(AudioPipeline::sanitize_filename("LPT9"), "_LPT9");
        assert_eq!(AudioPipeline::sanitize_filename("titulo...  "), "titulo");

        let long_utf8 = "á".repeat(200);
        let truncated = AudioPipeline::sanitize_filename(&long_utf8);
        assert_eq!(truncated.chars().count(), 180);

        let hostile_emoji = "🎵🔥áéíóú".repeat(50);
        let truncated_emoji = AudioPipeline::sanitize_filename(&hostile_emoji);
        assert_eq!(truncated_emoji.chars().count(), 180);

        assert_eq!(AudioPipeline::sanitize_filename("com1.mp3"), "_com1.mp3");
        assert_eq!(AudioPipeline::sanitize_filename("NUL.opus"), "_NUL.opus");
        assert_eq!(AudioPipeline::sanitize_filename("track. . "), "track");
        assert_eq!(AudioPipeline::sanitize_filename("a\\b/c\0d"), "a_b_c_d");
    }

    #[test]
    fn deduplicate_artist_prefix() {
        let m1 = TrackMetadata {
            title: "Justice - Neverender".into(),
            artist: Some("Justice".into()),
            ..Default::default()
        };
        assert_eq!(
            AudioPipeline::generate_dynamic_filename(&m1, "mp3"),
            "Justice - Neverender.mp3"
        );

        let m2 = TrackMetadata {
            title: "JUSTICE — Genesis".into(),
            artist: Some("justice".into()),
            ..Default::default()
        };
        assert_eq!(
            AudioPipeline::generate_dynamic_filename(&m2, "opus"),
            "JUSTICE — Genesis.opus"
        );

        let m3 = TrackMetadata {
            title: "Daft Punk: Aerodynamic".into(),
            artist: Some("Daft Punk".into()),
            ..Default::default()
        };
        assert_eq!(
            AudioPipeline::generate_dynamic_filename(&m3, "flac"),
            "Daft Punk_ Aerodynamic.flac"
        );

        let m4 = TrackMetadata {
            title: "Justice  -  D.A.N.C.E.".into(),
            artist: Some("Justice".into()),
            ..Default::default()
        };
        assert_eq!(
            AudioPipeline::generate_dynamic_filename(&m4, "mp3"),
            "Justice  -  D.A.N.C.E.mp3"
        );

        let m5 = TrackMetadata {
            title: "Artificial - Song".into(),
            artist: Some("Art".into()),
            ..Default::default()
        };
        assert_eq!(
            AudioPipeline::generate_dynamic_filename(&m5, "mp3"),
            "Art - Artificial - Song.mp3"
        );
    }
}

mod validation {
    use super::*;

    #[test]
    fn url_dash_injection() {
        let res = validate_url("-f bestaudio https://example.com");
        assert!(res.is_err());
        assert!(res.unwrap_err().contains("'-'"));

        assert!(validate_url("--exec=calc").is_err());
        assert!(validate_url(" -https://example.com").is_err());
        assert!(validate_url("javascript:alert(1)").is_err());
        assert!(validate_url("file:///etc/passwd").is_err());
        assert!(validate_url("ftp://example.com/a.mp3").is_err());
        assert!(validate_url("https://user:pass@example.com/a.mp3").is_ok());
        assert!(validate_url("https://xn--bcher-kva.example/a.mp3").is_ok());
    }

    #[test]
    fn strict_server_ssrf() {
        assert!(validate_url_with_mode("http://127.0.0.1:8080/a.mp3", true).is_err());
        assert!(validate_url_with_mode("http://localhost/a.mp3", true).is_err());
        assert!(validate_url_with_mode("http://169.254.169.254/latest", true).is_err());
        assert!(validate_url_with_mode("http://192.168.1.10/audio", true).is_err());
        assert!(validate_url_with_mode("http://[::1]/audio", true).is_err());
        assert!(validate_url_with_mode("https://example.com/audio.mp3", true).is_ok());
    }

    #[test]
    fn cookies() {
        let missing = PathBuf::from("non_existent_cookies_xyz.txt");
        assert!(validate_cookies_path(&missing).is_err());

        let temp = tempfile::NamedTempFile::new().expect("tempfile");
        assert!(validate_cookies_path(temp.path()).is_ok());
    }
}

mod ytdlp {
    use super::*;

    #[test]
    fn stream_args() {
        let cmd = AudioPipeline::build_ytdlp_stream_cmd("https://example.com/watch?v=123");
        let args = cmd.get_args();
        assert!(args.contains(&"--no-config".to_string()));
        assert!(!args.contains(&"--proto".to_string()));
        assert!(args.contains(&"-f".to_string()));
        assert!(
            args.contains(&"ba[protocol^=http][ext=webm]/251/ba[protocol^=http]/ba".to_string())
        );
        assert!(args.contains(&"--no-playlist".to_string()));
        assert!(args.contains(&"-o".to_string()));
        assert!(args.contains(&"-".to_string()));
        let len = args.len();
        assert_eq!(args[len - 2], "--");
        assert_eq!(args[len - 1], "https://example.com/watch?v=123");
    }

    #[test]
    fn metadata_args() {
        let cmd =
            AudioPipeline::build_ytdlp_metadata_cmd("https://example.com/watch?v=123&list=RD123");
        let args = cmd.get_args();
        assert!(args.contains(&"--no-config".to_string()));
        assert!(!args.contains(&"--proto".to_string()));
        assert!(args.contains(&"--no-playlist".to_string()));
        assert!(args.contains(&"--flat-playlist".to_string()));
        assert!(args.contains(&"-J".to_string()));
        let len = args.len();
        assert_eq!(args[len - 2], "--");
        assert_eq!(args[len - 1], "https://example.com/watch?v=123&list=RD123");
    }
}

mod doctor {
    use super::*;

    #[test]
    fn ytdlp_version_age() {
        let old = Doctor::ytdlp_age_days("2020.01.01").expect("valid date");
        assert!(old > 45);
        assert!(Doctor::ytdlp_age_days("invalid").is_none());
        assert!(Doctor::ytdlp_age_days("2025.99.01").is_none());
        assert!(Doctor::ytdlp_age_days("2025.02.29").is_none());
        assert!(Doctor::ytdlp_age_days("2025.02.31").is_none());
        assert!(Doctor::ytdlp_age_days("2025.04.31").is_none());
        assert!(Doctor::ytdlp_age_days("1960.01.01").is_none());
        assert!(Doctor::ytdlp_age_days("2024.02.29").is_some());
    }

    #[test]
    fn ffmpeg_version_parsing() {
        let sample = "ffmpeg version 2026-09-07-git-ecc7eb519e-essentials_build-www.gyan.dev Copyright (c) 2000-2026 the FFmpeg developers";
        assert_eq!(
            Doctor::parse_ffmpeg_version(sample),
            "2026-09-07-git-ecc7eb519e (essentials_build)"
        );

        let full = "ffmpeg version 7.1-full_build-www.gyan.dev Copyright (c) 2000-2024 the FFmpeg developers";
        assert_eq!(Doctor::parse_ffmpeg_version(full), "7.1 (full_build)");

        let linux = "ffmpeg version 6.1.1-3ubuntu5 Copyright (c) 2000-2023 the FFmpeg developers";
        assert_eq!(Doctor::parse_ffmpeg_version(linux), "6.1.1-3ubuntu5");
    }

    #[test]
    fn ffmpeg_filters_detection() {
        let ok_out = " T.C loudnorm A->A Normalize loudness\n ... alimiter A->A Limiter\n ... astats A->A Stats\n ... aresample A->A Resample\n";
        assert!(Doctor::missing_ffmpeg_filters(ok_out).is_empty());

        let missing_out = " T.C loudnorm A->A Normalize loudness\n ... aresample A->A Resample\n";
        assert_eq!(
            Doctor::missing_ffmpeg_filters(missing_out),
            vec!["alimiter", "astats"]
        );

        let enc_out = " A....D libopus Opus\n A....D aac AAC\n";
        assert_eq!(
            Doctor::missing_ffmpeg_encoders(enc_out),
            vec!["libmp3lame", "flac"]
        );
    }

    #[test]
    fn ytdlp_release_asset_mapping() {
        assert_eq!(Doctor::ytdlp_release_asset("windows"), "yt-dlp.exe");
        assert_eq!(Doctor::ytdlp_release_asset("macos"), "yt-dlp_macos");
        assert_eq!(Doctor::ytdlp_release_asset("linux"), "yt-dlp_linux");
        assert!(Doctor::ytdlp_download_url("windows").ends_with("/yt-dlp.exe"));
    }

    #[test]
    fn doctor_verdict_levels() {
        let ok_sec = SectionReport {
            title: "Test".into(),
            key: "test".into(),
            location: None,
            source: "system".into(),
            version: None,
            checks: vec![CheckEntry {
                label: "A".into(),
                state: CheckState::Ok,
                detail: "ok".into(),
            }],
            hints: vec![],
        };
        assert_eq!(
            DoctorVerdict::evaluate(std::slice::from_ref(&ok_sec)),
            DoctorVerdict::Ready
        );

        let warn_sec = SectionReport {
            checks: vec![CheckEntry {
                label: "B".into(),
                state: CheckState::Warn,
                detail: "warn".into(),
            }],
            ..ok_sec.clone()
        };
        assert_eq!(
            DoctorVerdict::evaluate(&[ok_sec.clone(), warn_sec.clone()]),
            DoctorVerdict::ReadyWithWarnings(1)
        );

        let fail_sec = SectionReport {
            checks: vec![CheckEntry {
                label: "C".into(),
                state: CheckState::Fail,
                detail: "fail".into(),
            }],
            ..ok_sec
        };
        assert_eq!(
            DoctorVerdict::evaluate(&[warn_sec, fail_sec]),
            DoctorVerdict::MissingDependencies(1)
        );
    }

    #[test]
    fn environment_check_uses_explicit_writable_output_dir() {
        let writable = tempfile::tempdir().expect("tempdir");
        let report_ok = Doctor::check_environment_for_dir(Some(writable.path()));
        assert_eq!(report_ok.key, "environment");
        let write_entry = report_ok
            .checks
            .iter()
            .find(|c| c.label == "Escritura")
            .expect("entry escritura");
        assert_eq!(write_entry.state, CheckState::Ok);
        assert!(write_entry.detail.contains("Carpeta de salida"));
        assert!(report_ok.hints.is_empty());

        let file_as_dir = writable.path().join("not_a_directory.txt");
        std::fs::write(&file_as_dir, b"locked").expect("write file");
        let report_warn = Doctor::check_environment_for_dir(Some(&file_as_dir));
        let warn_entry = report_warn
            .checks
            .iter()
            .find(|c| c.label == "Escritura")
            .expect("entry escritura");
        assert_eq!(warn_entry.state, CheckState::Warn);
        assert!(warn_entry.detail.contains("Carpeta de salida sin permisos"));
        assert!(!report_warn.hints.is_empty());
    }
}

mod contracts {
    use super::*;

    #[test]
    fn progress_tagged() {
        let evt = PipelineProgress::StreamingBytes(1024);
        let v = serde_json::to_value(&evt).expect("serialize progress");
        assert_eq!(v["event"], "streaming_bytes");
        assert_eq!(v["data"], 1024);

        let fin = PipelineProgress::Finished {
            output_path: PathBuf::from("salida.opus"),
        };
        let fv = serde_json::to_value(&fin).expect("serialize finished");
        assert_eq!(fv["event"], "finished");
        assert_eq!(fv["data"]["output_path"], "salida.opus");

        let inst = InstallProgress::Extracting {
            tool: "ffmpeg".into(),
        };
        let iv = serde_json::to_value(&inst).expect("serialize install progress");
        assert_eq!(iv["event"], "extracting");
        assert_eq!(iv["data"]["tool"], "ffmpeg");
    }

    #[test]
    fn error_dto() {
        let err = AudexError::ProcessFailed {
            command: "yt-dlp".into(),
            exit_code: 1,
            stderr: "ERROR: unable to download video data: HTTP Error 403: Forbidden".into(),
        };
        let dto = AudexErrorDto::from(&err);
        assert_eq!(dto.kind, ProcessFailureKind::HttpForbidden403);
        assert!(!dto.retryable);
        assert!(dto.remediation.is_some());

        let err_429 = AudexError::ProcessFailed {
            command: "yt-dlp".into(),
            exit_code: 1,
            stderr: "ERROR: HTTP Error 429: Too Many Requests".into(),
        };
        let dto_429 = AudexErrorDto::from(&err_429);
        assert_eq!(dto_429.kind, ProcessFailureKind::RateLimited429);
        assert!(dto_429.retryable);

        let url_err = AudexError::InvalidUrl("ftp://invalid".into());
        let url_dto = AudexErrorDto::from(&url_err);
        assert_eq!(url_dto.kind, ProcessFailureKind::Unknown);
        assert!(!url_dto.retryable);
    }

    #[tokio::test]
    async fn engine_probe_local() {
        let temp_dir = tempfile::tempdir().expect("tempdir");
        let wav_path = temp_dir.path().join("Mi Pista Local.wav");

        let pcm = vec![0u8; 64];
        let data_len = pcm.len() as u32;
        let riff_size = 36u32 + data_len;
        let mut wav = Vec::new();
        wav.extend_from_slice(b"RIFF");
        wav.extend_from_slice(&riff_size.to_le_bytes());
        wav.extend_from_slice(b"WAVEfmt ");
        wav.extend_from_slice(&16u32.to_le_bytes());
        wav.extend_from_slice(&1u16.to_le_bytes());
        wav.extend_from_slice(&1u16.to_le_bytes());
        wav.extend_from_slice(&44100u32.to_le_bytes());
        wav.extend_from_slice(&88200u32.to_le_bytes());
        wav.extend_from_slice(&2u16.to_le_bytes());
        wav.extend_from_slice(&16u16.to_le_bytes());
        wav.extend_from_slice(b"data");
        wav.extend_from_slice(&data_len.to_le_bytes());
        wav.extend_from_slice(&pcm);
        std::fs::write(&wav_path, wav).expect("write wav");

        let engine = AudexEngine::new();
        let meta = engine
            .probe(
                &InputSource::LocalFile(wav_path),
                None,
                CancellationToken::new(),
            )
            .await
            .expect("probe local wav");
        assert_eq!(meta.title, "Mi Pista Local");
        assert_eq!(meta.source_ext.as_deref(), Some("wav"));
        assert!(!meta.is_lossy_source);
    }

    #[test]
    fn roundtrip_all_public_dtos() {
        let input_url = InputSource::Url("https://example.com/audio.opus".into());
        let input_file = InputSource::LocalFile(PathBuf::from("C:/Music/track.flac"));
        for src in [&input_url, &input_file] {
            let json = serde_json::to_string(src).expect("serialize input");
            let back: InputSource = serde_json::from_str(&json).expect("deserialize input");
            assert_eq!(src, &back);
        }

        let meta = TrackMetadata {
            id: "vid1".into(),
            title: "Canción".into(),
            artist: Some("Artista".into()),
            cover_candidates: vec!["https://example.com/a.jpg".into()],
            ..Default::default()
        };
        let events = vec![
            PipelineProgress::Starting {
                url: "https://example.com".into(),
            },
            PipelineProgress::MetadataExtracted(Box::new(meta.clone())),
            PipelineProgress::StreamingBytes(4096),
            PipelineProgress::NormalizingLoudness { pass: 1 },
            PipelineProgress::InjectingMetadata,
            PipelineProgress::QualityAnalyzed(AudioQualityReport {
                peak_level_db: Some(-1.0),
                rms_level_db: Some(-14.0),
                crest_factor_db: Some(13.0),
                clipping_samples: 0,
                has_clipping: false,
                low_dynamic_range: false,
            }),
            PipelineProgress::TranscodingChapter {
                current: 1,
                total: 3,
                title: "Intro".into(),
            },
            PipelineProgress::Finished {
                output_path: PathBuf::from("salida.opus"),
            },
        ];
        for evt in events {
            let json = serde_json::to_string(&evt).expect("serialize PipelineProgress");
            let back: PipelineProgress =
                serde_json::from_str(&json).expect("deserialize PipelineProgress");
            let v1 = serde_json::to_value(&evt).expect("v1");
            let v2 = serde_json::to_value(&back).expect("v2");
            assert_eq!(v1, v2);
        }

        let output = PipelineOutput {
            output_path: PathBuf::from("salida.opus"),
            chapter_paths: vec![PathBuf::from("01.opus")],
            file_size_bytes: 123_456,
            elapsed_ms: 850,
            metadata: meta,
            quality_report: None,
            applied_codec: AudioCodec::Copy,
            was_smart_remux: true,
        };
        let out_json = serde_json::to_string(&output).expect("serialize PipelineOutput");
        let out_back: PipelineOutput =
            serde_json::from_str(&out_json).expect("deserialize PipelineOutput");
        assert_eq!(output, out_back);

        let report = DoctorReport {
            ready: false,
            status: "missing_dependencies".into(),
            warnings: 1,
            failures: 1,
            summary: "Faltan dependencias".into(),
            sections: vec![SectionReport {
                title: "FFmpeg".into(),
                key: "ffmpeg".into(),
                location: None,
                source: "none".into(),
                version: None,
                checks: vec![CheckEntry {
                    label: "Origen".into(),
                    state: CheckState::Fail,
                    detail: "No encontrado".into(),
                }],
                hints: vec![],
            }],
            ytdlp_action: Some(YtdlpFixAction::Install),
            verdict: DoctorVerdict::MissingDependencies(1),
            ffmpeg_missing: true,
            can_auto_repair: true,
        };
        let rep_json = serde_json::to_string(&report).expect("serialize DoctorReport");
        let rep_back: DoctorReport =
            serde_json::from_str(&rep_json).expect("deserialize DoctorReport");
        assert_eq!(report, rep_back);
        assert!(rep_back.can_auto_repair);
        assert!(rep_back.ffmpeg_missing);

        let install_events = vec![
            InstallProgress::Downloading {
                tool: "ffmpeg".into(),
                downloaded_bytes: 512,
                total_bytes: Some(1024),
            },
            InstallProgress::Extracting {
                tool: "ffmpeg".into(),
            },
            InstallProgress::Updating {
                tool: "yt-dlp".into(),
            },
            InstallProgress::Completed {
                tool: "yt-dlp".into(),
                path: PathBuf::from("yt-dlp.exe"),
                message: "OK".into(),
            },
            InstallProgress::Skipped {
                tool: "ffmpeg".into(),
                reason: "Linux".into(),
            },
        ];
        for evt in install_events {
            let json = serde_json::to_string(&evt).expect("serialize InstallProgress");
            let back: InstallProgress =
                serde_json::from_str(&json).expect("deserialize InstallProgress");
            assert_eq!(evt, back);
        }

        let kind_pairs = [
            (ProcessFailureKind::HttpForbidden403, "http_forbidden403"),
            (ProcessFailureKind::RateLimited429, "rate_limited429"),
            (ProcessFailureKind::JsRuntimeMissing, "js_runtime_missing"),
            (ProcessFailureKind::AgeRestricted, "age_restricted"),
            (ProcessFailureKind::GeoBlocked, "geo_blocked"),
            (
                ProcessFailureKind::PrivateOrUnavailable,
                "private_or_unavailable",
            ),
            (
                ProcessFailureKind::NetworkUnreachable,
                "network_unreachable",
            ),
            (ProcessFailureKind::InvalidStream, "invalid_stream"),
            (ProcessFailureKind::Unknown, "unknown"),
        ];
        for (kind, expected) in kind_pairs {
            let serialized = serde_json::to_value(kind).expect("serialize ProcessFailureKind");
            assert_eq!(serialized, serde_json::Value::String(expected.into()));
            let back: ProcessFailureKind =
                serde_json::from_value(serialized).expect("deserialize ProcessFailureKind");
            assert_eq!(back, kind);
        }

        let injecting_json =
            serde_json::to_value(PipelineProgress::InjectingMetadata).expect("injecting");
        assert_eq!(
            injecting_json,
            serde_json::json!({"event": "injecting_metadata"})
        );

        let engine = AudexEngine::new();
        let client_ptr: *const _ = engine.http_client();
        assert!(!client_ptr.is_null());

        let all_errors = [
            AudexError::MissingDependency("ffmpeg".into()),
            AudexError::ProcessExecution {
                command: "yt-dlp".into(),
                source: std::io::Error::new(std::io::ErrorKind::NotFound, "missing"),
            },
            AudexError::ProcessFailed {
                command: "yt-dlp".into(),
                exit_code: 1,
                stderr: "HTTP Error 429: Too Many Requests".into(),
            },
            AudexError::NoCompatibleStream("https://example.com".into()),
            AudexError::InvalidUrl("ftp://bad".into()),
            AudexError::Aborted,
            AudexError::FileNotFound(PathBuf::from("nope.wav")),
            AudexError::InvalidConfiguration("bad config".into()),
            AudexError::Io(std::io::Error::other("io err")),
            AudexError::Metadata("bad tag".into()),
        ];
        for err in &all_errors {
            let dto = AudexErrorDto::from(err);
            let json = serde_json::to_string(&dto).expect("serialize AudexErrorDto");
            let back: AudexErrorDto =
                serde_json::from_str(&json).expect("deserialize AudexErrorDto");
            assert_eq!(dto, back);
            assert!(!dto.summary.is_empty());
        }
    }

    #[test]
    fn exact_json_schema_match_with_desktop_ui() {
        let src_url = serde_json::to_value(InputSource::Url("https://example.com".into()))
            .expect("InputSource::Url");
        assert_eq!(src_url["kind"], "url");
        assert_eq!(src_url["value"], "https://example.com");

        let src_file = serde_json::to_value(InputSource::LocalFile(PathBuf::from("track.wav")))
            .expect("InputSource::LocalFile");
        assert_eq!(src_file["kind"], "local_file");
        assert_eq!(src_file["value"], "track.wav");

        let q_variants = [
            (AudioQuality::BestQuality, serde_json::json!("BestQuality")),
            (AudioQuality::Lossless, serde_json::json!("Lossless")),
            (
                AudioQuality::Bitrate(320),
                serde_json::json!({ "Bitrate": 320 }),
            ),
            (AudioQuality::Vbr(0), serde_json::json!({ "Vbr": 0 })),
        ];
        for (q, expected) in q_variants {
            let v = serde_json::to_value(q).expect("AudioQuality");
            assert_eq!(v, expected);
            let back: AudioQuality = serde_json::from_value(v).expect("AudioQuality back");
            assert_eq!(back, q);
        }

        let lp_variants = [
            (LoudnessProfile::Off, serde_json::json!("Off")),
            (LoudnessProfile::Streaming, serde_json::json!("Streaming")),
            (LoudnessProfile::Portable, serde_json::json!("Portable")),
            (LoudnessProfile::Broadcast, serde_json::json!("Broadcast")),
            (LoudnessProfile::Club, serde_json::json!("Club")),
            (LoudnessProfile::ReplayGain, serde_json::json!("ReplayGain")),
            (
                LoudnessProfile::Custom {
                    target_lufs: -15.0,
                    true_peak: -1.5,
                },
                serde_json::json!({ "Custom": { "target_lufs": -15.0, "true_peak": -1.5 } }),
            ),
        ];
        for (lp, expected) in lp_variants {
            let v = serde_json::to_value(lp).expect("LoudnessProfile");
            assert_eq!(v, expected);
            let back: LoudnessProfile = serde_json::from_value(v).expect("LoudnessProfile back");
            assert_eq!(back, lp);
        }

        let verdicts = [
            (DoctorVerdict::Ready, serde_json::json!({ "kind": "ready" })),
            (
                DoctorVerdict::ReadyWithWarnings(2),
                serde_json::json!({ "kind": "ready_with_warnings", "count": 2 }),
            ),
            (
                DoctorVerdict::MissingDependencies(1),
                serde_json::json!({ "kind": "missing_dependencies", "count": 1 }),
            ),
        ];
        for (vd, expected) in verdicts {
            let v = serde_json::to_value(vd).expect("DoctorVerdict");
            assert_eq!(v, expected);
        }

        let fix_install =
            serde_json::to_value(YtdlpFixAction::Install).expect("YtdlpFixAction::Install");
        assert_eq!(fix_install, serde_json::json!({ "action": "install" }));

        let fix_update = serde_json::to_value(YtdlpFixAction::UpdateLocal(PathBuf::from("yt.exe")))
            .expect("YtdlpFixAction::UpdateLocal");
        assert_eq!(
            fix_update,
            serde_json::json!({ "action": "update_local", "path": "yt.exe" })
        );

        let err_dto = AudexErrorDto::from(AudexError::ProcessFailed {
            command: "yt-dlp".into(),
            exit_code: 1,
            stderr: "ERROR: HTTP Error 403: Forbidden".into(),
        });
        let err_json = serde_json::to_value(&err_dto).expect("AudexErrorDto");
        assert_eq!(err_json["kind"], "http_forbidden403");
        assert!(err_json.get("summary").is_some());
        assert!(err_json.get("remediation").is_some());
        assert_eq!(err_json["retryable"], false);
        assert!(err_json.get("detail").is_some());
    }
}

mod hostile_inputs {
    use super::*;

    #[test]
    fn hostile_urls_and_output_dirs() {
        assert!(validate_url("--exec=sh").is_err());
        assert!(validate_url("file:///etc/passwd").is_err());
        assert!(validate_url("https://example.com/a\r\nHeader: x").is_err());
        assert!(validate_url("https://example.com/a\0b").is_err());
        assert!(validate_url_with_mode("http://169.254.169.254/latest/meta-data/", true).is_err());
        assert!(validate_url_with_mode("http://100.64.0.1/internal", true).is_err());
        assert!(validate_url_with_mode("http://[::ffff:127.0.0.1]/a", true).is_err());
        assert!(validate_url_with_mode("http://localhost./a", true).is_err());
        assert!(validate_url_with_mode("http://0.0.0.0/a", true).is_err());
        assert!(validate_url_with_mode("http://0.1.2.3/a", true).is_err());
        assert!(validate_url_with_mode("http://[::127.0.0.1]/a", true).is_err());
        assert!(validate_url_with_mode("http://[ff02::1]/a", true).is_err());
        assert!(validate_url_with_mode("http://198.18.0.1/a", true).is_err());
        assert!(validate_url_with_mode("http://metadata.google.internal./", true).is_err());

        assert!(validate_output_dir("CON").is_err());
        assert!(validate_output_dir("CON ").is_err());
        assert!(validate_output_dir("NUL  .txt").is_err());
        assert!(validate_output_dir("COM1").is_err());
        assert!(validate_output_dir("LPT9").is_err());
        assert!(validate_output_dir("dir:stream").is_err());
        assert!(validate_output_dir("bad\0dir").is_err());
        assert!(validate_output_dir("bad\ndir").is_err());
        assert!(validate_output_dir(&"a".repeat(265)).is_err());
        assert!(validate_output_dir(&"a".repeat(245)).is_err());

        assert!(validate_bitrate_kbps("0").is_err());
        assert!(validate_bitrate_kbps("31").is_err());
        assert!(validate_bitrate_kbps("1412").is_err());
        assert!(validate_bitrate_kbps("abc").is_err());
        assert_eq!(validate_bitrate_kbps("32").unwrap(), 32);
        assert_eq!(validate_bitrate_kbps("320").unwrap(), 320);
        assert_eq!(validate_bitrate_kbps("1411").unwrap(), 1411);
    }

    #[test]
    fn path_limit_and_duplicate_artists() {
        let dir = PathBuf::from("C:/Users/AudexStudio/Downloads/").join("sub_".repeat(45));
        let long_title = "Canción_ñandú_áéíóú_".repeat(12);
        let fitted =
            AudioPipeline::fit_path_within_limit(&dir, &format!("{}.opus", long_title), 240);
        assert!(fitted.to_string_lossy().chars().count() <= 240);
        assert_eq!(fitted.extension().and_then(|e| e.to_str()), Some("opus"));

        let reserved_dir = PathBuf::from("C:/Users/AudexStudio/Downloads/").join("a".repeat(202));
        let fitted_reserved =
            AudioPipeline::fit_path_within_limit(&reserved_dir, "CON.extra.opus", 240);
        assert!(fitted_reserved.to_string_lossy().chars().count() <= 240);
        assert_ne!(
            fitted_reserved
                .file_stem()
                .and_then(|s| s.to_str())
                .unwrap_or("")
                .to_ascii_uppercase(),
            "CON"
        );

        assert_eq!(AudioPipeline::sanitize_filename("CON "), "_CON");
        assert_eq!(AudioPipeline::sanitize_filename("NUL .opus"), "_NUL .opus");
        assert_eq!(
            AudioPipeline::sanitize_filename("COM1.extra.mp3"),
            "_COM1.extra.mp3"
        );
        let cjk_emoji = "日本語🎵é".repeat(70);
        let san_cjk = AudioPipeline::sanitize_filename(&cjk_emoji);
        assert_eq!(san_cjk.chars().count(), 180);

        let custom_nan = LoudnessProfile::Custom {
            target_lufs: f32::NAN,
            true_peak: f32::INFINITY,
        };
        assert_eq!(custom_nan.target_lufs(), -16.0);
        assert_eq!(custom_nan.true_peak(), -1.5);
        let custom_extreme = LoudnessProfile::Custom {
            target_lufs: -999.0,
            true_peak: 50.0,
        };
        assert_eq!(custom_extreme.target_lufs(), -70.0);
        assert_eq!(custom_extreme.true_peak(), 0.0);

        assert_eq!(
            AudioPipeline::format_track_label(Some("Artist"), "Artist - Artist - Song"),
            "Artist - Song"
        );
        assert_eq!(
            AudioPipeline::format_track_label(Some("Artist"), "Artist - Artist - Artist - Song"),
            "Artist - Song"
        );
        assert_eq!(
            AudioPipeline::format_track_label(Some("İstanbul"), "İstanbul - İstanbul - Track"),
            "İstanbul - Track"
        );
    }

    #[test]
    fn hostile_upload_date_utf8_no_panic() {
        let json = r#"{
            "id": "utf8date",
            "title": "Pista",
            "upload_date": "año2024"
        }"#;
        let val: serde_json::Value = serde_json::from_str(json).expect("json");
        let meta = AudioPipeline::parse_ytdlp_json(&val);
        assert!(meta.year.is_none());

        let emoji_json = r#"{
            "id": "utf8date2",
            "title": "Pista",
            "upload_date": "🎵2026"
        }"#;
        let val2: serde_json::Value = serde_json::from_str(emoji_json).expect("json");
        let meta2 = AudioPipeline::parse_ytdlp_json(&val2);
        assert!(meta2.year.is_none());
    }

    #[test]
    fn lossless_and_copy_codec_matrix() {
        let codecs = [
            AudioCodec::Copy,
            AudioCodec::Opus,
            AudioCodec::Aac,
            AudioCodec::Mp3,
            AudioCodec::Flac,
            AudioCodec::Pcm,
        ];
        let qualities = [
            AudioQuality::BestQuality,
            AudioQuality::Lossless,
            AudioQuality::Bitrate(256),
            AudioQuality::Vbr(2),
        ];

        for q in qualities {
            let copy_args = q.to_ffmpeg_args(AudioCodec::Copy);
            assert_eq!(copy_args, vec!["-c:a", "copy"]);
        }

        assert_eq!(
            AudioQuality::Lossless.to_ffmpeg_args(AudioCodec::Pcm),
            vec!["-c:a", "pcm_s24le"]
        );
        assert_eq!(
            AudioQuality::Lossless.to_ffmpeg_args(AudioCodec::Flac),
            vec!["-c:a", "flac"]
        );

        for lossy in [AudioCodec::Opus, AudioCodec::Aac, AudioCodec::Mp3] {
            let args = AudioQuality::Lossless.to_ffmpeg_args(lossy);
            assert!(!args.contains(&"flac".to_string()));
        }

        for c in codecs {
            for q in qualities {
                let args = q.to_ffmpeg_args(c);
                assert!(args.contains(&"-c:a".to_string()));
            }
        }
    }

    #[test]
    fn trailing_control_and_windows_dir_components() {
        assert!(validate_url("https://example.com/audio\r\n").is_err());
        assert!(validate_url("https://example.com/audio\0").is_err());
        assert!(validate_url("\nhttps://example.com/audio").is_err());
        assert!(validate_url("--exec=calc").is_err());
        assert!(validate_url("file:///C:/Windows/win.ini").is_err());

        assert!(validate_url_with_mode("http://127.0.0.1./secret", true).is_err());
        assert!(validate_url_with_mode("http://169.254.169.254./latest", true).is_err());
        assert!(validate_url_with_mode("http://[::127.0.0.1]/secret", true).is_err());
        assert!(validate_url_with_mode("http://[::ffff:169.254.169.254]/latest", true).is_err());
        assert!(validate_url_with_mode("http://[64:ff9b::127.0.0.1]/secret", true).is_err());
        assert!(validate_url_with_mode("http://[64:ff9b::169.254.169.254]/latest", true).is_err());
        assert!(validate_url_with_mode("http://[100::1]/secret", true).is_err());

        assert!(validate_output_dir("out/dir ").is_err());
        assert!(validate_output_dir("out/dir.").is_err());
        assert!(validate_output_dir("out\r\n").is_err());
        assert!(validate_output_dir("out\0dir").is_err());
        assert!(validate_output_dir(&"a".repeat(241)).is_err());
        assert!(validate_output_dir("NUL.opus").is_err());
        assert!(validate_output_dir("dir:stream").is_err());
    }

    #[test]
    fn fit_path_exact_240_boundary_no_off_by_one() {
        for dir_len in [20, 120, 210, 225, 232] {
            let dir_str = "d".repeat(dir_len);
            let dir = std::path::Path::new(&dir_str);
            let long_name = format!("{}.opus", "İstanbul_ñandú_日本語_".repeat(12));
            let fitted = AudioPipeline::fit_path_within_limit(dir, &long_name, 240);
            let total_chars = fitted.to_string_lossy().chars().count();
            assert!(
                total_chars <= 240,
                "Excedido límite 240 ({}) para dir_len={}: {}",
                total_chars,
                dir_len,
                fitted.display()
            );
            assert_eq!(fitted.extension().and_then(|e| e.to_str()), Some("opus"));
        }
    }
}
