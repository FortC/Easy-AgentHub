pub mod cli_hub;
pub mod cloud_server;
pub mod commands;
pub mod config_sync;
pub mod global_hub;
pub mod link_engine;
pub mod model;
pub mod paths;
pub mod presets_hub;
pub mod project_hub;
pub mod registry;
pub mod skills_hub;
pub mod store;
pub mod sync_cloud;
pub mod tray;
pub mod updater;

use tauri::{Manager, WindowEvent};

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    updater::recover_interrupted_update();

    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            if let Some(w) = app.get_webview_window("main") {
                let _ = w.show();
                let _ = w.unminimize();
                let _ = w.set_focus();
            }
        }))
        .on_window_event(|window, event| {
            if let WindowEvent::CloseRequested { api, .. } = event {
                let settings = store::load_settings();
                if settings.minimize_to_tray {
                    api.prevent_close();
                    let _ = window.hide();
                }
            }
        })
        .setup(|app| {
            let _ = tray::setup_tray(app.handle());
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::app_bootstrap,
            commands::settings_save,
            commands::discovery_scan,
            commands::discovery_import_mcps,
            commands::agent_upsert,
            commands::agent_delete,
            commands::agent_preview_mcp,
            commands::agent_sync_one,
            commands::hub_sync_all,
            commands::agent_read_raw_config,
            commands::agent_clone_from,
            commands::agent_import_unmanaged_mcps,
            commands::mcp_upsert,
            commands::mcp_delete,
            commands::mcp_parse_snippet,
            commands::mcp_probe,
            commands::mcp_assign_matrix,
            commands::skill_adopt,
            commands::skill_adopt_all_duplicates,
            commands::skill_adopt_batch,
            commands::skill_assign_matrix,
            commands::skill_import_folder,
            commands::skill_create,
            commands::skill_read_doc,
            commands::skill_save_doc,
            commands::skill_delete_from_hub,
            commands::cli_discover,
            commands::cli_upsert,
            commands::cli_delete,
            commands::cli_register_path,
            commands::cli_export_skill,
            commands::rule_read,
            commands::rule_save,
            commands::rule_delete,
            commands::rule_apply_to_agents,
            commands::provider_upsert,
            commands::provider_delete,
            commands::provider_apply,
            commands::backup_list,
            commands::backup_restore,
            commands::doctor_audit,
            commands::doctor_clean_broken_links,
            commands::os_open_path,
            commands::os_open_url,
            commands::preset_upsert,
            commands::preset_delete,
            commands::preset_snapshot_agent,
            commands::preset_apply,
            commands::project_mount_upsert,
            commands::project_mount_delete,
            commands::project_mount_sync,
            commands::project_mount_unmount,
            commands::cloud_export_sanitized,
            commands::cloud_import_bundle,
            commands::cloud_git_status,
            commands::cloud_git_init,
            commands::cloud_git_push,
            commands::cloud_git_pull,
            commands::cloud_server_save_config,
            commands::cloud_server_test,
            commands::cloud_server_overview,
            commands::cloud_server_push_skills,
            commands::cloud_server_pull_skills,
            commands::cloud_server_delete_skills,
            commands::cloud_server_push_config,
            commands::cloud_server_pull_config,
            updater::updater_info,
            updater::updater_check,
            updater::updater_download,
            updater::updater_apply_and_restart,
        ])
        .run(tauri::generate_context!())
        .expect("error while running Easy-AgentHub");
}
