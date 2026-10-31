mod attachments;
mod audio_runtime;
mod backup;
mod comfy;
mod commands;
mod connectors;
mod db;
mod error;
mod free_models;
mod gallery;
mod jobs;
mod llm;
mod llm_runtime;
mod local_workflows;
mod mcp;
mod models;
mod remote;
mod remote_comfy;
mod search;
mod secrets;
mod vram;
mod vram_policy;
mod schedule_tuner;
mod settings;
mod skills;
mod state;
mod workflows;

use std::sync::{Mutex, OnceLock};

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Manager, PhysicalPosition, PhysicalSize, WebviewWindow};

#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
struct WindowBounds {
    x: i32,
    y: i32,
    width: u32,
    height: u32,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
struct SavedWindowState {
    bounds: Option<WindowBounds>,
    maximized: bool,
}

static WINDOW_NORMAL: OnceLock<Mutex<Option<WindowBounds>>> = OnceLock::new();

fn normal_bounds() -> &'static Mutex<Option<WindowBounds>> {
    WINDOW_NORMAL.get_or_init(|| Mutex::new(None))
}

fn window_state_path(app: &AppHandle) -> Option<std::path::PathBuf> {
    app.path()
        .app_local_data_dir()
        .ok()
        .map(|dir| dir.join("window-state.json"))
}

fn remember_window_bounds(window: &WebviewWindow) {
    if window.is_maximized().unwrap_or(false) {
        return;
    }
    let (Ok(position), Ok(size)) = (window.outer_position(), window.outer_size()) else {
        return;
    };
    if size.width == 0 || size.height == 0 {
        return;
    }
    // Windows fires Resized just before is_maximized() flips, so a maximize can
    // land here first and overwrite the normal bounds with the maximized rect.
    if let Ok(Some(monitor)) = window.current_monitor() {
        let work = monitor.work_area();
        if size.width + 4 >= work.size.width && size.height + 4 >= work.size.height {
            return;
        }
    }
    if let Ok(mut guard) = normal_bounds().lock() {
        *guard = Some(WindowBounds {
            x: position.x,
            y: position.y,
            width: size.width,
            height: size.height,
        });
    }
}

fn bounds_visible(app: &AppHandle, bounds: &WindowBounds) -> bool {
    let Ok(monitors) = app.available_monitors() else {
        return false;
    };
    monitors.iter().any(|monitor| {
        let work = monitor.work_area();
        let right = work.position.x.saturating_add(work.size.width as i32);
        let bottom = work.position.y.saturating_add(work.size.height as i32);
        let saved_right = bounds.x.saturating_add(bounds.width as i32);
        let saved_bottom = bounds.y.saturating_add(bounds.height as i32);
        bounds.x < right
            && saved_right > work.position.x
            && bounds.y < bottom
            && saved_bottom > work.position.y
    })
}

fn clamp_bounds(app: &AppHandle, bounds: WindowBounds) -> WindowBounds {
    let Ok(monitors) = app.available_monitors() else {
        return bounds;
    };
    let Some(monitor) = monitors
        .iter()
        .find(|monitor| {
            let work = monitor.work_area();
            bounds.x >= work.position.x
                && bounds.y >= work.position.y
                && bounds.x < work.position.x.saturating_add(work.size.width as i32)
                && bounds.y < work.position.y.saturating_add(work.size.height as i32)
        })
        .or_else(|| monitors.first())
    else {
        return bounds;
    };
    let work = monitor.work_area();
    let width = bounds.width.max(760).min(work.size.width.max(760));
    let height = bounds.height.max(440).min(work.size.height.max(440));
    let max_x = work
        .position
        .x
        .saturating_add(work.size.width as i32)
        .saturating_sub(width as i32);
    let max_y = work
        .position
        .y
        .saturating_add(work.size.height as i32)
        .saturating_sub(height as i32);
    WindowBounds {
        x: bounds.x.clamp(work.position.x, max_x.max(work.position.x)),
        y: bounds.y.clamp(work.position.y, max_y.max(work.position.y)),
        width,
        height,
    }
}

struct SchedulerHostImpl {
    app: AppHandle,
}

impl vram::SchedulerHost for SchedulerHostImpl {
    fn scheduling_enabled(&self) -> bool {
        self.app
            .state::<state::AppState>()
            .inner
            .settings
            .public()
            .vram
            .enabled
    }

    fn vram_budgets(&self) -> vram::VramBudgets {
        let vram = self
            .app
            .state::<state::AppState>()
            .inner
            .settings
            .public()
            .vram;
        vram::VramBudgets {
            image_mb: f64::from(vram.image_budget_mb),
            video_mb: f64::from(vram.video_budget_mb),
            audio_mb: f64::from(vram.audio_budget_mb),
            safety_margin_mb: f64::from(vram.safety_margin_mb),
        }
    }

    fn current_llm(&self) -> Option<vram::RunningLlm> {
        let state = self
            .app
            .state::<llm_runtime::process::ProcessState>();
        let mut guard = state.0.lock().ok()?;
        let managed = guard.as_mut()?;
        match managed.child.try_wait() {
            Ok(Some(_)) => {
                *guard = None;
                None
            }
            Ok(None) if managed.status.running => Some(vram::RunningLlm {
                model_id: managed.status.model_id.clone()?,
                profile_id: managed.status.profile_id.clone()?,
                model_name: managed.status.model_name.clone().unwrap_or_default(),
            }),
            _ => None,
        }
    }

    fn llm_exiting(&self) -> bool {
        llm_runtime::process::EXITING
            .load(std::sync::atomic::Ordering::SeqCst)
    }

    fn stop_llm(&self) -> Result<(), String> {
        llm_runtime::process::llm_stop_server(
            self.app.clone(),
            self.app
                .state::<llm_runtime::process::ProcessState>(),
        )
        .map(|_| ())
    }

    fn start_llm(&self, model_id: String, profile_id: String) -> Result<(), String> {
        llm_runtime::process::llm_start_server(
            self.app.clone(),
            self.app
                .state::<llm_runtime::process::ProcessState>(),
            model_id,
            profile_id,
        )
        .map(|_| ())
    }

    fn stop_audio(&self) -> Result<bool, String> {
        stop_audio_force(&self.app)
    }

    fn comfy_busy(&self) -> Option<bool> {
        comfy::comfy_queue_busy().ok()
    }

    fn log(&self, line: String) {
        llm_runtime::process::emit_log(&self.app, "system", line);
    }

    fn free_comfy(&self) -> std::pin::Pin<
        Box<dyn std::future::Future<Output = ()> + Send>,
    > {
        let app = self.app.clone();
        Box::pin(free_comfy_impl(app))
    }
}

async fn free_comfy_impl(app: AppHandle) {
    if !comfy::port_open(comfy::COMFY_PORT) {
        return;
    }
    let network = app
        .state::<state::AppState>()
        .inner
        .settings
        .public()
        .network;
    let Ok(client) = crate::llm::http::build_client(&network) else {
        return;
    };
    let url = format!("http://127.0.0.1:{}/free", comfy::COMFY_PORT);
    let result = client
        .post(&url)
        .timeout(std::time::Duration::from_secs(10))
        .json(&serde_json::json!({ "unload_models": true, "free_memory": true }))
        .send()
        .await;
    let message = match result {
        Ok(response) if response.status().is_success() => {
            "显存调度：已通知 ComfyUI 卸载模型并清理缓存".to_string()
        }
        Ok(response) => format!(
            "显存调度：ComfyUI /free 返回 {}（不影响后续任务）",
            response.status()
        ),
        Err(error) => format!("显存调度：ComfyUI /free 调用失败：{error}"),
    };
    llm_runtime::process::emit_log(&app, "system", message);
}

fn stop_audio_force(app: &AppHandle) -> Result<bool, String> {
    let Some(state) = app.try_state::<audio_runtime::AudioState>() else {
        return Ok(false);
    };
    let status = state.0.status();
    if status.state != "running" && status.state != "starting" {
        return Ok(false);
    }
    if let Some(generation) = app.try_state::<audio_runtime::AudioGenerationState>() {
        // 音坊最低优先级：高优先级任务需要显存时直接取消在途生成并停机。
        generation
            .cancel
            .store(true, std::sync::atomic::Ordering::SeqCst);
    }
    state
        .0
        .stop()
        .map_err(|error| format!("音坊让位失败：{error}"))?;
    Ok(true)
}

fn spawn_audio_idle_monitor(app: AppHandle) {
    std::thread::spawn(move || loop {
        std::thread::sleep(std::time::Duration::from_secs(30));
        let Some(state) = app.try_state::<state::AppState>() else {
            continue;
        };
        let audio_settings = state.inner.settings.public().audio;
        let scheduling_enabled = state.inner.settings.public().vram.enabled;
        if !scheduling_enabled || audio_settings.auto_start || audio_settings.idle_unload_minutes == 0 {
            continue;
        }
        let Some(audio) = app.try_state::<audio_runtime::AudioState>() else {
            continue;
        };
        let status = audio.0.status();
        let busy = app
            .try_state::<audio_runtime::AudioGenerationState>()
            .map(|value| {
                value
                    .busy
                    .load(std::sync::atomic::Ordering::SeqCst)
            })
            .unwrap_or(false);
        if audio_runtime::process::should_idle_stop(
            &status,
            busy,
            audio_settings.idle_unload_minutes,
            crate::models::now_ms(),
        ) {
            let _ = audio.0.stop();
            crate::llm_runtime::process::emit_log(
                &app,
                "system",
                format!(
                    "音坊空闲 {} 分钟，已自动卸载；下次使用声音时需重新启动",
                    audio_settings.idle_unload_minutes
                ),
            );
        }
    });
}

fn spawn_llm_idle_monitor(app: AppHandle) {
    std::thread::spawn(move || loop {
        std::thread::sleep(std::time::Duration::from_secs(30));
        if llm_runtime::process::EXITING.load(std::sync::atomic::Ordering::SeqCst) {
            return;
        }
        let Some(state) = app.try_state::<state::AppState>() else {
            continue;
        };
        let minutes = state.inner.settings.public().llm.idle_unload_minutes;
        if !state.inner.settings.public().vram.enabled || minutes == 0 || state.has_active_runs()
        {
            continue;
        }
        let running = app
            .try_state::<llm_runtime::process::ProcessState>()
            .and_then(|process| {
                llm_runtime::process::llm_server_status(process)
                    .ok()
                    .map(|status| status.running)
            })
            .unwrap_or(false);
        if llm_runtime::idle::should_idle_stop(
            running,
            llm_runtime::idle::active_requests(),
            minutes,
            llm_runtime::idle::last_activity_ms(),
            crate::models::now_ms(),
        ) {
            llm_runtime::process::emit_log(
                &app,
                "system",
                format!(
                    "本地模型空闲 {} 分钟，已自动卸载；下次发送消息会自动拉起",
                    minutes
                ),
            );
            let _ = llm_runtime::process::llm_stop_server(
                app.clone(),
                app.state::<llm_runtime::process::ProcessState>(),
            );
        }
    });
}

/// ComfyUI 手动/外部任务监控：未经过 Aico 任务入口时，也按 ComfyUI 最高优先级让位。
fn spawn_comfy_activity_monitor(app: AppHandle) {
    std::thread::spawn(move || {
        let mut manual_busy = false;
        let mut restore: Option<(String, String)> = None;
        loop {
            std::thread::sleep(std::time::Duration::from_secs(2));
            if llm_runtime::process::EXITING.load(std::sync::atomic::Ordering::SeqCst) {
                return;
            }
            let Some(state) = app.try_state::<state::AppState>() else {
                continue;
            };
            let settings = state.inner.settings.public();
            if !settings.vram.enabled {
                manual_busy = false;
                restore = None;
                continue;
            }
            // Aico 自家 ComfyUI 任务由 yield_for_task/cleanup_after_task 处理，避免双重操作。
            if vram::comfy_task_active() {
                continue;
            }
            let busy = comfy::comfy_queue_busy().ok();
            match (manual_busy, busy) {
                (false, Some(true)) => {
                    manual_busy = true;
                    let _ = stop_audio_force(&app);
                    let status = llm_runtime::process::llm_server_status(
                        app.state::<llm_runtime::process::ProcessState>(),
                    )
                    .ok();
                    if let Some(status) = status.filter(|status| status.running) {
                        if let (Some(model_id), Some(profile_id)) =
                            (status.model_id, status.profile_id)
                        {
                            match llm_runtime::process::llm_stop_server(
                                app.clone(),
                                app.state::<llm_runtime::process::ProcessState>(),
                            ) {
                                Ok(_) => {
                                    restore = Some((model_id, profile_id));
                                    llm_runtime::process::emit_log(
                                        &app,
                                        "system",
                                        "显存调度：检测到 ComfyUI 任务，已卸载音坊与大模型，优先保证生成",
                                    );
                                }
                                Err(error) => llm_runtime::process::emit_log(
                                    &app,
                                    "system",
                                    format!("显存调度：ComfyUI 任务优先，但停止大模型失败：{error}"),
                                ),
                            }
                        }
                    }
                }
                (true, Some(false)) => {
                    manual_busy = false;
                    let target = restore.take();
                    if let Some((model_id, profile_id)) = target {
                        let running = llm_runtime::process::llm_server_status(
                            app.state::<llm_runtime::process::ProcessState>(),
                        )
                        .map(|status| status.running)
                        .unwrap_or(false);
                        if running {
                            continue;
                        }
                        let app_restore = app.clone();
                        tauri::async_runtime::spawn(async move {
                            llm_runtime::process::emit_log(
                                &app_restore,
                                "system",
                                "显存调度：ComfyUI 空闲，恢复本地大模型…",
                            );
                            let _ = llm_runtime::process::llm_start_server(
                                app_restore.clone(),
                                app_restore.state::<llm_runtime::process::ProcessState>(),
                                model_id,
                                profile_id,
                            );
                        });
                    }
                }
                (true, None) => {}
                _ => {}
            }
        }
    });
}

fn fit_main_window(app: &AppHandle) {
    let Some(window) = app.get_webview_window("main") else {
        return;
    };
    let saved = window_state_path(app)
        .and_then(|path| std::fs::read_to_string(path).ok())
        .and_then(|raw| serde_json::from_str::<SavedWindowState>(&raw).ok());
    if let Some(saved) = saved {
        if let Some(bounds) = saved.bounds.filter(|bounds| bounds_visible(app, bounds)) {
            let bounds = clamp_bounds(app, bounds);
            let _ = window.set_size(PhysicalSize::new(bounds.width, bounds.height));
            let _ = window.set_position(PhysicalPosition::new(bounds.x, bounds.y));
            if let Ok(mut guard) = normal_bounds().lock() {
                *guard = Some(bounds);
            }
            if saved.maximized {
                // set_size/set_position are queued on the window event loop; maximizing
                // immediately can beat them and lose the saved restore rect.
                let window = window.clone();
                tauri::async_runtime::spawn(async move {
                    tokio::time::sleep(std::time::Duration::from_millis(150)).await;
                    let _ = window.maximize();
                });
            }
            return;
        }
    }
    let Some(monitor) = window.primary_monitor().ok().flatten() else {
        return;
    };
    let scale = window.scale_factor().unwrap_or(1.0).max(1.0);
    let work = monitor.work_area();
    let work_width = work.size.width as f64;
    let work_height = work.size.height as f64;
    let width = (1200.0_f64.min(work_width / scale - 32.0).max(760.0) * scale).round() as u32;
    let height = (760.0_f64.min(work_height / scale - 80.0).max(440.0) * scale).round() as u32;
    let x = work.position.x + ((work_width - width as f64) / 2.0).max(0.0) as i32;
    let y = work.position.y + ((work_height - height as f64) / 2.0).max(0.0) as i32;
    let _ = window.set_size(PhysicalSize::new(width, height));
    let _ = window.set_position(PhysicalPosition::new(x, y));
    if let Ok(mut guard) = normal_bounds().lock() {
        *guard = Some(WindowBounds {
            x,
            y,
            width,
            height,
        });
    }
}

fn save_window_state(app: &AppHandle) {
    let Some(window) = app.get_webview_window("main") else {
        return;
    };
    if !window.is_maximized().unwrap_or(false) {
        remember_window_bounds(&window);
    }
    let maximized = window.is_maximized().unwrap_or(false);
    let bounds = normal_bounds()
        .lock()
        .ok()
        .and_then(|guard| *guard)
        .or_else(|| {
            let position = window.outer_position().ok()?;
            let size = window.outer_size().ok()?;
            Some(WindowBounds {
                x: position.x,
                y: position.y,
                width: size.width,
                height: size.height,
            })
        });
    let Some(path) = window_state_path(app) else {
        return;
    };
    if let Ok(raw) = serde_json::to_string(&SavedWindowState { bounds, maximized }) {
        let _ = std::fs::write(path, raw);
    }
}

pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_dialog::init())
        .setup(|app| {
            let state = state::AppState::initialize(app.handle())
                .map_err(|error| -> Box<dyn std::error::Error> { Box::new(error) })?;
            app.manage(llm_runtime::process::ProcessState::default());
            app.manage(audio_runtime::AudioState::default());
            app.manage(audio_runtime::AudioGenerationState::default());
            llm_runtime::process::set_app_handle(app.handle().clone());
            llm_runtime::idle::set_ensure_handler(llm_runtime::process::ensure_provider_ready_impl);
            vram::set_host(std::sync::Arc::new(SchedulerHostImpl {
                app: app.handle().clone(),
            }));
            app.manage(state);
            fit_main_window(app.handle());
            let state = app.state::<state::AppState>();
            remote::reset_on_launch(&state);
            let connectors = state.inner.connectors.clone();
            let comfy = state.inner.comfy.clone();
            let settings = state.inner.settings.public();
            // 音坊引擎默认不常驻；开启「随应用启动」后独立线程加载，不阻塞壳启动。
            if settings.audio.auto_start && !settings.audio.engine_dir.trim().is_empty() {
                let manager = app.state::<audio_runtime::AudioState>().0.clone();
                let audio = settings.audio.clone();
                let data_dir = state.inner.data_dir.clone();
                std::thread::spawn(move || {
                    let _ = manager.start(&audio.engine_dir, audio.port, &audio.launch_args, &data_dir);
                });
            }
            spawn_audio_idle_monitor(app.handle().clone());
            spawn_llm_idle_monitor(app.handle().clone());
            spawn_comfy_activity_monitor(app.handle().clone());
            tauri::async_runtime::spawn(async move {
                // 随应用启动：先拉起本地 ComfyUI，就绪后再连接 ComfyUI MCP。
                if settings.comfyui.auto_start {
                    let path = settings.comfyui.portable_path.trim().to_string();
                    let should_connect =
                        !path.is_empty() || crate::comfy::port_open(crate::comfy::COMFY_PORT);
                    if !path.is_empty() {
                        let args = settings.comfyui.launch_args.clone();
                        let manager = comfy.clone();
                        let launch_path = path.clone();
                        let _ = tokio::task::spawn_blocking(move || {
                            manager.ensure_started(&launch_path, &args);
                        })
                        .await;
                        let deadline =
                            std::time::Instant::now() + std::time::Duration::from_secs(120);
                        loop {
                            let status = comfy.status();
                            if matches!(status.state.as_str(), "running" | "external" | "error") {
                                break;
                            }
                            if std::time::Instant::now() >= deadline {
                                break;
                            }
                            tokio::time::sleep(std::time::Duration::from_millis(500)).await;
                        }
                    }
                    if should_connect {
                        let connector_id = if settings.agent.connector_id.trim().is_empty() {
                            "comfyui-mcp".to_string()
                        } else {
                            settings.agent.connector_id.trim().to_string()
                        };
                        let _ = connectors
                            .ensure_ready(&connector_id, std::time::Duration::from_secs(120))
                            .await;
                    }
                }
                if let Ok(items) = connectors.list() {
                    for item in items.into_iter().filter(|item| item.config.auto_start) {
                        let _ = connectors.start(&item.config.id);
                    }
                }
            });
            Ok(())
        })
        .on_window_event(|window, event| {
            if window.label() != "main" {
                return;
            }
            if let Some(webview) = window.app_handle().get_webview_window("main") {
                if matches!(
                    event,
                    tauri::WindowEvent::Moved(_) | tauri::WindowEvent::Resized(_)
                ) {
                    remember_window_bounds(&webview);
                }
            }
            if matches!(event, tauri::WindowEvent::CloseRequested { .. }) {
                save_window_state(window.app_handle());
                let state = window.state::<state::AppState>();
                remote::stop_for_exit(&state);
                state.inner.connectors.stop_all();
                // 关闭 Aico 时停掉本地模型服务；Provider 保留，供下次启动后聊天懒启动。
                if let Some(llm_state) = window.try_state::<llm_runtime::process::ProcessState>() {
                    llm_runtime::process::shutdown(&llm_state);
                }
                if let Some(audio_state) = window.try_state::<audio_runtime::AudioState>() {
                    audio_state.0.shutdown();
                }
                // 关闭 Aico 时同步停 ComfyUI 并释放端口（设置里可关）。
                if state
                    .inner
                    .settings
                    .public()
                    .comfyui
                    .stop_on_exit
                {
                    state.inner.comfy.stop_for_exit();
                } else {
                    let _ = state.inner.comfy.stop();
                }
                let tokens: Vec<_> = state
                    .inner
                    .runs
                    .lock()
                    .map(|runs| runs.values().map(|run| run.token.clone()).collect())
                    .unwrap_or_default();
                for token in tokens {
                    token.cancel();
                }
                if let Some(canvas) = window.app_handle().get_webview_window("comfy-canvas") {
                    let _ = canvas.close();
                }
            }
        })
        .invoke_handler(tauri::generate_handler![
            commands::app::bootstrap,
            commands::app::save_settings,
            commands::app::restart_app,
            commands::agent::respond_approval,
            commands::catalog::tool_catalog,
            commands::llm_runtime::llm_config_load,
            commands::llm_runtime::llm_config_save,
            commands::llm_runtime::llm_pick_files,
            commands::llm_runtime::llm_expand_paths,
            commands::llm_runtime::llm_inspect_model,
            commands::llm_runtime::llm_pick_server_dir,
            commands::llm_runtime::llm_pick_server_file,
            llm_runtime::process::llm_start_server,
            llm_runtime::process::llm_stop_server,
            llm_runtime::process::llm_server_status,
            llm_runtime::process::llm_check_orphan_server,
            llm_runtime::process::llm_kill_orphan_server,
            llm_runtime::process::llm_free_memory,
            llm_runtime::process::release_all_resources,
            llm_runtime::process::llm_read_request_log,
            llm_runtime::metrics::llm_gpu_info,
            llm_runtime::metrics::llm_gpu_stats,
            commands::settings::upsert_provider,
            commands::settings::delete_provider,
            commands::settings::set_default_provider,
            commands::settings::test_provider,
            commands::settings::fetch_provider_models,
            commands::settings::upsert_role,
            commands::settings::delete_role,
            commands::settings::set_default_role,
            commands::settings::upsert_prompt_preset,
            commands::settings::delete_prompt_preset,
            commands::schedule::optimize_local_schedule,
            commands::search::search_settings,
            commands::search::save_search_settings,
            commands::search::test_search,
            commands::skills::skills_list,
            commands::skills::skills_admin_list,
            commands::skills::skill_rename,
            commands::skills::skill_read,
            commands::skills::skill_read_file,
            commands::skills::skill_save,
            commands::skills::skill_import,
            commands::skills::skill_import_folder,
            commands::skills::skill_import_library,
            commands::skills::skill_update_folder_meta,
            commands::skills::skill_delete,
            commands::skills::skill_reset,
            commands::workflows::workflow_presets,
            commands::workflows::sync_local_workflows,
            commands::workflows::list_local_workflows,
            commands::workflows::preflight_local_workflow,
            commands::workflows::run_workflow_from_card,
            commands::workflows::retry_workflow_run,
            commands::workflows::resume_workflow_run,
            commands::generation::retry_generation,
            commands::conversations::list_conversations,
            commands::conversations::get_conversation,
            commands::conversations::create_conversation,
            commands::conversations::update_conversation,
            commands::conversations::delete_conversation,
            commands::conversations::branch_conversation,
            commands::conversations::search_messages,
            commands::chat::send_message,
            commands::chat::regenerate_message,
            commands::chat::resend_user_message,
            commands::chat::cancel_run,
            commands::clipboard::read_clipboard_text,
            commands::chat::chat_interject,
            commands::messages::delete_message,
            commands::messages::restore_messages,
            commands::attachments::save_attachment,
            commands::attachments::save_pasted_image,
            commands::attachments::delete_attachment,
            commands::assets::list_assets,
            commands::assets::get_asset_project,
            commands::assets::list_assets_page,
            commands::assets::create_prompt_asset,
            commands::assets::create_text_asset,
            commands::assets::save_attachment_asset,
            commands::assets::asset_lineage,
            commands::storyboards::generate_storyboard,
            commands::assets::import_asset,
            commands::assets::update_asset_subtype,
            commands::assets::update_asset,
            commands::assets::delete_asset,
            commands::projects::list_projects,
            commands::projects::create_project,
            commands::projects::update_project,
            commands::projects::delete_project,
            commands::projects::get_project_detail,
            commands::projects::set_conversation_project,
            commands::projects::set_asset_project,
            commands::gallery::gallery_scan,
            commands::gallery::gallery_import,
            commands::gallery::gallery_import_many,
            commands::gallery::gallery_delete_files,
            commands::data::export_conversation,
            commands::data::get_storage_stats,
            commands::data::create_backup,
            commands::data::list_backups,
            commands::data::prepare_restore,
            commands::data::take_restore_result,
            commands::data::clear_all_data,
            commands::data::cleanup_unused_media,
            commands::free_api::free_models_pins,
            commands::free_api::free_models_catalog,
            commands::free_api::free_models_set_pin,
            commands::free_api::free_models_test,
            commands::connectors::connectors_list,
            commands::connectors::connector_save,
            commands::connectors::connector_delete,
            commands::connectors::connector_set_default,
            commands::connectors::connector_start,
            commands::connectors::connector_stop,
            commands::connectors::connector_probe,
            commands::connectors::connector_logs,
            commands::connectors::open_comfy_canvas,
            commands::comfy::comfy_local_status,
            commands::comfy::comfy_lan_url,
            commands::comfy::comfy_cancel_generation,
            commands::comfy::comfy_local_start,
            commands::comfy::comfy_local_stop,
            commands::comfy::comfy_local_restart,
            commands::comfy::comfy_maintenance_status,
            commands::comfy::comfy_maintenance_cancel,
            commands::comfy::comfy_maintenance_update,
            commands::comfy::comfy_install_node,
            commands::comfy::comfy_nodes_list,
            commands::comfy::comfy_nodes_check_updates,
            commands::comfy::comfy_node_set_enabled,
            commands::comfy::comfy_node_uninstall,
            commands::comfy::comfy_node_update,
            commands::comfy::comfy_kernel_update,
            commands::comfy::comfy_embedded_place,
            commands::comfy::comfy_embedded_hide,
            commands::comfy::comfy_embedded_reload,
            commands::comfy::comfy_embedded_ready,
            commands::audio::audio_engine_probe,
            commands::audio::audio_engine_status,
            commands::audio::audio_engine_start,
            commands::audio::audio_engine_stop,
            commands::audio::audio_import_reference,
            commands::audio::audio_allow_media,
            commands::audio::audio_extract_reference,
            commands::audio::audio_generate,
            commands::audio::audio_cancel_generation,
            commands::audio::audio_save_voice,
            commands::audio::audio_export_voice,
            commands::audio::audio_import_voice,
            commands::audio::audio_list_voices,
            commands::audio::audio_convert,
            commands::audio::audio_update_voice,
            commands::audio::audio_delete_voice,
            commands::audio::audio_list_outputs,
            commands::audio::audio_delete_output,
            commands::audio::audio_rename_output,
            commands::audio::audio_cache_info,
            commands::audio::audio_clean_imports,
            commands::audio::audio_clean_logs,
            commands::audio::audio_kill_port_owner,
            commands::usage::usage_stats,
            commands::health::agent_health_check,
            commands::health::agent_health_fix,
            remote::remote_status,
            remote::remote_start,
            remote::remote_stop,
            remote::remote_rotate_token,
            remote::remote_refresh_pair_code,
            remote::remote_revoke_pairs,
            remote::remote_download_cloudflared,
        ])
        .build(tauri::generate_context!())
        .expect("error while building Aico")
        .run(|app_handle, event| {
            // 兜底：任何退出路径（关闭窗口/系统关机/任务栏退出）都强杀本地模型引擎，
            // CloseRequested 只覆盖主窗口关闭这一条路径。
            if matches!(
                event,
                tauri::RunEvent::ExitRequested { .. } | tauri::RunEvent::Exit
            ) {
                save_window_state(app_handle);
                let state = app_handle.state::<llm_runtime::process::ProcessState>();
                llm_runtime::process::shutdown(&state);
                if let Some(audio) = app_handle.try_state::<audio_runtime::AudioState>() {
                    audio.0.shutdown();
                }
                remote::shutdown();
            }
        });
}
