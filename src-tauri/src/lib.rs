//! # lib.rs
//! Hibiya Haraki (August, 2026)
//! ## Purpose
//! Library script for HASM Tauri app.

pub mod hasm;
#[allow(unused_imports)]
#[path = "hasm_logger/src/tauri/logger.rs"]
mod logger;

use crate::hasm::splash_commands::{start_splash_fallback, SplashState};
use crate::logger::init_logger;
use tauri::{Emitter, Manager};
use std::time::Instant;

/// [REQ-01-FUNC-001][REQ-01-RULE-009] Builds and runs the Tauri app: initializes the
/// shared logger, measures the splash minimum duration from process launch, registers
/// plugins, and exposes every frontend-invokable command handler.
#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    init_logger();
    // [SEQ-MD-01][SPLASH] Minimum splash duration is measured from process launch.
    let launched_at = Instant::now();
    // Step 1. Build Tauri app container.
    tauri::Builder::default()
        // Step 2. Register plugins used by desktop runtime.
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .manage(SplashState::new(launched_at))
        .manage(hasm::tutorial_commands::TutorialWorkspace::default())
        .setup(|app| {
            start_splash_fallback(app.handle());
            Ok(())
        })
        .on_window_event(|window, event| {
            if window.label() == "main" {
              if let tauri::WindowEvent::CloseRequested { api, .. } = event {
                if let Err(error) = hasm::tutorial_commands::cleanup(&window.state::<hasm::tutorial_commands::TutorialWorkspace>()) {
                    log::error!("[SEQ-MD-02][TUTORIAL] cleanup on close failed: {error}");
                    api.prevent_close();
                    if let Err(emit_error) = window.emit("tutorial-cleanup-error", error) {
                        log::error!("[SEQ-MD-02][TUTORIAL] could not report cleanup failure: {emit_error}");
                    }
                }
              }
            }
        })
        // Step 3. Register frontend-invokable command handlers.
        .invoke_handler(tauri::generate_handler![
            hasm::splash_commands::complete_app_launch,
            hasm::app_commands::validate_hasm_markdown_app,
            hasm::app_commands::validate_app_version,
            hasm::app_commands::validate_hasm_folder_path,
            hasm::model_commands::check_workspace_lock,
            hasm::model_commands::release_workspace_lock,
            hasm::model_commands::switch_workspace_cleanly,
            hasm::model_commands::load_hasm_model_db,
            hasm::model_commands::verify_hasm_storage,
            hasm::tutorial_commands::create_tutorial_workspace,
            hasm::tutorial_commands::cleanup_tutorial_workspace,
            hasm::entity_creation_commands::create_hasm_workspace,
            hasm::entity_creation_commands::create_person,
            hasm::entity_creation_commands::create_experience,
            hasm::entity_creation_commands::create_fact,
            hasm::entity_creation_commands::create_link,
            hasm::entity_deletion_commands::delete_entity,
            hasm::entity_deletion_commands::convert_entity,
            hasm::visualizer_commands::compute_visualizer_layout,
            hasm::entity_editor_commands::load_entity_detail,
            hasm::entity_search_commands::search_entities,
            hasm::entity_editor_commands::check_entity_mtime,
            hasm::entity_editor_commands::reload_entity_markdown,
            hasm::external_editor_commands::launch_external_markdown_app,
            hasm::external_favicon_commands::get_external_favicon,
            hasm::commands::open_hasm_model,
            hasm::commands::read_model_database,
            hasm::commands::get_person_detail,
            hasm::commands::get_experience_detail,
            hasm::commands::get_fact_detail,
            hasm::commands::get_link_detail,
            hasm::commands::save_model_database,
            hasm::commands::save_person_detail,
            hasm::commands::save_experience_detail,
            hasm::commands::save_fact_detail,
            hasm::commands::save_link_detail
        ])
        // Step 4. Launch application context.
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
