// Prevents additional console window on Windows in release, DO NOT REMOVE!!
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use serde_json::json;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering as AtomicOrdering};
use std::sync::Arc;
use std::time::Duration;
use tauri::Emitter; // for app.emit
use tauri::{Manager, RunEvent};
use tauri_plugin_dialog::{DialogExt, MessageDialogButtons};
use tauri_plugin_updater::UpdaterExt;
use tokio::sync::Notify;

// Import plugins
use tauri_plugin_clipboard_manager::init as clipboard_plugin;
use tauri_plugin_fs::init as fs_plugin;
use tauri_plugin_http::init as http_plugin;
use tauri_plugin_opener::init as opener_plugin;
use tauri_plugin_process::init as process_plugin;
use tauri_plugin_shell::init as shell_plugin;
use tauri_plugin_shell::ShellExt; // for app.shell()
use tauri_plugin_single_instance::init as single_instance_plugin;
use tauri_plugin_store::Builder as StoreBuilder;
use tokio::process::Command as TokioCommand;

mod audio_preprocess;
mod analysis_jobs;
mod logging;
mod models;
mod resolve_bridge;
mod transcript_types;
mod transcription_api;

// Include integration-like tests that need crate visibility
#[cfg(test)]
mod tests;

// Global guard to avoid re-entrant exit handling
static EXITING: AtomicBool = AtomicBool::new(false);

/// Read the Windows system proxy from the Internet Settings registry key and inject it
/// into the process environment as HTTP_PROXY / HTTPS_PROXY so that HTTP clients that
/// read proxy settings from env vars (ureq used by hf-hub, reqwest) can use the proxy
/// that VPN and proxy software configures via Windows Settings.
///
/// Only runs when the env vars are not already set, so explicit overrides (e.g. from a
/// launch script) are always preserved.
#[cfg(target_os = "windows")]
fn setup_proxy_env() {
    let already_set = std::env::var_os("HTTP_PROXY").is_some()
        || std::env::var_os("HTTPS_PROXY").is_some()
        || std::env::var_os("http_proxy").is_some()
        || std::env::var_os("https_proxy").is_some()
        || std::env::var_os("ALL_PROXY").is_some();
    if already_set {
        return;
    }

    use winreg::enums::*;
    use winreg::RegKey;

    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    let Ok(ie) =
        hkcu.open_subkey("Software\\Microsoft\\Windows\\CurrentVersion\\Internet Settings")
    else {
        return;
    };

    let enabled: u32 = ie.get_value("ProxyEnable").unwrap_or(0u32);
    if enabled == 0 {
        return;
    }

    let server: String = match ie.get_value("ProxyServer") {
        Ok(s) => s,
        Err(_) => return,
    };
    if server.is_empty() {
        return;
    }

    // ProxyServer is either a bare "host:port" or a semicolon-separated
    // "proto=host:port" list (e.g. "http=127.0.0.1:8080;https=127.0.0.1:8080;socks=127.0.0.1:1080").
    let make_url = |addr: &str| -> String {
        if addr.starts_with("http://") || addr.starts_with("https://") || addr.starts_with("socks")
        {
            addr.to_string()
        } else {
            format!("http://{}", addr)
        }
    };

    // Parse HTTP_PROXY / HTTPS_PROXY from the ProxyServer value.
    // ProxyServer is either a bare "host:port" (applies to all protocols, use as HTTP proxy)
    // or a semicolon-separated "proto=host:port" list. Only map http/https entries —
    // never fall back to socks entries, because reqwest has no SOCKS support in this build
    // and speaking HTTP proxy protocol to a SOCKS listener causes immediate failures.
    let (http_url, https_url) = if server.contains('=') {
        let find = |proto: &str| -> Option<String> {
            server
                .split(';')
                .find(|s| s.to_ascii_lowercase().starts_with(&format!("{}=", proto)))
                .and_then(|s| s.splitn(2, '=').nth(1))
                .map(|addr| make_url(addr))
        };
        // Only use explicitly named http/https entries; skip socks-only configurations.
        let http = find("http");
        let https = find("https").or_else(|| find("http"));
        (http, https)
    } else {
        // Bare "host:port" means use for all protocols including HTTP — this is correct.
        let url = make_url(&server);
        (Some(url.clone()), Some(url))
    };

    if let Some(ref url) = http_url {
        unsafe {
            std::env::set_var("HTTP_PROXY", url);
            std::env::set_var("http_proxy", url);
        }
    }
    if let Some(ref url) = https_url {
        unsafe {
            std::env::set_var("HTTPS_PROXY", url);
            std::env::set_var("https_proxy", url);
        }
    }

    // Build NO_PROXY from the WinINet ProxyOverride list so that local
    // connections (Resolve bridge on 127.0.0.1:56002, etc.) are never
    // routed through the proxy. Always include loopback addresses even if
    // ProxyOverride is absent; WinINet's "<local>" sentinel is replaced
    // with the canonical addresses that ureq/reqwest understand.
    let existing_no_proxy = std::env::var_os("NO_PROXY")
        .or_else(|| std::env::var_os("no_proxy"))
        .is_some();
    if !existing_no_proxy {
        let mut no_proxy_entries: Vec<String> =
            vec!["127.0.0.1".into(), "localhost".into(), "::1".into()];

        if let Ok(override_val) = ie.get_value::<String, _>("ProxyOverride") {
            for entry in override_val.split(';') {
                let entry = entry.trim();
                if entry.is_empty() || entry.eq_ignore_ascii_case("<local>") {
                    // <local> is already covered by the loopback entries above.
                    continue;
                }
                no_proxy_entries.push(entry.to_string());
            }
        }

        let no_proxy = no_proxy_entries.join(",");
        unsafe {
            std::env::set_var("NO_PROXY", &no_proxy);
            std::env::set_var("no_proxy", &no_proxy);
        }
    }
}

/// If a Resolve server is already running (e.g. from a previous app session
/// or before a restart), ask it to hot-reload when its version differs from
/// the app's version. This lets updated Lua code take effect without forcing
/// the user to relaunch the AutoSubs script in Resolve.
async fn ensure_resolve_server_is_current(app_version: &str) {
    tokio::time::sleep(Duration::from_millis(500)).await;

    let server_version = match resolve_bridge::resolve_server_version().await {
        Ok(Some(v)) => v,
        Ok(None) => {
            tracing::info!("Resolve server does not report a version; skipping auto-reload");
            return;
        }
        Err(e) => {
            tracing::debug!("Resolve server not reachable on startup: {}", e);
            return;
        }
    };

    if server_version == app_version {
        tracing::info!("Resolve server is already at version {}", app_version);
        return;
    }

    tracing::info!(
        "Resolve server is at version {}, app is {}; requesting reload...",
        server_version,
        app_version
    );
    if let Err(e) = resolve_bridge::reload_resolve_server().await {
        tracing::warn!("Failed to request Resolve server reload: {}", e);
        return;
    }

    for attempt in 0..15 {
        tokio::time::sleep(Duration::from_millis(300)).await;
        match resolve_bridge::resolve_server_version().await {
            Ok(Some(v)) if v == app_version => {
                tracing::info!(
                    "Resolve server reloaded to version {} after {} attempts",
                    app_version,
                    attempt + 1
                );
                return;
            }
            Ok(Some(v)) => {
                tracing::debug!("Resolve server still at version {} after reload", v);
            }
            Ok(None) => {
                tracing::debug!("Resolve server response missing version during reload");
            }
            Err(e) => {
                tracing::debug!("Resolve server not yet reachable after reload: {}", e);
            }
        }
    }

    tracing::warn!(
        "Resolve server did not report version {} after reload",
        app_version
    );
}

struct InstallSignal(Arc<Notify>);

#[tauri::command]
fn trigger_install_update(state: tauri::State<InstallSignal>) {
    state.0.notify_one();
}

/// Build the main GUI window programmatically.
///
/// The window is intentionally NOT declared in `tauri.conf.json`: a config-defined
/// window is created automatically at startup. Creating it here keeps startup and
/// focus behavior explicit for the Windows desktop application.
fn create_main_window(app: &tauri::AppHandle) -> tauri::Result<tauri::WebviewWindow> {
    tauri::WebviewWindowBuilder::new(app, "main", tauri::WebviewUrl::App("index.html".into()))
        .title("AutoSubs")
        .inner_size(1100.0, 760.0)
        .min_inner_size(720.0, 640.0)
        .decorations(true)
        .accept_first_mouse(true)
        .visible(false)
        .zoom_hotkeys_enabled(true)
        .build()
}

fn main() {
    // Inject system proxy env vars before any thread or HTTP client is created so
    // that both ureq (hf-hub) and reqwest pick up the Windows system proxy set by
    // VPN software via WinINet.
    setup_proxy_env();

    // Route whisper.cpp C-side logs through Rust's tracing system so they can be
    // filtered rather than being dumped raw to stderr.
    transcription_engine::install_logging_hooks();

    tauri::Builder::default()
        .plugin(tauri_plugin_updater::Builder::new().build())
        .plugin(tauri_plugin_dialog::init())
        .plugin(StoreBuilder::default().build())
        // Register each plugin
        .plugin(http_plugin())
        .plugin(fs_plugin())
        .plugin(process_plugin())
        .plugin(shell_plugin())
        .plugin(clipboard_plugin())
        .plugin(opener_plugin())
        .plugin(single_instance_plugin(|app, _args, _cwd| {
            // Focus the existing window when a second instance is launched
            let _ = app.get_webview_window("main").map(|w| w.set_focus());
        }))
        .setup(|app| {
            // Initialize backend logging (file + in-memory ring buffer).
            crate::logging::init_logging(&app.handle());

            let analysis_manager = analysis_jobs::AnalysisManager::initialize(&app.handle())
                .map_err(|error| std::io::Error::other(format!("analysis manager initialization failed: {error}")))?;
            app.manage(analysis_manager.clone());
            analysis_jobs::resume_pending_jobs(app.handle().clone(), analysis_manager);

            // GUI mode: create the main window programmatically (see create_main_window
            // for why it isn't declared in tauri.conf.json).
            create_main_window(app.handle())?;

            if let Some(window) = app.get_webview_window("main") {
                let _ = window.set_title("AutoSubs");
            }

            if let Some(window) = app.get_webview_window("main") {
                let _ = window.show();
                let _ = window.unminimize();
                let _ = window.set_focus();
            }

            // Startup sidecar health check: ffmpeg availability & version
            {
                let app_handle = app.handle().clone();
                tauri::async_runtime::spawn(async move {
                    let mut ffmpeg_ok = false;
                    let mut ffmpeg_version = String::new();

                    // ffmpeg -version (sidecar first, then system fallback)
                    match app_handle.shell().sidecar("ffmpeg") {
                        Ok(cmd) => {
                            match cmd.args(["-version"]).output().await {
                                Ok(out) if out.status.success() => {
                                    ffmpeg_ok = true;
                                    let stdout = String::from_utf8_lossy(&out.stdout);
                                    ffmpeg_version = stdout.lines().next().unwrap_or("").to_string();
                                    tracing::info!("ffmpeg check (sidecar): ok=true, version=\"{}\"", ffmpeg_version);
                                }
                                Ok(out) => {
                                    let stderr = String::from_utf8_lossy(&out.stderr);
                                    tracing::warn!("ffmpeg sidecar -version exited non-zero. stderr: {}", stderr);
                                    // fallback to system
                                    if let Ok(sys) = TokioCommand::new("ffmpeg").arg("-version").output().await {
                                        ffmpeg_ok = sys.status.success();
                                        let stdout = String::from_utf8_lossy(&sys.stdout);
                                        ffmpeg_version = stdout.lines().next().unwrap_or("").to_string();
                                        tracing::info!("ffmpeg check (system): ok={}, version=\"{}\"", ffmpeg_ok, ffmpeg_version);
                                    }
                                }
                                Err(e) => {
                                    tracing::warn!("ffmpeg sidecar execution failed: {:?}", e);
                                    if let Ok(sys) = TokioCommand::new("ffmpeg").arg("-version").output().await {
                                        ffmpeg_ok = sys.status.success();
                                        let stdout = String::from_utf8_lossy(&sys.stdout);
                                        ffmpeg_version = stdout.lines().next().unwrap_or("").to_string();
                                        tracing::info!("ffmpeg check (system): ok={}, version=\"{}\"", ffmpeg_ok, ffmpeg_version);
                                    }
                                }
                            }
                        }
                        Err(e) => {
                            tracing::warn!("ffmpeg sidecar not found/failed to init: {:?}", e);
                            if let Ok(sys) = TokioCommand::new("ffmpeg").arg("-version").output().await {
                                ffmpeg_ok = sys.status.success();
                                let stdout = String::from_utf8_lossy(&sys.stdout);
                                ffmpeg_version = stdout.lines().next().unwrap_or("").to_string();
                                tracing::info!("ffmpeg check (system): ok={}, version=\"{}\"", ffmpeg_ok, ffmpeg_version);
                            }
                        }
                    }

                    // Emit an event to frontend so users can access diagnostics quickly
                    let payload = json!({
                        "ffmpeg_ok": ffmpeg_ok,
                        "ffmpeg_version": ffmpeg_version,
                    });
                    let _ = app_handle.emit("sidecar-health", payload);

                    if !ffmpeg_ok {
                        tracing::warn!("One or more sidecars appear unavailable. On Windows, AV or SmartScreen may block sidecars; try 'Open Logs Folder' for details.");
                    }
                });
            }

            // If a Resolve server from a previous session is running, make sure it
            // hot-reloads to the current app's Lua code and version.
            let app_version = app.package_info().version.to_string();
            tauri::async_runtime::spawn(async move {
                ensure_resolve_server_is_current(&app_version).await;
            });

            // Check for updates in the background on startup
            let install_signal = Arc::new(Notify::new());
            app.manage(InstallSignal(install_signal.clone()));

            let handle = app.handle().clone();
            tauri::async_runtime::spawn(async move {
                if let Ok(builder) = handle.updater_builder().build() {
                  if let Ok(Some(info)) = builder.check().await {
                    let title = "Update available".to_string();
                    let message = format!("Version {} is available.\nInstall now?", info.version);
                    let handle_for_cb = handle.clone();
                    handle
                      .dialog()
                      .message(message)
                      .title(title)
                      .buttons(MessageDialogButtons::OkCancelCustom("Install".to_string(), "Later".to_string()))
                      .show(move |should_update| {
                        if should_update {
                          let handle_for_dl = handle_for_cb.clone();
                          let signal = install_signal.clone();
                          tauri::async_runtime::spawn(async move {
                            if let Ok(builder2) = handle_for_dl.updater_builder().build() {
                              if let Ok(Some(update2)) = builder2.check().await {
                                let downloaded = Arc::new(AtomicU64::new(0));
                                let handle_progress = handle_for_dl.clone();

                                let bytes = match update2
                                  .download(
                                    move |chunk, total| {
                                      let prev = downloaded.fetch_add(chunk as u64, AtomicOrdering::Relaxed);
                                      let current = prev + chunk as u64;
                                      let percentage = total.map(|t| if t > 0 { (current as f64 / t as f64 * 100.0).min(100.0) } else { 0.0 }).unwrap_or(0.0);
                                      let _ = handle_progress.emit("update-progress", json!({
                                        "percentage": percentage,
                                        "downloaded": current,
                                        "total": total.unwrap_or(0)
                                      }));
                                    },
                                    || {},
                                  )
                                  .await
                                {
                                  Ok(bytes) => bytes,
                                  Err(e) => {
                                    tracing::error!("Update download failed: {}", e);
                                    let _ = handle_for_dl.emit("update-error", json!({ "error": e.to_string() }));
                                    return;
                                  }
                                };

                                let _ = handle_for_dl.emit("update-ready", json!({}));
                                signal.notified().await;

                                let _ = handle_for_dl.emit("update-installing", json!({}));
                                if let Err(e) = update2.install(bytes) {
                                  tracing::error!("Update install failed: {}", e);
                                  let _ = handle_for_dl.emit("update-error", json!({ "error": e.to_string() }));
                                  return;
                                }

                                // Ask the running Resolve server (if any) to hot-reload
                                // into the new Lua code before the app restarts, so the
                                // user does not have to relaunch the AutoSubs script.
                                if let Err(e) = resolve_bridge::reload_resolve_server().await {
                                  tracing::warn!("Failed to reload Resolve server during update: {}", e);
                                }

                                let _ = handle_for_dl.emit("update-restarting", json!({}));
                                handle_for_dl.restart();
                              }
                            }
                          });
                        }
                      });
                  }
                }
            });

            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            transcription_api::transcribe_audio,
            transcription_api::ensure_models,
            transcription_api::cancel_transcription,
            transcription_api::reformat_subtitles,
            models::get_downloaded_models,
            models::delete_model,
            logging::get_backend_logs,
            logging::clear_backend_logs,
            logging::get_log_dir,
            logging::export_backend_logs,
            logging::open_log_dir,
            resolve_bridge::resolve_bridge,
            resolve_bridge::get_resolve_server_version,
            trigger_install_update,
            audio_preprocess::extract_audio_peaks,
            analysis_jobs::start_analysis_job,
            analysis_jobs::list_analysis_jobs,
            analysis_jobs::get_analysis_job,
            analysis_jobs::save_analysis_job,
            analysis_jobs::cancel_analysis_job,
            analysis_jobs::retry_analysis_job,
            analysis_jobs::delete_analysis_job,
            analysis_jobs::rescore_analysis_job,
            analysis_jobs::review_highlight_candidate,
            analysis_jobs::review_all_highlight_candidates,
            analysis_jobs::list_archetypes,
            analysis_jobs::save_archetype,
            analysis_jobs::duplicate_archetype,
            analysis_jobs::import_archetype,
            analysis_jobs::export_archetype,
            analysis_jobs::delete_archetype,
            analysis_jobs::generate_sequence_plan,
            analysis_jobs::update_sequence_plan,
            analysis_jobs::replace_sequence_item,
            analysis_jobs::preflight_sequence_timeline,
            analysis_jobs::publish_sequence_timeline,
        ])
        .build(tauri::generate_context!())
        .expect("error while building Tauri application")
        .run(|app, event| {
            match event {
                RunEvent::Ready => {
                    let app_handle = app.clone();
                    tauri::async_runtime::spawn(async move {
                        for delay_ms in [100_u64, 500, 1200] {
                            tokio::time::sleep(Duration::from_millis(delay_ms)).await;
                            if let Some(window) = app_handle.get_webview_window("main") {
                                let _ = window.show();
                                let _ = window.unminimize();
                                let _ = window.set_focus();
                            }
                        }
                    });
                }
                RunEvent::ExitRequested { api, code, .. } => {
                    if code == Some(tauri::RESTART_EXIT_CODE) {
                        return;
                    }

                    // If we're already exiting, don't intercept again; allow exit to proceed
                    if EXITING.swap(true, AtomicOrdering::SeqCst) {
                        return;
                    }

                    // keep the app alive long enough to send the shutdown signal
                    api.prevent_exit();

                    // Proactively cancel any active long-running tasks (e.g., transcription)
                    if let Ok(mut should_cancel) = crate::transcription_api::SHOULD_CANCEL.lock() {
                        *should_cancel = true;
                    }

                    // Windows: do a small blocking send inline so we don't exit before the request is on the wire
                    #[cfg(target_os = "windows")]
                    {
                        let url = "http://127.0.0.1:56002/";
                        let bc = reqwest::blocking::Client::builder()
                            .no_proxy()
                            .tcp_nodelay(true)
                            .timeout(Duration::from_millis(800))
                            .build();
                        if let Ok(bc) = bc {
                            let _ = bc
                                .post(url)
                                .header("Connection", "close")
                                .json(&json!({ "func": "Exit" }))
                                .send();
                        }

                        // As an extra-safe fallback, send a raw HTTP request over TCP synchronously
                        {
                            use std::io::Write;
                            use std::net::TcpStream;
                            let body = b"{\"func\":\"Exit\"}";
                            let req = format!(
                                "POST / HTTP/1.1\r\nHost: 127.0.0.1:56002\r\nConnection: close\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n",
                                body.len()
                            );
                            if let Ok(mut stream) = TcpStream::connect_timeout(
                                &"127.0.0.1:56002".parse().unwrap(),
                                Duration::from_millis(400),
                            ) {
                                let _ = stream.set_nodelay(true);
                                let _ = stream.set_write_timeout(Some(Duration::from_millis(400)));
                                let _ = stream.write_all(req.as_bytes());
                                let _ = stream.write_all(body);
                                let _ = stream.flush();
                            }
                        }
                        // brief pause to allow flush
                        std::thread::sleep(Duration::from_millis(250));

                        // now actually exit the app
                        app.exit(0);

                        // last resort hard exit after a grace period
                        std::thread::spawn(|| {
                            std::thread::sleep(Duration::from_millis(1200));
                            std::process::exit(0);
                        });
                    }
                }
                RunEvent::WindowEvent { event, .. } => {
                    // Ensure clicking the window close (X) reliably routes through ExitRequested
                    if let tauri::WindowEvent::CloseRequested { .. } = event {
                        if !EXITING.load(AtomicOrdering::SeqCst) {
                            app.exit(0);
                        }
                    }
                }
                _ => {}
            }
        });
}
