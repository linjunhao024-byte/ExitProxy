use super::*;
use std::sync::atomic::AtomicU64;
use tauri::{Emitter, Manager};

const DEFAULT_PROBE_URL: &str = "https://www.gstatic.com/generate_204";
const MAX_GUARD_EVENTS: usize = 80;
const MAX_BACKUP_CANDIDATES: usize = 8;

static GUARD_EVAL_LOCK: Mutex<()> = Mutex::new(());
static GUARD_EVENT_SEQ: AtomicU64 = AtomicU64::new(1);

#[derive(Debug, Serialize, Deserialize, Clone)]
#[serde(rename_all = "camelCase", default)]
pub struct GuardSettings {
    pub enabled: bool,
    pub interval_secs: u64,
    pub failure_threshold: u32,
    pub cooldown_secs: u64,
    pub probe_url: String,
    pub timeout_secs: u64,
    pub backup_node_ids: Vec<String>,
}

impl Default for GuardSettings {
    fn default() -> Self {
        Self {
            enabled: false,
            interval_secs: 30,
            failure_threshold: 2,
            cooldown_secs: 300,
            probe_url: DEFAULT_PROBE_URL.to_string(),
            timeout_secs: 8,
            backup_node_ids: Vec::new(),
        }
    }
}

#[derive(Debug, Serialize, Deserialize, Clone, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct GuardRuntime {
    pub active_node_id: String,
    pub active_node_name: String,
    pub last_checked_at: u64,
    pub last_ok_at: u64,
    pub last_delay_ms: u32,
    pub last_status: u16,
    pub last_error: String,
    pub consecutive_failures: u32,
    pub checks_total: u64,
    pub checks_failed: u64,
    pub switches_total: u64,
    pub cooldown_until: u64,
    pub last_switch_at: u64,
    pub last_switch_from: String,
    pub last_switch_from_id: String,
    pub last_switch_to: String,
    pub last_result: String,
    pub last_message: String,
    pub switching: bool,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct GuardEvent {
    pub id: String,
    pub ts: u64,
    pub kind: String,
    pub node_id: String,
    pub node_name: String,
    pub target_id: String,
    pub target_name: String,
    pub ok: bool,
    pub latency_ms: u32,
    pub message: String,
}

#[derive(Debug, Serialize, Deserialize, Clone, Default)]
#[serde(rename_all = "camelCase", default)]
pub(super) struct GuardState {
    pub(super) runtime: GuardRuntime,
    pub(super) events: Vec<GuardEvent>,
    pub(super) maintenance_until: u64,
}

#[derive(Debug, Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct GuardView {
    pub settings: GuardSettings,
    pub runtime: GuardRuntime,
    pub events: Vec<GuardEvent>,
    pub active_node_id: String,
    pub active_node_name: String,
    pub now: u64,
    pub cooldown_remaining_secs: u64,
    pub maintenance_until: u64,
    pub maintenance_remaining_secs: u64,
    pub phase: String,
    pub v2rayn_running: bool,
    pub proxy_port: u16,
    pub proxy_listening: bool,
    pub warnings: Vec<String>,
}

fn settings_path(dir: &Path) -> PathBuf {
    dir.join("guard-settings.json")
}

fn state_path(dir: &Path) -> PathBuf {
    dir.join("guard-state.json")
}

pub(super) fn normalize_settings(mut settings: GuardSettings) -> Result<GuardSettings, String> {
    settings.interval_secs = settings.interval_secs.clamp(10, 600);
    settings.failure_threshold = settings.failure_threshold.clamp(1, 10);
    settings.cooldown_secs = settings.cooldown_secs.clamp(30, 86_400);
    settings.timeout_secs = settings.timeout_secs.clamp(3, 30);
    let raw_url = settings.probe_url.trim();
    let url = if raw_url.is_empty() { DEFAULT_PROBE_URL } else { raw_url };
    settings.probe_url = normalize_probe_url(url)?;
    let mut seen = HashSet::new();
    settings.backup_node_ids = settings
        .backup_node_ids
        .into_iter()
        .map(|id| id.trim().to_string())
        .filter(|id| !id.is_empty() && seen.insert(id.clone()))
        .take(MAX_BACKUP_CANDIDATES)
        .collect();
    Ok(settings)
}

pub(super) fn load_settings(dir: &Path) -> GuardSettings {
    let raw = fs::read_to_string(settings_path(dir))
        .ok()
        .and_then(|text| serde_json::from_str::<GuardSettings>(text.trim_start_matches('\u{feff}')).ok())
        .unwrap_or_default();
    let mut candidate = raw;
    if normalize_probe_url(candidate.probe_url.trim()).is_err() {
        candidate.probe_url = DEFAULT_PROBE_URL.to_string();
    }
    normalize_settings(candidate).unwrap_or_default()
}

pub(super) fn save_settings(dir: &Path, settings: &GuardSettings) -> Result<(), String> {
    fs::create_dir_all(dir).map_err(|e| format!("创建应用数据目录失败：{e}"))?;
    let text = serde_json::to_string_pretty(settings).map_err(|e| format!("序列化守护设置失败：{e}"))?;
    fs::write(settings_path(dir), text).map_err(|e| format!("保存守护设置失败：{e}"))
}

pub(super) fn load_state(dir: &Path) -> GuardState {
    let mut state = fs::read_to_string(state_path(dir))
        .ok()
        .and_then(|text| serde_json::from_str::<GuardState>(text.trim_start_matches('\u{feff}')).ok())
        .unwrap_or_default();
    state.runtime.switching = false;
    if state.events.len() > MAX_GUARD_EVENTS {
        state.events.truncate(MAX_GUARD_EVENTS);
    }
    state
}

pub(super) fn save_state(dir: &Path, state: &GuardState) -> Result<(), String> {
    fs::create_dir_all(dir).map_err(|e| format!("创建应用数据目录失败：{e}"))?;
    let text = serde_json::to_string_pretty(state).map_err(|e| format!("序列化守护状态失败：{e}"))?;
    fs::write(state_path(dir), text).map_err(|e| format!("保存守护状态失败：{e}"))
}

#[allow(clippy::too_many_arguments)]
pub(super) fn push_event(
    state: &mut GuardState,
    ts: u64,
    kind: &str,
    node_id: &str,
    node_name: &str,
    target_id: &str,
    target_name: &str,
    ok: bool,
    latency_ms: u32,
    message: String,
) {
    let seq = GUARD_EVENT_SEQ.fetch_add(1, Ordering::Relaxed);
    let event = GuardEvent {
        id: format!("{ts}-{seq}"),
        ts,
        kind: kind.to_string(),
        node_id: node_id.to_string(),
        node_name: node_name.to_string(),
        target_id: target_id.to_string(),
        target_name: target_name.to_string(),
        ok,
        latency_ms,
        message,
    };
    state.events.insert(0, event);
    if state.events.len() > MAX_GUARD_EVENTS {
        state.events.truncate(MAX_GUARD_EVENTS);
    }
}

fn resolve_active_node(root: &Path) -> Option<(String, String)> {
    let gui = read_gui_config(root).ok()?;
    let active_id = value_string(gui.get("IndexId"));
    if active_id.is_empty() {
        return None;
    }
    let name = read_db_snapshot(root)
        .ok()
        .and_then(|snapshot| snapshot.rows.iter().find(|row| row.id == active_id).map(|row| row.remarks.clone()))
        .unwrap_or_default();
    Some((active_id, name))
}

fn read_proxy_state(root: &Path) -> (bool, u16, bool) {
    let running = is_process_running("v2rayN.exe");
    let port = read_gui_config(root)
        .ok()
        .and_then(|gui| {
            gui.get("Inbound")
                .and_then(|value| value.as_array())
                .and_then(|items| items.first())
                .map(|item| value_i64(item.get("LocalPort")) as u16)
        })
        .filter(|port| *port > 0)
        .unwrap_or(10808);
    let listening = running && is_port_listening(port);
    (running, port, listening)
}

fn probe_health(
    config_path: &str,
    node_id: &str,
    probe_url: &str,
    timeout_secs: u64,
) -> (bool, u16, u32, String) {
    match probe::test_node_url_blocking(
        config_path.to_string(),
        node_id.to_string(),
        probe_url.to_string(),
        Some(timeout_secs),
    ) {
        Ok(result) => {
            let healthy = result.ok && result.status > 0 && result.status < 400;
            let detail = if healthy {
                String::new()
            } else if !result.ok {
                result
                    .error
                    .clone()
                    .filter(|text| !text.trim().is_empty())
                    .unwrap_or_else(|| format!("网址探测失败（HTTP {}）", result.status))
            } else {
                format!("HTTP {}", result.status)
            };
            (healthy, result.status, result.latency_ms, detail)
        }
        Err(err) => (false, 0, 0, err),
    }
}

pub(super) fn compute_phase(
    settings: &GuardSettings,
    runtime: &GuardRuntime,
    v2rayn_running: bool,
    cooldown_remaining_secs: u64,
) -> &'static str {
    if !settings.enabled {
        return "disabled";
    }
    if runtime.switching || runtime.last_result == "switching" {
        return "switching";
    }
    if !v2rayn_running {
        return "paused";
    }
    if runtime.last_checked_at == 0 {
        return "waiting";
    }
    if runtime.last_result == "healthy" {
        return "healthy";
    }
    if cooldown_remaining_secs > 0 {
        return "cooldown";
    }
    match runtime.last_result.as_str() {
        "failed" | "cooldown" | "no_candidate" | "switch_failed" | "error" => "degraded",
        "switched" => "cooldown",
        _ => "waiting",
    }
}

pub(super) fn build_guard_view(dir: &Path, root: Option<&Path>, now: u64) -> GuardView {
    let settings = load_settings(dir);
    let state = load_state(dir);
    let live = root.and_then(resolve_active_node);
    let (active_id, active_name) = match live {
        Some((id, name)) => (id, name),
        None => (
            state.runtime.active_node_id.clone(),
            state.runtime.active_node_name.clone(),
        ),
    };
    let (running, port, listening) = root.map(read_proxy_state).unwrap_or((false, 10808, false));
    let cooldown_remaining = state.runtime.cooldown_until.saturating_sub(now);
    let maintenance_remaining = state.maintenance_until.saturating_sub(now);
    let mut phase = compute_phase(&settings, &state.runtime, running, cooldown_remaining).to_string();
    if maintenance_remaining > 0 && phase != "disabled" && phase != "switching" {
        phase = "maintenance".to_string();
    }
    let mut warnings = Vec::new();
    if settings.enabled && maintenance_remaining > 0 {
        warnings.push(format!(
            "处于维护窗口：剩余 {}，期间暂停自动探测与切换（可手动检测）。",
            shorten_text(&format!("{maintenance_remaining} 秒"), 40)
        ));
    }
    if settings.enabled && settings.backup_node_ids.is_empty() {
        warnings.push("尚未选择备用节点：连续失败时只会记录告警，不会自动切换。".to_string());
    }
    if settings.enabled && !running {
        warnings.push("v2rayN 未运行：健康守护已暂停自动探测与切换。".to_string());
    }
    if settings.enabled && state.runtime.last_result == "no_candidate" {
        warnings.push("最近一次故障没有找到可用备用节点，请检查备用列表或稍后重试。".to_string());
    }
    GuardView {
        settings,
        runtime: state.runtime,
        events: state.events,
        active_node_id: active_id,
        active_node_name: active_name,
        now,
        cooldown_remaining_secs: cooldown_remaining,
        maintenance_until: state.maintenance_until,
        maintenance_remaining_secs: maintenance_remaining,
        phase,
        v2rayn_running: running,
        proxy_port: port,
        proxy_listening: listening,
        warnings,
    }
}

#[allow(clippy::too_many_arguments)]
fn try_auto_switch(
    app: &tauri::AppHandle,
    dir: &Path,
    root: &Path,
    state: &mut GuardState,
    snapshot: &DbSnapshot,
    active_row: &ProfileRow,
    settings: &GuardSettings,
    now: u64,
) {
    let config_path = root.to_string_lossy().to_string();
    let active_id = active_row.id.clone();
    let active_name = active_row.remarks.clone();
    let candidates: Vec<ProfileRow> = settings
        .backup_node_ids
        .iter()
        .filter(|id| *id != &active_id)
        .filter_map(|id| snapshot.rows.iter().find(|row| &row.id == id).cloned())
        .take(MAX_BACKUP_CANDIDATES)
        .collect();
    if candidates.is_empty() {
        state.runtime.last_result = "no_candidate".to_string();
        state.runtime.last_message = "活动节点连续失败，但备用列表中找不到可用节点".to_string();
        push_event(
            state,
            now,
            "no_candidate",
            &active_id,
            &active_name,
            "",
            "",
            false,
            0,
            "活动节点连续失败，但备用列表中没有仍存在的节点，未切换".to_string(),
        );
        return;
    }

    let mut chosen: Option<(ProfileRow, u16, u32)> = None;
    let mut failed_summaries: Vec<String> = Vec::new();
    for candidate in candidates {
        let (ok, status, latency_ms, error) =
            probe_health(&config_path, &candidate.id, &settings.probe_url, settings.timeout_secs);
        if ok {
            chosen = Some((candidate, status, latency_ms));
            break;
        }
        failed_summaries.push(format!("{}：{}", candidate.remarks, shorten_text(&error, 90)));
    }

    let Some((candidate, status, latency_ms)) = chosen else {
        state.runtime.cooldown_until = now.saturating_add(settings.cooldown_secs);
        state.runtime.last_result = "no_candidate".to_string();
        let summary = shorten_text(&failed_summaries.join("；"), 220);
        let message = format!("备用节点均不可用，未切换：{summary}");
        state.runtime.last_message = message.clone();
        push_event(
            state,
            now,
            "no_candidate",
            &active_id,
            &active_name,
            "",
            "",
            false,
            0,
            message.clone(),
        );
        save_state(dir, state).ok();
        send_tray_notification(app, "ExitProxy 健康守护", &message);
        return;
    };

    let fresh = load_settings(dir);
    if !fresh.enabled {
        state.runtime.last_result = "idle".to_string();
        state.runtime.last_message = "守护已关闭，已取消本次自动切换".to_string();
        return;
    }

    state.runtime.switching = true;
    state.runtime.last_result = "switching".to_string();
    state.runtime.last_message = format!("正在自动切换到备用节点「{}」…", candidate.remarks);
    save_state(dir, state).ok();

    let switch_result = switch_active_node_blocking(config_path, candidate.id.clone());
    state.runtime.switching = false;
    match switch_result {
        Ok(_message) => {
            state.runtime.active_node_id = candidate.id.clone();
            state.runtime.active_node_name = candidate.remarks.clone();
            state.runtime.last_result = "switched".to_string();
            state.runtime.last_ok_at = now;
            state.runtime.last_delay_ms = latency_ms;
            state.runtime.last_status = status;
            state.runtime.last_error.clear();
            state.runtime.consecutive_failures = 0;
            state.runtime.last_checked_at = now;
            state.runtime.last_switch_at = now;
            state.runtime.last_switch_from = active_name.clone();
            state.runtime.last_switch_from_id = active_id.clone();
            state.runtime.last_switch_to = candidate.remarks.clone();
            state.runtime.switches_total = state.runtime.switches_total.saturating_add(1);
            state.runtime.cooldown_until = now.saturating_add(settings.cooldown_secs);
            let message = format!(
                "活动节点「{}」连续失败，已自动切换到「{}」（探测 {} ms）",
                active_name, candidate.remarks, latency_ms
            );
            state.runtime.last_message = message.clone();
            push_event(
                state,
                now,
                "switch",
                &active_id,
                &active_name,
                &candidate.id,
                &candidate.remarks,
                true,
                latency_ms,
                message.clone(),
            );
            save_state(dir, state).ok();
            let payload = json!({
                "message": format!("健康守护已自动切换到「{}」", candidate.remarks),
                "from": active_name,
                "fromId": active_id,
                "to": candidate.remarks,
                "toId": candidate.id,
            });
            let _ = app.emit("guard-switched", payload);
            send_tray_notification(app, "ExitProxy 自动切换", &message);
        }
        Err(err) => {
            state.runtime.last_result = "switch_failed".to_string();
            state.runtime.cooldown_until = now.saturating_add(settings.cooldown_secs);
            let message = format!(
                "自动切换到「{}」失败：{}",
                candidate.remarks,
                shorten_text(&err, 200)
            );
            state.runtime.last_message = message.clone();
            push_event(
                state,
                now,
                "switch_failed",
                &active_id,
                &active_name,
                &candidate.id,
                &candidate.remarks,
                false,
                latency_ms,
                message.clone(),
            );
            save_state(dir, state).ok();
            send_tray_notification(app, "ExitProxy 健康守护", &message);
        }
    }
}

pub(super) fn run_guard_cycle(
    app: &tauri::AppHandle,
    dir: &Path,
    root: &Path,
    manual: bool,
) -> Result<(), String> {
    let _eval_guard = GUARD_EVAL_LOCK
        .try_lock()
        .map_err(|_| "健康守护正在检测或切换中，请稍后再试".to_string())?;
    let settings = load_settings(dir);
    if !manual && !settings.enabled {
        return Ok(());
    }
    let now = now_unix();
    let mut state = load_state(dir);
    state.runtime.switching = false;
    let (running, _port, _listening) = read_proxy_state(root);

    let gui = read_gui_config(root).map_err(|e| format!("读取 v2rayN 配置失败：{e}"))?;
    let active_id = value_string(gui.get("IndexId"));
    let snapshot = read_db_snapshot(root).map_err(|e| format!("读取节点数据库失败：{e}"))?;
    let active_row = snapshot.rows.iter().find(|row| row.id == active_id).cloned();
    let active_name = active_row
        .as_ref()
        .map(|row| row.remarks.clone())
        .unwrap_or_default();
    state.runtime.active_node_id = active_id.clone();
    state.runtime.active_node_name = active_name.clone();

    if active_row.is_none() {
        let prev = state.runtime.last_result.clone();
        state.runtime.last_result = "error".to_string();
        state.runtime.last_message = "未找到当前活动节点，跳过健康检测".to_string();
        if prev != "error" {
            push_event(
                &mut state,
                now,
                "error",
                &active_id,
                "",
                "",
                "",
                false,
                0,
                "未找到当前活动节点，跳过健康检测".to_string(),
            );
        }
        save_state(dir, &state)?;
        return Ok(());
    }
    let active_row = active_row.expect("checked above");

    if !manual && now < state.maintenance_until {
        let remain = state.maintenance_until - now;
        let prev = state.runtime.last_result.clone();
        state.runtime.last_result = "maintenance".to_string();
        state.runtime.last_message = format!("处于维护窗口（剩余 {remain} 秒），暂停自动探测与切换");
        if prev != "maintenance" {
            push_event(
                &mut state,
                now,
                "maintenance",
                &active_row.id,
                &active_row.remarks,
                "",
                "",
                true,
                0,
                format!("已进入维护窗口（剩余 {remain} 秒），自动探测与切换暂停"),
            );
        }
        save_state(dir, &state)?;
        return Ok(());
    }

    if settings.enabled && !running && !manual {
        let prev = state.runtime.last_result.clone();
        state.runtime.last_result = "paused".to_string();
        state.runtime.last_message = "v2rayN 未运行，已跳过本轮健康检测（不自动切换）".to_string();
        if prev != "paused" {
            push_event(
                &mut state,
                now,
                "skip",
                &active_id,
                &active_name,
                "",
                "",
                false,
                0,
                "v2rayN 未运行，健康守护暂停自动探测与切换".to_string(),
            );
        }
        save_state(dir, &state)?;
        return Ok(());
    }

    let config_path = root.to_string_lossy().to_string();
    let prev_result = state.runtime.last_result.clone();
    let (ok, status, latency_ms, error) =
        probe_health(&config_path, &active_row.id, &settings.probe_url, settings.timeout_secs);
    state.runtime.last_checked_at = now;
    state.runtime.checks_total = state.runtime.checks_total.saturating_add(1);
    state.runtime.last_status = status;
    state.runtime.last_delay_ms = latency_ms;

    if ok {
        let recovering = matches!(
            prev_result.as_str(),
            "failed" | "cooldown" | "no_candidate" | "switch_failed" | "switched" | "paused" | "maintenance"
        );
        state.runtime.consecutive_failures = 0;
        state.runtime.last_ok_at = now;
        state.runtime.last_error.clear();
        state.runtime.last_result = "healthy".to_string();
        state.runtime.last_message = format!("节点健康 · {latency_ms} ms · HTTP {status}");
        if prev_result != "healthy" {
            let kind = if recovering { "recover" } else { "ok" };
            let message = if recovering {
                format!("连接已恢复：活动节点「{}」健康（{latency_ms} ms，HTTP {status}）", active_row.remarks)
            } else {
                format!("活动节点「{}」健康（{latency_ms} ms，HTTP {status}）", active_row.remarks)
            };
            push_event(
                &mut state,
                now,
                kind,
                &active_row.id,
                &active_row.remarks,
                "",
                "",
                true,
                latency_ms,
                message,
            );
        }
        save_state(dir, &state)?;
        return Ok(());
    }

    state.runtime.checks_failed = state.runtime.checks_failed.saturating_add(1);
    state.runtime.consecutive_failures = state.runtime.consecutive_failures.saturating_add(1);
    state.runtime.last_error = error.clone();
    state.runtime.last_result = "failed".to_string();
    let failures = state.runtime.consecutive_failures;
    state.runtime.last_message = format!(
        "探测失败（连续 {failures}/{}）：{}",
        settings.failure_threshold, error
    );
    push_event(
        &mut state,
        now,
        if manual { "manual_fail" } else { "fail" },
        &active_row.id,
        &active_row.remarks,
        "",
        "",
        false,
        0,
        format!(
            "活动节点「{}」探测失败（第 {} 次，阈值 {}）：{}",
            active_row.remarks,
            failures,
            settings.failure_threshold,
            shorten_text(&error, 180)
        ),
    );

    if settings.enabled && running && failures >= settings.failure_threshold {
        if now < state.runtime.cooldown_until {
            let remain = state.runtime.cooldown_until - now;
            state.runtime.last_result = "cooldown".to_string();
            state.runtime.last_message = format!("节点连续失败，处于切换冷却期（剩余 {remain} 秒）");
            if prev_result != "cooldown" {
                push_event(
                    &mut state,
                    now,
                    "cooldown",
                    &active_row.id,
                    &active_row.remarks,
                    "",
                    "",
                    false,
                    0,
                    format!("活动节点连续失败，但仍在切换冷却期（剩余 {remain} 秒），暂不切换"),
                );
            }
        } else {
            try_auto_switch(app, dir, root, &mut state, &snapshot, &active_row, &settings, now);
        }
    }
    save_state(dir, &state)?;
    Ok(())
}

pub(super) fn spawn_guard_monitor(app: tauri::AppHandle) {
    std::thread::spawn(move || {
        std::thread::sleep(Duration::from_secs(14));
        loop {
            if EXITING.load(Ordering::SeqCst) {
                break;
            }
            if let Ok(dir) = app.path().app_config_dir() {
                let settings = load_settings(&dir);
                if settings.enabled {
                    if let Some(root) = current_watch_root() {
                        let state = load_state(&dir);
                        let now = now_unix();
                        let due = state.runtime.last_checked_at == 0
                            || now
                                >= state
                                    .runtime
                                    .last_checked_at
                                    .saturating_add(settings.interval_secs);
                        if due && now >= state.maintenance_until {
                            if let Err(err) = run_guard_cycle(&app, &dir, &root, false) {
                                eprintln!("guard cycle skipped/failed: {err}");
                            }
                        }
                    }
                }
            }
            std::thread::sleep(Duration::from_secs(2));
        }
    });
}

fn guard_dir(app: &tauri::AppHandle) -> Result<PathBuf, String> {
    app.path()
        .app_config_dir()
        .map_err(|e| format!("无法定位应用配置目录：{e}"))
}

fn resolve_guard_root(config_path: Option<String>) -> Option<PathBuf> {
    config_path
        .filter(|path| !path.trim().is_empty())
        .map(|path| normalize_v2rayn_dir(&path))
        .or_else(current_watch_root)
}

#[tauri::command]
pub async fn get_guard_view(
    app: tauri::AppHandle,
    config_path: Option<String>,
) -> Result<GuardView, String> {
    let dir = guard_dir(&app)?;
    tauri::async_runtime::spawn_blocking(move || {
        let root = resolve_guard_root(config_path);
        Ok(build_guard_view(&dir, root.as_deref(), now_unix()))
    })
    .await
    .map_err(|e| format!("读取健康守护状态失败：{e}"))?
}

#[tauri::command]
#[allow(clippy::too_many_arguments)]
pub async fn update_guard_settings(
    app: tauri::AppHandle,
    enabled: bool,
    interval_secs: u64,
    failure_threshold: u32,
    cooldown_secs: u64,
    probe_url: String,
    timeout_secs: u64,
    backup_node_ids: Vec<String>,
    config_path: Option<String>,
) -> Result<GuardView, String> {
    let dir = guard_dir(&app)?;
    tauri::async_runtime::spawn_blocking(move || {
        let next = normalize_settings(GuardSettings {
            enabled,
            interval_secs,
            failure_threshold,
            cooldown_secs,
            probe_url,
            timeout_secs,
            backup_node_ids,
        })?;
        fs::create_dir_all(&dir).map_err(|e| format!("创建应用数据目录失败：{e}"))?;
        let previous = load_settings(&dir);
        let mut state = load_state(&dir);
        let now = now_unix();
        save_settings(&dir, &next)?;
        if next.enabled != previous.enabled {
            if next.enabled {
                state.runtime.consecutive_failures = 0;
                state.runtime.cooldown_until = 0;
                state.runtime.last_result = "waiting".to_string();
                state.runtime.last_message = "已开启健康守护，等待首次检测".to_string();
                push_event(
                    &mut state,
                    now,
                    "enable",
                    "",
                    "",
                    "",
                    "",
                    true,
                    0,
                    format!(
                        "已开启健康守护：每 {} 秒探测一次，连续 {} 次失败后自动切换，切换冷却 {} 秒",
                        next.interval_secs, next.failure_threshold, next.cooldown_secs
                    ),
                );
            } else {
                state.runtime.last_result = "idle".to_string();
                state.runtime.last_message = "健康守护已关闭，不再自动探测与切换".to_string();
                push_event(
                    &mut state,
                    now,
                    "disable",
                    "",
                    "",
                    "",
                    "",
                    true,
                    0,
                    "已关闭健康守护，保留历史记录与统计".to_string(),
                );
            }
            save_state(&dir, &state)?;
        }
        let root = resolve_guard_root(config_path);
        Ok(build_guard_view(&dir, root.as_deref(), now_unix()))
    })
    .await
    .map_err(|e| format!("保存健康守护设置失败：{e}"))?
}

#[tauri::command]
pub async fn guard_run_check_now(
    app: tauri::AppHandle,
    config_path: Option<String>,
) -> Result<GuardView, String> {
    let dir = guard_dir(&app)?;
    let root = resolve_guard_root(config_path).ok_or_else(|| "当前没有可用的 v2rayN 配置路径".to_string())?;
    tauri::async_runtime::spawn_blocking(move || {
        run_guard_cycle(&app, &dir, &root, true)?;
        Ok(build_guard_view(&dir, Some(&root), now_unix()))
    })
    .await
    .map_err(|e| format!("执行健康检测失败：{e}"))?
}

#[tauri::command]
pub async fn guard_clear_events(
    app: tauri::AppHandle,
    config_path: Option<String>,
) -> Result<GuardView, String> {
    let dir = guard_dir(&app)?;
    tauri::async_runtime::spawn_blocking(move || {
        let mut state = load_state(&dir);
        state.events.clear();
        save_state(&dir, &state)?;
        let root = resolve_guard_root(config_path);
        Ok(build_guard_view(&dir, root.as_deref(), now_unix()))
    })
    .await
    .map_err(|e| format!("清空守护记录失败：{e}"))?
}

#[tauri::command]
pub async fn guard_set_maintenance(
    app: tauri::AppHandle,
    minutes: u64,
    config_path: Option<String>,
) -> Result<GuardView, String> {
    let dir = guard_dir(&app)?;
    tauri::async_runtime::spawn_blocking(move || {
        let mut state = load_state(&dir);
        let now = now_unix();
        let clamped = minutes.min(24 * 60);
        if clamped == 0 {
            state.maintenance_until = 0;
            state.runtime.last_result = "waiting".to_string();
            state.runtime.last_message = "已结束维护窗口，恢复健康守护调度".to_string();
            let active_id = state.runtime.active_node_id.clone();
            let active_name = state.runtime.active_node_name.clone();
            push_event(
                &mut state,
                now,
                "maintenance_end",
                &active_id,
                &active_name,
                "",
                "",
                true,
                0,
                "已手动结束维护窗口，恢复自动探测与切换".to_string(),
            );
        } else {
            state.maintenance_until = now.saturating_add(clamped.saturating_mul(60));
            state.runtime.last_result = "maintenance".to_string();
            state.runtime.last_message = format!(
                "已开启维护窗口：{} 分钟内暂停自动探测与切换",
                clamped
            );
            let active_id = state.runtime.active_node_id.clone();
            let active_name = state.runtime.active_node_name.clone();
            push_event(
                &mut state,
                now,
                "maintenance",
                &active_id,
                &active_name,
                "",
                "",
                true,
                0,
                format!("已开启维护窗口 {clamped} 分钟，期间暂停自动探测与切换"),
            );
        }
        save_state(&dir, &state)?;
        let root = resolve_guard_root(config_path);
        Ok(build_guard_view(&dir, root.as_deref(), now_unix()))
    })
    .await
    .map_err(|e| format!("设置维护窗口失败：{e}"))?
}

#[tauri::command]
pub async fn guard_rollback_last_switch(
    app: tauri::AppHandle,
    config_path: Option<String>,
) -> Result<GuardView, String> {
    let dir = guard_dir(&app)?;
    let root = resolve_guard_root(config_path).ok_or_else(|| "当前没有可用的 v2rayN 配置路径".to_string())?;
    let app_handle = app.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let _eval_guard = GUARD_EVAL_LOCK
            .try_lock()
            .map_err(|_| "健康守护正在检测或切换中，请稍后再试".to_string())?;
        let mut state = load_state(&dir);
        let from_id = state.runtime.last_switch_from_id.trim().to_string();
        if from_id.is_empty() {
            return Err("没有可回滚的上次自动切换记录".to_string());
        }
        let snapshot = read_db_snapshot(&root).map_err(|e| format!("读取节点数据库失败：{e}"))?;
        let target_row = snapshot
            .rows
            .iter()
            .find(|row| row.id == from_id)
            .cloned()
            .ok_or_else(|| "上次自动切换前的节点已不在节点列表中，无法回滚".to_string())?;
        let settings = load_settings(&dir);
        let now = now_unix();
        let config_path_str = root.to_string_lossy().to_string();
        let current_row = read_gui_config(&root)
            .ok()
            .and_then(|gui| {
                let id = value_string(gui.get("IndexId"));
                snapshot.rows.iter().find(|row| row.id == id).cloned()
            });
        let current_id = current_row.as_ref().map(|row| row.id.clone()).unwrap_or_default();
        let current_name = current_row
            .as_ref()
            .map(|row| row.remarks.clone())
            .unwrap_or_else(|| state.runtime.last_switch_to.clone());
        if target_row.id == current_id {
            return Err(format!("当前已经位于节点「{}」，无需回滚", target_row.remarks));
        }
        state.runtime.switching = true;
        state.runtime.last_result = "switching".to_string();
        state.runtime.last_message = format!("正在回滚到自动切换前的节点「{}」…", target_row.remarks);
        save_state(&dir, &state).ok();
        let switch_result = switch_active_node_blocking(config_path_str, target_row.id.clone());
        state.runtime.switching = false;
        match switch_result {
            Ok(_) => {
                state.runtime.active_node_id = target_row.id.clone();
                state.runtime.active_node_name = target_row.remarks.clone();
                state.runtime.last_result = "rolled_back".to_string();
                state.runtime.last_message = format!(
                    "已回滚到自动切换前的节点「{}」（原节点：{}）",
                    target_row.remarks, current_name
                );
                state.runtime.last_checked_at = now;
                state.runtime.consecutive_failures = 0;
                state.runtime.cooldown_until = now.saturating_add(settings.cooldown_secs);
                state.runtime.last_switch_from_id.clear();
                let rollback_message = state.runtime.last_message.clone();
                push_event(
                    &mut state,
                    now,
                    "rollback",
                    &current_id,
                    &current_name,
                    &target_row.id,
                    &target_row.remarks,
                    true,
                    0,
                    rollback_message,
                );
                save_state(&dir, &state)?;
                let payload = json!({
                    "message": format!("健康守护已手动回滚到「{}」", target_row.remarks),
                    "from": current_name,
                    "fromId": current_id,
                    "to": target_row.remarks,
                    "toId": target_row.id,
                });
                let _ = app_handle.emit("guard-switched", payload);
                send_tray_notification(&app_handle, "ExitProxy 手动回滚", &state.runtime.last_message);
                Ok(build_guard_view(&dir, Some(&root), now_unix()))
            }
            Err(err) => {
                state.runtime.last_result = "rollback_failed".to_string();
                state.runtime.last_message = format!(
                    "回滚到「{}」失败：{}",
                    target_row.remarks,
                    shorten_text(&err, 200)
                );
                let fail_message = state.runtime.last_message.clone();
                push_event(
                    &mut state,
                    now,
                    "rollback_failed",
                    &current_id,
                    &current_name,
                    &target_row.id,
                    &target_row.remarks,
                    false,
                    0,
                    fail_message,
                );
                save_state(&dir, &state).ok();
                Err(state.runtime.last_message.clone())
            }
        }
    })
    .await
    .map_err(|e| format!("回滚上次自动切换失败：{e}"))?
}