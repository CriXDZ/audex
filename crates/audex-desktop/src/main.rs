#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod commands;

use commands::{
    cmd_can_smart_remux, cmd_cancel_job, cmd_default_output_dir, cmd_diagnose, cmd_probe_media,
    cmd_repair, cmd_start_conversion, delete_audio_file, get_audio_cover, list_folder_audio,
    open_folder, AppState,
};
use tauri::Manager;
use tracing_subscriber::{layer::SubscriberExt, util::SubscriberInitExt, EnvFilter};

fn main() {
    tracing_subscriber::registry()
        .with(EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info")))
        .with(tracing_subscriber::fmt::layer().with_target(false))
        .init();

    let app = tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_process::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .manage(AppState::new())
        .invoke_handler(tauri::generate_handler![
            cmd_diagnose,
            cmd_repair,
            cmd_probe_media,
            cmd_can_smart_remux,
            cmd_start_conversion,
            cmd_cancel_job,
            list_folder_audio,
            get_audio_cover,
            cmd_default_output_dir,
            open_folder,
            delete_audio_file,
        ])
        .build(tauri::generate_context!());

    let app = match app {
        Ok(instance) => instance,
        Err(err) => {
            tracing::error!(error = %err, "Error fatal al construir Audex Studio");
            std::process::exit(1);
        }
    };

    app.run(|app_handle, event| {
        if matches!(
            event,
            tauri::RunEvent::ExitRequested { .. } | tauri::RunEvent::Exit
        ) {
            if let Some(state) = app_handle.try_state::<AppState>() {
                state.cancel_all();
            }
        }
    });
}
