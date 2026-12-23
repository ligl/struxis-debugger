mod app;
mod catalog;
mod catalog_settings;
mod checkpoint;
mod commands;
mod compare;
mod dataset;
mod diagnostics;
mod discovery;
mod effective_config;
mod ipc;
mod manager;
mod observation;
mod replay;
mod run;
mod snapshot;
mod snapshot_store;
mod snapshot_writer;
mod worker;

#[tauri::command]
fn open_devtools(window: tauri::WebviewWindow) {
    window.open_devtools();
}

use tauri::Manager;

fn main() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .setup(|app| {
            let settings_file = app.path().app_config_dir()?.join("catalog.json");
            app.manage(app::AppState::with_configured_catalog(&settings_file));
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            open_devtools,
            commands::list_catalog_datasets,
            commands::get_catalog_directory,
            commands::choose_catalog_directory,
            commands::load_origin,
            commands::get_current_origin,
            commands::create_test_dataset,
            commands::get_current_test_dataset,
            commands::list_snapshots,
            commands::get_snapshot_reference,
            commands::get_snapshot_reference_checkpoint,
            commands::get_snapshot_reference_object,
            commands::save_run_snapshot,
            commands::compare_snapshots,
            commands::start_run,
            commands::restart_run,
            commands::restart_to_sbar,
            commands::get_run_state,
            commands::get_replay_inspector,
            commands::create_fixed_price_range,
            commands::create_keyzone_observation,
            commands::cancel_keyzone_observation,
            commands::step_run,
            commands::play_run,
            commands::pause_run,
            commands::stop_run,
            commands::dispose_run,
            commands::reset_run,
        ])
        .run(tauri::generate_context!())
        .expect("failed to run Struxis Debugger");
}

#[cfg(test)]
mod tests;
