use assert_cmd::Command;
use predicates::prelude::*;

mod info {
    use super::*;

    #[test]
    fn help() {
        let mut cmd = Command::cargo_bin("audex").expect("binario audex no encontrado");
        cmd.arg("--help");

        cmd.assert()
            .success()
            .stdout(predicate::str::contains(
                "motor de terminal de alto rendimiento",
            ))
            .stdout(predicate::str::contains("convert"))
            .stdout(predicate::str::contains("doctor"))
            .stdout(predicate::str::contains("--normalize"))
            .stdout(predicate::str::contains("--quiet"));
    }

    #[test]
    fn version() {
        let mut cmd = Command::cargo_bin("audex").expect("binario audex no encontrado");
        cmd.arg("--version");

        cmd.assert()
            .success()
            .stdout(predicate::str::contains("audex"));
    }

    #[test]
    fn doctor() {
        let mut cmd = Command::cargo_bin("audex").expect("binario audex no encontrado");
        cmd.arg("doctor");

        cmd.assert()
            .stdout(predicate::str::contains("AUDEX DOCTOR"))
            .stdout(predicate::str::contains("Diagnóstico del Sistema"))
            .stdout(predicate::str::contains("FFmpeg"))
            .stdout(predicate::str::contains("yt-dlp"))
            .stdout(predicate::str::contains("Entorno"));
    }

    #[test]
    fn doctor_json() {
        let mut cmd = Command::cargo_bin("audex").expect("binario audex no encontrado");
        cmd.args(["doctor", "--json"]);

        let output = cmd.output().expect("ejecucion de doctor --json");
        let stdout = String::from_utf8_lossy(&output.stdout);
        let parsed: serde_json::Value =
            serde_json::from_str(stdout.trim()).expect("salida JSON valida");
        assert!(parsed.get("ready").and_then(|v| v.as_bool()).is_some());
        assert!(parsed.get("status").and_then(|v| v.as_str()).is_some());
        assert!(parsed.get("tools").and_then(|v| v.as_array()).is_some());
    }

    #[test]
    fn doctor_help_fix() {
        let mut cmd = Command::cargo_bin("audex").expect("binario audex no encontrado");
        cmd.args(["doctor", "--help"]);

        cmd.assert()
            .success()
            .stdout(predicate::str::contains("--fix"));
    }
}

mod url {
    use super::*;

    #[test]
    fn empty() {
        let mut cmd = Command::cargo_bin("audex").expect("binario");
        cmd.args(["--url", "   "]);
        cmd.assert()
            .code(2)
            .stderr(predicate::str::contains("URL no puede estar vacía"));
    }

    #[test]
    fn schemes() {
        let mut cmd_ftp = Command::cargo_bin("audex").expect("binario");
        cmd_ftp.args(["--url", "ftp://example.com/audio.mp3"]);
        cmd_ftp
            .assert()
            .code(2)
            .stderr(predicate::str::contains("Esquema de URL no soportado"));

        let mut cmd_file = Command::cargo_bin("audex").expect("binario");
        cmd_file.args(["--url", "file:///C:/secret.mp3"]);
        cmd_file
            .assert()
            .code(2)
            .stderr(predicate::str::contains("Esquema de URL no soportado"));
    }

    #[test]
    fn malformed() {
        let mut cmd = Command::cargo_bin("audex").expect("binario");
        cmd.args(["--url", "ht!tp://:::invalid"]);
        cmd.assert()
            .code(2)
            .stderr(predicate::str::contains("URL inválida o malformada"));
    }

    #[test]
    fn youtube_sanitization() {
        let mut cmd = Command::cargo_bin("audex").expect("binario");
        cmd.args([
            "--url",
            "https://www.youtube.com/watch?v=dQw4w9WgXcQ&list=PL12345&index=2&start_radio=1&si=tracking_id&t=42",
            "--output-dir",
            "NUL",
        ]);
        let output = cmd.output().expect("ejecucion exitosa");
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert!(!stderr.contains("URL inválida o malformada"));
        assert!(stderr.contains("nombre reservado de dispositivo del sistema"));

        let mut cmd_music = Command::cargo_bin("audex").expect("binario");
        cmd_music.args([
            "--url",
            "https://music.youtube.com/watch?v=dQw4w9WgXcQ&list=RDCLAK5uy&start_radio=1",
            "--output-dir",
            "NUL",
        ]);
        let output_music = cmd_music.output().expect("ejecucion exitosa");
        let stderr_music = String::from_utf8_lossy(&output_music.stderr);
        assert!(!stderr_music.contains("URL inválida o malformada"));
        assert!(stderr_music.contains("nombre reservado de dispositivo del sistema"));
    }
}

mod path {
    use super::*;

    #[test]
    fn traversal() {
        let mut cmd = Command::cargo_bin("audex").expect("binario");
        cmd.args([
            "--url",
            "https://youtube.com/watch?v=123",
            "--output-dir",
            "../../etc",
        ]);
        cmd.assert().code(2).stderr(predicate::str::contains(
            "Path traversal ('..') no permitido",
        ));
    }

    #[test]
    fn reserved() {
        let mut cmd = Command::cargo_bin("audex").expect("binario");
        cmd.args([
            "--url",
            "https://youtube.com/watch?v=123",
            "--output-dir",
            "NUL",
        ]);
        cmd.assert().code(2).stderr(predicate::str::contains(
            "nombre reservado de dispositivo del sistema",
        ));
    }

    #[test]
    fn characters() {
        let mut cmd = Command::cargo_bin("audex").expect("binario");
        cmd.args([
            "--url",
            "https://youtube.com/watch?v=123",
            "--output-dir",
            "bad<dir>name",
        ]);
        cmd.assert().code(2).stderr(predicate::str::contains(
            "Ruta contiene caracteres no permitidos",
        ));
    }
}

mod flags {
    use super::*;

    #[test]
    fn quiet() {
        let mut cmd = Command::cargo_bin("audex").expect("binario");
        cmd.args(["--quiet", "-v"]);

        cmd.assert()
            .code(2)
            .stderr(predicate::str::contains("cannot be used with"));
    }

    #[test]
    fn unknown() {
        let mut cmd = Command::cargo_bin("audex").expect("binario");
        cmd.arg("--invalid-flag-xyz");

        cmd.assert().code(2).stderr(predicate::str::contains(
            "unexpected argument '--invalid-flag-xyz'",
        ));
    }

    #[test]
    fn non_interactive() {
        let mut cmd = Command::cargo_bin("audex").expect("binario");
        let assert = cmd.assert().failure();
        assert.stderr(
            predicate::str::contains("terminal no interactiva")
                .or(predicate::str::contains("se requiere especificar --url")),
        );
    }

    #[test]
    fn bitrate_required_for_quality_bitrate() {
        let mut cmd = Command::cargo_bin("audex").expect("binario");
        cmd.args([
            "--url",
            "https://example.com/audio.mp3",
            "--quality",
            "bitrate",
        ]);
        cmd.assert()
            .code(2)
            .stderr(predicate::str::contains("--bitrate"));
    }

    #[test]
    fn new_cli_flags_in_help() {
        let mut cmd = Command::cargo_bin("audex").expect("binario");
        cmd.arg("--help");
        cmd.assert()
            .success()
            .stdout(predicate::str::contains("--cookies"))
            .stdout(predicate::str::contains("--overwrite"))
            .stdout(predicate::str::contains("--conflict"))
            .stdout(predicate::str::contains("--loudness-profile"))
            .stdout(predicate::str::contains("--target-lufs"))
            .stdout(predicate::str::contains("--replay-gain"))
            .stdout(predicate::str::contains("--analyze"))
            .stdout(predicate::str::contains("--json"));
    }

    #[test]
    fn json_conflicts_with_quiet() {
        let mut cmd = Command::cargo_bin("audex").expect("binario");
        cmd.args(["--json", "--quiet"]);
        cmd.assert()
            .code(2)
            .stderr(predicate::str::contains("cannot be used with"));
    }

    #[test]
    fn replay_gain_conflicts_with_loudness_profile() {
        let mut cmd = Command::cargo_bin("audex").expect("binario");
        cmd.args([
            "--url",
            "https://example.com/audio.mp3",
            "--replay-gain",
            "--loudness-profile",
            "club",
        ]);
        cmd.assert()
            .code(2)
            .stderr(predicate::str::contains("cannot be used with"));
    }

    #[test]
    fn hostile_bitrate_and_url_and_long_dir_rejected() {
        for bad_bitrate in ["0", "31", "9999"] {
            let mut cmd = Command::cargo_bin("audex").expect("binario");
            cmd.args([
                "--url",
                "https://example.com/audio.mp3",
                "--quality",
                "bitrate",
                "--bitrate",
                bad_bitrate,
            ]);
            cmd.assert()
                .code(2)
                .stderr(predicate::str::contains("32 y 1411"));
        }

        let mut cmd_exec = Command::cargo_bin("audex").expect("binario");
        cmd_exec.args(["--url", "--exec=calc"]);
        cmd_exec
            .assert()
            .code(2)
            .stderr(predicate::str::contains("no puede comenzar con '-'"));

        let long_dir = "a".repeat(265);
        let mut cmd_dir = Command::cargo_bin("audex").expect("binario");
        cmd_dir.args([
            "--url",
            "https://example.com/audio.mp3",
            "--output-dir",
            &long_dir,
        ]);
        cmd_dir
            .assert()
            .code(2)
            .stderr(predicate::str::contains("240 caracteres"));

        for bad_suffix_dir in ["bad_dir.", "bad_dir "] {
            let mut cmd_suffix = Command::cargo_bin("audex").expect("binario");
            cmd_suffix.args([
                "--url",
                "https://example.com/audio.mp3",
                "--output-dir",
                bad_suffix_dir,
            ]);
            cmd_suffix
                .assert()
                .code(2)
                .stderr(predicate::str::contains("espacio o punto"));
        }

        let mut cmd_ctrl = Command::cargo_bin("audex").expect("binario");
        cmd_ctrl.args(["--url", "https://example.com/audio.mp3\r\n"]);
        cmd_ctrl
            .assert()
            .code(2)
            .stderr(predicate::str::contains("caracteres de control"));
    }
}
