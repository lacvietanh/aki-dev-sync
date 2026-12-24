mod agent_usage;
mod app_paths;
mod claude_cleanup;
mod claude_profile;
mod conflict;
#[cfg(debug_assertions)]
mod control;
mod gemini_allowlist;
mod git;
mod global_note;
mod keep_awake;
mod logger;
mod project_config;
mod project_notes;
mod projects;
mod pty;
mod remote_shell;
mod ssh;
mod ssh_links;
mod ssh_route;
mod statusline;
mod sync;
mod sync_state;
mod system;
#[cfg(test)]
mod test_dir;
mod web_server;
mod window_state;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    #[cfg_attr(not(all(debug_assertions, target_os = "macos")), allow(unused_mut))]
    let mut app = tauri::Builder::default()
        .setup(|app| {
            #[cfg(debug_assertions)]
            let seed_summary = app_paths::seed_dev_data_dir();
            // Must run before logger::init: it moves usage.log itself, and the logger has not opened a file yet to log through.
            let migration_summary = app_paths::migrate_legacy_app_data(app.handle());
            // Runs here, not from JS, so every path resolves before a sync command primes `sync::APP_DATA_DIR` (settings-and-state-layout.md § Migration).
            let settings_state_summary =
                sync_state::migrate_settings_and_state_on_boot(app.handle());
            logger::init(app.handle());
            logger::info("MIGRATE", &migration_summary);
            logger::info("MIGRATE", &settings_state_summary);
            // Before keep_awake, which opts out only the webviews that already exist.
            window_state::open_main_window(app.handle())?;
            keep_awake::hold(app.handle());
            #[cfg(debug_assertions)]
            {
                logger::info("MIGRATE", &seed_summary);
                control::start(app.handle().clone());
            }
            // Remote Control relay (docs/plan/done/remote-control.md §7) — binds the axum server on Tauri's own tokio runtime; never blocks this setup thread (see web_server::init).
            web_server::init(app.handle());
            Ok(())
        })
        // Spawn-origin ownership registry (docs/plan/done/terminal-ownership-model.md §3, S3) — RAM-only, rebuilt empty on every launch (registry non-persistence is a decided, non-lossy degrade, §6).
        .manage(system::TerminalOwnership::default())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        // Socket is keyed by bundle identifier, so a dev build exits into the installed app: docs/research/agent-control-channel.md § R2.
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            use tauri::Manager;
            #[cfg(debug_assertions)]
            if control::agent_mode() {
                return;
            }
            if let Some(window) = app.get_webview_window("main") {
                let _ = window.show();
                let _ = window.set_focus();
            }
        }))
        .register_uri_scheme_protocol("aki-devsync-icon", |_ctx, request| {
            let uri_str = request.uri().to_string();
            let host = if let Some(stripped) = uri_str.strip_prefix("aki-devsync-icon://") {
                let end = stripped.find(['/', '?']).unwrap_or(stripped.len());
                &stripped[..end]
            } else {
                ""
            };

            let icons = system::get_project_icons().lock().unwrap();
            if let Some(icon) = icons.get(host) {
                tauri::http::Response::builder()
                    .status(200)
                    .header("Content-Type", &icon.mime_type)
                    .body(icon.bytes.clone())
                    .unwrap()
            } else {
                tauri::http::Response::builder()
                    .status(404)
                    .header("Content-Type", "text/plain")
                    .body(Vec::new())
                    .unwrap()
            }
        })
        .invoke_handler(tauri::generate_handler![
            // projects
            projects::load_projects,
            projects::save_projects,
            projects::reload_project_icons,
            // ssh
            ssh::get_ssh_hosts,
            ssh::read_ssh_config,
            ssh::save_ssh_config,
            ssh::undo_ssh_config,
            ssh::redo_ssh_config,
            ssh::get_ssh_history_status,
            // one computer, several SSH names (docs/plan/done/ssh-one-machine.md)
            ssh_links::load_ssh_links,
            ssh_route::save_ssh_links,
            ssh_route::ssh_candidates,
            ssh_route::compare_ssh_names,
            ssh_route::resolve_route,
            // git
            git::get_git_info,
            git::run_git_command,
            git::get_file_conflict_info,
            // sync
            sync::run_sync,
            sync::check_sync_status,
            sync::explain_sync_status,
            sync::check_agy_available,
            sync::list_agy_models,
            sync::get_sync_delete_preview,
            sync::get_sync_overwrite_preview,
            sync::cancel_sync,
            sync::cleanup_legacy_baselines,
            sync_state::write_last_sync,
            sync_state::read_last_sync_all,
            sync_state::read_last_sync_for_host,
            sync_state::delete_project_state,
            // agent usage
            agent_usage::provision_agent_usage,
            agent_usage::get_agent_usage,
            system::macos_open,
            system::install_ssh_terminal_color,
            system::install_akidevrule,
            system::open_local_terminal,
            system::open_remote_subprocess,
            system::build_remote_ssh_command,
            system::build_remote_deploy_command,
            system::check_ide_availability,
            system::resolve_remote_path,
            system::resolve_report_html,
            system::check_for_updates,
            system::find_in_downloads,
            system::check_project_stack,
            system::read_project_changelog,
            system::list_terminal_sessions,
            system::describe_terminal_sessions,
            // global note
            global_note::read_global_note,
            global_note::read_global_note_mtime,
            global_note::write_global_note,
            // per-project tasks & notes, stored in the repo (docs/plan/done/1.22.0-notes-json-ssot.md)
            project_notes::read_project_notes,
            project_notes::read_project_notes_map,
            project_notes::read_project_notes_mtimes,
            project_notes::write_project_notes,
            // per-project settings, stored in the repo (docs/plan/done/settings-and-state-layout.md)
            project_config::read_project_config,
            project_config::read_project_config_map,
            project_config::write_project_config,
            project_config::write_project_configs_if_missing,
            // claude profile switcher
            claude_profile::get_claude_mode,
            claude_profile::set_claude_profile,
            // Claude Code cleanup (docs/plan/done/claudecode-cleanup.md) — host-only by design; both commands are deliberately absent from COMPANION_ALLOWED_COMMANDS.
            claude_cleanup::scan_claude_cleanup,
            claude_cleanup::run_claude_cleanup,
            // statusline customizer
            statusline::apply_statusline_config,
            statusline::check_statusline_status,
            // agy allowlist preload
            gemini_allowlist::apply_gemini_allowlist,
            // logger / debug
            logger::is_debug_mode,
            logger::get_log_path,
            logger::log_frontend,
            // remote control relay (docs/plan/done/remote-control.md §7)
            web_server::start_companion_server,
            web_server::stop_companion_server,
            web_server::get_companion_url,
            web_server::get_companion_status,
            web_server::get_tailscale_https,
            web_server::set_tailscale_https,
            web_server::get_remote_ingress,
            web_server::set_remote_ingress,
            web_server::list_paired_devices,
            web_server::revoke_device,
            web_server::get_project_icons_map,
            web_server::read_text_file,
            // in-app terminal (docs/plan/done/1.20.0-terminal-and-remote-sync.md §4)
            pty::pty_spawn,
            pty::pty_write,
            pty::pty_resize,
            pty::pty_get_scrollback,
            pty::pty_kill,
            pty::pty_restart,
            pty::pty_clear,
            pty::pty_cwd,
            // Multi-tab surface: enumerate the backend's tabs (scrollback replay + host re-adoption after a frontend reload) and close exactly one of them.
            pty::pty_list_tabs,
            pty::pty_close_tab,
            pty::pty_rename_tab,
            pty::pty_set_tab_pinned,
        ])
        // `build` + `run(closure)` rather than `run(context)` so the activation policy and the exit hook below have somewhere to go.
        .build(tauri::generate_context!())
        .expect("error while building tauri application");

    // A Prohibited app cannot become active, so an agent-driven launch never takes the owner's focus (docs/research/agent-control-channel.md § R3).
    #[cfg(all(debug_assertions, target_os = "macos"))]
    if control::agent_mode() {
        app.set_activation_policy(tauri::ActivationPolicy::Prohibited);
    }

    app.run(|_app, event| {
        // Kill in-app terminal process tree on quit: prevents orphaned shells (e.g. live ssh running agy/claude) from outliving the app indefinitely (see pty::kill_process_group).
        // Kill running sync on quit: prevents orphaned rsync/ssh processes from continuing to write to remote after exit.
        if let tauri::RunEvent::Exit = event {
            pty::shutdown();
            sync::shutdown();
            #[cfg(debug_assertions)]
            control::shutdown();
        }
    });
}
