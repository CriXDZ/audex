use audex_core::{
    AudexEngine, AudioQuality, AudioQualityReport, ConflictPolicy, LoudnessProfile, OutputFormat,
    PipelineOptions, PipelineProgress, TrackMetadata,
};
use cliclack::{intro, select, set_theme, Theme, ThemeState};
use color_eyre::eyre::eyre;
use color_eyre::Result;
use console::{style, Style};
use indicatif::{ProgressBar, ProgressStyle};
use std::io::IsTerminal;
use std::path::PathBuf;
use std::time::Instant;
use tokio::sync::mpsc;

use crate::args::{Cli, CliLoudnessProfile, CliQuality};

pub(crate) struct VercelTheme;

impl Theme for VercelTheme {
    fn bar_color(&self, state: &ThemeState) -> Style {
        match state {
            ThemeState::Active => Style::new().dim(),
            ThemeState::Cancel => Style::new().red(),
            ThemeState::Submit => Style::new().dim(),
            ThemeState::Error(_) => Style::new().yellow(),
        }
    }

    fn state_symbol_color(&self, state: &ThemeState) -> Style {
        match state {
            ThemeState::Submit => Style::new().green(),
            ThemeState::Active => Style::new().cyan(),
            ThemeState::Cancel => Style::new().red(),
            ThemeState::Error(_) => Style::new().yellow(),
        }
    }

    fn state_symbol(&self, state: &ThemeState) -> String {
        let color = self.state_symbol_color(state);
        match state {
            ThemeState::Active => color.apply_to("◇"),
            ThemeState::Cancel => color.apply_to("■"),
            ThemeState::Submit => color.apply_to("◆"),
            ThemeState::Error(_) => color.apply_to("▲"),
        }
        .to_string()
    }

    fn radio_symbol(&self, state: &ThemeState, selected: bool) -> String {
        match state {
            ThemeState::Active if selected => style("●").green().to_string(),
            ThemeState::Active => style("○").dim().to_string(),
            _ => String::new(),
        }
    }

    fn checkbox_symbol(&self, state: &ThemeState, selected: bool, active: bool) -> String {
        match state {
            ThemeState::Active | ThemeState::Error(_) => {
                if selected {
                    style("◼").green().to_string()
                } else if active {
                    style("◻").cyan().to_string()
                } else {
                    style("◻").dim().to_string()
                }
            }
            _ => String::new(),
        }
    }

    fn remark_symbol(&self) -> String {
        self.bar_color(&ThemeState::Submit)
            .apply_to("├")
            .to_string()
    }

    fn info_symbol(&self) -> String {
        style("●").cyan().to_string()
    }

    fn warning_symbol(&self) -> String {
        style("▲").yellow().to_string()
    }

    fn error_symbol(&self) -> String {
        style("■").red().to_string()
    }

    fn active_symbol(&self) -> String {
        style("◆").green().to_string()
    }

    fn submit_symbol(&self) -> String {
        style("◆").green().to_string()
    }

    fn format_intro(&self, title: &str) -> String {
        let color = self.bar_color(&ThemeState::Submit);
        format!(
            "{start_bar}  {title}\n{bar}\n",
            start_bar = color.apply_to("┌"),
            bar = color.apply_to("│"),
        )
    }

    fn format_outro(&self, message: &str) -> String {
        let color = self.bar_color(&ThemeState::Submit);
        format!("{bar_end}  {message}\n", bar_end = color.apply_to("└"))
    }

    fn format_outro_cancel(&self, message: &str) -> String {
        let color = self.bar_color(&ThemeState::Submit);
        format!(
            "{bar}  {message}\n",
            bar = color.apply_to("└"),
            message = style(message).red()
        )
    }

    fn format_header(&self, state: &ThemeState, prompt: &str) -> String {
        let mut lines = vec![];
        for (i, line) in prompt.lines().enumerate() {
            if i == 0 {
                lines.push(format!(
                    "{state_symbol}  {line}\n",
                    state_symbol = self.state_symbol(state)
                ));
            } else {
                lines.push(format!(
                    "{bar}  {line}\n",
                    bar = self.bar_color(state).apply_to("│")
                ));
            }
        }
        lines.join("")
    }

    fn format_footer(&self, state: &ThemeState) -> String {
        self.format_footer_with_message(state, "")
    }

    fn format_footer_with_message(&self, state: &ThemeState, message: &str) -> String {
        format!(
            "{}\n",
            self.bar_color(state).apply_to(match state {
                ThemeState::Active => format!("└  {message}"),
                ThemeState::Cancel => "└  Operación cancelada.".to_string(),
                ThemeState::Submit => "│".to_string(),
                ThemeState::Error(err) => format!("└  {err}"),
            })
        )
    }

    fn format_footer_for_autocomplete(&self, state: &ThemeState, message: &str) -> String {
        self.format_footer_with_message(state, message)
    }

    fn format_input(&self, state: &ThemeState, cursor: &cliclack::StringCursor) -> String {
        let new_style = &self.input_style(state);
        let mut input = match state {
            ThemeState::Active | ThemeState::Error(_) => self.cursor_with_style(cursor, new_style),
            _ => cursor.to_string(),
        };
        if input.ends_with('\n') {
            input.push('\n');
        }
        input.lines().fold(String::new(), |acc, line| {
            format!(
                "{acc}{bar}  {line}\n",
                bar = self.bar_color(state).apply_to("│"),
                line = new_style.apply_to(line)
            )
        })
    }

    fn format_placeholder(&self, state: &ThemeState, cursor: &cliclack::StringCursor) -> String {
        let new_style = &self.placeholder_style(state);
        let placeholder = match state {
            ThemeState::Active | ThemeState::Error(_) => self.cursor_with_style(cursor, new_style),
            ThemeState::Cancel => String::new(),
            _ => cursor.to_string(),
        };
        placeholder.lines().fold(String::new(), |acc, line| {
            format!(
                "{acc}{bar}  {line}\n",
                bar = self.bar_color(state).apply_to("│"),
                line = new_style.apply_to(line)
            )
        })
    }

    fn radio_item(&self, state: &ThemeState, selected: bool, label: &str, hint: &str) -> String {
        match state {
            ThemeState::Cancel | ThemeState::Submit if !selected => return String::new(),
            _ => {}
        }

        let input_style = &self.input_style(state);
        let inactive_style = &self.placeholder_style(state);

        let label_styled = if selected {
            input_style.apply_to(label)
        } else {
            inactive_style.apply_to(label)
        }
        .to_string();

        let hint_styled = match state {
            ThemeState::Active | ThemeState::Error(_) if !hint.is_empty() && selected => {
                inactive_style.apply_to(format!("({})", hint)).to_string()
            }
            _ => String::new(),
        };

        let (pointer, radio) = if selected {
            (
                style("❯").cyan().to_string(),
                style("●").green().to_string(),
            )
        } else {
            (" ".to_string(), style("○").dim().to_string())
        };

        format!(
            "{pointer} {radio} {label_styled}{space}{hint_styled}",
            space = if hint_styled.is_empty() { "" } else { " " }
        )
    }

    fn format_select_item(
        &self,
        state: &ThemeState,
        selected: bool,
        label: &str,
        hint: &str,
    ) -> String {
        match state {
            ThemeState::Cancel | ThemeState::Submit if !selected => return String::new(),
            _ => {}
        }

        format!(
            "{bar}  {radio_item}\n",
            bar = self.bar_color(state).apply_to("│"),
            radio_item = self.radio_item(state, selected, label, hint)
        )
    }

    fn spinner_chars(&self) -> String {
        "⠋⠙⠹⠸⠼⠴⠦⠧⠇⠏".to_string()
    }

    fn format_note_with_symbol(
        &self,
        is_outro: bool,
        symbol: &str,
        prompt: &str,
        message: &str,
    ) -> String {
        let bar_color = self.bar_color(&ThemeState::Submit);
        let text_color = self.input_style(&ThemeState::Submit);

        let symbol = if is_outro {
            bar_color.apply_to("├").to_string()
        } else {
            symbol.to_string()
        };

        let prompt_lines: Vec<&str> = prompt.lines().collect();
        let message_formatted = if prompt.is_empty() {
            message.to_string() + "\n"
        } else {
            format!("\n{message}\n")
        };

        let last_header_line = prompt_lines
            .last()
            .map(|l| format!("  {l} "))
            .unwrap_or_default();

        let width = message_formatted
            .split('\n')
            .fold(0usize, |acc, line| {
                (console::measure_text_width(line) + 2).max(acc)
            })
            .max(console::measure_text_width(&last_header_line));

        let mut header = prompt_lines
            .iter()
            .take(prompt_lines.len().saturating_sub(1))
            .enumerate()
            .map(|(i, line)| {
                if i == 0 {
                    format!("{symbol}  {line}\n")
                } else {
                    format!("{bar}  {line}\n", bar = bar_color.apply_to("│"))
                }
            })
            .collect::<String>();

        let left_symbol = if prompt_lines.len() > 1 {
            bar_color.apply_to("│").to_string()
        } else {
            symbol
        };

        let pad_len = 2 + width.saturating_sub(console::measure_text_width(&last_header_line));
        header.push_str(&format!(
            "{left_symbol}{last_header_line}{horizontal_bar}{corner}\n",
            horizontal_bar = bar_color.apply_to("─".repeat(pad_len)),
            corner = bar_color.apply_to("┐"),
        ));

        let body = message_formatted
            .lines()
            .map(|line| {
                let text_len = console::measure_text_width(line);
                let spaces = " ".repeat(width.saturating_sub(text_len));
                format!(
                    "{bar}  {line}{spaces}{bar}\n",
                    bar = bar_color.apply_to("│"),
                    line = text_color.apply_to(line)
                )
            })
            .collect::<String>();

        let footer = if is_outro {
            bar_color
                .apply_to(format!("└{}┘\n", "─".repeat(width + 2)))
                .to_string()
        } else {
            bar_color
                .apply_to(format!("├{}┘\n│\n", "─".repeat(width + 2)))
                .to_string()
        };

        header + &body + &footer
    }
}

struct ProgressViewState {
    output_format: OutputFormat,
    format_label: String,
    quality_text: String,
    loudness_profile: LoudnessProfile,
    loudness_text: String,
    normalize_active: bool,
    quiet: bool,
    json_output: bool,
    pipeline_start: Instant,
    source_codec: Option<String>,
    quality_report: Option<AudioQualityReport>,
    stream_bytes: u64,
    stream_tick: Instant,
}

pub struct Wizard;

impl Wizard {
    pub fn prompt_missing_options(cli: &Cli) -> Result<PipelineOptions> {
        let is_interactive = std::io::stdin().is_terminal() && !cli.json;

        if is_interactive {
            set_theme(VercelTheme);
            intro(format!(
                "{}  {} • {}",
                style("AUDEX").bold(),
                style(format!("v{}", env!("CARGO_PKG_VERSION"))).dim(),
                style("Motor de Audio de Alta Fidelidad").dim()
            ))?;
        }

        let url = Self::prompt_url(cli, is_interactive)?;
        let format = Self::prompt_format(cli, is_interactive)?;
        let quality = Self::prompt_quality(cli, is_interactive)?;
        let loudness_profile = Self::prompt_loudness(cli, is_interactive)?;

        let conflict_policy = if cli.overwrite {
            ConflictPolicy::Overwrite
        } else if let Some(policy) = cli.conflict {
            policy.into()
        } else {
            ConflictPolicy::RenameAuto
        };

        let mut opts = PipelineOptions::new(url, &cli.output_dir);
        opts.output_format = format;
        opts.audio_quality = quality;
        opts.normalize_loudness = loudness_profile.requires_reencode();
        opts.loudness_profile = loudness_profile;
        opts.custom_filename = cli.name.clone();
        opts.cookies_path = cli.cookies.clone();
        opts.conflict_policy = conflict_policy;
        opts.split_chapters = cli.chapters;
        opts.analyze_quality = cli.analyze;

        Ok(opts)
    }

    fn prompt_url(cli: &Cli, is_interactive: bool) -> Result<String> {
        if let Some(ref u) = cli.url {
            if !u.trim().is_empty() {
                return Ok(u.clone());
            }
        }
        if !is_interactive {
            return Err(eyre!(
                "Entorno de terminal no interactiva detectado: se requiere especificar --url directamente por argumento de línea de comandos"
            ));
        }
        let input_url: String = cliclack::input("Ingrese la URL o recurso multimedia a procesar:")
            .placeholder("https://...")
            .validate(|input: &String| audex_core::validate_url(input).map(|_| ()))
            .interact()?;
        audex_core::validate_url(&input_url).map_err(|e| eyre!(e))
    }

    fn prompt_format(cli: &Cli, is_interactive: bool) -> Result<OutputFormat> {
        if let Some(f) = cli.format {
            return Ok(f.into());
        }
        if !is_interactive {
            return Ok(OutputFormat::Opus);
        }
        let chosen = select("Selecciona cómo deseas guardar el audio:")
            .item(
                OutputFormat::Opus,
                format!(
                    "{:<18} ▸  Copia directa nativa 1:1 (Recomendado)",
                    "Opus (Smart)"
                ),
                "",
            )
            .item(
                OutputFormat::M4a,
                format!(
                    "{:<18} ▸  Dispositivos móviles y escritorio (AAC)",
                    "M4A (AAC)"
                ),
                "",
            )
            .item(
                OutputFormat::Mp3,
                format!(
                    "{:<18} ▸  Máxima compatibilidad (VBR V0)",
                    "MP3 (Universal)"
                ),
                "",
            )
            .item(
                OutputFormat::Flac,
                format!("{:<18} ▸  Calidad sin pérdida (Lossless)", "FLAC (Estudio)"),
                "",
            )
            .item(
                OutputFormat::Wav,
                format!(
                    "{:<18} ▸  Audio sin procesar ni comprimir",
                    "WAV (PCM Crudo)"
                ),
                "",
            )
            .interact()?;
        Ok(chosen)
    }

    fn prompt_quality(cli: &Cli, is_interactive: bool) -> Result<AudioQuality> {
        if let Some(q) = cli.quality {
            return Ok(q.to_core_quality(cli.bitrate));
        }
        if !is_interactive {
            return Ok(AudioQuality::BestQuality);
        }
        let chosen_quality = select("Selecciona el perfil de calidad:")
            .item(
                CliQuality::Best,
                "Best / Smart Remux (Recomendado)",
                "Copia directa o máxima eficiencia",
            )
            .item(CliQuality::Lossless, "Lossless", "Codificación sin pérdida")
            .item(
                CliQuality::Vbr0,
                "VBR0",
                "Máxima calidad variable (~245 kbps)",
            )
            .item(
                CliQuality::Bitrate,
                "Bitrate personalizado",
                "Especificar kbps manualmente",
            )
            .interact()?;

        if chosen_quality != CliQuality::Bitrate {
            return Ok(chosen_quality.to_core_quality(cli.bitrate));
        }

        let kbps_str: String = cliclack::input("Bitrate objetivo en kbps:")
            .default_input("192")
            .validate(|input: &String| audex_core::validate_bitrate_kbps(input).map(|_| ()))
            .interact()?;
        let kbps = audex_core::validate_bitrate_kbps(&kbps_str).map_err(|e| eyre!(e))?;
        Ok(AudioQuality::Bitrate(kbps))
    }

    fn prompt_loudness(cli: &Cli, is_interactive: bool) -> Result<LoudnessProfile> {
        if cli.replay_gain {
            return Ok(LoudnessProfile::ReplayGain);
        }
        if let Some(target_lufs) = cli.target_lufs {
            return Ok(LoudnessProfile::Custom {
                target_lufs,
                true_peak: -1.5,
            });
        }
        if let Some(profile) = cli.loudness_profile {
            return Ok(profile.into());
        }
        if cli.normalize {
            return Ok(LoudnessProfile::Portable);
        }
        if !is_interactive {
            return Ok(LoudnessProfile::Off);
        }
        let chosen = select("Selecciona el perfil de normalización acústica (EBU R128):")
            .item(
                CliLoudnessProfile::Off,
                "Desactivada",
                "Preservar dinámica y volumen original",
            )
            .item(
                CliLoudnessProfile::ReplayGain,
                "ReplayGain 2.0 (Bit-Exact)",
                "Sin recodificar: escribe tags REPLAYGAIN_TRACK_*",
            )
            .item(
                CliLoudnessProfile::Streaming,
                "Streaming (-14 LUFS)",
                "Estándar de distribución digital (-14 LUFS)",
            )
            .item(
                CliLoudnessProfile::Portable,
                "Portátil (-16 LUFS)",
                "Equilibrio óptimo para auriculares y móvil",
            )
            .item(
                CliLoudnessProfile::Broadcast,
                "Broadcast (-23 LUFS)",
                "Estándar EBU R128 de radiodifusión",
            )
            .item(
                CliLoudnessProfile::Club,
                "Club / DJ (-10.5 LUFS)",
                "Alta energía con limitador look-ahead -1.0 dBTP",
            )
            .interact()?;
        Ok(chosen.into())
    }

    pub async fn run_pipeline_with_progress(
        engine: &AudexEngine,
        options: PipelineOptions,
        quiet: bool,
        json_output: bool,
    ) -> Result<PathBuf> {
        let is_interactive = std::io::stdin().is_terminal() && !json_output;
        let hide_ui = quiet || json_output;
        let (tx, mut rx) = mpsc::channel::<PipelineProgress>(32);

        let (pb, tick_task) = Self::create_progress_spinner(hide_ui)?;

        let output_format = options.output_format;
        let audio_quality = options.audio_quality;
        let loudness_profile = options.effective_loudness_profile();
        let cancel_token = options.cancel_token.clone();
        let pipeline_start = Instant::now();

        let signal_token = cancel_token.clone();
        let signal_task = tokio::spawn(async move {
            if tokio::signal::ctrl_c().await.is_ok() {
                signal_token.cancel();
            }
        });

        let engine_clone = engine.clone();
        let cancel_clone = cancel_token.clone();
        let pipeline_handle =
            tokio::spawn(async move { engine_clone.process(options, tx, cancel_clone).await });

        let mut ctx = ProgressViewState {
            output_format,
            format_label: output_format.to_string(),
            quality_text: Self::quality_label(audio_quality),
            loudness_profile,
            loudness_text: Self::loudness_label(loudness_profile),
            normalize_active: loudness_profile.is_enabled(),
            quiet,
            json_output,
            pipeline_start,
            source_codec: None,
            quality_report: None,
            stream_bytes: 0,
            stream_tick: Instant::now(),
        };

        while let Some(evt) = rx.recv().await {
            Self::handle_progress_event(&pb, &mut ctx, evt);
        }

        signal_task.abort();
        if let Some(handle) = tick_task {
            handle.abort();
        }

        let join_res = pipeline_handle.await;
        match join_res {
            Ok(Ok(output)) => {
                if is_interactive {
                    Self::pause_on_exit();
                }
                Ok(output.output_path)
            }
            Ok(Err(e)) => {
                if !hide_ui {
                    pb.finish_and_clear();
                }
                Err(e.into())
            }
            Err(join_err) => {
                if !hide_ui {
                    pb.finish_and_clear();
                }
                Err(join_err.into())
            }
        }
    }

    fn handle_progress_event(pb: &ProgressBar, ctx: &mut ProgressViewState, evt: PipelineProgress) {
        match evt {
            PipelineProgress::Starting { url } => {
                if ctx.json_output {
                    println!("{}", serde_json::json!({ "event": "starting", "url": url }));
                } else if !ctx.quiet {
                    pb.set_message("Conectando y leyendo metadatos...");
                }
            }
            PipelineProgress::MetadataExtracted(meta) => {
                ctx.source_codec = meta.source_codec.clone();
                if ctx.json_output {
                    println!(
                        "{}",
                        serde_json::json!({
                            "event": "metadata",
                            "title": meta.title,
                            "artist": meta.artist,
                            "source_codec": meta.source_codec,
                            "source_bitrate_kbps": meta.source_bitrate_kbps,
                            "is_lossy_source": meta.is_lossy_source,
                        })
                    );
                } else if !ctx.quiet {
                    Self::render_lossy_warning(pb, &meta, ctx.output_format);
                    pb.set_message("Descargando stream (  0.00 MiB ·  0.00 MiB/s)");
                }
            }
            PipelineProgress::StreamingBytes(bytes) => {
                let elapsed = ctx.stream_tick.elapsed().as_secs_f64();
                let speed = if elapsed > 0.0 {
                    (bytes.saturating_sub(ctx.stream_bytes) as f64 / elapsed) as u64
                } else {
                    0
                };
                if ctx.json_output {
                    println!(
                        "{}",
                        serde_json::json!({
                            "event": "streaming",
                            "bytes": bytes,
                            "bytes_per_sec": speed,
                        })
                    );
                } else if !ctx.quiet {
                    let mib = bytes as f64 / (1024.0 * 1024.0);
                    let speed_mib = speed as f64 / (1024.0 * 1024.0);
                    pb.set_message(format!(
                        "Descargando stream ({:>6.2} MiB · {:>5.2} MiB/s)",
                        mib, speed_mib
                    ));
                }
                ctx.stream_bytes = bytes;
                ctx.stream_tick = Instant::now();
            }
            PipelineProgress::NormalizingLoudness { pass } => {
                if ctx.json_output {
                    println!(
                        "{}",
                        serde_json::json!({ "event": "normalizing", "pass": pass })
                    );
                } else if !ctx.quiet {
                    if ctx.loudness_profile.is_replay_gain() {
                        pb.set_message("Calculando ReplayGain 2.0 (midiendo sonoridad)...");
                    } else if pass == 1 {
                        pb.set_message("Normalizando EBU R128 (Pasada 1/2 · midiendo)");
                    } else {
                        pb.set_message(
                            "Normalizando EBU R128 (Pasada 2/2 · aplicando ganancia lineal)",
                        );
                    }
                }
            }
            PipelineProgress::InjectingMetadata => {
                if ctx.json_output {
                    println!("{}", serde_json::json!({ "event": "injecting_metadata" }));
                } else if !ctx.quiet {
                    pb.set_message("Escribiendo etiquetas y carátula...");
                }
            }
            PipelineProgress::QualityAnalyzed(report) => {
                if ctx.json_output {
                    println!(
                        "{}",
                        serde_json::json!({ "event": "quality_report", "report": report })
                    );
                }
                ctx.quality_report = Some(report);
            }
            PipelineProgress::TranscodingChapter {
                current,
                total,
                title,
            } => {
                if ctx.json_output {
                    println!(
                        "{}",
                        serde_json::json!({
                            "event": "chapter",
                            "current": current,
                            "total": total,
                            "title": title,
                        })
                    );
                } else if !ctx.quiet {
                    pb.set_message(format!(
                        "Cortando capítulos ({}/{}) · {}",
                        current,
                        total,
                        Self::truncate_text(&title, 48)
                    ));
                }
            }
            PipelineProgress::Finished { output_path } => {
                Self::render_finished_summary(pb, ctx, &output_path);
            }
        }
    }

    fn create_progress_spinner(
        hide_ui: bool,
    ) -> Result<(ProgressBar, Option<tokio::task::JoinHandle<()>>)> {
        if hide_ui {
            return Ok((ProgressBar::hidden(), None));
        }
        let p = ProgressBar::new_spinner();
        p.set_style(
            ProgressStyle::default_spinner()
                .tick_chars("⠋⠙⠹⠸⠼⠴⠦⠧⠇⠏✓")
                .template("{prefix}  {spinner:.cyan} {msg}")?,
        );
        p.set_prefix(style("│").dim().to_string());
        p.set_message("Conectando y leyendo metadatos...");

        let p_clone = p.clone();
        let handle = tokio::spawn(async move {
            let mut interval = tokio::time::interval(std::time::Duration::from_millis(80));
            loop {
                interval.tick().await;
                if p_clone.is_finished() {
                    break;
                }
                p_clone.tick();
            }
        });
        Ok((p, Some(handle)))
    }

    fn render_lossy_warning(pb: &ProgressBar, meta: &TrackMetadata, output_format: OutputFormat) {
        if !meta.is_lossy_source || !matches!(output_format, OutputFormat::Flac | OutputFormat::Wav)
        {
            return;
        }
        let codec_info = meta.source_codec.as_deref().unwrap_or("lossy");
        let bitrate_info = meta
            .source_bitrate_kbps
            .map(|b| format!(" ~{} kbps", b))
            .unwrap_or_default();
        pb.println(format!(
            "{}  {} Fuente con pérdida ({}{}): exportar a {} no restaurará frecuencias eliminadas.",
            style("│").dim(),
            style("[WARN]").yellow().bold(),
            codec_info,
            bitrate_info,
            output_format
        ));
    }

    fn render_finished_summary(
        pb: &ProgressBar,
        ctx: &ProgressViewState,
        output_path: &std::path::Path,
    ) {
        if ctx.json_output {
            println!(
                "{}",
                serde_json::json!({
                    "event": "finished",
                    "output_path": output_path,
                    "elapsed_secs": ctx.pipeline_start.elapsed().as_secs_f64(),
                })
            );
            return;
        }
        if ctx.quiet {
            return;
        }
        pb.finish_and_clear();
        let size_mib = match std::fs::metadata(output_path) {
            Ok(file) => format!("{:.2} MiB", file.len() as f64 / (1024.0 * 1024.0)),
            Err(_) => "N/D".to_string(),
        };
        let mode_text = if ctx.normalize_active {
            ctx.loudness_text.clone()
        } else {
            ctx.quality_text.clone()
        };
        let codec_flow = match ctx.source_codec.as_deref().filter(|s| !s.is_empty()) {
            Some(sc) => format!("{} → {}", sc, ctx.format_label),
            None => ctx.format_label.clone(),
        };
        println!(
            "{}  {} Completado en {:.1} s · {} · {} ({})",
            style("│").dim(),
            style("✓").green().bold(),
            ctx.pipeline_start.elapsed().as_secs_f64(),
            size_mib,
            codec_flow,
            mode_text
        );
        let bar_file = if ctx.quality_report.is_some() {
            style("│").dim()
        } else {
            style("└").dim()
        };
        println!(
            "{}  {} Archivo: {}",
            bar_file,
            style("▸").cyan().bold(),
            output_path.display()
        );
        if let Some(ref qr) = ctx.quality_report {
            println!(
                "{}  {} {}",
                style("└").dim(),
                style("▸").dim(),
                Self::format_quality_inline(qr)
            );
        }
    }

    fn loudness_label(profile: LoudnessProfile) -> String {
        match profile {
            LoudnessProfile::Off => "Desactivada".to_string(),
            LoudnessProfile::ReplayGain => "ReplayGain 2.0 (-18.0 LUFS)".to_string(),
            LoudnessProfile::Streaming => "Streaming (-14.0 LUFS)".to_string(),
            LoudnessProfile::Portable => "Portátil (-16.0 LUFS)".to_string(),
            LoudnessProfile::Broadcast => "Broadcast (-23.0 LUFS)".to_string(),
            LoudnessProfile::Club => "Club / DJ (-10.5 LUFS)".to_string(),
            LoudnessProfile::Custom { target_lufs, .. } => {
                format!("Personalizado ({:.1} LUFS)", target_lufs)
            }
        }
    }

    fn truncate_text(text: &str, max_chars: usize) -> String {
        let count = text.chars().count();
        if count <= max_chars {
            text.to_string()
        } else {
            let cut = max_chars.saturating_sub(3);
            let mut out: String = text.chars().take(cut).collect();
            out.push_str("...");
            out
        }
    }

    fn format_quality_inline(qr: &AudioQualityReport) -> String {
        let peak_raw = qr
            .peak_level_db
            .map(|v| format!("{:.2} dB", v))
            .unwrap_or_else(|| "N/D".into());
        let peak_styled = if qr.has_clipping {
            style(peak_raw).red().bold().to_string()
        } else {
            style(peak_raw).green().to_string()
        };

        let rms_raw = qr
            .rms_level_db
            .map(|v| format!("{:.2} dB", v))
            .unwrap_or_else(|| "N/D".into());
        let rms_styled = style(rms_raw).cyan().to_string();

        let crest_raw = qr
            .crest_factor_db
            .map(|v| format!("{:.2} dB", v))
            .unwrap_or_else(|| "N/D".into());
        let crest_styled = if qr.low_dynamic_range {
            style(format!("{} (baja)", crest_raw)).yellow().to_string()
        } else {
            style(crest_raw).green().to_string()
        };

        let clips_styled = if qr.has_clipping {
            style(format!("{} (clip)", qr.clipping_samples))
                .red()
                .bold()
                .to_string()
        } else {
            style(qr.clipping_samples.to_string()).green().to_string()
        };

        format!(
            "Peak {} · RMS {} · Crest {} · Clips {}",
            peak_styled, rms_styled, crest_styled, clips_styled
        )
    }

    fn quality_label(quality: AudioQuality) -> String {
        match quality {
            AudioQuality::BestQuality => "Óptima".to_string(),
            AudioQuality::Lossless => "Sin pérdida".to_string(),
            AudioQuality::Bitrate(kbps) => format!("{kbps} kbps"),
            AudioQuality::Vbr(level) => format!("VBR V{level}"),
        }
    }

    pub(crate) fn pause_on_exit() {
        use std::io::Write;
        print!("\nPresione Enter para salir...");
        let _ = std::io::stdout().flush();
        let mut line = String::new();
        let _ = std::io::stdin().read_line(&mut line);
    }
}
