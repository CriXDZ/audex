mod args;
mod doctor;
mod wizard;

use std::io::IsTerminal;

use audex_core::{
    AudexEngine, AudexError, AudexErrorDto, DoctorReport, ProcessFailureKind, YtdlpFixAction,
};
use clap::Parser;
use color_eyre::Result;
use console::style;
use tracing_subscriber::{layer::SubscriberExt, util::SubscriberInitExt, EnvFilter};

use args::{Cli, Commands};
use doctor::DoctorCli;
use wizard::{VercelTheme, Wizard};

fn init_tracing(quiet: bool, json_output: bool, verbose: u8) {
    let filter = if quiet || json_output {
        "off"
    } else {
        match verbose {
            0 => "error",
            1 => "info",
            2 => "debug",
            _ => "trace",
        }
    };

    tracing_subscriber::registry()
        .with(EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new(filter)))
        .with(tracing_subscriber::fmt::layer().with_target(false))
        .init();
}

async fn prompt_interactive_doctor_fixes(
    engine: &AudexEngine,
    output_dir: &std::path::Path,
    report: &mut DoctorReport,
) -> Result<bool> {
    let mut updated = false;
    if let Some(ref action) = report.ytdlp_action {
        cliclack::set_theme(VercelTheme);
        let prompt_msg = match action {
            YtdlpFixAction::Install => {
                "¿Deseas descargar automáticamente yt-dlp en la carpeta local?"
            }
            YtdlpFixAction::UpdateLocal(_) => {
                "¿Deseas actualizar yt-dlp en la carpeta local ahora?"
            }
        };
        if cliclack::confirm(prompt_msg)
            .initial_value(true)
            .interact()?
        {
            let fix_msg = engine.apply_ytdlp_fix(action, None).await?;
            println!(
                "{}  {} {}",
                style("│").dim(),
                style("✓").green().bold(),
                fix_msg
            );
            updated = true;
        }
    }

    if report.ffmpeg_missing && cfg!(windows) {
        cliclack::set_theme(VercelTheme);
        if cliclack::confirm("¿Deseas descargar automáticamente FFmpeg en la carpeta local?")
            .initial_value(true)
            .interact()?
        {
            let fix_msg = engine.install_ffmpeg(None).await?;
            println!(
                "{}  {} {}",
                style("│").dim(),
                style("✓").green().bold(),
                fix_msg
            );
            updated = true;
        }
    }

    if updated {
        *report = engine.diagnose_for_dir(Some(output_dir)).await?;
    }
    Ok(updated)
}

async fn run_doctor_command(
    engine: &AudexEngine,
    output_dir: &std::path::Path,
    fix: bool,
    json_output: bool,
) -> Result<()> {
    let mut report = engine.diagnose_for_dir(Some(output_dir)).await?;

    if fix && report.can_auto_repair {
        if !json_output {
            println!(
                "{}  {} Reparando o actualizando dependencias en almacenamiento local...",
                style("│").dim(),
                style("▸").cyan().bold(),
            );
        }
        report = engine.repair_for_dir(Some(output_dir), None).await?;
        if !json_output {
            println!(
                "{}  {} Dependencias locales actualizadas.",
                style("│").dim(),
                style("✓").green().bold(),
            );
        }
    }

    let mut ok = if json_output {
        DoctorCli::print_report_json(&report)
    } else {
        DoctorCli::print_report(&report)
    };

    if !fix
        && !json_output
        && std::io::stdin().is_terminal()
        && prompt_interactive_doctor_fixes(engine, output_dir, &mut report).await?
    {
        ok = DoctorCli::print_report(&report);
    }

    if !ok {
        if !json_output && std::io::stdin().is_terminal() {
            Wizard::pause_on_exit();
        }
        std::process::exit(1);
    }
    Ok(())
}

fn render_error_details(remediation: Option<&str>, detail_text: Option<&str>) {
    let has_detail = detail_text.is_some_and(|d| !d.is_empty());
    if let Some(rem) = remediation {
        let rem_bar = if has_detail {
            style("│").dim()
        } else {
            style("└").dim()
        };
        eprintln!(
            "{}  {} Sugerencia: {}",
            rem_bar,
            style("▸").yellow().bold(),
            style(rem).cyan()
        );
    }
    if let Some(detail) = detail_text.filter(|d| !d.is_empty()) {
        eprintln!(
            "{}  {}",
            style("└").dim(),
            style(format!("Detalle: {}", detail)).dim()
        );
    }
}

fn render_process_failed(
    command: &str,
    proc_code: i32,
    stderr: &str,
    dto: &AudexErrorDto,
    json_output: bool,
    verbose: u8,
) {
    if json_output {
        println!(
            "{}",
            serde_json::json!({
                "event": "error",
                "code": 1,
                "command": command,
                "process_exit_code": proc_code,
                "kind": dto.kind,
                "message": dto.summary,
                "remediation": dto.remediation,
                "retryable": dto.retryable,
                "raw_stderr": stderr,
            })
        );
        return;
    }

    let detail_text = dto.detail.as_deref().filter(|d| !d.is_empty()).map(|d| {
        if verbose > 0 {
            stderr.trim()
        } else {
            d
        }
    });
    let head_bar = if dto.remediation.is_some() || detail_text.is_some() {
        style("│").dim()
    } else {
        style("└").dim()
    };
    eprintln!(
        "{}  {} Error [{} · código {}]: {}",
        head_bar,
        style("■").red().bold(),
        command,
        proc_code,
        style(&dto.summary).red()
    );
    render_error_details(dto.remediation.as_deref(), detail_text);
}

fn render_audex_error(dto: &AudexErrorDto, json_output: bool) {
    if json_output {
        println!(
            "{}",
            serde_json::json!({
                "event": "error",
                "code": 1,
                "kind": dto.kind,
                "message": dto.summary,
                "remediation": dto.remediation,
                "retryable": dto.retryable,
                "raw_stderr": "",
            })
        );
        return;
    }

    let detail_text = dto.detail.as_deref().filter(|d| !d.is_empty());
    let head_bar = if dto.remediation.is_some() || detail_text.is_some() {
        style("│").dim()
    } else {
        style("└").dim()
    };
    eprintln!(
        "{}  {} Error: {}",
        head_bar,
        style("■").red().bold(),
        style(&dto.summary).red()
    );
    render_error_details(dto.remediation.as_deref(), detail_text);
}

fn handle_run_error(err: color_eyre::Report, json_output: bool, verbose: u8) -> ! {
    match err.downcast_ref::<AudexError>() {
        Some(AudexError::Aborted) => {
            if json_output {
                println!(
                    "{}",
                    serde_json::json!({
                        "event": "error",
                        "code": 130,
                        "kind": "aborted",
                        "message": "Operación cancelada por el usuario.",
                        "remediation": serde_json::Value::Null,
                        "raw_stderr": "",
                    })
                );
            } else {
                eprintln!(
                    "{}  {} Operación cancelada por el usuario.",
                    style("└").dim(),
                    style("■").red()
                );
            }
            std::process::exit(130);
        }
        Some(
            audex_err @ AudexError::ProcessFailed {
                command,
                exit_code: proc_code,
                stderr,
            },
        ) => {
            let dto = AudexErrorDto::from(audex_err);
            render_process_failed(command, *proc_code, stderr, &dto, json_output, verbose);
            if json_output {
                std::process::exit(1);
            }
        }
        Some(audex_err) => {
            let dto = AudexErrorDto::from(audex_err);
            render_audex_error(&dto, json_output);
            if json_output {
                std::process::exit(1);
            }
        }
        None => {
            let msg = format!("{:#}", err);
            if json_output {
                println!(
                    "{}",
                    serde_json::json!({
                        "event": "error",
                        "code": 1,
                        "kind": ProcessFailureKind::Unknown,
                        "message": msg,
                        "remediation": serde_json::Value::Null,
                        "raw_stderr": "",
                    })
                );
                std::process::exit(1);
            }
            eprintln!(
                "{}  {} Error: {}",
                style("└").dim(),
                style("■").red().bold(),
                style(&msg).red()
            );
        }
    }

    if std::io::stdin().is_terminal() {
        Wizard::pause_on_exit();
    }
    std::process::exit(1);
}

#[tokio::main]
async fn main() -> Result<()> {
    color_eyre::install()?;

    #[cfg(windows)]
    init_windows_terminal();

    let cli = Cli::parse();
    let quiet = cli.quiet;
    let json_output = cli.json;
    let verbose = cli.verbose;

    init_tracing(quiet, json_output, verbose);

    let engine = AudexEngine::new();
    let command = cli.command.clone();
    let run_res = match command {
        Some(Commands::Doctor { fix }) => {
            run_doctor_command(&engine, &cli.output_dir, fix, json_output).await
        }
        Some(Commands::Convert { url }) => {
            let mut local_cli = cli;
            if url.is_some() {
                local_cli.url = url;
            }
            let options = Wizard::prompt_missing_options(&local_cli)?;
            Wizard::run_pipeline_with_progress(&engine, options, quiet, json_output)
                .await
                .map(|_| ())
        }
        None => {
            let options = Wizard::prompt_missing_options(&cli)?;
            Wizard::run_pipeline_with_progress(&engine, options, quiet, json_output)
                .await
                .map(|_| ())
        }
    };

    if let Err(err) = run_res {
        handle_run_error(err, json_output, verbose);
    }

    Ok(())
}

#[cfg(windows)]
fn init_windows_terminal() {
    // SAFETY: Las funciones Win32 de consola son seguras de llamar desde el hilo
    // principal bajo las siguientes garantías:
    // - GetStdHandle retorna un handle válido o INVALID_HANDLE_VALUE; nunca produce UB.
    // - El guard `!handle.is_null() && handle != INVALID_HANDLE_VALUE` protege toda
    //   llamada subsiguiente sobre el handle.
    // - GetConsoleMode solo escribe en `mode` si el handle referencia una consola real;
    //   si falla, `mode` queda en 0 y SetConsoleMode no es invocado.
    // - SetConsoleMode es idempotente y no produce UB con los flags definidos por
    //   ENABLE_VIRTUAL_TERMINAL_PROCESSING.
    unsafe {
        use windows_sys::Win32::System::Console::{
            GetConsoleMode, GetStdHandle, SetConsoleMode, SetConsoleOutputCP,
            ENABLE_VIRTUAL_TERMINAL_PROCESSING, STD_ERROR_HANDLE, STD_OUTPUT_HANDLE,
        };

        SetConsoleOutputCP(65001);

        for handle_id in [STD_OUTPUT_HANDLE, STD_ERROR_HANDLE] {
            let handle = GetStdHandle(handle_id);
            if !handle.is_null() && handle != windows_sys::Win32::Foundation::INVALID_HANDLE_VALUE {
                let mut mode: u32 = 0;
                if GetConsoleMode(handle, &mut mode) != 0 {
                    let _ = SetConsoleMode(handle, mode | ENABLE_VIRTUAL_TERMINAL_PROCESSING);
                }
            }
        }
    }
}
