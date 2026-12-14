use audex_core::*;
use std::path::{Path, PathBuf};

mod stream {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};

    #[tokio::test]
    async fn eof() {
        let (mut client, mut server) = tokio::io::duplex(64);
        let sample_data = b"STREAMING_AUDIO_PAYLOAD_TEST";

        let writer = tokio::spawn(async move {
            client.write_all(sample_data).await.unwrap();
            client.shutdown().await.unwrap();
            drop(client);
        });

        let reader = tokio::spawn(async move {
            let mut received = Vec::new();
            server.read_to_end(&mut received).await.unwrap();
            received
        });

        let (_, received) = tokio::join!(writer, reader);
        assert_eq!(received.unwrap(), sample_data);
    }

    #[tokio::test]
    async fn broken_pipe() {
        let (mut client, mut server) = tokio::io::duplex(32);

        let server_task = tokio::spawn(async move {
            let mut buf = [0u8; 10];
            let _ = server.read_exact(&mut buf).await;
            drop(server);
        });

        let client_task = tokio::spawn(async move {
            let payload = vec![0x42u8; 1024];
            let mut cursor = 0;
            let mut broken_pipe_occurred = false;

            while cursor < payload.len() {
                match client.write_all(&payload[cursor..cursor + 32]).await {
                    Ok(_) => cursor += 32,
                    Err(e) if e.kind() == std::io::ErrorKind::BrokenPipe => {
                        broken_pipe_occurred = true;
                        break;
                    }
                    Err(_) => break,
                }
            }
            broken_pipe_occurred
        });

        let (_, client_res) = tokio::join!(server_task, client_task);
        assert!(client_res.unwrap());
    }
}

mod metadata {
    use super::*;

    #[tokio::test]
    async fn synthetic() {
        let synthetic_wav = fixtures::dummy_wav();
        let temp_file = tempfile::Builder::new()
            .suffix(".wav")
            .tempfile()
            .expect("tempfile");
        std::fs::write(temp_file.path(), &synthetic_wav).expect("write");

        let meta = TrackMetadata {
            title: "Pista Sintetica Test".into(),
            artist: Some("QA Lead Bot".into()),
            album: Some("Audex Test Suite".into()),
            year: Some(2026),
            track_number: Some(1),
            ..Default::default()
        };

        MetadataEngine::write_metadata(temp_file.path(), &meta)
            .await
            .expect("inyeccion de metadatos");

        let read_back =
            MetadataEngine::read_metadata(temp_file.path()).expect("lectura de metadatos");
        assert_eq!(read_back.title, "Pista Sintetica Test");
        assert_eq!(read_back.artist.as_deref(), Some("QA Lead Bot"));
        assert_eq!(read_back.album.as_deref(), Some("Audex Test Suite"));
        assert!(read_back.duration_seconds.is_some());
    }

    #[tokio::test]
    async fn corrupted() {
        let temp_file = tempfile::Builder::new()
            .suffix(".mp3")
            .tempfile()
            .expect("tempfile");

        std::fs::write(temp_file.path(), b"CORRUPTED_NOT_AN_AUDIO_FILE_GARBAGE").expect("write");

        let meta = TrackMetadata {
            title: "Test Corrupt".into(),
            ..Default::default()
        };

        let write_res = MetadataEngine::write_metadata(temp_file.path(), &meta).await;
        assert!(write_res.is_err());
        match write_res.unwrap_err() {
            AudexError::Metadata(msg) => {
                assert!(msg.contains("lofty") || msg.contains("Error"));
            }
            err => panic!("Esperado AudexError::Metadata, obtenido: {:?}", err),
        }

        let read_res = MetadataEngine::read_metadata(temp_file.path());
        assert!(read_res.is_err());
    }

    #[tokio::test]
    async fn cover() {
        let synthetic_wav = fixtures::dummy_wav();
        let temp_file = tempfile::Builder::new()
            .suffix(".wav")
            .tempfile()
            .expect("tempfile");
        std::fs::write(temp_file.path(), &synthetic_wav).expect("write");

        let invalid_bytes = vec![0xDE, 0xAD, 0xBE, 0xEF, 0x00, 0x11, 0x22];
        let embed_res = MetadataEngine::embed_cover_art(
            temp_file.path(),
            invalid_bytes,
            Some("image/jpeg".into()),
        );

        match embed_res {
            Ok(()) => {}
            Err(AudexError::Metadata(msg)) => {
                assert!(!msg.is_empty());
            }
            Err(e) => panic!("Error inesperado: {:?}", e),
        }

        assert!(temp_file.path().exists());
        assert!(std::fs::metadata(temp_file.path()).unwrap().len() > 0);
    }

    #[test]
    fn magic_bytes() {
        assert_eq!(
            MetadataEngine::detect_image_mime(&[0xFF, 0xD8, 0xFF, 0xE0]),
            Some(lofty::picture::MimeType::Jpeg)
        );
        assert_eq!(
            MetadataEngine::detect_image_mime(&[0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A]),
            Some(lofty::picture::MimeType::Png)
        );
        let webp = b"RIFF\x00\x00\x00\x00WEBP";
        assert_eq!(
            MetadataEngine::detect_image_mime(webp),
            Some(lofty::picture::MimeType::from_str("image/webp"))
        );
        assert_eq!(MetadataEngine::detect_image_mime(b"NOT_AN_IMAGE"), None);
    }

    #[tokio::test]
    async fn extreme_windows_paths_bare_file_and_oversize_cover() {
        let root = tempfile::tempdir().expect("tempdir");
        let nested = root
            .path()
            .join("Sesión (Acústica) 2026 [Ñandú]")
            .join("Subcarpeta");
        std::fs::create_dir_all(&nested).expect("create nested dir");

        let bare_mp3 = nested.join("pista sin datos (v1).mp3");
        let mut frame = vec![0u8; 417];
        frame[0] = 0xFF;
        frame[1] = 0xFB;
        frame[2] = 0x90;
        frame[3] = 0x00;
        let mut minimal_mp3 = Vec::with_capacity(417 * 4);
        for _ in 0..4 {
            minimal_mp3.extend_from_slice(&frame);
        }
        std::fs::write(&bare_mp3, &minimal_mp3).expect("write bare mp3");

        let bare_meta = MetadataEngine::read_metadata(&bare_mp3).expect("read bare mp3");
        assert!(bare_meta.title.is_empty());
        assert!(bare_meta.artist.is_none());
        assert!(MetadataEngine::read_embedded_cover(&bare_mp3).is_none());

        let oversize_bytes = vec![0xABu8; 10 * 1024 * 1024 + 64];
        MetadataEngine::embed_cover_art(&bare_mp3, oversize_bytes, Some("image/jpeg".into()))
            .expect("embed oversize picture tag");
        assert!(MetadataEngine::read_embedded_cover(&bare_mp3).is_none());

        let missing_path = nested.join("no_existe.mp3");
        let err = MetadataEngine::new()
            .write_metadata_with_cover(&missing_path, &bare_meta, None)
            .await
            .expect_err("missing target must fail cleanly");
        assert!(matches!(err, AudexError::FileNotFound(_)));
    }

    #[tokio::test]
    async fn local_embedded_cover_and_metadata_preserved_on_write_and_pipeline() {
        let dir = tempfile::tempdir().expect("tempdir");
        let source_mp3 = dir.path().join("source.mp3");
        let dest_mp3 = dir.path().join("dest.mp3");
        let dest_wav = dir.path().join("dest.wav");

        let mut frame = vec![0u8; 417];
        frame[0] = 0xFF;
        frame[1] = 0xFB;
        frame[2] = 0x90;
        frame[3] = 0x00;
        let mut minimal_mp3 = Vec::with_capacity(417 * 4);
        for _ in 0..4 {
            minimal_mp3.extend_from_slice(&frame);
        }
        std::fs::write(&source_mp3, &minimal_mp3).expect("write source mp3");
        std::fs::write(&dest_mp3, &minimal_mp3).expect("write dest mp3");
        std::fs::write(&dest_wav, fixtures::dummy_wav()).expect("write dest wav");

        let png_bytes: Vec<u8> = vec![
            0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A, 0x00, 0x00, 0x00, 0x0D, 0x49, 0x48,
            0x44, 0x52, 0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x01, 0x08, 0x06, 0x00, 0x00,
            0x00, 0x1F, 0x15, 0xC4, 0x89, 0x00, 0x00, 0x00, 0x0A, 0x49, 0x44, 0x41, 0x54, 0x78,
            0x9C, 0x63, 0x00, 0x01, 0x00, 0x00, 0x05, 0x00, 0x01, 0x0D, 0x0A, 0x2D, 0xB4, 0x00,
            0x00, 0x00, 0x00, 0x49, 0x45, 0x4E, 0x44, 0xAE, 0x42, 0x60, 0x82,
        ];

        let src_meta = TrackMetadata {
            title: "Estudio Local".into(),
            artist: Some("Ensamble Acústico".into()),
            album: Some("Sesiones 2026".into()),
            year: Some(2026),
            track_number: Some(2),
            ..Default::default()
        };

        let engine = MetadataEngine::new();
        engine
            .write_metadata_with_cover(
                &source_mp3,
                &src_meta,
                Some((png_bytes.clone(), lofty::picture::MimeType::Png)),
            )
            .await
            .expect("write source metadata and cover");

        let extracted_cover =
            MetadataEngine::read_embedded_cover(&source_mp3).expect("cover extracted from source");
        assert_eq!(extracted_cover.0, png_bytes);
        assert_eq!(extracted_cover.1, lofty::picture::MimeType::Png);

        let read_src = MetadataEngine::read_metadata(&source_mp3).expect("read source metadata");
        assert_eq!(read_src.title, "Estudio Local");
        assert_eq!(read_src.artist.as_deref(), Some("Ensamble Acústico"));
        assert_eq!(read_src.album.as_deref(), Some("Sesiones 2026"));

        engine
            .write_metadata_with_cover(&dest_mp3, &read_src, Some(extracted_cover.clone()))
            .await
            .expect("write dest metadata and cover");

        let read_dest = MetadataEngine::read_metadata(&dest_mp3).expect("read dest metadata");
        let dest_cover =
            MetadataEngine::read_embedded_cover(&dest_mp3).expect("dest preserved cover");
        assert_eq!(read_dest.title, "Estudio Local");
        assert_eq!(read_dest.artist.as_deref(), Some("Ensamble Acústico"));
        assert_eq!(read_dest.album.as_deref(), Some("Sesiones 2026"));
        assert_eq!(dest_cover.0, png_bytes);

        engine
            .write_metadata_with_cover(&dest_wav, &read_src, Some(extracted_cover))
            .await
            .expect("wav skips cover without error");
        assert!(MetadataEngine::read_embedded_cover(&dest_wav).is_none());

        let ffmpeg = audex_core::ProcessCommand::find_executable("ffmpeg");
        if std::process::Command::new(&ffmpeg)
            .arg("-version")
            .output()
            .is_ok_and(|o| o.status.success())
        {
            let wav_with_cover_src = dir.path().join("pipe_src.flac");
            let status = std::process::Command::new(&ffmpeg)
                .args([
                    "-hide_banner",
                    "-loglevel",
                    "error",
                    "-f",
                    "lavfi",
                    "-i",
                    "sine=frequency=440:duration=0.4",
                    "-c:a",
                    "flac",
                    "-y",
                    &wav_with_cover_src.to_string_lossy(),
                ])
                .status()
                .expect("generate flac fixture");
            assert!(status.success());

            engine
                .write_metadata_with_cover(
                    &wav_with_cover_src,
                    &src_meta,
                    Some((png_bytes.clone(), lofty::picture::MimeType::Png)),
                )
                .await
                .expect("embed cover into flac fixture");

            for (idx, profile) in [LoudnessProfile::Off, LoudnessProfile::Streaming]
                .into_iter()
                .enumerate()
            {
                let out_dir = dir.path().join(format!("out_{}", idx));
                std::fs::create_dir_all(&out_dir).expect("create out dir");
                let mut opts = PipelineOptions::from_input(
                    InputSource::LocalFile(wav_with_cover_src.clone()),
                    &out_dir,
                );
                opts.output_format = OutputFormat::Mp3;
                opts.loudness_profile = profile;
                opts.normalize_loudness = profile.requires_reencode();

                let out = AudioPipeline::new(opts)
                    .with_metadata_engine(engine.clone())
                    .execute()
                    .await
                    .expect("pipeline local conversion succeeded");

                let out_meta =
                    MetadataEngine::read_metadata(&out.output_path).expect("read converted meta");
                let out_cover = MetadataEngine::read_embedded_cover(&out.output_path)
                    .expect("converted output preserved embedded cover");
                assert_eq!(out_meta.title, "Estudio Local");
                assert_eq!(out_meta.artist.as_deref(), Some("Ensamble Acústico"));
                assert_eq!(out_meta.album.as_deref(), Some("Sesiones 2026"));
                assert_eq!(out_cover.0, png_bytes);
            }
        }
    }

    #[tokio::test]
    async fn ssrf_redirect_blocked() {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
            .await
            .expect("bind");
        let addr = listener.local_addr().expect("addr");

        let server = tokio::spawn(async move {
            if let Ok((mut socket, _)) = listener.accept().await {
                let mut buf = [0u8; 512];
                let _ = socket.read(&mut buf).await;
                let resp = format!(
                    "HTTP/1.1 302 Found\r\nLocation: http://127.0.0.1:{}/secret\r\nContent-Length: 0\r\n\r\n",
                    addr.port()
                );
                let _ = socket.write_all(resp.as_bytes()).await;
            }
        });

        let engine = MetadataEngine::with_timeout(std::time::Duration::from_secs(2));
        let res = engine
            .fetch_cover(&format!("http://127.0.0.1:{}/cover.jpg", addr.port()))
            .await;
        assert!(res.is_none());
        let _ = server.await;
    }

    #[tokio::test]
    async fn oversize_cover_aborted() {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
            .await
            .expect("bind");
        let addr = listener.local_addr().expect("addr");

        let server = tokio::spawn(async move {
            if let Ok((mut socket, _)) = listener.accept().await {
                let mut buf = [0u8; 512];
                let _ = socket.read(&mut buf).await;
                let resp = "HTTP/1.1 200 OK\r\nContent-Length: 12582912\r\n\r\n";
                let _ = socket.write_all(resp.as_bytes()).await;
            }
        });

        let engine = MetadataEngine::with_timeout(std::time::Duration::from_secs(2));
        let res = engine
            .fetch_cover(&format!("http://127.0.0.1:{}/big.jpg", addr.port()))
            .await;
        assert!(res.is_none());
        let _ = server.await;
    }

    #[tokio::test]
    async fn timeout_cover_aborted() {
        use tokio::io::AsyncReadExt;
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
            .await
            .expect("bind");
        let addr = listener.local_addr().expect("addr");

        let server = tokio::spawn(async move {
            if let Ok((mut socket, _)) = listener.accept().await {
                let mut buf = [0u8; 512];
                let _ = socket.read(&mut buf).await;
                tokio::time::sleep(std::time::Duration::from_secs(3)).await;
            }
        });

        let engine = MetadataEngine::with_timeout(std::time::Duration::from_millis(250));
        let start = std::time::Instant::now();
        let res = engine
            .fetch_cover(&format!("http://127.0.0.1:{}/hang.jpg", addr.port()))
            .await;
        assert!(res.is_none());
        assert!(start.elapsed() < std::time::Duration::from_secs(2));
        server.abort();
    }

    #[test]
    fn empty_container_rejected() {
        let temp = tempfile::Builder::new()
            .suffix(".opus")
            .tempfile()
            .expect("tempfile");
        let res = MetadataEngine::verify_audio_container(temp.path());
        assert!(res.is_err());
    }

    #[tokio::test]
    async fn cover_candidates_fallback() {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
            .await
            .expect("bind");
        let addr = listener.local_addr().expect("addr");

        let server = tokio::spawn(async move {
            for idx in 0..2 {
                if let Ok((mut socket, _)) = listener.accept().await {
                    let mut buf = [0u8; 512];
                    let _ = socket.read(&mut buf).await;
                    if idx == 0 {
                        let resp = "HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n";
                        let _ = socket.write_all(resp.as_bytes()).await;
                    } else {
                        let body = b"\xFF\xD8\xFF\xE0FAKE_JPEG_DATA";
                        let header = format!(
                            "HTTP/1.1 200 OK\r\nContent-Type: image/jpeg\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                            body.len()
                        );
                        let _ = socket.write_all(header.as_bytes()).await;
                        let _ = socket.write_all(body).await;
                    }
                }
            }
        });

        let engine = MetadataEngine::with_timeout(std::time::Duration::from_secs(2));
        let candidates = vec![
            format!("http://127.0.0.1:{}/maxres.jpg", addr.port()),
            format!("http://127.0.0.1:{}/hq.jpg", addr.port()),
        ];
        let result = engine.fetch_cover_from_candidates(&candidates).await;
        assert!(result.is_some());
        let (bytes, mime) = result.expect("fallback cover");
        assert_eq!(mime, lofty::picture::MimeType::Jpeg);
        assert!(bytes.starts_with(b"\xFF\xD8\xFF\xE0"));
        let _ = server.await;
    }

    #[tokio::test]
    async fn ssrf_redirect_metadata_ip_blocked() {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
            .await
            .expect("bind");
        let addr = listener.local_addr().expect("addr");

        let server = tokio::spawn(async move {
            if let Ok((mut socket, _)) = listener.accept().await {
                let mut buf = [0u8; 512];
                let _ = socket.read(&mut buf).await;
                let resp = "HTTP/1.1 302 Found\r\nLocation: http://169.254.169.254/latest/meta-data/\r\nContent-Length: 0\r\n\r\n";
                let _ = socket.write_all(resp.as_bytes()).await;
            }
        });

        let engine = MetadataEngine::with_timeout(std::time::Duration::from_secs(2));
        let res = engine
            .fetch_cover(&format!("http://127.0.0.1:{}/cover.jpg", addr.port()))
            .await;
        assert!(res.is_none());
        let _ = server.await;
    }

    #[tokio::test]
    async fn streaming_oversize_cover_without_content_length_aborted() {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
            .await
            .expect("bind");
        let addr = listener.local_addr().expect("addr");

        let server = tokio::spawn(async move {
            if let Ok((mut socket, _)) = listener.accept().await {
                let mut buf = [0u8; 512];
                let _ = socket.read(&mut buf).await;
                let header =
                    "HTTP/1.1 200 OK\r\nContent-Type: image/jpeg\r\nConnection: close\r\n\r\n";
                let _ = socket.write_all(header.as_bytes()).await;
                let _ = socket.write_all(b"\xFF\xD8\xFF\xE0").await;
                let chunk = vec![0xABu8; 256 * 1024];
                for _ in 0..44 {
                    if socket.write_all(&chunk).await.is_err() {
                        break;
                    }
                }
            }
        });

        let engine = MetadataEngine::with_timeout(std::time::Duration::from_secs(5));
        let res = engine
            .fetch_cover(&format!("http://127.0.0.1:{}/stream_big.jpg", addr.port()))
            .await;
        assert!(res.is_none());
        server.abort();
    }

    #[tokio::test]
    async fn ssrf_redirect_variants_and_loop_blocked() {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};

        let targets = [
            "http://localhost./secret",
            "http://0.0.0.0/secret",
            "http://[::1]/secret",
            "http://10.0.0.1/secret",
            "file:///etc/passwd",
        ];

        for target in targets {
            let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
                .await
                .expect("bind");
            let addr = listener.local_addr().expect("addr");
            let loc = target.to_string();
            let server = tokio::spawn(async move {
                if let Ok((mut socket, _)) = listener.accept().await {
                    let mut buf = [0u8; 512];
                    let _ = socket.read(&mut buf).await;
                    let resp = format!(
                        "HTTP/1.1 302 Found\r\nLocation: {}\r\nContent-Length: 0\r\n\r\n",
                        loc
                    );
                    let _ = socket.write_all(resp.as_bytes()).await;
                }
            });

            let engine = MetadataEngine::with_timeout(std::time::Duration::from_secs(2));
            let res = engine
                .fetch_cover(&format!("http://127.0.0.1:{}/cover.jpg", addr.port()))
                .await;
            assert!(res.is_none(), "Redirección SSRF permitida hacia {}", target);
            let _ = server.await;
        }

        let loop_listener = tokio::net::TcpListener::bind("127.0.0.1:0")
            .await
            .expect("bind loop");
        let loop_addr = loop_listener.local_addr().expect("loop addr");
        let loop_server = tokio::spawn(async move {
            for _ in 0..8 {
                if let Ok((mut socket, _)) = loop_listener.accept().await {
                    let mut buf = [0u8; 512];
                    let _ = socket.read(&mut buf).await;
                    let resp = format!(
                        "HTTP/1.1 302 Found\r\nLocation: http://127.0.0.1:{}/next\r\nContent-Length: 0\r\n\r\n",
                        loop_addr.port()
                    );
                    let _ = socket.write_all(resp.as_bytes()).await;
                }
            }
        });
        let engine = MetadataEngine::with_timeout(std::time::Duration::from_secs(2));
        assert!(engine
            .fetch_cover(&format!("http://127.0.0.1:{}/start", loop_addr.port()))
            .await
            .is_none());
        loop_server.abort();

        assert!(engine
            .fetch_cover("https://example.com/a\r\nb.jpg")
            .await
            .is_none());
        assert!(engine
            .fetch_cover("https://example.com/a.jpg\r\n")
            .await
            .is_none());
        assert!(engine.fetch_cover("file:///etc/passwd").await.is_none());
    }

    #[tokio::test]
    async fn ssrf_redirect_ipv6_compat_and_trailing_dot_blocked() {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};

        let targets = [
            "http://[::127.0.0.1]/secret",
            "http://[::ffff:169.254.169.254]/latest",
            "http://127.0.0.1./secret",
            "http://169.254.169.254./latest",
            "http://[64:ff9b::127.0.0.1]/secret",
        ];

        for target in targets {
            let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
                .await
                .expect("bind");
            let addr = listener.local_addr().expect("addr");
            let loc = target.to_string();
            let server = tokio::spawn(async move {
                if let Ok((mut socket, _)) = listener.accept().await {
                    let mut buf = [0u8; 512];
                    let _ = socket.read(&mut buf).await;
                    let resp = format!(
                        "HTTP/1.1 302 Found\r\nLocation: {}\r\nContent-Length: 0\r\n\r\n",
                        loc
                    );
                    let _ = socket.write_all(resp.as_bytes()).await;
                }
            });

            let engine = MetadataEngine::with_timeout(std::time::Duration::from_secs(2));
            let res = engine
                .fetch_cover(&format!("http://127.0.0.1:{}/cover.jpg", addr.port()))
                .await;
            assert!(res.is_none(), "Redirección SSRF permitida hacia {}", target);
            let _ = server.await;
        }
    }

    #[tokio::test]
    async fn roundtrip_replaygain_and_total_tracks() {
        let synthetic_wav = fixtures::dummy_wav();
        let temp_file = tempfile::Builder::new()
            .suffix(".wav")
            .tempfile()
            .expect("tempfile");
        std::fs::write(temp_file.path(), &synthetic_wav).expect("write");

        let meta = TrackMetadata {
            title: "Roundtrip Track".into(),
            artist: Some("Audex".into()),
            track_number: Some(3),
            total_tracks: Some(12),
            replaygain_track_gain: Some("-4.25 dB".into()),
            replaygain_track_peak: Some("0.891251".into()),
            ..Default::default()
        };

        MetadataEngine::write_metadata(temp_file.path(), &meta)
            .await
            .expect("write metadata");

        let read_back = MetadataEngine::read_metadata(temp_file.path()).expect("read metadata");
        assert_eq!(read_back.title, "Roundtrip Track");
        assert_eq!(read_back.track_number, Some(3));
        assert_eq!(read_back.total_tracks, Some(12));
        assert_eq!(read_back.replaygain_track_gain.as_deref(), Some("-4.25 dB"));
        assert_eq!(read_back.replaygain_track_peak.as_deref(), Some("0.891251"));
    }
}

mod cancellation {
    use super::*;

    #[tokio::test]
    async fn token() {
        let token = CancellationToken::new();
        token.cancel();

        let mut opts = PipelineOptions::new("https://example.com/audio.mp3", ".");
        opts.cancel_token = token;

        let pipeline = AudioPipeline::new(opts);
        let res = pipeline.execute().await;
        assert!(matches!(res, Err(AudexError::Aborted)));
    }

    #[tokio::test]
    async fn active_pipe_transfer_cleans_all_part_files() {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};

        let temp_dir = tempfile::tempdir().expect("tempdir");
        let part_file = temp_dir.path().join("track.audex.part.opus");
        let stage1_file = temp_dir.path().join("track.audex.stage1.part.flac");
        std::fs::write(&part_file, b"partial").expect("write part");
        std::fs::write(&stage1_file, b"stage1").expect("write stage1");

        let token = CancellationToken::new();
        let (tx, mut rx) = tokio::sync::mpsc::channel(16);
        let (mut src_writer, src_reader) = tokio::io::duplex(8192);
        let (dst_writer, mut dst_reader) = tokio::io::duplex(8192);

        let drain_task = tokio::spawn(async move {
            let mut buf = [0u8; 4096];
            while let Ok(n) = dst_reader.read(&mut buf).await {
                if n == 0 {
                    break;
                }
            }
        });

        let producer = tokio::spawn(async move {
            let payload = vec![0x5Au8; 32 * 1024];
            loop {
                if src_writer.write_all(&payload).await.is_err() {
                    break;
                }
                tokio::time::sleep(std::time::Duration::from_millis(20)).await;
            }
        });

        let token_canceller = token.clone();
        let cancel_trigger = tokio::spawn(async move {
            if let Some(PipelineProgress::StreamingBytes(_)) = rx.recv().await {
                token_canceller.cancel();
            } else {
                token_canceller.cancel();
            }
        });

        {
            let _part_guard = PartFileGuard::new(part_file.clone());
            let _stage1_guard = PartFileGuard::new(stage1_file.clone());
            let res =
                AudioPipeline::pipe_stream_cancelable(src_reader, dst_writer, Some(tx), &token)
                    .await;
            assert!(matches!(res, Err(AudexError::Aborted)));
        }

        producer.abort();
        drain_task.abort();
        let _ = cancel_trigger.await;

        assert!(!part_file.exists());
        assert!(!stage1_file.exists());
        assert_eq!(
            std::fs::read_dir(temp_dir.path())
                .expect("read_dir")
                .count(),
            0
        );
    }

    #[tokio::test]
    async fn doctor_concurrent_check_all_no_race() {
        let (r1, r2) = tokio::join!(Doctor::check_all(), Doctor::check_all());
        let rep1 = r1.expect("doctor 1");
        let rep2 = r2.expect("doctor 2");
        assert_eq!(rep1.sections.len(), 3);
        assert_eq!(rep2.sections.len(), 3);
    }

    #[tokio::test]
    async fn cancel_chapters_loudnorm_and_analysis_zero_residuals() {
        let temp_dir = tempfile::tempdir().expect("tempdir");
        let wav_path = temp_dir.path().join("source.wav");
        std::fs::write(&wav_path, fixtures::dummy_wav()).expect("write wav");

        let token = CancellationToken::new();
        token.cancel();

        let mut opts =
            PipelineOptions::from_input(InputSource::LocalFile(wav_path.clone()), temp_dir.path());
        opts.output_format = OutputFormat::Opus;
        opts.loudness_profile = LoudnessProfile::Streaming;
        opts.analyze_quality = true;
        opts.split_chapters = true;
        opts.cancel_token = token.clone();

        let pipeline = AudioPipeline::new(opts);
        let exec_res = pipeline.execute().await;
        assert!(matches!(exec_res, Err(AudexError::Aborted)));

        let analysis_res = AudioPipeline::analyze_audio_quality_cancelable(&wav_path, &token).await;
        assert!(matches!(analysis_res, Err(AudexError::Aborted)));

        let meta_with_chapters = TrackMetadata {
            id: "ch1".into(),
            title: "Album".into(),
            chapters: vec![
                ChapterInfo {
                    title: "Intro".into(),
                    start_time: 0.0,
                    end_time: 0.5,
                },
                ChapterInfo {
                    title: "Outro".into(),
                    start_time: 0.5,
                    end_time: 1.0,
                },
            ],
            ..Default::default()
        };
        let split_res = pipeline
            .split_audio_by_chapters(&wav_path, "wav", &meta_with_chapters)
            .await;
        assert!(matches!(split_res, Err(AudexError::Aborted)));

        let entries: Vec<String> = std::fs::read_dir(temp_dir.path())
            .expect("read_dir")
            .filter_map(|e| e.ok())
            .map(|e| e.file_name().to_string_lossy().to_string())
            .collect();
        assert_eq!(entries, vec!["source.wav".to_string()]);
    }

    #[tokio::test]
    async fn local_pipeline_invalid_output_dir_and_cancel_leave_zero_part_files() {
        let dir = tempfile::tempdir().expect("tempdir");
        let src_wav = dir.path().join("entrada.wav");
        std::fs::write(&src_wav, fixtures::dummy_wav()).expect("write wav");

        let blocked_dir_as_file = dir.path().join("archivo_bloqueado.txt");
        std::fs::write(&blocked_dir_as_file, b"lock").expect("write lock file");

        let mut bad_opts = PipelineOptions::from_input(
            InputSource::LocalFile(src_wav.clone()),
            &blocked_dir_as_file,
        );
        bad_opts.output_format = OutputFormat::Mp3;
        let bad_res = AudioPipeline::new(bad_opts).execute().await;
        assert!(bad_res.is_err());

        let cancel_token = tokio_util::sync::CancellationToken::new();
        cancel_token.cancel();
        let mut cancel_opts =
            PipelineOptions::from_input(InputSource::LocalFile(src_wav.clone()), dir.path());
        cancel_opts.output_format = OutputFormat::Mp3;
        cancel_opts.cancel_token = cancel_token;
        let cancel_res = AudioPipeline::new(cancel_opts).execute().await;
        assert!(matches!(cancel_res, Err(AudexError::Aborted)));

        let leftovers: Vec<String> = std::fs::read_dir(dir.path())
            .expect("read_dir")
            .filter_map(|e| e.ok())
            .map(|e| e.file_name().to_string_lossy().to_string())
            .filter(|name| name.contains(".audex.part.") || name.contains(".audex.stage1."))
            .collect();
        assert!(
            leftovers.is_empty(),
            "Residuos temporales encontrados: {:?}",
            leftovers
        );
    }
}

mod strategy {
    use super::*;

    #[test]
    fn remux() {
        let strategy_opus = AudioPipeline::resolve_codec_strategy(
            Some("opus"),
            OutputFormat::Opus,
            AudioQuality::BestQuality,
            false,
        );
        assert_eq!(strategy_opus, AudioCodec::Copy);

        let strategy_opus_norm = AudioPipeline::resolve_codec_strategy(
            Some("opus"),
            OutputFormat::Opus,
            AudioQuality::BestQuality,
            true,
        );
        assert_eq!(strategy_opus_norm, AudioCodec::Opus);

        let strategy_aac = AudioPipeline::resolve_codec_strategy(
            Some("aac"),
            OutputFormat::M4a,
            AudioQuality::BestQuality,
            false,
        );
        assert_eq!(strategy_aac, AudioCodec::Copy);

        let strategy_aac_norm = AudioPipeline::resolve_codec_strategy(
            Some("aac"),
            OutputFormat::M4a,
            AudioQuality::BestQuality,
            true,
        );
        assert_eq!(strategy_aac_norm, AudioCodec::Aac);

        let strategy_mp3 = AudioPipeline::resolve_codec_strategy(
            Some("opus"),
            OutputFormat::Mp3,
            AudioQuality::BestQuality,
            false,
        );
        assert_eq!(strategy_mp3, AudioCodec::Mp3);
    }

    #[test]
    fn loudness() {
        let path = PathBuf::from("output.mp3");
        let args = AudioPipeline::build_ffmpeg_args(
            &path,
            AudioCodec::Mp3,
            AudioQuality::BestQuality,
            true,
        );

        assert!(args.contains(&"-i".to_string()));
        assert!(args.contains(&"pipe:0".to_string()));
        assert!(args.contains(&"-af".to_string()));
        assert!(args.contains(&"loudnorm=I=-16:TP=-1.5:LRA=11:linear=false".to_string()));
        assert!(args.contains(&"-c:a".to_string()));
        assert!(args.contains(&"libmp3lame".to_string()));
        assert!(args.contains(&"-y".to_string()));

        let opus_path = PathBuf::from("output.opus");
        let args_copy_override = AudioPipeline::build_ffmpeg_args(
            &opus_path,
            AudioCodec::Copy,
            AudioQuality::BestQuality,
            true,
        );
        assert!(args_copy_override.contains(&"-af".to_string()));
        assert!(args_copy_override.contains(&"libopus".to_string()));
        assert!(!args_copy_override.contains(&"copy".to_string()));
    }

    #[test]
    fn chapter_split_args() {
        let src = PathBuf::from("input.opus");
        let dst = PathBuf::from("chapter_01.audex.part.opus");
        let args = AudioPipeline::build_chapter_split_args(&src, &dst, 12.5, 45.0);
        assert!(args.contains(&"-avoid_negative_ts".to_string()));
        assert!(args.contains(&"make_zero".to_string()));
        assert!(args.contains(&"-ss".to_string()));
        assert!(args.contains(&"12.500".to_string()));
        assert!(args.contains(&"-to".to_string()));
        assert!(args.contains(&"45.000".to_string()));
    }

    #[test]
    fn loudnorm_two_pass() {
        let stderr = r#"
[Parsed_loudnorm_0 @ 000001] 
{
	"input_i" : "-18.42",
	"input_tp" : "-2.10",
	"input_lra" : "6.80",
	"input_thresh" : "-28.90",
	"output_i" : "-15.95",
	"output_tp" : "-1.50",
	"output_lra" : "6.10",
	"output_thresh" : "-26.20",
	"normalization_type" : "linear",
	"target_offset" : "0.05"
}
"#;
        let measured = AudioPipeline::parse_loudnorm_json(stderr).expect("json valido");
        assert_eq!(measured.input_i, "-18.42");
        assert_eq!(measured.input_tp, "-2.10");
        assert_eq!(measured.input_lra, "6.80");
        assert_eq!(measured.input_thresh, "-28.90");
        assert_eq!(measured.target_offset, "0.05");

        let pass1 = AudioPipeline::build_loudnorm_pass1_args(
            Path::new("in.flac"),
            LoudnessProfile::Streaming,
        );
        assert!(pass1
            .iter()
            .any(|a| a.contains("I=-14:TP=-1.5:LRA=11:print_format=json")));

        let pass2 = AudioPipeline::build_loudnorm_pass2_args(&LoudnormPass2Params {
            input_file: Path::new("in.flac"),
            output_file: Path::new("out.opus"),
            codec: AudioCodec::Opus,
            quality: AudioQuality::BestQuality,
            profile: LoudnessProfile::Streaming,
            measured: Some(&measured),
            aresample_filter: None,
            target_sample_rate: None,
            source_sample_rate: None,
        });
        assert!(pass2
            .iter()
            .any(|a| a.contains("linear=true:measured_I=-18.42:measured_TP=-2.10:measured_LRA=6.80:measured_thresh=-28.90")));
    }

    #[test]
    fn resampler_soxr_and_bit_exact() {
        assert_eq!(
            AudioPipeline::build_aresample_filter(
                Some(48000),
                Some(48000),
                None,
                OutputFormat::Flac,
                true
            ),
            None
        );

        assert_eq!(
            AudioPipeline::build_aresample_filter(
                Some(48000),
                Some(44100),
                None,
                OutputFormat::Flac,
                true
            )
            .as_deref(),
            Some("aresample=resampler=soxr:precision=28:dither_method=shibata")
        );

        assert_eq!(
            AudioPipeline::build_aresample_filter(
                Some(48000),
                None,
                Some(16),
                OutputFormat::Wav,
                false
            )
            .as_deref(),
            Some("aresample=resampler=swr:dither_method=shibata")
        );
    }

    #[test]
    fn full_dsp_matrix_and_club_limiter() {
        let formats = [
            OutputFormat::Opus,
            OutputFormat::M4a,
            OutputFormat::Mp3,
            OutputFormat::Flac,
            OutputFormat::Wav,
        ];
        let qualities = [
            AudioQuality::BestQuality,
            AudioQuality::Lossless,
            AudioQuality::Bitrate(0),
            AudioQuality::Bitrate(192),
            AudioQuality::Vbr(0),
            AudioQuality::Vbr(5),
        ];
        let profiles = [
            LoudnessProfile::Off,
            LoudnessProfile::Streaming,
            LoudnessProfile::Portable,
            LoudnessProfile::Broadcast,
            LoudnessProfile::Club,
            LoudnessProfile::ReplayGain,
            LoudnessProfile::Custom {
                target_lufs: -15.0,
                true_peak: -1.0,
            },
        ];

        for &fmt in &formats {
            for &qual in &qualities {
                for &prof in &profiles {
                    let codec = AudioPipeline::resolve_codec_strategy(
                        Some("opus"),
                        fmt,
                        qual,
                        prof.requires_reencode(),
                    );
                    if prof.requires_reencode() {
                        assert_ne!(codec, AudioCodec::Copy);
                    }
                    let args = AudioPipeline::build_ffmpeg_args(
                        Path::new(&format!("out.{}", fmt.extension())),
                        codec,
                        qual,
                        prof.requires_reencode(),
                    );
                    if args.iter().any(|a| a == "copy") {
                        assert!(!args.iter().any(|a| a == "-af"));
                    }
                    if matches!(fmt, OutputFormat::Flac | OutputFormat::Wav) {
                        assert!(!args.iter().any(|a| a == "-b:a"));
                        assert!(!args.iter().any(|a| a == "-vbr"));
                    }
                    if fmt == OutputFormat::Wav && qual == AudioQuality::Lossless {
                        assert!(args.iter().any(|a| a == "pcm_s24le"));
                    }
                    if codec == AudioCodec::Aac && matches!(qual, AudioQuality::Vbr(_)) {
                        assert!(args.iter().any(|a| a == "-q:a"));
                        assert!(!args.iter().any(|a| a == "-vbr"));
                    }
                    if codec == AudioCodec::Opus && matches!(qual, AudioQuality::Vbr(_)) {
                        let vbr_pos = args.iter().position(|a| a == "-vbr").expect("-vbr en opus");
                        assert_eq!(args[vbr_pos + 1], "on");
                    }
                    if matches!(codec, AudioCodec::Opus | AudioCodec::Aac | AudioCodec::Mp3)
                        && qual == AudioQuality::Bitrate(0)
                    {
                        assert!(args.iter().any(|a| a == "32k"));
                    }
                }
            }
        }

        let opus_from_44k =
            AudioPipeline::resolve_loudnorm_sample_rate(AudioCodec::Opus, None, Some(44_100));
        assert_eq!(opus_from_44k, Some(48_000));

        let flac_no_sr = AudioPipeline::resolve_loudnorm_sample_rate(AudioCodec::Flac, None, None);
        assert_eq!(flac_no_sr, Some(48_000));

        let flac_hires =
            AudioPipeline::resolve_loudnorm_sample_rate(AudioCodec::Flac, None, Some(96_000));
        assert_eq!(flac_hires, Some(96_000));

        let rg_codec = AudioPipeline::resolve_codec_strategy(
            Some("opus"),
            OutputFormat::Opus,
            AudioQuality::BestQuality,
            LoudnessProfile::ReplayGain.requires_reencode(),
        );
        assert_eq!(rg_codec, AudioCodec::Copy);

        let club_args = AudioPipeline::build_loudnorm_pass2_args(&LoudnormPass2Params {
            input_file: Path::new("in.flac"),
            output_file: Path::new("out.mp3"),
            codec: AudioCodec::Mp3,
            quality: AudioQuality::BestQuality,
            profile: LoudnessProfile::Club,
            measured: None,
            aresample_filter: None,
            target_sample_rate: None,
            source_sample_rate: None,
        });
        assert!(club_args
            .iter()
            .any(|a| a.contains("alimiter=limit=-1.0dB:attack=5:release=50")));
    }

    #[test]
    fn loudnorm_pass2_matrix_and_sample_rate() {
        let formats = [
            OutputFormat::Opus,
            OutputFormat::M4a,
            OutputFormat::Mp3,
            OutputFormat::Flac,
            OutputFormat::Wav,
        ];
        let qualities = [
            AudioQuality::BestQuality,
            AudioQuality::Lossless,
            AudioQuality::Bitrate(192),
            AudioQuality::Vbr(0),
        ];

        for fmt in formats {
            for qual in qualities {
                let codec = AudioPipeline::resolve_codec_strategy(Some("opus"), fmt, qual, true);
                assert_ne!(codec, AudioCodec::Copy);

                let args = AudioPipeline::build_loudnorm_pass2_args(&LoudnormPass2Params {
                    input_file: Path::new("stage1.flac"),
                    output_file: &PathBuf::from(format!("out.{}", fmt.extension())),
                    codec,
                    quality: qual,
                    profile: LoudnessProfile::Streaming,
                    measured: None,
                    aresample_filter: None,
                    target_sample_rate: None,
                    source_sample_rate: Some(96_000),
                });

                assert!(!args.contains(&"copy".to_string()));
                if fmt == OutputFormat::Wav && qual == AudioQuality::Lossless {
                    assert!(args.contains(&"pcm_s24le".to_string()));
                }
                if matches!(
                    fmt,
                    OutputFormat::Opus | OutputFormat::Mp3 | OutputFormat::M4a
                ) {
                    assert!(!args.contains(&"flac".to_string()));
                    let ar_pos = args.iter().position(|a| a == "-ar").expect("-ar fijado");
                    assert_eq!(args[ar_pos + 1], "48000");
                }
            }
        }
    }

    #[test]
    fn loudnorm_hostile_json_and_replaygain() {
        let hostile_stderr = r#"
[info] random noise {not valid json}
frame= 123 size=N/A
{
	"target_offset" : "0.123456",
	"input_thresh" : "-inf",
	"input_lra" : "12.345678",
	"input_tp" : "0.000000",
	"input_i" : "-24.000000"
}
trailing garbage from ffmpeg
"#;
        let parsed = AudioPipeline::parse_loudnorm_json(hostile_stderr).expect("json valido");
        assert_eq!(parsed.input_i, "-24.000000");
        assert_eq!(parsed.input_tp, "0.000000");
        assert_eq!(parsed.input_thresh, "-inf");

        let (gain, peak) = AudioPipeline::compute_replay_gain_tags(-24.0, 0.0);
        assert_eq!(gain, "+6.00 dB");
        assert_eq!(peak, "1.000000");

        let (gain_silent, peak_silent) =
            AudioPipeline::compute_replay_gain_tags(f64::NEG_INFINITY, f64::NEG_INFINITY);
        assert_eq!(gain_silent, "+0.00 dB");
        assert_eq!(peak_silent, "0.000000");
    }

    #[test]
    fn astats_quality_report() {
        let stderr = r#"
[Parsed_astats_0 @ 0x123] Channel: 1
[Parsed_astats_0 @ 0x123] Peak level dB: -0.01
[Parsed_astats_0 @ 0x123] RMS level dB: -5.20
[Parsed_astats_0 @ 0x123] Number of samples clipped: 14
"#;
        let report = AudioPipeline::parse_astats_output(stderr);
        assert_eq!(report.peak_level_db, Some(-0.01));
        assert_eq!(report.rms_level_db, Some(-5.20));
        assert_eq!(report.clipping_samples, 14);
        assert!(report.has_clipping);
        assert!(report.low_dynamic_range);
    }

    #[test]
    fn conflict_policy_resolution() {
        let dir = tempfile::tempdir().expect("tempdir");
        let base = dir.path().join("song.opus");
        std::fs::write(&base, b"1").expect("write");
        std::fs::write(dir.path().join("song (1).opus"), b"2").expect("write");

        assert!(AudioPipeline::resolve_conflict_path(&base, ConflictPolicy::Skip).is_none());
        assert_eq!(
            AudioPipeline::resolve_conflict_path(&base, ConflictPolicy::Overwrite),
            Some(base.clone())
        );
        assert_eq!(
            AudioPipeline::resolve_conflict_path(&base, ConflictPolicy::RenameAuto),
            Some(dir.path().join("song (2).opus"))
        );
    }

    #[test]
    fn full_matrix_loudnorm_pass2_invariants() {
        let formats = [
            OutputFormat::Opus,
            OutputFormat::M4a,
            OutputFormat::Mp3,
            OutputFormat::Flac,
            OutputFormat::Wav,
        ];
        let qualities = [
            AudioQuality::BestQuality,
            AudioQuality::Lossless,
            AudioQuality::Bitrate(128),
            AudioQuality::Bitrate(320),
            AudioQuality::Vbr(0),
            AudioQuality::Vbr(2),
        ];
        let profiles = [
            LoudnessProfile::Off,
            LoudnessProfile::Streaming,
            LoudnessProfile::Portable,
            LoudnessProfile::Broadcast,
            LoudnessProfile::Club,
            LoudnessProfile::ReplayGain,
        ];
        let source_codecs = [Some("opus"), Some("aac"), Some("flac"), None];

        for src_codec in source_codecs {
            for fmt in formats {
                for qual in qualities {
                    for prof in profiles {
                        let codec = AudioPipeline::resolve_codec_strategy(
                            src_codec,
                            fmt,
                            qual,
                            prof.requires_reencode(),
                        );
                        let args = AudioPipeline::build_ffmpeg_args(
                            Path::new(&format!("out.{}", fmt.extension())),
                            codec,
                            qual,
                            prof.requires_reencode(),
                        );
                        if codec == AudioCodec::Copy {
                            assert!(!args.iter().any(|a| a == "-af"));
                        }
                        if fmt == OutputFormat::Wav && qual == AudioQuality::Lossless {
                            assert!(args.iter().any(|a| a == "pcm_s24le"));
                        }

                        if prof.requires_reencode() {
                            assert_ne!(codec, AudioCodec::Copy);
                            let p2 =
                                AudioPipeline::build_loudnorm_pass2_args(&LoudnormPass2Params {
                                    input_file: Path::new("stage1.flac"),
                                    output_file: Path::new(&format!("out.{}", fmt.extension())),
                                    codec,
                                    quality: qual,
                                    profile: prof,
                                    measured: None,
                                    aresample_filter: None,
                                    target_sample_rate: None,
                                    source_sample_rate: Some(96_000),
                                });
                            let ar_pos = p2.iter().position(|a| a == "-ar").expect("-ar en pass2");
                            let ar_val = &p2[ar_pos + 1];
                            match fmt {
                                OutputFormat::Opus | OutputFormat::M4a | OutputFormat::Mp3 => {
                                    assert_eq!(ar_val, "48000");
                                }
                                OutputFormat::Flac | OutputFormat::Wav => {
                                    assert_eq!(ar_val, "96000");
                                }
                            }
                            if fmt == OutputFormat::Wav && qual == AudioQuality::Lossless {
                                assert!(p2.iter().any(|a| a == "pcm_s24le"));
                            }
                        }
                    }
                }
            }
        }
    }
}

mod stderr {
    use super::*;

    #[test]
    fn empty() {
        let raw = "Output file is empty, nothing was encoded\n-1094995529";
        let msg = AudioPipeline::humanize_stderr(raw);
        assert!(msg.contains("no entregó datos de audio"));
        assert!(msg.contains("Detalle técnico:"));
        assert!(msg.contains("Output file is empty"));
    }

    #[test]
    fn private() {
        let raw = "ERROR: [youtube] dQw4w9WgXcQ: Private video. Sign in if you've been granted access to this video";
        let msg = AudioPipeline::humanize_stderr(raw);
        assert!(msg.contains("privado"));
        assert!(msg.contains("Detalle técnico:"));
    }

    #[test]
    fn age() {
        let raw = "ERROR: [youtube] xyz: Sign in to confirm your age";
        let msg = AudioPipeline::humanize_stderr(raw);
        assert!(msg.contains("restricción de edad"));
    }

    #[test]
    fn network() {
        let raw = "ERROR: unable to download video data: getaddrinfo failed";
        let msg = AudioPipeline::humanize_stderr(raw);
        assert!(msg.contains("conexión de red"));
        assert!(msg.contains("Detalle técnico:"));
    }

    #[test]
    fn raw() {
        let raw = "Error desconocido en codec libopus";
        let msg = AudioPipeline::humanize_stderr(raw);
        assert_eq!(msg, raw);
    }

    #[test]
    fn classify_all_kinds() {
        let forbidden_raw =
            "[youtube] Extracting URL: https://www.youtube.com/watch?v=5dPwBWvmcbQ\n\
[youtube] 5dPwBWvmcbQ: Downloading webpage\n\
[youtube] 5dPwBWvmcbQ: Downloading visionos player API JSON\n\
[youtube] 5dPwBWvmcbQ: Downloading m3u8 information\n\
[info] 5dPwBWvmcbQ: Downloading 1 format(s): 251\n\
ERROR: unable to download video data: HTTP Error 403: Forbidden";

        let local_bin = BinaryLocation::LocalData(PathBuf::from(
            r"C:\Users\Test\AppData\Roaming\audex\bin\yt-dlp.exe",
        ));
        let d403 =
            AudioPipeline::classify_stderr_with_binary("yt-dlp", forbidden_raw, Some(&local_bin));
        assert_eq!(d403.kind, ProcessFailureKind::HttpForbidden403);
        assert_ne!(d403.kind, ProcessFailureKind::NetworkUnreachable);
        assert!(d403.summary.contains("HTTP 403 Forbidden"));
        assert!(d403
            .remediation
            .as_deref()
            .is_some_and(|r| r.contains("yt-dlp.exe") && r.contains("-U")));
        assert!(d403.detail.contains("HTTP Error 403: Forbidden"));
        assert!(!d403.detail.contains("Downloading webpage"));

        let d429 = AudioPipeline::classify_stderr(
            "yt-dlp",
            "ERROR: unable to download: HTTP Error 429: Too Many Requests",
        );
        assert_eq!(d429.kind, ProcessFailureKind::RateLimited429);

        let d_js = AudioPipeline::classify_stderr(
            "yt-dlp",
            "WARNING: [youtube] No supported JavaScript runtime could be found",
        );
        assert_eq!(d_js.kind, ProcessFailureKind::JsRuntimeMissing);

        let d_age = AudioPipeline::classify_stderr("yt-dlp", "ERROR: Sign in to confirm your age");
        assert_eq!(d_age.kind, ProcessFailureKind::AgeRestricted);

        let d_geo = AudioPipeline::classify_stderr(
            "yt-dlp",
            "ERROR: This video is not available in your country",
        );
        assert_eq!(d_geo.kind, ProcessFailureKind::GeoBlocked);

        let d_priv = AudioPipeline::classify_stderr("yt-dlp", "ERROR: Private video");
        assert_eq!(d_priv.kind, ProcessFailureKind::PrivateOrUnavailable);

        let d_404 = AudioPipeline::classify_stderr("yt-dlp", "ERROR: HTTP Error 404: Not Found");
        assert_eq!(d_404.kind, ProcessFailureKind::PrivateOrUnavailable);

        let d_empty = AudioPipeline::classify_stderr("ffmpeg", "Output file is empty");
        assert_eq!(d_empty.kind, ProcessFailureKind::InvalidStream);

        let d_unsup =
            AudioPipeline::classify_stderr("yt-dlp", "ERROR: Unsupported URL: https://x.test");
        assert_eq!(d_unsup.kind, ProcessFailureKind::InvalidStream);

        let d_net = AudioPipeline::classify_stderr(
            "yt-dlp",
            "ERROR: unable to download video data: getaddrinfo failed",
        );
        assert_eq!(d_net.kind, ProcessFailureKind::NetworkUnreachable);

        let d_unk = AudioPipeline::classify_stderr("ffmpeg", "Fallo interno inesperado");
        assert_eq!(d_unk.kind, ProcessFailureKind::Unknown);
        assert!(d_unk.remediation.is_none());
    }
}

mod fixtures {
    pub fn dummy_wav() -> Vec<u8> {
        let pcm_data = vec![0u8; 200];
        let data_len = pcm_data.len() as u32;
        let riff_chunk_size = 36u32 + data_len;

        let mut wav: Vec<u8> = Vec::new();
        wav.extend_from_slice(b"RIFF");
        wav.extend_from_slice(&riff_chunk_size.to_le_bytes());
        wav.extend_from_slice(b"WAVE");
        wav.extend_from_slice(b"fmt ");
        wav.extend_from_slice(&(16u32).to_le_bytes());
        wav.extend_from_slice(&(1u16).to_le_bytes());
        wav.extend_from_slice(&(1u16).to_le_bytes());
        wav.extend_from_slice(&(44100u32).to_le_bytes());
        wav.extend_from_slice(&(88200u32).to_le_bytes());
        wav.extend_from_slice(&(2u16).to_le_bytes());
        wav.extend_from_slice(&(16u16).to_le_bytes());
        wav.extend_from_slice(b"data");
        wav.extend_from_slice(&data_len.to_le_bytes());
        wav.extend_from_slice(&pcm_data);
        wav
    }
}
