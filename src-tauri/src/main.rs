#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use rusqlite::{params, Connection, OpenFlags};
use serde::{Deserialize, Serialize};
use serde_json::{json, Map, Value};
use std::collections::{HashMap, HashSet};
use std::fs;
use std::io::{ErrorKind, Read, Seek, SeekFrom, Write};
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr, TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, AtomicU16, AtomicU64, Ordering};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use tauri::menu::{CheckMenuItem, Menu, MenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{Emitter, Manager, PhysicalPosition, PhysicalSize, WindowEvent};
use tauri_plugin_global_shortcut::{GlobalShortcutExt, ShortcutState};
use tauri_plugin_notification::NotificationExt;

mod standalone;

#[path = "main_probe.rs"]
mod probe;
use probe::*;

#[path = "main_routing.rs"]
mod routing;
use routing::*;

#[path = "main_routing_diag.rs"]
mod routing_diag;
#[cfg(test)]
use routing_diag::*;

#[path = "main_backups.rs"]
mod backups;
use backups::*;

#[path = "main_history.rs"]
mod history;

#[path = "main_guard.rs"]
mod guard;

#[cfg(test)]
#[path = "main_tests.rs"]
mod tests;
#[cfg(target_os = "windows")]
use std::os::windows::process::CommandExt;

const CREATE_NO_WINDOW: u32 = 0x08000000;
const AUTOSTART_NAME: &str = "GateDock";
const LEGACY_AUTOSTART_NAMES: &[&str] = &["ExitProxy", "V2rayN-WebUI"];
const LEGACY_APP_DATA_DIRS: &[&str] = &["com.exitproxy.app", "com.v2rayn.webui"];
static TEMP_COUNTER: AtomicU64 = AtomicU64::new(1);
static EXITING: AtomicBool = AtomicBool::new(false);
static CLASH_API_PORT: AtomicU16 = AtomicU16::new(0);
static CLASH_API_LAST_FAIL: AtomicU64 = AtomicU64::new(0);
static WATCH_ROOT: Mutex<Option<PathBuf>> = Mutex::new(None);
static SWITCH_NODE_LOCK: Mutex<()> = Mutex::new(());
static TRAY_STATUS_ITEM: OnceLock<MenuItem<tauri::Wry>> = OnceLock::new();
static TRAY_AUTOSTART_ITEM: OnceLock<CheckMenuItem<tauri::Wry>> = OnceLock::new();

#[derive(Debug, Clone)]
struct ProfileRow {
    id: String,
    config_type: i64,
    remarks: String,
    address: String,
    port: u16,
    network: String,
    stream_security: String,
    sni: String,
    flow: String,
    password: String,
    username: String,
    fingerprint: String,
    public_key: String,
    short_id: String,
    spider_x: String,
    mldsa65_verify: String,
    proto_extra: String,
    transport_extra: String,
    subid: String,
    request_host: String,
    path: String,
    allow_insecure: String,
    alpn: String,
    ech_config_list: String,
    verify_peer_cert_by_name: String,
    sort_order: i64,
}

#[derive(Debug, Clone, Default)]
struct ExtInfo {
    delay: i32,
    speed: f64,
    message: String,
    sort: i64,
}

#[derive(Debug, Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct NodeGroupInfo {
    pub id: String,
    pub name: String,
}

#[derive(Debug, Clone)]
struct DbSnapshot {
    rows: Vec<ProfileRow>,
    ext: HashMap<String, ExtInfo>,
    routing_name: String,
    node_groups: Vec<NodeGroupInfo>,
}

#[derive(Debug, Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct NodeInfo {
    pub id: String,
    pub tag: String,
    pub protocol: String,
    pub address: String,
    pub port: u16,
    pub network: String,
    pub security: String,
    pub sni: String,
    pub flow: String,
    pub encryption: String,
    pub fingerprint: String,
    pub short_id: String,
    pub transport_host: String,
    pub transport_path: String,
    pub delay: i32,
    pub speed: f64,
    pub message: String,
    pub subid: String,
    pub config_type: i64,
    pub active: bool,
}

#[derive(Debug, Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct Dashboard {
    pub config_path: String,
    pub db_path: String,
    pub nodes: Vec<NodeInfo>,
    pub node_groups: Vec<NodeGroupInfo>,
    pub active_id: String,
    pub active_name: String,
    pub active_protocol: String,
    pub active_endpoint: String,
    pub active_delay: i32,
    pub proxy_port: u16,
    pub proxy_listening: bool,
    pub tun_configured: bool,
    pub tun_active: bool,
    pub sys_proxy_type: i64,
    pub routing_name: String,
    pub v2rayn_running: bool,
    pub runtime_matches: bool,
    pub runtime_port: u16,
    pub runtime_address: String,
    pub warnings: Vec<String>,
    pub refreshed_at: u64,
}

#[derive(Debug, Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct DelayResult {
    pub node_id: String,
    pub delay: i32,
    pub ok: bool,
    pub error: Option<String>,
    pub tested_at: u64,
}

#[derive(Debug, Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct UrlProbeResult {
    pub node_id: String,
    pub url: String,
    pub ok: bool,
    pub status: u16,
    pub latency_ms: u32,
    pub ttfb_ms: u32,
    pub final_url: String,
    pub remote_ip: String,
    pub redirects: u32,
    pub size_bytes: u64,
    pub dns_ms: u32,
    pub tcp_ms: u32,
    pub tls_ms: u32,
    pub wait_ms: u32,
    pub error: Option<String>,
    pub tested_at: u64,
}

#[derive(Debug, Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct DiagnosticCheck {
    pub id: String,
    pub title: String,
    pub status: String,
    pub detail: String,
    pub hint: Option<String>,
}

#[derive(Debug, Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct DiagnosticsReport {
    pub generated_at: u64,
    pub ok_count: usize,
    pub warn_count: usize,
    pub error_count: usize,
    pub info_count: usize,
    pub checks: Vec<DiagnosticCheck>,
}

#[derive(Debug, Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct RoutingRuleInfo {
    pub id: String,
    pub outbound_tag: String,
    pub enabled: bool,
    pub remarks: String,
    pub domains: Vec<String>,
    pub ips: Vec<String>,
    pub ports: String,
    pub network: String,
    pub processes: Vec<String>,
    pub managed: bool,
}

#[derive(Debug, Deserialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct RoutingRulePatch {
    pub remarks: String,
    pub outbound_tag: String,
    pub enabled: bool,
    pub domains: Vec<String>,
    pub ips: Vec<String>,
    pub ports: String,
    pub network: String,
    pub processes: Vec<String>,
}

#[derive(Debug, Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct RouteRuleIssue {
    pub kind: String,
    pub severity: String,
    pub rule_index: usize,
    pub related_index: Option<usize>,
    pub message: String,
}

#[derive(Debug, Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct RoutingView {
    pub routing_id: String,
    pub routing_name: String,
    pub rule_num: usize,
    pub rules: Vec<RoutingRuleInfo>,
    pub issues: Vec<RouteRuleIssue>,
    pub refreshed_at: u64,
}

#[derive(Debug, Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct RouteMatchResult {
    pub target: String,
    pub host: String,
    pub kind: String,
    pub port: Option<u16>,
    pub network: String,
    pub process: String,
    pub outbound_tag: String,
    pub default_outbound: String,
    pub used_default: bool,
    pub matched_rule_index: Option<usize>,
    pub matched_rule_id: String,
    pub matched_remarks: String,
    pub matched_on: Vec<String>,
    pub summary: String,
    pub evaluated_rules: usize,
    pub skipped_rules: usize,
}

#[derive(Debug, Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct ConnectionInfo {
    pub id: String,
    pub host: String,
    pub destination: String,
    pub port: u16,
    pub network: String,
    pub process: String,
    pub chains: Vec<String>,
    pub rule: String,
    pub rule_payload: String,
    pub upload: u64,
    pub download: u64,
    pub start: String,
}

#[derive(Debug, Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct TrafficSnapshot {
    pub available: bool,
    pub api_port: u16,
    pub up_bps: u64,
    pub down_bps: u64,
    pub total_connections: usize,
    pub connections: Vec<ConnectionInfo>,
    pub sampled_at: u64,
    pub error: Option<String>,
}

#[derive(Debug, Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct LogSnapshot {
    pub file_name: String,
    pub file_path: String,
    pub size: u64,
    pub updated_at: u64,
    pub lines: Vec<String>,
}

#[derive(Debug, Serialize, Deserialize, Default, Clone)]
#[serde(rename_all = "camelCase", default)]
struct SavedSettings {
    v2rayn_path: String,
    window_x: Option<i32>,
    window_y: Option<i32>,
    window_width: Option<u32>,
    window_height: Option<u32>,
}

fn hide_window(cmd: &mut Command) {
    #[cfg(target_os = "windows")]
    {
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
}

fn now_unix() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}

fn opt_text(row: &rusqlite::Row, idx: usize) -> String {
    row.get::<_, Option<String>>(idx)
        .ok()
        .flatten()
        .unwrap_or_default()
}

fn parse_extra_json(raw: &str) -> Option<Value> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return None;
    }
    serde_json::from_str::<Value>(trimmed).ok()
}

fn json_text_field_from(parsed: Option<&Value>, key: &str) -> String {
    parsed
        .and_then(|v| v.get(key))
        .and_then(|x| x.as_str())
        .map(|s| s.to_string())
        .unwrap_or_default()
}

fn json_text_field(raw: &str, key: &str) -> String {
    json_text_field_from(parse_extra_json(raw).as_ref(), key)
}

fn value_string(value: Option<&Value>) -> String {
    match value {
        Some(Value::String(s)) => s.clone(),
        Some(Value::Number(n)) => n.to_string(),
        Some(Value::Bool(b)) => b.to_string(),
        _ => String::new(),
    }
}

fn value_i64(value: Option<&Value>) -> i64 {
    match value {
        Some(Value::Number(n)) => n.as_i64().unwrap_or(0),
        Some(Value::String(s)) => s.trim().parse::<i64>().unwrap_or(0),
        Some(Value::Bool(b)) => {
            if *b {
                1
            } else {
                0
            }
        }
        _ => 0,
    }
}

fn value_bool(value: Option<&Value>) -> bool {
    match value {
        Some(Value::Bool(b)) => *b,
        Some(Value::Number(n)) => n.as_i64().unwrap_or(0) != 0,
        Some(Value::String(s)) => matches!(s.to_lowercase().as_str(), "true" | "1" | "yes"),
        _ => false,
    }
}

fn protocol_name(config_type: i64) -> String {
    match config_type {
        1 => "vmess",
        2 => "custom",
        3 => "shadowsocks",
        4 => "socks",
        5 => "vless",
        6 => "trojan",
        7 => "hysteria2",
        8 => "tuic",
        9 => "wireguard",
        10 => "http",
        11 => "anytls",
        12 => "naive",
        13 => "outbound",
        14 => "masque",
        101 => "policy-group",
        102 => "proxy-chain",
        _ => "unknown",
    }
    .to_string()
}

fn has_v2rayn_data(root: &Path) -> bool {
    root.join("guiConfigs").join("guiNDB.db").is_file()
        || root
            .join("guiConfigs")
            .join("guiNConfig.json")
            .is_file()
}

fn normalize_v2rayn_dir(raw: &str) -> PathBuf {
    let mut path = PathBuf::from(raw.trim().trim_matches('"'));
    if path
        .file_name()
        .map(|n| n.to_string_lossy().eq_ignore_ascii_case("guiConfigs"))
        .unwrap_or(false)
    {
        if let Some(parent) = path.parent() {
            path = parent.to_path_buf();
        }
    }
    path
}

fn copy_dir_recursive(from: &Path, to: &Path) -> std::io::Result<()> {
    fs::create_dir_all(to)?;
    for entry in fs::read_dir(from)? {
        let entry = entry?;
        let file_type = entry.file_type()?;
        let dest = to.join(entry.file_name());
        if file_type.is_dir() {
            copy_dir_recursive(&entry.path(), &dest)?;
        } else if file_type.is_file() {
            fs::copy(entry.path(), &dest)?;
        }
    }
    Ok(())
}

/// v0.11.1 起应用标识改为 `com.gatedock.app`（避免 `.desktop` 结尾目录在 Windows 上触发 WebView2 初始化崩溃）。
/// 首次启动时优先从 `com.exitproxy.app`、其次从 `com.v2rayn.webui` 复制设置、历史、守护与独立模式数据到新目录；旧目录保留用于回退。
fn find_legacy_app_data_dir(base_dir: &Path, new_dir: &Path) -> Option<PathBuf> {
    LEGACY_APP_DATA_DIRS
        .iter()
        .map(|name| base_dir.join(name))
        .find(|dir| dir.is_dir() && dir.as_path() != new_dir)
}

fn migrate_legacy_app_data(app: &tauri::AppHandle) {
    #[cfg(target_os = "windows")]
    {
        let Ok(new_dir) = app.path().app_config_dir() else {
            return;
        };
        let Ok(base_dir) = app.path().data_dir() else {
            return;
        };
        let Some(legacy_dir) = find_legacy_app_data_dir(&base_dir, &new_dir) else {
            return;
        };
        let new_dir_empty = !new_dir.exists()
            || fs::read_dir(&new_dir)
                .map(|mut entries| entries.next().is_none())
                .unwrap_or(false);
        if !new_dir_empty {
            return;
        }
        match copy_dir_recursive(&legacy_dir, &new_dir) {
            Ok(()) => eprintln!(
                "migrated legacy app data: {} -> {}",
                legacy_dir.display(),
                new_dir.display()
            ),
            Err(err) => eprintln!("failed to migrate legacy app data: {err}"),
        }
    }
    #[cfg(not(target_os = "windows"))]
    {
        let _ = app;
    }
}

fn settings_file(app: &tauri::AppHandle) -> Option<PathBuf> {
    app.path().app_config_dir().ok().map(|dir| dir.join("settings.json"))
}

fn read_settings(app: &tauri::AppHandle) -> SavedSettings {
    let Some(file) = settings_file(app) else {
        return SavedSettings::default();
    };
    let Ok(content) = fs::read_to_string(file) else {
        return SavedSettings::default();
    };
    serde_json::from_str(content.trim_start_matches('\u{feff}')).unwrap_or_default()
}

fn write_settings(app: &tauri::AppHandle, settings: &SavedSettings) -> Result<(), String> {
    let file = settings_file(app).ok_or_else(|| "无法定位应用配置目录".to_string())?;
    if let Some(parent) = file.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("无法创建配置目录：{e}"))?;
    }
    let data = serde_json::to_string_pretty(settings).map_err(|e| e.to_string())?;
    fs::write(file, data).map_err(|e| format!("保存设置失败：{e}"))
}

fn read_saved_path(app: &tauri::AppHandle) -> Option<String> {
    let parsed = read_settings(app);
    let path = normalize_v2rayn_dir(&parsed.v2rayn_path);
    if has_v2rayn_data(&path) {
        Some(path.to_string_lossy().to_string())
    } else {
        None
    }
}

fn save_path(app: &tauri::AppHandle, path: &str) -> Result<(), String> {
    let mut settings = read_settings(app);
    settings.v2rayn_path = path.to_string();
    write_settings(app, &settings)
}

fn save_window_state(app: &tauri::AppHandle) {
    let Some(window) = app.get_webview_window("main") else {
        return;
    };
    let Ok(position) = window.outer_position() else {
        return;
    };
    let Ok(size) = window.inner_size() else {
        return;
    };
    if size.width < 640 || size.height < 420 {
        return;
    }
    let mut settings = read_settings(app);
    settings.window_x = Some(position.x);
    settings.window_y = Some(position.y);
    settings.window_width = Some(size.width);
    settings.window_height = Some(size.height);
    let _ = write_settings(app, &settings);
}

fn apply_window_state(app: &tauri::AppHandle) {
    let Some(window) = app.get_webview_window("main") else {
        return;
    };
    let settings = read_settings(app);
    if let (Some(width), Some(height)) = (settings.window_width, settings.window_height) {
        if width >= 640 && height >= 420 {
            let _ = window.set_size(PhysicalSize::new(width, height));
        }
    }
    if let (Some(x), Some(y)) = (settings.window_x, settings.window_y) {
        if (-20000..=20000).contains(&x) && (-20000..=20000).contains(&y) {
            let _ = window.set_position(PhysicalPosition::new(x, y));
        }
    }
}

/// 通过 Toolhelp + QueryFullProcessImageName 原生读取正在运行进程的完整路径，
/// 避免为了探测 v2rayN 目录而每次拉起 PowerShell 子进程。
#[cfg(target_os = "windows")]
fn running_process_path(image_name: &str) -> Option<PathBuf> {
    use windows_sys::Win32::Foundation::{CloseHandle, INVALID_HANDLE_VALUE};
    use windows_sys::Win32::System::Diagnostics::ToolHelp::{
        CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W,
        TH32CS_SNAPPROCESS,
    };
    use windows_sys::Win32::System::Threading::{
        OpenProcess, QueryFullProcessImageNameW, PROCESS_NAME_WIN32,
        PROCESS_QUERY_LIMITED_INFORMATION,
    };
    unsafe {
        let snapshot = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
        if snapshot == INVALID_HANDLE_VALUE {
            return None;
        }
        let mut entry: PROCESSENTRY32W = std::mem::zeroed();
        entry.dwSize = std::mem::size_of::<PROCESSENTRY32W>() as u32;
        let mut found = None;
        let mut has_entry = Process32FirstW(snapshot, &mut entry) != 0;
        while has_entry {
            let len = entry
                .szExeFile
                .iter()
                .position(|&c| c == 0)
                .unwrap_or(entry.szExeFile.len());
            if let Ok(name) = String::from_utf16(&entry.szExeFile[..len]) {
                if name.eq_ignore_ascii_case(image_name) {
                    let process = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, entry.th32ProcessID);
                    if !process.is_null() {
                        let mut buf = [0u16; 32768];
                        let mut size = buf.len() as u32;
                        if QueryFullProcessImageNameW(
                            process,
                            PROCESS_NAME_WIN32,
                            buf.as_mut_ptr(),
                            &mut size,
                        ) != 0
                        {
                            found = Some(PathBuf::from(String::from_utf16_lossy(&buf[..size as usize])));
                        }
                        CloseHandle(process);
                    }
                    if found.is_some() {
                        break;
                    }
                }
            }
            has_entry = Process32NextW(snapshot, &mut entry) != 0;
        }
        CloseHandle(snapshot);
        found
    }
}

#[cfg(target_os = "windows")]
fn running_v2rayn_dir() -> Option<PathBuf> {
    let exe = running_process_path("v2rayN.exe")?;
    let root = exe.parent()?.to_path_buf();
    if has_v2rayn_data(&root) {
        Some(root)
    } else {
        None
    }
}

#[cfg(not(target_os = "windows"))]
fn running_v2rayn_dir() -> Option<PathBuf> {
    let mut cmd = Command::new("powershell.exe");
    hide_window(&mut cmd);
    cmd.args([
        "-NoProfile",
        "-NonInteractive",
        "-Command",
        "(Get-Process v2rayN -ErrorAction SilentlyContinue | Select-Object -First 1).Path",
    ]);
    let out = cmd.output().ok()?;
    let text = String::from_utf8_lossy(&out.stdout).trim().to_string();
    if text.is_empty() {
        return None;
    }
    let root = Path::new(&text).parent()?.to_path_buf();
    if has_v2rayn_data(&root) {
        Some(root)
    } else {
        None
    }
}

fn scan_v2rayn_candidates() -> Vec<(u64, PathBuf)> {
    let mut roots: Vec<PathBuf> = Vec::new();
    for key in ["ProgramFiles", "ProgramFiles(x86)"] {
        if let Ok(value) = std::env::var(key) {
            if !value.trim().is_empty() {
                roots.push(PathBuf::from(value));
            }
        }
    }
    if let Ok(local) = std::env::var("LOCALAPPDATA") {
        if !local.trim().is_empty() {
            roots.push(PathBuf::from(local).join("Programs"));
        }
    }
    if let Ok(home) = std::env::var("USERPROFILE") {
        if !home.trim().is_empty() {
            roots.push(PathBuf::from(home));
        }
    }

    let mut found: Vec<(u64, PathBuf)> = Vec::new();
    for root in roots {
        let Ok(entries) = fs::read_dir(&root) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            let name = entry.file_name().to_string_lossy().to_lowercase();
            if !path.is_dir() || !(name.contains("v2rayn") || name.contains("v2ray-n")) {
                continue;
            }
            if !has_v2rayn_data(&path) {
                continue;
            }
            let mtime = fs::metadata(path.join("guiConfigs").join("guiNDB.db"))
                .or_else(|_| fs::metadata(path.join("guiConfigs").join("guiNConfig.json")))
                .and_then(|m| m.modified())
                .ok()
                .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
                .map(|d| d.as_secs())
                .unwrap_or(0);
            found.push((mtime, path));
        }
    }
    found.sort_by(|a, b| b.0.cmp(&a.0));
    found
}

fn set_watch_root(root: PathBuf) {
    if let Ok(mut guard) = WATCH_ROOT.lock() {
        *guard = Some(root);
    }
}

fn current_watch_root() -> Option<PathBuf> {
    WATCH_ROOT.lock().ok().and_then(|guard| guard.clone())
}

fn file_signature(path: &Path) -> (u64, u64) {
    match fs::metadata(path) {
        Ok(meta) => {
            let modified = meta
                .modified()
                .ok()
                .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
                .map(|d| d.as_nanos() as u64)
                .unwrap_or(0);
            (meta.len(), modified)
        }
        Err(_) => (0, 0),
    }
}

fn config_signature(root: &Path) -> [(u64, u64); 3] {
    [
        file_signature(&root.join("guiConfigs").join("guiNDB.db")),
        file_signature(&root.join("guiConfigs").join("guiNConfig.json")),
        file_signature(&root.join("binConfigs").join("config.json")),
    ]
}

fn resolve_v2rayn_path(app: &tauri::AppHandle) -> Result<PathBuf, String> {
    let resolved = if let Some(saved) = read_saved_path(app) {
        PathBuf::from(saved)
    } else {
        let candidates = scan_v2rayn_candidates();
        let from_running = running_v2rayn_dir();
        let from_candidates = candidates.first().map(|(_, path)| path.clone());
        from_candidates.or(from_running)
            .ok_or_else(|| {
                "未找到 v2rayN 目录。请点击“选择目录”手动指定（目录内应包含 guiConfigs）。"
                    .to_string()
            })?
    };
    set_watch_root(resolved.clone());
    Ok(resolved)
}

fn read_gui_config(root: &Path) -> Result<Value, String> {
    let file = root.join("guiConfigs").join("guiNConfig.json");
    let content = fs::read_to_string(&file)
        .map_err(|e| format!("读取 guiNConfig.json 失败：{e}\n{}", file.display()))?;
    serde_json::from_str(content.trim_start_matches('\u{feff}'))
        .map_err(|e| format!("解析 guiNConfig.json 失败：{e}"))
}

/// 托盘刷新只需要当前节点备注，按主键单行查询，避免每次轮询加载全部节点与扩展表。
fn read_profile_remarks(root: &Path, profile_id: &str) -> Option<String> {
    let db_path = root.join("guiConfigs").join("guiNDB.db");
    if !db_path.is_file() {
        return None;
    }
    let conn = Connection::open_with_flags(
        &db_path,
        OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX,
    )
    .ok()?;
    let _ = conn.busy_timeout(Duration::from_millis(900));
    let mut stmt = conn
        .prepare_cached("SELECT Remarks FROM ProfileItem WHERE IndexId = ?1 LIMIT 1")
        .ok()?;
    let mut rows = stmt.query([profile_id]).ok()?;
    if let Ok(Some(row)) = rows.next() {
        row.get::<_, Option<String>>(0).ok().flatten()
    } else {
        None
    }
}

fn read_db_snapshot(root: &Path) -> Result<DbSnapshot, String> {
    let db_path = root.join("guiConfigs").join("guiNDB.db");
    if !db_path.is_file() {
        return Err(format!(
            "未找到 v2rayN 数据库：{}\n请确认选择的是 v2rayN 7.x 安装目录。",
            db_path.display()
        ));
    }

    let conn = Connection::open_with_flags(
        &db_path,
        OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX,
    )
    .map_err(|e| format!("打开 v2rayN 数据库失败：{e}"))?;
    let _ = conn.busy_timeout(Duration::from_millis(900));

    let mut rows: Vec<ProfileRow> = Vec::new();
    {
        let mut stmt = conn
            .prepare(
                r#"SELECT IndexId, ConfigType, Remarks, Address, Port, Network, StreamSecurity,
                          Sni, Flow, Password, Username, Fingerprint, PublicKey, ShortId, SpiderX,
                          Mldsa65Verify, ProtoExtra, TransportExtra, Subid, RequestHost, Path,
                          AllowInsecure, Alpn, HeaderType, EchConfigList, VerifyPeerCertByName,
                          Security
                   FROM ProfileItem"#,
            )
            .map_err(|e| format!("读取节点表失败：{e}"))?;
        let mapped = stmt
            .query_map([], |row| {
                Ok(ProfileRow {
                    id: opt_text(row, 0),
                    config_type: row.get::<_, Option<i64>>(1).ok().flatten().unwrap_or(0),
                    remarks: opt_text(row, 2),
                    address: opt_text(row, 3),
                    port: row.get::<_, Option<i64>>(4).ok().flatten().unwrap_or(0) as u16,
                    network: opt_text(row, 5),
                    stream_security: opt_text(row, 6),
                    sni: opt_text(row, 7),
                    flow: opt_text(row, 8),
                    password: opt_text(row, 9),
                    username: opt_text(row, 10),
                    fingerprint: opt_text(row, 11),
                    public_key: opt_text(row, 12),
                    short_id: opt_text(row, 13),
                    spider_x: opt_text(row, 14),
                    mldsa65_verify: opt_text(row, 15),
                    proto_extra: opt_text(row, 16),
                    transport_extra: opt_text(row, 17),
                    subid: opt_text(row, 18),
                    request_host: opt_text(row, 19),
                    path: opt_text(row, 20),
                    allow_insecure: opt_text(row, 21),
                    alpn: opt_text(row, 22),
                    ech_config_list: opt_text(row, 24),
                    verify_peer_cert_by_name: opt_text(row, 25),
                    sort_order: 9999,
                })
            })
            .map_err(|e| format!("查询节点失败：{e}"))?;
        for item in mapped {
            if let Ok(row) = item {
                if !row.id.is_empty() {
                    rows.push(row);
                }
            }
        }
    }

    let mut ext: HashMap<String, ExtInfo> = HashMap::new();
    if let Ok(mut stmt) = conn.prepare(
        "SELECT IndexId, COALESCE(Delay, -1), COALESCE(Speed, 0), COALESCE(Message, ''), COALESCE(Sort, 9999) FROM ProfileExItem",
    ) {
        if let Ok(mapped) = stmt.query_map([], |row| {
            let id: String = row.get::<_, Option<String>>(0).ok().flatten().unwrap_or_default();
            let delay = row.get::<_, Option<i64>>(1).ok().flatten().unwrap_or(-1) as i32;
            let speed = row.get::<_, Option<f64>>(2).ok().flatten().unwrap_or(0.0);
            let message = row.get::<_, Option<String>>(3).ok().flatten().unwrap_or_default();
            let sort = row.get::<_, Option<i64>>(4).ok().flatten().unwrap_or(9999);
            Ok((id, ExtInfo { delay, speed, message, sort }))
        }) {
            for item in mapped.flatten() {
                ext.insert(item.0, item.1);
            }
        }
    }

    for row in rows.iter_mut() {
        if let Some(e) = ext.get(&row.id) {
            row.sort_order = e.sort;
        }
    }
    rows.sort_by(|a, b| {
        a.sort_order
            .cmp(&b.sort_order)
            .then_with(|| a.remarks.to_lowercase().cmp(&b.remarks.to_lowercase()))
    });

    let mut routing_name = String::new();
    if let Ok(mut stmt) = conn.prepare(
        "SELECT Remarks FROM RoutingItem WHERE IsActive = 1 ORDER BY Sort LIMIT 1",
    ) {
        if let Ok(mut q) = stmt.query([]) {
            if let Ok(Some(row)) = q.next() {
                routing_name = row.get::<_, Option<String>>(0).ok().flatten().unwrap_or_default();
            }
        }
    }

    let mut node_groups: Vec<NodeGroupInfo> = Vec::new();
    if let Ok(mut stmt) = conn.prepare(
        "SELECT Id, COALESCE(Remarks, '') FROM SubItem ORDER BY COALESCE(Sort, 0), Remarks",
    ) {
        if let Ok(mapped) = stmt.query_map([], |row| {
            let id = opt_text(row, 0);
            let remarks = opt_text(row, 1);
            Ok(NodeGroupInfo {
                id,
                name: if remarks.trim().is_empty() {
                    "未命名订阅".to_string()
                } else {
                    remarks
                },
            })
        }) {
            for item in mapped.flatten() {
                if !item.id.is_empty() {
                    node_groups.push(item);
                }
            }
        }
    }

    Ok(DbSnapshot {
        rows,
        ext,
        routing_name,
        node_groups,
    })
}

fn extract_runtime_endpoint(runtime: &Value) -> Option<(String, u16)> {
    let outbounds = runtime.get("outbounds")?.as_array()?;
    let proxy = outbounds
        .iter()
        .find(|o| o.get("tag").and_then(|t| t.as_str()) == Some("proxy"))
        .or_else(|| {
            outbounds.iter().find(|o| {
                let protocol = o.get("protocol").and_then(|p| p.as_str()).unwrap_or("");
                !matches!(protocol, "freedom" | "blackhole" | "dns" | "")
            })
        })?;
    let settings = proxy.get("settings")?;
    let address = settings
        .get("address")
        .and_then(|v| v.as_str())
        .map(|s| s.to_string())
        .or_else(|| {
            settings
                .get("vnext")
                .and_then(|v| v.as_array())
                .and_then(|a| a.first())
                .and_then(|v| v.get("address"))
                .and_then(|v| v.as_str())
                .map(|s| s.to_string())
        })
        .or_else(|| {
            settings
                .get("servers")
                .and_then(|v| v.as_array())
                .and_then(|a| a.first())
                .and_then(|v| v.get("address"))
                .and_then(|v| v.as_str())
                .map(|s| s.to_string())
        })?;
    let port = settings
        .get("port")
        .and_then(|v| v.as_u64())
        .or_else(|| {
            settings
                .get("vnext")
                .and_then(|v| v.as_array())
                .and_then(|a| a.first())
                .and_then(|v| v.get("port"))
                .and_then(|v| v.as_u64())
        })
        .or_else(|| {
            settings
                .get("servers")
                .and_then(|v| v.as_array())
                .and_then(|a| a.first())
                .and_then(|v| v.get("port"))
                .and_then(|v| v.as_u64())
        })
        .unwrap_or(0) as u16;
    Some((address, port))
}

fn is_port_listening(port: u16) -> bool {
    if port == 0 {
        return false;
    }
    let addr = SocketAddr::from(([127, 0, 0, 1], port));
    TcpStream::connect_timeout(&addr, Duration::from_millis(160)).is_ok()
}

#[cfg(target_os = "windows")]
fn wide_z_to_lower(buf: &[u16]) -> String {
    let len = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
    String::from_utf16_lossy(&buf[..len]).to_lowercase()
}

/// 使用 Toolhelp 快照枚举进程，替代每次拉起 tasklist.exe（省去控制台子进程开销）。
#[cfg(target_os = "windows")]
fn is_process_running(image_name: &str) -> bool {
    use windows_sys::Win32::Foundation::{CloseHandle, INVALID_HANDLE_VALUE};
    use windows_sys::Win32::System::Diagnostics::ToolHelp::{
        CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W,
        TH32CS_SNAPPROCESS,
    };
    unsafe {
        let snapshot = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
        if snapshot == INVALID_HANDLE_VALUE {
            return false;
        }
        let mut entry: PROCESSENTRY32W = std::mem::zeroed();
        entry.dwSize = std::mem::size_of::<PROCESSENTRY32W>() as u32;
        let mut has_entry = Process32FirstW(snapshot, &mut entry) != 0;
        while has_entry {
            let len = entry
                .szExeFile
                .iter()
                .position(|&c| c == 0)
                .unwrap_or(entry.szExeFile.len());
            if let Ok(name) = String::from_utf16(&entry.szExeFile[..len]) {
                if name.eq_ignore_ascii_case(image_name) {
                    CloseHandle(snapshot);
                    return true;
                }
            }
            has_entry = Process32NextW(snapshot, &mut entry) != 0;
        }
        CloseHandle(snapshot);
        false
    }
}

#[cfg(not(target_os = "windows"))]
fn is_process_running(image_name: &str) -> bool {
    let mut cmd = Command::new("tasklist.exe");
    hide_window(&mut cmd);
    cmd.args(["/FI", &format!("IMAGENAME eq {}", image_name), "/NH"]);
    let Ok(out) = cmd.output() else {
        return false;
    };
    String::from_utf8_lossy(&out.stdout)
        .to_lowercase()
        .contains(&image_name.to_lowercase())
}

/// 使用 IP Helper 直接枚举网卡别名/描述，替代拉起 ipconfig.exe。
#[cfg(target_os = "windows")]
fn is_tun_adapter_present() -> bool {
    use windows_sys::Win32::NetworkManagement::IpHelper::{
        FreeMibTable, GetIfTable2, MIB_IF_ROW2, MIB_IF_TABLE2,
    };
    let mut table: *mut MIB_IF_TABLE2 = std::ptr::null_mut();
    unsafe {
        if GetIfTable2(&mut table) != 0 || table.is_null() {
            return false;
        }
        let entries = &*table;
        let rows = std::slice::from_raw_parts(
            entries.Table.as_ptr() as *const MIB_IF_ROW2,
            entries.NumEntries as usize,
        );
        let mut present = false;
        for row in rows {
            let alias = wide_z_to_lower(&row.Alias);
            let description = wide_z_to_lower(&row.Description);
            if ["singbox_tun", "sing-tun", "wintun", "v2ui_tun"]
                .iter()
                .any(|keyword| alias.contains(keyword) || description.contains(keyword))
            {
                present = true;
                break;
            }
        }
        FreeMibTable(table as *const std::ffi::c_void);
        present
    }
}

#[cfg(not(target_os = "windows"))]
fn is_tun_adapter_present() -> bool {
    let mut cmd = Command::new("ipconfig.exe");
    hide_window(&mut cmd);
    let Ok(out) = cmd.output() else {
        return false;
    };
    let text = String::from_utf8_lossy(&out.stdout).to_lowercase();
    text.contains("singbox_tun") || text.contains("sing-tun") || text.contains("wintun") || text.contains("v2ui_tun")
}

fn read_runtime_config(root: &Path) -> Option<Value> {
    let file = root.join("binConfigs").join("config.json");
    let content = fs::read_to_string(file).ok()?;
    serde_json::from_str(content.trim_start_matches('\u{feff}')).ok()
}

fn build_dashboard(root: &Path) -> Result<Dashboard, String> {
    let snapshot = read_db_snapshot(root)?;
    let gui = read_gui_config(root).unwrap_or(Value::Null);

    let active_id = value_string(gui.get("IndexId"));
    let inbound_port = gui
        .get("Inbound")
        .and_then(|v| v.as_array())
        .and_then(|a| a.first())
        .map(|i| value_i64(i.get("LocalPort")) as u16)
        .filter(|p| *p > 0)
        .unwrap_or(10808);
    let tun_configured = value_bool(gui.get("TunModeItem").and_then(|v| v.get("EnableTun")));
    let sys_proxy_type = value_i64(gui.get("SystemProxyItem").and_then(|v| v.get("SysProxyType")));

    let mut nodes: Vec<NodeInfo> = Vec::with_capacity(snapshot.rows.len());
    let mut active_name = String::new();
    let mut active_protocol = String::new();
    let mut active_endpoint = String::new();
    let mut active_delay = -1i32;

    for row in &snapshot.rows {
        let ext = snapshot.ext.get(&row.id);
        let delay = ext
            .map(|e| if e.delay > 0 { e.delay } else { -1 })
            .unwrap_or(-1);
        // ProtoExtra / TransportExtra 各只解析一次，避免每节点 4 次重复 JSON 解析。
        let proto_extra = parse_extra_json(&row.proto_extra);
        let transport_extra = parse_extra_json(&row.transport_extra);
        let flow = {
            let f = json_text_field_from(proto_extra.as_ref(), "Flow");
            if f.is_empty() {
                row.flow.clone()
            } else {
                f
            }
        };
        let encryption = {
            let e = json_text_field_from(proto_extra.as_ref(), "VlessEncryption");
            if e.is_empty() {
                "none".to_string()
            } else {
                e
            }
        };
        let transport_host = {
            let h = json_text_field_from(transport_extra.as_ref(), "Host");
            if h.is_empty() {
                row.request_host.clone()
            } else {
                h
            }
        };
        let transport_path = {
            let p = json_text_field_from(transport_extra.as_ref(), "Path");
            if p.is_empty() {
                row.path.clone()
            } else {
                p
            }
        };
        let active = !active_id.is_empty() && row.id == active_id;
        let endpoint = format!("{}:{}", row.address, row.port);

        if active {
            active_name = row.remarks.clone();
            active_protocol = protocol_name(row.config_type);
            active_endpoint = endpoint.clone();
            active_delay = delay;
        }

        nodes.push(NodeInfo {
            id: row.id.clone(),
            tag: row.remarks.clone(),
            protocol: protocol_name(row.config_type),
            address: row.address.clone(),
            port: row.port,
            network: if row.network.is_empty() {
                "raw".to_string()
            } else {
                row.network.clone()
            },
            security: if row.stream_security.is_empty() {
                "none".to_string()
            } else {
                row.stream_security.clone()
            },
            sni: row.sni.clone(),
            flow,
            encryption,
            fingerprint: row.fingerprint.clone(),
            short_id: row.short_id.clone(),
            transport_host,
            transport_path,
            delay,
            speed: ext.map(|e| e.speed).unwrap_or(0.0),
            message: ext.map(|e| e.message.clone()).unwrap_or_default(),
            subid: row.subid.clone(),
            config_type: row.config_type,
            active,
        });
    }

    let proxy_listening = is_port_listening(inbound_port);
    let tun_active = if tun_configured {
        is_tun_adapter_present()
    } else {
        false
    };
    let v2rayn_running = is_process_running("v2rayN.exe");

    let mut runtime_address = String::new();
    let mut runtime_port = 0u16;
    let mut runtime_matches = true;
    if let Some(runtime) = read_runtime_config(root) {
        if let Some((address, port)) = extract_runtime_endpoint(&runtime) {
            runtime_address = address.clone();
            runtime_port = port;
            if !active_id.is_empty() {
                runtime_matches = active_endpoint == format!("{}:{}", address, port);
            }
        }
    }

    let mut warnings: Vec<String> = Vec::new();
    if nodes.is_empty() {
        warnings.push("数据库中还没有节点，请先在 v2rayN 中添加节点。".to_string());
    }
    if !active_id.is_empty() && active_name.is_empty() {
        warnings.push("当前活动节点在数据库中不存在，可能在 v2rayN 中需要重新选择节点。".to_string());
    }
    if !runtime_matches {
        warnings.push(format!(
            "运行配置正在使用 {}:{}，与活动节点 {} 不一致；如刚切换节点，请在 v2rayN 中重启服务。",
            runtime_address, runtime_port, active_endpoint
        ));
    }
    if !proxy_listening {
        warnings.push(format!(
            "本地代理端口 127.0.0.1:{} 未监听，v2rayN 核心可能尚未启动。",
            inbound_port
        ));
    }

    Ok(Dashboard {
        config_path: root.to_string_lossy().to_string(),
        db_path: root
            .join("guiConfigs")
            .join("guiNDB.db")
            .to_string_lossy()
            .to_string(),
        nodes,
        node_groups: snapshot.node_groups,
        active_id,
        active_name,
        active_protocol,
        active_endpoint,
        active_delay,
        proxy_port: inbound_port,
        proxy_listening,
        tun_configured,
        tun_active,
        sys_proxy_type,
        routing_name: snapshot.routing_name,
        v2rayn_running,
        runtime_matches,
        runtime_port,
        runtime_address,
        warnings,
        refreshed_at: now_unix(),
    })
}

#[tauri::command]
fn get_v2rayn_path(app: tauri::AppHandle) -> Result<String, String> {
    resolve_v2rayn_path(&app).map(|p| p.to_string_lossy().to_string())
}

#[tauri::command]
fn set_v2rayn_path(app: tauri::AppHandle, path: String) -> Result<String, String> {
    let root = normalize_v2rayn_dir(&path);
    if !has_v2rayn_data(&root) {
        return Err(format!(
            "所选目录不是有效的 v2rayN 配置目录：{}\n应包含 guiConfigs\\guiNConfig.json 或 guiNDB.db",
            root.display()
        ));
    }
    let normalized = root.to_string_lossy().to_string();
    save_path(&app, &normalized)?;
    set_watch_root(root);
    Ok(normalized)
}

#[tauri::command]
async fn get_dashboard(config_path: String) -> Result<Dashboard, String> {
    let root = normalize_v2rayn_dir(&config_path);
    tauri::async_runtime::spawn_blocking(move || build_dashboard(&root))
        .await
        .map_err(|e| format!("读取配置失败：{e}"))?
}

#[tauri::command]
fn open_config_dir(config_path: String) -> Result<(), String> {
    let root = normalize_v2rayn_dir(&config_path);
    let dir = root.join("guiConfigs");
    if !dir.is_dir() {
        return Err(format!("配置目录不存在：{}", dir.display()));
    }
    Command::new("explorer.exe")
        .arg(&dir)
        .spawn()
        .map_err(|e| format!("打开配置目录失败：{e}"))?;
    Ok(())
}

#[tauri::command]
fn launch_v2rayn(config_path: String) -> Result<(), String> {
    if is_process_running("v2rayN.exe") {
        return Err("v2rayN 已在运行，请在系统托盘图标中打开主窗口。".to_string());
    }
    let root = normalize_v2rayn_dir(&config_path);
    let exe = root.join("v2rayN.exe");
    if !exe.is_file() {
        return Err(format!("未找到 v2rayN.exe：{}", exe.display()));
    }
    Command::new(&exe)
        .current_dir(&root)
        .spawn()
        .map_err(|e| format!("启动 v2rayN 失败：{e}"))?;
    Ok(())
}

fn diag_check(
    id: &str,
    title: &str,
    status: &str,
    detail: impl Into<String>,
    hint: Option<&str>,
) -> DiagnosticCheck {
    DiagnosticCheck {
        id: id.to_string(),
        title: title.to_string(),
        status: status.to_string(),
        detail: detail.into(),
        hint: hint.map(|s| s.to_string()),
    }
}

#[tauri::command]
async fn run_diagnostics(config_path: String) -> Result<DiagnosticsReport, String> {
    tauri::async_runtime::spawn_blocking(move || run_diagnostics_blocking(config_path))
        .await
        .map_err(|e| format!("诊断任务失败：{e}"))?
}

fn run_diagnostics_blocking(config_path: String) -> Result<DiagnosticsReport, String> {
    let root = normalize_v2rayn_dir(&config_path);
    let mut checks: Vec<DiagnosticCheck> = Vec::new();

    if has_v2rayn_data(&root) {
        checks.push(diag_check(
            "data-dir",
            "v2rayN 数据目录",
            "ok",
            format!("已定位目录：{}", root.display()),
            None,
        ));
    } else {
        checks.push(diag_check(
            "data-dir",
            "v2rayN 数据目录",
            "error",
            format!("目录内未找到 guiConfigs 数据：{}", root.display()),
            Some("在右上角重新选择包含 guiConfigs 的 v2rayN 安装目录。"),
        ));
        return Ok(finish_diagnostics(checks));
    }

    let snapshot = read_db_snapshot(&root);
    match &snapshot {
        Ok(snap) => {
            if snap.rows.is_empty() {
                checks.push(diag_check(
                    "database",
                    "节点数据库",
                    "warn",
                    "guiNDB.db 可读取，但节点表为空。",
                    Some("先在 v2rayN 中添加节点或更新订阅。"),
                ));
            } else {
                checks.push(diag_check(
                    "database",
                    "节点数据库",
                    "ok",
                    format!("已读取 {} 个节点，路由配置：{}", snap.rows.len(), if snap.routing_name.is_empty() { "未识别" } else { &snap.routing_name }),
                    None,
                ));
            }
        }
        Err(err) => checks.push(diag_check(
            "database",
            "节点数据库",
            "error",
            err.clone(),
            Some("确认 v2rayN 已正确安装，guiNDB.db 未被其他程序独占占用。"),
        )),
    }

    let gui = read_gui_config(&root);
    let active_id = gui
        .as_ref()
        .ok()
        .map(|g| value_string(g.get("IndexId")))
        .unwrap_or_default();
    match &gui {
        Ok(_) => {
            let exists = snapshot
                .as_ref()
                .ok()
                .map(|s| s.rows.iter().any(|r| r.id == active_id && !active_id.is_empty()))
                .unwrap_or(false);
            if active_id.is_empty() {
                checks.push(diag_check(
                    "gui-config",
                    "GUI 配置文件",
                    "warn",
                    "guiNConfig.json 可读取，但没有记录活动节点 IndexId。",
                    Some("在 v2rayN 中选择一个节点作为活动节点。"),
                ));
            } else if exists {
                checks.push(diag_check(
                    "gui-config",
                    "GUI 配置文件",
                    "ok",
                    "guiNConfig.json 可解析，活动节点索引有效。",
                    None,
                ));
            } else {
                checks.push(diag_check(
                    "gui-config",
                    "GUI 配置文件",
                    "warn",
                    format!("活动节点索引 {} 在数据库中不存在。", active_id),
                    Some("在 v2rayN 中重新选择当前节点。"),
                ));
            }
        }
        Err(err) => checks.push(diag_check(
            "gui-config",
            "GUI 配置文件",
            "error",
            err.clone(),
            Some("检查 guiConfigs\\guiNConfig.json 是否完整。"),
        )),
    }

    let xray_exe = root.join("bin").join("xray").join("xray.exe");
    let singbox_exe = root.join("bin").join("sing_box").join("sing-box.exe");
    let mut cores: Vec<&str> = Vec::new();
    if xray_exe.is_file() {
        cores.push("xray");
    }
    if singbox_exe.is_file() {
        cores.push("sing-box");
    }
    if cores.is_empty() {
        checks.push(diag_check(
            "core",
            "代理核心",
            "error",
            "未在 bin 目录中找到 xray.exe 或 sing-box.exe。",
            Some("在 v2rayN 中重新安装或切换核心。"),
        ));
    } else {
        checks.push(diag_check(
            "core",
            "代理核心",
            "ok",
            format!("已检测到核心：{}", cores.join(" / ")),
            None,
        ));
    }

    let running = is_process_running("v2rayN.exe");
    checks.push(diag_check(
        "process",
        "v2rayN 进程",
        if running { "ok" } else { "warn" },
        if running {
            "v2rayN.exe 正在运行。".to_string()
        } else {
            "未检测到 v2rayN.exe 进程。".to_string()
        },
        if running {
            None
        } else {
            Some("点击右上角或概览卡片启动 v2rayN。")
        },
    ));

    let inbound_port = gui
        .as_ref()
        .ok()
        .and_then(|g| g.get("Inbound"))
        .and_then(|v| v.as_array())
        .and_then(|a| a.first())
        .map(|i| value_i64(i.get("LocalPort")) as u16)
        .filter(|p| *p > 0)
        .unwrap_or(10808);
    let listening = is_port_listening(inbound_port);
    checks.push(diag_check(
        "proxy-port",
        "本地代理端口",
        if listening { "ok" } else { "warn" },
        if listening {
            format!("127.0.0.1:{} 正在监听。", inbound_port)
        } else {
            format!("127.0.0.1:{} 未监听。", inbound_port)
        },
        if listening {
            None
        } else {
            Some("启动 v2rayN 并在托盘菜单中启动服务。")
        },
    ));

    let tun_configured = gui
        .as_ref()
        .ok()
        .map(|g| value_bool(g.get("TunModeItem").and_then(|v| v.get("EnableTun"))))
        .unwrap_or(false);
    let tun_active = tun_configured && is_tun_adapter_present();
    if !tun_configured {
        checks.push(diag_check(
            "tun",
            "TUN 模式",
            "info",
            "v2rayN 配置中未启用 TUN。",
            Some("需要全局透明代理时，在 v2rayN 设置中开启 TUN 模式。"),
        ));
    } else if tun_active {
        checks.push(diag_check(
            "tun",
            "TUN 模式",
            "ok",
            "已启用 TUN，检测到虚拟网卡。",
            None,
        ));
    } else {
        checks.push(diag_check(
            "tun",
            "TUN 模式",
            "warn",
            "配置已启用 TUN，但未检测到虚拟网卡。",
            Some("确认 v2rayN 服务已启动，并检查是否以管理员权限运行。"),
        ));
    }

    let sys_proxy = gui
        .as_ref()
        .ok()
        .map(|g| value_i64(g.get("SystemProxyItem").and_then(|v| v.get("SysProxyType"))))
        .unwrap_or(0);
    let sys_status = match sys_proxy {
        1 => ("ok", "Windows 系统代理已开启。"),
        3 => ("info", "Windows 系统代理为 PAC 模式。"),
        0 => ("info", "Windows 系统代理未开启。"),
        _ => ("info", "Windows 系统代理状态未知。"),
    };
    checks.push(diag_check(
        "system-proxy",
        "系统代理",
        sys_status.0,
        sys_status.1,
        None,
    ));

    match read_runtime_config(&root) {
        Some(runtime) => match extract_runtime_endpoint(&runtime) {
            Some((address, port)) => {
                let active_endpoint = snapshot
                    .as_ref()
                    .ok()
                    .and_then(|s| {
                        s.rows
                            .iter()
                            .find(|r| r.id == active_id)
                            .map(|r| format!("{}:{}", r.address, r.port))
                    })
                    .unwrap_or_default();
                let endpoint = format!("{}:{}", address, port);
                let matches = active_endpoint.is_empty() || active_endpoint == endpoint;
                checks.push(diag_check(
                    "runtime",
                    "运行配置一致性",
                    if matches { "ok" } else { "warn" },
                    if matches {
                        format!("运行配置正在使用活动节点 {}。", endpoint)
                    } else {
                        format!("运行配置使用 {}，活动节点为 {}。", endpoint, active_endpoint)
                    },
                    if matches {
                        None
                    } else {
                        Some("在 v2rayN 中重启服务，或在本面板重启 v2rayN。")
                    },
                ));
            }
            None => checks.push(diag_check(
                "runtime",
                "运行配置一致性",
                "warn",
                "binConfigs\\config.json 中未识别到代理出站。",
                Some("重启 v2rayN 服务重新生成运行配置。"),
            )),
        },
        None => checks.push(diag_check(
            "runtime",
            "运行配置一致性",
            "warn",
            "尚未生成 binConfigs\\config.json。",
            Some("启动 v2rayN 核心服务后会自动生成。"),
        )),
    }

    match find_clash_api_port(&root) {
        Some(port) => checks.push(diag_check(
            "clash-api",
            "实时流量接口",
            "ok",
            format!("Clash API 127.0.0.1:{} 可用，可查看实时流量与连接。", port),
            None,
        )),
        None => checks.push(diag_check(
            "clash-api",
            "实时流量接口",
            "info",
            "未检测到 Clash API（通常仅在 sing-box / TUN 模式下提供）。",
            Some("开启 TUN 并重启服务后可查看实时流量与连接。"),
        )),
    }

    let routing_name = snapshot
        .as_ref()
        .ok()
        .map(|s| s.routing_name.clone())
        .unwrap_or_default();
    checks.push(diag_check(
        "routing",
        "路由配置",
        if routing_name.is_empty() { "warn" } else { "ok" },
        if routing_name.is_empty() {
            "数据库中未找到启用的路由规则集。".to_string()
        } else {
            format!("当前启用：{}", routing_name)
        },
        if routing_name.is_empty() {
            Some("在 v2rayN 路由设置中启用一个路由规则集。")
        } else {
            None
        },
    ));

    Ok(finish_diagnostics(checks))
}

fn finish_diagnostics(checks: Vec<DiagnosticCheck>) -> DiagnosticsReport {
    let ok_count = checks.iter().filter(|c| c.status == "ok").count();
    let warn_count = checks.iter().filter(|c| c.status == "warn").count();
    let error_count = checks.iter().filter(|c| c.status == "error").count();
    let info_count = checks.iter().filter(|c| c.status == "info").count();
    DiagnosticsReport {
        generated_at: now_unix(),
        ok_count,
        warn_count,
        error_count,
        info_count,
        checks,
    }
}


fn find_balanced_json(buf: &[u8]) -> Option<String> {
    let start = buf.iter().position(|&b| b == b'{')?;
    let mut depth: i32 = 0;
    let mut in_string = false;
    let mut escaped = false;
    for (idx, &byte) in buf.iter().enumerate().skip(start) {
        if in_string {
            if escaped {
                escaped = false;
            } else if byte == b'\\' {
                escaped = true;
            } else if byte == b'"' {
                in_string = false;
            }
        } else {
            match byte {
                b'"' => in_string = true,
                b'{' => depth += 1,
                b'}' => {
                    depth -= 1;
                    if depth == 0 {
                        return Some(String::from_utf8_lossy(&buf[start..=idx]).to_string());
                    }
                }
                _ => {}
            }
        }
    }
    None
}

fn http_request_json(port: u16, path: &str, deadline: Duration) -> Result<String, String> {
    let addr = SocketAddr::from(([127, 0, 0, 1], port));
    let mut stream = TcpStream::connect_timeout(&addr, Duration::from_millis(90))
        .map_err(|e| format!("连接 127.0.0.1:{} 失败：{e}", port))?;
    let _ = stream.set_write_timeout(Some(Duration::from_millis(500)));
    let request = format!(
        "GET {} HTTP/1.1\r\nHost: 127.0.0.1:{}\r\nAccept: application/json\r\nConnection: close\r\n\r\n",
        path, port
    );
    stream
        .write_all(request.as_bytes())
        .map_err(|e| format!("发送请求失败：{e}"))?;

    let started = Instant::now();
    let mut buf: Vec<u8> = Vec::with_capacity(8192);
    let mut chunk = [0u8; 2048];
    loop {
        if let Some(obj) = find_balanced_json(&buf) {
            return Ok(obj);
        }
        if started.elapsed() >= deadline {
            break;
        }
        let remain = deadline.saturating_sub(started.elapsed());
        let wait = remain.min(Duration::from_millis(350)).max(Duration::from_millis(25));
        let _ = stream.set_read_timeout(Some(wait));
        match stream.read(&mut chunk) {
            Ok(0) => break,
            Ok(n) => {
                buf.extend_from_slice(&chunk[..n]);
                if buf.len() > 512 * 1024 {
                    break;
                }
            }
            Err(err) if matches!(err.kind(), ErrorKind::WouldBlock | ErrorKind::TimedOut) => {
                continue;
            }
            Err(_) => break,
        }
    }
    find_balanced_json(&buf).ok_or_else(|| "未收到有效 JSON 响应".to_string())
}

fn encode_connection_id(id: &str) -> String {
    let mut out = String::with_capacity(id.len());
    for byte in id.as_bytes() {
        if byte.is_ascii_alphanumeric() || matches!(*byte, b'-' | b'_' | b'.' | b'~') {
            out.push(*byte as char);
        } else {
            out.push_str(&format!("%{:02X}", byte));
        }
    }
    out
}

fn http_delete(port: u16, path: &str, deadline: Duration) -> Result<(), String> {
    let addr = SocketAddr::from(([127, 0, 0, 1], port));
    let mut stream = TcpStream::connect_timeout(&addr, Duration::from_millis(90))
        .map_err(|e| format!("连接 127.0.0.1:{} 失败：{e}", port))?;
    let _ = stream.set_write_timeout(Some(Duration::from_millis(500)));
    let request = format!(
        "DELETE {} HTTP/1.1\r\nHost: 127.0.0.1:{}\r\nAccept: application/json\r\nConnection: close\r\n\r\n",
        path, port
    );
    stream
        .write_all(request.as_bytes())
        .map_err(|e| format!("发送请求失败：{e}"))?;

    let started = Instant::now();
    let mut buf: Vec<u8> = Vec::with_capacity(1024);
    let mut chunk = [0u8; 1024];
    loop {
        if buf.windows(4).any(|window| window == b"\r\n\r\n") {
            break;
        }
        if started.elapsed() >= deadline {
            break;
        }
        let remain = deadline.saturating_sub(started.elapsed());
        let wait = remain.min(Duration::from_millis(300)).max(Duration::from_millis(25));
        let _ = stream.set_read_timeout(Some(wait));
        match stream.read(&mut chunk) {
            Ok(0) => break,
            Ok(n) => {
                buf.extend_from_slice(&chunk[..n]);
                if buf.len() > 16 * 1024 {
                    break;
                }
            }
            Err(err) if matches!(err.kind(), ErrorKind::WouldBlock | ErrorKind::TimedOut) => {
                continue;
            }
            Err(_) => break,
        }
    }
    if buf.is_empty() {
        return Err("Clash API 未返回响应".to_string());
    }
    let head = String::from_utf8_lossy(&buf);
    let status_line = head.lines().next().unwrap_or("").trim();
    let code = status_line
        .split_whitespace()
        .nth(1)
        .and_then(|text| text.parse::<u16>().ok())
        .unwrap_or(0);
    if (200..300).contains(&code) {
        Ok(())
    } else if code == 0 {
        Err(format!("Clash API 返回异常响应：{status_line}"))
    } else {
        Err(format!("Clash API 拒绝关闭连接（HTTP {code}）"))
    }
}

fn close_connection_on_port(port: u16, connection_id: &str) -> Result<(), String> {
    let id = connection_id.trim();
    if id.is_empty() {
        return Err("连接 ID 为空".to_string());
    }
    if id.len() > 256 {
        return Err("连接 ID 过长".to_string());
    }
    if id.chars().any(|ch| ch.is_control()) {
        return Err("连接 ID 包含非法字符".to_string());
    }
    http_delete(
        port,
        &format!("/connections/{}", encode_connection_id(id)),
        Duration::from_millis(1500),
    )
}

fn probe_clash_api(port: u16) -> bool {
    match http_request_json(port, "/version", Duration::from_millis(650)) {
        Ok(raw) => raw.contains("\"version\"") || raw.contains("\"hello\""),
        Err(_) => false,
    }
}

fn parse_port_from_controller(text: &str) -> Option<u16> {
    let trimmed = text.trim();
    if trimmed.is_empty() {
        return None;
    }
    if let Ok(port) = trimmed.parse::<u16>() {
        return (port > 0).then_some(port);
    }
    let without_scheme = trimmed.split("://").nth(1).unwrap_or(trimmed);
    let authority = without_scheme.split('/').next().unwrap_or(without_scheme);
    let port_text = authority.rsplit(':').next()?;
    port_text.parse::<u16>().ok().filter(|port| *port > 0)
}

fn collect_clash_ports_from_value(value: &Value, out: &mut Vec<u16>, depth: usize) {
    if depth > 6 {
        return;
    }
    match value {
        Value::Object(map) => {
            for (key, child) in map {
                let lower = key.to_lowercase();
                let is_controller = lower == "external_controller" || lower == "externalcontroller";
                if is_controller || (lower.contains("clash") && !lower.contains("port")) {
                    if let Some(text) = child.as_str() {
                        if let Some(port) = parse_port_from_controller(text) {
                            if !out.contains(&port) {
                                out.push(port);
                            }
                        }
                    }
                }
                if lower.contains("clash") && lower.contains("port") {
                    if let Some(port) = child.as_u64().and_then(|n| u16::try_from(n).ok()) {
                        if port > 0 && !out.contains(&port) {
                            out.push(port);
                        }
                    } else if let Some(text) = child.as_str() {
                        if let Some(port) = parse_port_from_controller(text) {
                            if !out.contains(&port) {
                                out.push(port);
                            }
                        }
                    }
                }
                collect_clash_ports_from_value(child, out, depth + 1);
            }
        }
        Value::Array(items) => {
            for item in items {
                collect_clash_ports_from_value(item, out, depth + 1);
            }
        }
        _ => {}
    }
}

fn clash_api_hints_from_config(root: &Path) -> Vec<u16> {
    let mut ports = Vec::new();
    for rel in [
        ["binConfigs", "config.json"],
        ["binConfigs", "configPre.json"],
        ["guiConfigs", "guiNConfig.json"],
    ] {
        let path = rel.iter().fold(root.to_path_buf(), |acc, part| acc.join(part));
        let Ok(raw) = fs::read_to_string(&path) else {
            continue;
        };
        let Ok(value) = serde_json::from_str::<Value>(raw.trim_start_matches('\u{feff}')) else {
            continue;
        };
        for pointer in [
            "/experimental/clash_api/external_controller",
            "/clash_api/external_controller",
            "/external_controller",
        ] {
            if let Some(text) = value.pointer(pointer).and_then(|v| v.as_str()) {
                if let Some(port) = parse_port_from_controller(text) {
                    if !ports.contains(&port) {
                        ports.push(port);
                    }
                }
            }
        }
        collect_clash_ports_from_value(&value, &mut ports, 0);
    }
    ports
}

fn listening_tcp_ports() -> Vec<(u16, u32)> {
    let mut cmd = Command::new("netstat.exe");
    hide_window(&mut cmd);
    cmd.args(["-ano"]);
    let Ok(output) = cmd.output() else {
        return Vec::new();
    };
    let text = String::from_utf8_lossy(&output.stdout);
    let mut result = Vec::new();
    for line in text.lines() {
        let parts: Vec<&str> = line.split_whitespace().collect();
        if parts.len() < 5 || !parts[0].eq_ignore_ascii_case("TCP") {
            continue;
        }
        let local = parts[1];
        let foreign = parts[2];
        let pid = parts[4].parse::<u32>().unwrap_or(0);
        if !foreign.ends_with(":0") && !foreign.ends_with(":*") {
            continue;
        }
        if let Some(port) = local
            .rsplit(':')
            .next()
            .and_then(|value| value.parse::<u16>().ok())
        {
            if port > 0 && !result.iter().any(|(existing, _)| *existing == port) {
                result.push((port, pid));
            }
        }
    }
    result
}

fn process_names_by_pid() -> HashMap<u32, String> {
    let mut cmd = Command::new("tasklist.exe");
    hide_window(&mut cmd);
    cmd.args(["/FO", "CSV", "/NH"]);
    let Ok(output) = cmd.output() else {
        return HashMap::new();
    };
    let text = String::from_utf8_lossy(&output.stdout);
    let mut names = HashMap::new();
    for line in text.lines() {
        let mut cols = line.split("\",\"");
        let Some(name) = cols.next() else { continue };
        let Some(pid_text) = cols.next() else { continue };
        if let Ok(pid) = pid_text.trim_matches('"').trim().parse::<u32>() {
            names.insert(pid, name.trim_matches('"').to_lowercase());
        }
    }
    names
}

fn find_clash_api_port(root: &Path) -> Option<u16> {
    let cached = CLASH_API_PORT.load(Ordering::Relaxed);
    if cached != 0 {
        if probe_clash_api(cached) {
            return Some(cached);
        }
        CLASH_API_PORT.store(0, Ordering::Relaxed);
    }

    let now = now_unix();
    let last_fail = CLASH_API_LAST_FAIL.load(Ordering::Relaxed);
    if last_fail != 0 && now.saturating_sub(last_fail) < 8 {
        return None;
    }

    let base = read_gui_config(root)
        .ok()
        .and_then(|gui| {
            gui.get("Inbound")
                .and_then(|v| v.as_array())
                .and_then(|a| a.first())
                .map(|i| value_i64(i.get("LocalPort")) as u16)
        })
        .filter(|p| *p > 0)
        .unwrap_or(10808);

    let mut candidates: Vec<u16> = Vec::new();
    let push_candidate = |port: u16, list: &mut Vec<u16>| {
        if port > 0 && !list.contains(&port) {
            list.push(port);
        }
    };

    for port in clash_api_hints_from_config(root) {
        push_candidate(port, &mut candidates);
    }

    let listening = listening_tcp_ports();
    let names = process_names_by_pid();
    for (port, pid) in &listening {
        if let Some(name) = names.get(pid) {
            if name.contains("sing-box")
                || name.contains("sing_box")
                || name.contains("mihomo")
                || name.contains("clash")
            {
                push_candidate(*port, &mut candidates);
            }
        }
    }
    for (port, _) in &listening {
        if *port > base && *port <= base.saturating_add(80) {
            push_candidate(*port, &mut candidates);
        }
    }

    if listening.is_empty() {
        for delta in [2u16, 4, 6, 8, 10, 12, 14, 16, 20, 24] {
            push_candidate(base.saturating_add(delta), &mut candidates);
        }
    }
    for extra in [9090u16, 9091, 20123, 6170] {
        push_candidate(extra, &mut candidates);
    }
    for candidate in candidates {
        if probe_clash_api(candidate) {
            CLASH_API_PORT.store(candidate, Ordering::Relaxed);
            CLASH_API_LAST_FAIL.store(0, Ordering::Relaxed);
            return Some(candidate);
        }
    }

    CLASH_API_LAST_FAIL.store(now, Ordering::Relaxed);
    None
}

fn parse_connections(raw: &str) -> (usize, Vec<ConnectionInfo>) {
    let value: Value = match serde_json::from_str(raw) {
        Ok(v) => v,
        Err(_) => return (0, Vec::new()),
    };
    let Some(array) = value.get("connections").and_then(|v| v.as_array()) else {
        return (0, Vec::new());
    };
    let total = array.len();
    let mut list: Vec<ConnectionInfo> = array
        .iter()
        .map(|conn| {
            let meta = conn.get("metadata").cloned().unwrap_or(Value::Null);
            let mut host = value_string(meta.get("host"));
            if host.is_empty() {
                host = value_string(meta.get("sniffHost"));
            }
            let destination = value_string(meta.get("destinationIP"));
            let port = value_i64(meta.get("destinationPort")) as u16;
            let mut network = value_string(meta.get("network"));
            if network.is_empty() {
                network = value_string(meta.get("type"));
            }
            let chains = value_string_list(conn.get("chains"));
            let mut process = value_string(meta.get("process"));
            if process.is_empty() {
                process = value_string(meta.get("processPath"));
            }
            ConnectionInfo {
                id: value_string(conn.get("id")),
                host,
                destination,
                port,
                network,
                process,
                chains,
                rule: value_string(conn.get("rule")),
                rule_payload: value_string(conn.get("rulePayload")),
                upload: conn.get("upload").and_then(|v| v.as_u64()).unwrap_or(0),
                download: conn.get("download").and_then(|v| v.as_u64()).unwrap_or(0),
                start: value_string(conn.get("start")),
            }
        })
        .collect();
    list.sort_by(|a, b| b.start.cmp(&a.start));
    list.truncate(40);
    (total, list)
}

fn build_traffic_snapshot(root: &Path, include_connections: bool) -> TrafficSnapshot {
    let sampled_at = now_unix();
    let Some(port) = find_clash_api_port(root) else {
        return TrafficSnapshot {
            available: false,
            api_port: 0,
            up_bps: 0,
            down_bps: 0,
            total_connections: 0,
            connections: Vec::new(),
            sampled_at,
            error: Some("未检测到 Clash API（需要 TUN / sing-box 核心服务运行，且其 Clash API 端口处于监听状态）".to_string()),
        };
    };

    let (up_bps, down_bps, traffic_error) =
        match http_request_json(port, "/traffic", Duration::from_millis(1500)) {
            Ok(raw) => match serde_json::from_str::<Value>(&raw) {
                Ok(value) => (
                    value.get("up").and_then(|v| v.as_u64()).unwrap_or(0),
                    value.get("down").and_then(|v| v.as_u64()).unwrap_or(0),
                    None,
                ),
                Err(err) => (0, 0, Some(format!("解析流量数据失败：{err}"))),
            },
            Err(err) => (0, 0, Some(format!("读取流量采样失败：{err}"))),
        };

    let (total_connections, connections, connections_error) =
        match http_request_json(port, "/connections", Duration::from_millis(1000)) {
            Ok(raw) => {
                if include_connections {
                    let (total, list) = parse_connections(&raw);
                    (total, list, None)
                } else {
                    // Summary polling only needs the count; avoid building/sorting/serializing
                    // detailed connection rows on every 3-second refresh.
                    let total = serde_json::from_str::<Value>(&raw)
                        .ok()
                        .and_then(|value| value.get("connections").and_then(|v| v.as_array()).map(|items| items.len()))
                        .unwrap_or(0);
                    (total, Vec::new(), None)
                }
            }
            Err(err) => (0, Vec::new(), Some(format!("读取连接列表失败：{err}"))),
        };

    let available = traffic_error.is_none() || connections_error.is_none();
    let error = traffic_error.or(connections_error);

    TrafficSnapshot {
        available,
        api_port: port,
        up_bps,
        down_bps,
        total_connections,
        connections,
        sampled_at,
        error,
    }
}

#[tauri::command]
async fn get_traffic_snapshot(
    config_path: String,
    include_connections: Option<bool>,
) -> Result<TrafficSnapshot, String> {
    let root = normalize_v2rayn_dir(&config_path);
    let include_connections = include_connections.unwrap_or(true);
    tauri::async_runtime::spawn_blocking(move || build_traffic_snapshot(&root, include_connections))
        .await
        .map_err(|e| format!("读取实时流量失败：{e}"))
}

#[tauri::command]
async fn close_connection(config_path: String, connection_id: String) -> Result<(), String> {
    let root = normalize_v2rayn_dir(&config_path);
    tauri::async_runtime::spawn_blocking(move || {
        let port = find_clash_api_port(&root).ok_or_else(|| {
            "未检测到 Clash API（需要 TUN / sing-box 核心服务运行，且其 Clash API 端口处于监听状态）"
                .to_string()
        })?;
        close_connection_on_port(port, &connection_id)
    })
    .await
    .map_err(|e| format!("关闭连接失败：{e}"))?
}

#[tauri::command]
async fn get_recent_logs(config_path: String, limit: Option<u32>) -> Result<LogSnapshot, String> {
    tauri::async_runtime::spawn_blocking(move || read_recent_logs_blocking(config_path, limit))
        .await
        .map_err(|e| format!("读取日志失败：{e}"))?
}

fn read_recent_logs_blocking(config_path: String, limit: Option<u32>) -> Result<LogSnapshot, String> {
    let root = normalize_v2rayn_dir(&config_path);
    let logs_dir = root.join("guiLogs");
    if !logs_dir.is_dir() {
        return Ok(LogSnapshot {
            file_name: String::new(),
            file_path: logs_dir.to_string_lossy().to_string(),
            size: 0,
            updated_at: 0,
            lines: Vec::new(),
        });
    }

    let mut newest: Option<(SystemTime, PathBuf)> = None;
    if let Ok(entries) = fs::read_dir(&logs_dir) {
        for entry in entries.flatten() {
            let path = entry.path();
            if !path.is_file() {
                continue;
            }
            let modified = entry
                .metadata()
                .and_then(|m| m.modified())
                .unwrap_or(UNIX_EPOCH);
            if newest.as_ref().map(|(t, _)| modified > *t).unwrap_or(true) {
                newest = Some((modified, path));
            }
        }
    }
    let Some((_, file_path)) = newest else {
        return Ok(LogSnapshot {
            file_name: String::new(),
            file_path: logs_dir.to_string_lossy().to_string(),
            size: 0,
            updated_at: 0,
            lines: Vec::new(),
        });
    };

    let meta = fs::metadata(&file_path).ok();
    let size = meta.as_ref().map(|m| m.len()).unwrap_or(0);
    let updated_at = meta
        .as_ref()
        .and_then(|m| m.modified().ok())
        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .map(|d| d.as_secs())
        .unwrap_or(0);

    let max_bytes: u64 = 128 * 1024;
    let mut content = String::new();
    if let Ok(mut file) = fs::File::open(&file_path) {
        let start = size.saturating_sub(max_bytes);
        if file.seek(SeekFrom::Start(start)).is_ok() {
            let mut buf = Vec::new();
            if file.read_to_end(&mut buf).is_ok() {
                content = String::from_utf8_lossy(&buf).to_string();
            }
        }
    }
    let all_lines: Vec<&str> = content.lines().collect();
    let take = limit.unwrap_or(160).clamp(20, 1000) as usize;
    let from = all_lines.len().saturating_sub(take);
    let lines: Vec<String> = all_lines[from..]
        .iter()
        .map(|line| line.trim_end_matches('\r').to_string())
        .collect();

    Ok(LogSnapshot {
        file_name: file_path
            .file_name()
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_default(),
        file_path: file_path.to_string_lossy().to_string(),
        size,
        updated_at,
        lines,
    })
}

static TRAY_READY: AtomicBool = AtomicBool::new(false);

#[tauri::command]
fn open_logs_dir(config_path: String) -> Result<String, String> {
    let root = normalize_v2rayn_dir(&config_path);
    let dir = root.join("guiLogs");
    if !dir.is_dir() {
        return Err(format!("未找到日志目录：{}", dir.display()));
    }
    Command::new("explorer.exe")
        .arg(&dir)
        .spawn()
        .map_err(|e| format!("打开日志目录失败：{e}"))?;
    Ok(dir.to_string_lossy().to_string())
}

#[tauri::command]
async fn export_report_file(
    app: tauri::AppHandle,
    format: String,
    content: String,
) -> Result<String, String> {
    let fmt = format.trim().to_lowercase();
    if fmt != "md" && fmt != "json" {
        return Err("仅支持导出 md 或 json 格式的体检报告".to_string());
    }
    tauri::async_runtime::spawn_blocking(move || {
        let dir = app
            .path()
            .download_dir()
            .or_else(|_| app.path().desktop_dir())
            .map_err(|e| format!("无法定位下载目录：{e}"))?;
        fs::create_dir_all(&dir).map_err(|e| format!("无法创建导出目录：{e}"))?;
        let stamp = now_unix();
        let mut file = dir.join(format!("gatedock-diagnostics-{stamp}.{fmt}"));
        let mut suffix = 1u32;
        while file.exists() {
            file = dir.join(format!("gatedock-diagnostics-{stamp}-{suffix}.{fmt}"));
            suffix += 1;
        }
        fs::write(&file, content.as_bytes())
            .map_err(|e| format!("写入报告文件失败：{e}"))?;
        Ok(file.to_string_lossy().to_string())
    })
    .await
    .map_err(|e| format!("导出体检报告失败：{e}"))?
}

#[tauri::command]
async fn export_history_file(
    app: tauri::AppHandle,
    format: String,
    content: String,
) -> Result<String, String> {
    let fmt = format.trim().to_lowercase();
    if fmt != "csv" && fmt != "json" {
        return Err("仅支持导出 csv 或 json 格式的历史统计".to_string());
    }
    tauri::async_runtime::spawn_blocking(move || {
        let dir = app
            .path()
            .download_dir()
            .or_else(|_| app.path().desktop_dir())
            .map_err(|e| format!("无法定位下载目录：{e}"))?;
        fs::create_dir_all(&dir).map_err(|e| format!("无法创建导出目录：{e}"))?;
        let stamp = now_unix();
        let mut file = dir.join(format!("gatedock-history-{stamp}.{fmt}"));
        let mut suffix = 1u32;
        while file.exists() {
            file = dir.join(format!("gatedock-history-{stamp}-{suffix}.{fmt}"));
            suffix += 1;
        }
        fs::write(&file, content.as_bytes()).map_err(|e| format!("写入历史统计文件失败：{e}"))?;
        Ok(file.to_string_lossy().to_string())
    })
    .await
    .map_err(|e| format!("导出历史统计失败：{e}"))?
}

#[tauri::command]
async fn export_url_batch_file(
    app: tauri::AppHandle,
    format: String,
    content: String,
) -> Result<String, String> {
    let fmt = format.trim().to_lowercase();
    if fmt != "csv" && fmt != "json" {
        return Err("仅支持导出 csv 或 json 格式的网址批测结果".to_string());
    }
    tauri::async_runtime::spawn_blocking(move || {
        let dir = app
            .path()
            .download_dir()
            .or_else(|_| app.path().desktop_dir())
            .map_err(|e| format!("无法定位下载目录：{e}"))?;
        fs::create_dir_all(&dir).map_err(|e| format!("无法创建导出目录：{e}"))?;
        let stamp = now_unix();
        let mut file = dir.join(format!("gatedock-url-probe-{stamp}.{fmt}"));
        let mut suffix = 1u32;
        while file.exists() {
            file = dir.join(format!("gatedock-url-probe-{stamp}-{suffix}.{fmt}"));
            suffix += 1;
        }
        fs::write(&file, content.as_bytes())
            .map_err(|e| format!("写入网址批测文件失败：{e}"))?;
        Ok(file.to_string_lossy().to_string())
    })
    .await
    .map_err(|e| format!("导出网址批测结果失败：{e}"))?
}

fn autostart_value_exists(name: &str) -> bool {
    let mut cmd = Command::new("reg.exe");
    hide_window(&mut cmd);
    cmd.args([
        "query",
        r"HKCU\Software\Microsoft\Windows\CurrentVersion\Run",
        "/v",
        name,
    ]);
    cmd.output()
        .map(|out| {
            out.status.success()
                && String::from_utf8_lossy(&out.stdout)
                    .to_lowercase()
                    .contains(&name.to_lowercase())
        })
        .unwrap_or(false)
}

fn autostart_enabled() -> bool {
    autostart_value_exists(AUTOSTART_NAME)
        || LEGACY_AUTOSTART_NAMES
            .iter()
            .any(|name| autostart_value_exists(name))
}

fn cleanup_legacy_autostart() {
    for name in LEGACY_AUTOSTART_NAMES {
        delete_autostart_value_quietly(name);
    }
}

fn delete_autostart_value_quietly(name: &str) {
    let mut cmd = Command::new("reg.exe");
    hide_window(&mut cmd);
    cmd.args([
        "delete",
        r"HKCU\Software\Microsoft\Windows\CurrentVersion\Run",
        "/v",
        name,
        "/f",
    ]);
    let _ = cmd.output();
}

fn apply_autostart(enabled: bool) -> Result<bool, String> {
    let mut cmd = Command::new("reg.exe");
    hide_window(&mut cmd);
    if enabled {
        let exe = std::env::current_exe().map_err(|e| format!("无法定位当前程序路径：{e}"))?;
        let value = format!("\"{}\" --minimized", exe.to_string_lossy());
        cmd.args([
            "add",
            r"HKCU\Software\Microsoft\Windows\CurrentVersion\Run",
            "/v",
            AUTOSTART_NAME,
            "/t",
            "REG_SZ",
            "/d",
            &value,
            "/f",
        ]);
    } else {
        cmd.args([
            "delete",
            r"HKCU\Software\Microsoft\Windows\CurrentVersion\Run",
            "/v",
            AUTOSTART_NAME,
            "/f",
        ]);
    }
    let out = cmd
        .output()
        .map_err(|e| format!("调用注册表工具失败：{e}"))?;
    if enabled && !out.status.success() {
        return Err(format!(
            "设置开机自启失败：{}",
            String::from_utf8_lossy(&out.stderr).trim()
        ));
    }
    // 升级自旧品牌时清理旧注册表项，避免同一程序注册多条开机启动。
    cleanup_legacy_autostart();
    if !enabled && !out.status.success() && autostart_enabled() {
        return Err(format!(
            "取消开机自启失败：{}",
            String::from_utf8_lossy(&out.stderr).trim()
        ));
    }
    if let Some(item) = TRAY_AUTOSTART_ITEM.get() {
        let _ = item.set_checked(enabled);
    }
    Ok(enabled)
}

#[tauri::command]
fn get_autostart() -> Result<bool, String> {
    Ok(autostart_enabled())
}

#[tauri::command]
fn set_autostart(app: tauri::AppHandle, enabled: bool) -> Result<bool, String> {
    let result = apply_autostart(enabled)?;
    let _ = app.emit("autostart-changed", result);
    Ok(result)
}

fn windows_system_proxy_enabled() -> Option<bool> {
    let mut cmd = Command::new("reg.exe");
    hide_window(&mut cmd);
    cmd.args(["query", r"HKCU\Internet Settings", "/v", "ProxyEnable"]);
    let output = cmd.output().ok()?;
    if !output.status.success() {
        return None;
    }
    let text = String::from_utf8_lossy(&output.stdout);
    for line in text.lines() {
        if line.to_lowercase().contains("proxyenable") {
            let token = line.split_whitespace().last()?;
            return Some(token == "0x1" || token == "1");
        }
    }
    None
}

#[derive(Default)]
struct RuntimeStatusSnapshot {
    gui_ok: bool,
    active_name: String,
    port: u16,
    tun: bool,
    sys_proxy_type: i64,
    v2rayn_running: bool,
    port_listening: bool,
    tun_adapter_present: Option<bool>,
    system_proxy_enabled: Option<bool>,
}

/// 一次采集同时供托盘与健康巡检使用，避免同一周期重复读取 guiNConfig、节点备注、进程/端口与 TUN 状态。
fn collect_runtime_snapshot(root: Option<&Path>) -> RuntimeStatusSnapshot {
    let mut snap = RuntimeStatusSnapshot {
        port: 10808,
        ..Default::default()
    };
    if let Some(root) = root {
        if let Ok(gui) = read_gui_config(root) {
            snap.gui_ok = true;
            snap.port = gui
                .get("Inbound")
                .and_then(|v| v.as_array())
                .and_then(|a| a.first())
                .map(|i| value_i64(i.get("LocalPort")) as u16)
                .filter(|p| *p > 0)
                .unwrap_or(10808);
            snap.tun = value_bool(gui.get("EnableTun"));
            snap.sys_proxy_type = value_i64(gui.get("SysProxyType"));
            let active_id = value_string(gui.get("IndexId"));
            if !active_id.is_empty() {
                if let Some(remarks) = read_profile_remarks(root, &active_id) {
                    snap.active_name = remarks;
                }
            }
        }
    }
    snap.v2rayn_running = is_process_running("v2rayN.exe");
    snap.port_listening = snap.v2rayn_running && is_port_listening(snap.port);
    if snap.tun {
        snap.tun_adapter_present = Some(snap.v2rayn_running && is_tun_adapter_present());
    }
    if snap.sys_proxy_type == 1 {
        snap.system_proxy_enabled = windows_system_proxy_enabled();
    }
    snap
}

impl RuntimeStatusSnapshot {
    fn runtime_text(&self) -> &'static str {
        if self.port_listening {
            "代理运行中"
        } else if self.v2rayn_running {
            "核心未监听"
        } else {
            "代理未运行"
        }
    }

    fn health_issues(&self) -> Vec<String> {
        if !self.gui_ok {
            return vec!["无法读取 v2rayN 配置（guiNConfig.json）".to_string()];
        }
        let mut issues = Vec::new();
        if !self.v2rayn_running {
            issues.push("v2rayN 未运行".to_string());
        } else {
            if !self.port_listening {
                issues.push(format!("本地代理端口 {} 未监听", self.port));
            }
            if self.tun && self.tun_adapter_present == Some(false) {
                issues.push("TUN 已开启但未检测到虚拟网卡".to_string());
            }
        }
        if self.sys_proxy_type == 1 && self.system_proxy_enabled == Some(false) {
            issues.push("v2rayN 配置已启用系统代理，但 Windows 系统代理未开启".to_string());
        }
        issues
    }
}

fn apply_tray_status(app: &tauri::AppHandle, snap: &RuntimeStatusSnapshot) {
    let node_text = if snap.active_name.is_empty() {
        "未选择节点".to_string()
    } else {
        shorten_text(&snap.active_name, 24)
    };
    let runtime_text = snap.runtime_text();
    if let Some(item) = TRAY_STATUS_ITEM.get() {
        let _ = item.set_text(format!("当前节点：{node_text} · {runtime_text}"));
    }
    if let Some(tray) = app.tray_by_id("main-tray") {
        let tun_text = if snap.tun {
            if snap.tun_adapter_present == Some(true) {
                "TUN 已连接"
            } else {
                "TUN 未连接"
            }
        } else {
            "TUN 关闭"
        };
        let sys_text = match snap.sys_proxy_type {
            1 => match snap.system_proxy_enabled {
                Some(false) => "系统代理未生效",
                _ => "系统代理开",
            },
            3 => "PAC 模式",
            _ => "系统代理关",
        };
        let tooltip = format!(
            "GateDock · {} · {} · {} · {}",
            shorten_text(&snap.active_name, 20),
            runtime_text,
            tun_text,
            sys_text
        );
        let _ = tray.set_tooltip(Some(tooltip));
    }
}

fn update_tray_status(app: &tauri::AppHandle, root_override: Option<&Path>) {
    let root = root_override
        .map(|p| p.to_path_buf())
        .or_else(current_watch_root);
    let snap = collect_runtime_snapshot(root.as_deref());
    apply_tray_status(app, &snap);
}

fn send_tray_notification(app: &tauri::AppHandle, title: &str, body: &str) {
    if let Err(err) = app.notification().builder().title(title).body(body).show() {
        eprintln!("notification failed: {err}");
    }
}

fn shorten_text(text: &str, max_chars: usize) -> String {
    if text.chars().count() <= max_chars {
        return text.to_string();
    }
    let mut out: String = text.chars().take(max_chars.saturating_sub(1)).collect();
    out.push('…');
    out
}

#[cfg(target_os = "windows")]
struct ConfigDirWatch {
    handle: windows_sys::Win32::Foundation::HANDLE,
}

#[cfg(target_os = "windows")]
impl ConfigDirWatch {
    fn new(root: &Path) -> Option<Self> {
        use std::os::windows::ffi::OsStrExt;
        use windows_sys::Win32::Foundation::INVALID_HANDLE_VALUE;
        use windows_sys::Win32::Storage::FileSystem::{
            FindFirstChangeNotificationW, FILE_NOTIFY_CHANGE_FILE_NAME,
            FILE_NOTIFY_CHANGE_LAST_WRITE,
        };
        let mut wide: Vec<u16> = root.as_os_str().encode_wide().collect();
        wide.push(0);
        let handle = unsafe {
            FindFirstChangeNotificationW(
                wide.as_ptr(),
                1,
                FILE_NOTIFY_CHANGE_FILE_NAME | FILE_NOTIFY_CHANGE_LAST_WRITE,
            )
        };
        if handle == INVALID_HANDLE_VALUE {
            None
        } else {
            Some(Self { handle })
        }
    }

    fn wait(&self, timeout_ms: u32) -> bool {
        use windows_sys::Win32::Foundation::WAIT_OBJECT_0;
        use windows_sys::Win32::System::Threading::WaitForSingleObject;
        unsafe { WaitForSingleObject(self.handle, timeout_ms) == WAIT_OBJECT_0 }
    }

    fn rearm(&self) -> bool {
        use windows_sys::Win32::Storage::FileSystem::FindNextChangeNotification;
        unsafe { FindNextChangeNotification(self.handle) != 0 }
    }
}

#[cfg(target_os = "windows")]
impl Drop for ConfigDirWatch {
    fn drop(&mut self) {
        use windows_sys::Win32::Storage::FileSystem::FindCloseChangeNotification;
        unsafe {
            FindCloseChangeNotification(self.handle);
        }
    }
}

/// Windows 下使用 FindFirstChangeNotificationW 事件驱动监听 v2rayN 数据目录，
/// 仅在目录实际变化时唤醒（带 350ms 防抖）；空闲时每 2.5 秒只醒来检查退出/根目录切换。
#[cfg(target_os = "windows")]
fn spawn_config_watcher(app: tauri::AppHandle) {
    std::thread::spawn(move || {
        let mut last_root = current_watch_root();
        let mut last_sig = last_root.as_deref().map(config_signature);
        let mut watch = last_root.as_deref().and_then(ConfigDirWatch::new);
        if let Some(root) = last_root.as_deref() {
            update_tray_status(&app, Some(root));
        }
        loop {
            if EXITING.load(Ordering::SeqCst) {
                break;
            }
            let root = current_watch_root();
            if root != last_root {
                last_root = root.clone();
                last_sig = last_root.as_deref().map(config_signature);
                watch = last_root.as_deref().and_then(ConfigDirWatch::new);
                if let Some(root_ref) = last_root.as_deref() {
                    update_tray_status(&app, Some(root_ref));
                }
                continue;
            }
            let Some(root_ref) = root.as_deref() else {
                std::thread::sleep(Duration::from_millis(500));
                continue;
            };
            if watch.is_none() {
                watch = ConfigDirWatch::new(root_ref);
            }
            let signaled = match watch.as_ref() {
                Some(active) => active.wait(2500),
                None => {
                    std::thread::sleep(Duration::from_millis(1000));
                    false
                }
            };
            if !signaled {
                continue;
            }
            let rearmed = match watch.as_ref() {
                Some(active) => active.rearm(),
                None => false,
            };
            if !rearmed {
                watch = None;
                continue;
            }
            let mut deadline = Instant::now() + Duration::from_millis(350);
            loop {
                let now = Instant::now();
                if now >= deadline {
                    break;
                }
                let remaining = (deadline - now).as_millis().clamp(1, 500) as u32;
                let more = match watch.as_ref() {
                    Some(active) => active.wait(remaining),
                    None => false,
                };
                if !more {
                    break;
                }
                let ok = match watch.as_ref() {
                    Some(active) => active.rearm(),
                    None => false,
                };
                if !ok {
                    watch = None;
                    break;
                }
                deadline = Instant::now() + Duration::from_millis(350);
            }
            let sig = config_signature(root_ref);
            if Some(sig) != last_sig {
                last_sig = Some(sig);
                let _ = app.emit("config-changed", ());
                update_tray_status(&app, Some(root_ref));
            }
        }
    });
}

#[cfg(not(target_os = "windows"))]
fn spawn_config_watcher(app: tauri::AppHandle) {
    std::thread::spawn(move || {
        let mut last_root = current_watch_root();
        let mut last_sig = last_root.as_deref().map(config_signature);
        let mut pending_sig: Option<[(u64, u64); 3]> = None;
        let mut pending_since: Option<Instant> = None;
        if let Some(root) = last_root.as_deref() {
            update_tray_status(&app, Some(root));
        }
        loop {
            std::thread::sleep(Duration::from_millis(1200));
            if EXITING.load(Ordering::SeqCst) {
                break;
            }
            let root = current_watch_root();
            if root != last_root {
                last_root = root.clone();
                last_sig = last_root.as_deref().map(config_signature);
                pending_sig = None;
                pending_since = None;
                if let Some(root_ref) = last_root.as_deref() {
                    update_tray_status(&app, Some(root_ref));
                }
                continue;
            }
            let Some(root_ref) = root.as_deref() else {
                continue;
            };
            let sig = config_signature(root_ref);
            if Some(sig) != last_sig {
                if pending_sig != Some(sig) {
                    pending_sig = Some(sig);
                    pending_since = Some(Instant::now());
                } else if pending_since
                    .map(|since| since.elapsed() >= Duration::from_millis(350))
                    .unwrap_or(false)
                {
                    last_sig = Some(sig);
                    pending_sig = None;
                    pending_since = None;
                    let _ = app.emit("config-changed", ());
                    update_tray_status(&app, Some(root_ref));
                }
            } else {
                pending_sig = None;
                pending_since = None;
            }
        }
    });
}

fn spawn_health_monitor(app: tauri::AppHandle) {
    std::thread::spawn(move || {
        std::thread::sleep(Duration::from_secs(22));
        let mut last_alert_key: Option<String> = None;
        let mut was_alerting = false;
        loop {
            if EXITING.load(Ordering::SeqCst) {
                break;
            }
            if let Some(root) = current_watch_root() {
                let mut snap = collect_runtime_snapshot(Some(&root));
                apply_tray_status(&app, &snap);
                let mut issues = snap.health_issues();
                if !issues.is_empty() {
                    std::thread::sleep(Duration::from_secs(4));
                    if EXITING.load(Ordering::SeqCst) {
                        break;
                    }
                    snap = collect_runtime_snapshot(Some(&root));
                    apply_tray_status(&app, &snap);
                    issues = snap.health_issues();
                }
                if !issues.is_empty() {
                    let key = issues.join("；");
                    if last_alert_key.as_deref() != Some(key.as_str()) {
                        let body = issues.join("\n");
                        let payload = json!({ "issues": issues });
                        let _ = app.emit("health-alert", payload);
                        send_tray_notification(&app, "GateDock 运行提醒", &body);
                        last_alert_key = Some(key);
                    }
                    was_alerting = true;
                } else if was_alerting {
                    let _ = app.emit("health-alert", json!({ "issues": [] }));
                    send_tray_notification(
                        &app,
                        "GateDock 已恢复",
                        "核心服务、代理端口与 TUN 状态恢复正常。",
                    );
                    was_alerting = false;
                    last_alert_key = None;
                }
            }
            std::thread::sleep(Duration::from_secs(45));
        }
    });
}

fn close_v2rayn_gracefully() -> Result<(), String> {
    if !is_process_running("v2rayN.exe") {
        return Ok(());
    }
    let script = "$p = Get-Process -Name v2rayN -ErrorAction SilentlyContinue | Select-Object -First 1; if ($null -eq $p) { 'NOTRUNNING' } elseif (-not $p.CloseMainWindow()) { 'NOWINDOW' } elseif ($p.WaitForExit(9000)) { 'CLOSED' } else { 'TIMEOUT' }";
    let mut cmd = Command::new("powershell.exe");
    hide_window(&mut cmd);
    cmd.args(["-NoProfile", "-NonInteractive", "-Command", script]);
    let out = cmd
        .output()
        .map_err(|e| format!("请求关闭 v2rayN 失败：{e}"))?;
    let text = String::from_utf8_lossy(&out.stdout).trim().to_string();
    match text.as_str() {
        "CLOSED" | "NOTRUNNING" => Ok(()),
        "NOWINDOW" => Err(
            "v2rayN 没有可关闭的主窗口，请先从系统托盘退出 v2rayN 后再试".to_string(),
        ),
        "TIMEOUT" => Err(
            "v2rayN 未在 9 秒内退出，已取消操作（未强制结束进程）".to_string(),
        ),
        _ => Err(format!(
            "关闭 v2rayN 返回异常：{}",
            if text.is_empty() { "无输出" } else { &text }
        )),
    }
}

fn spawn_v2rayn(root: &Path) -> Result<(), String> {
    let exe = root.join("v2rayN.exe");
    if !exe.is_file() {
        return Err(format!("未找到 v2rayN.exe：{}", exe.display()));
    }
    Command::new(&exe)
        .current_dir(root)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map(|_| ())
        .map_err(|e| format!("启动 v2rayN 失败：{e}"))
}

#[tauri::command]
async fn restart_v2rayn(config_path: String) -> Result<String, String> {
    tauri::async_runtime::spawn_blocking(move || restart_v2rayn_blocking(config_path))
        .await
        .map_err(|e| format!("重启 v2rayN 失败：{e}"))?
}

fn restart_v2rayn_blocking(config_path: String) -> Result<String, String> {
    let root = normalize_v2rayn_dir(&config_path);
    let exe = root.join("v2rayN.exe");
    if !exe.is_file() {
        return Err(format!("未找到 v2rayN.exe：{}", exe.display()));
    }
    close_v2rayn_gracefully()?;
    std::thread::sleep(Duration::from_millis(450));
    spawn_v2rayn(&root)?;
    Ok("已请求重启 v2rayN，服务将在几秒内恢复".to_string())
}

#[tauri::command]
async fn switch_active_node(config_path: String, node_id: String) -> Result<String, String> {
    tauri::async_runtime::spawn_blocking(move || {
        switch_active_node_blocking(config_path, node_id)
    })
    .await
    .map_err(|e| format!("切换节点任务失败：{e}"))?
}

fn switch_active_node_blocking(config_path: String, node_id: String) -> Result<String, String> {
    let _switch_guard = SWITCH_NODE_LOCK
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    let root = normalize_v2rayn_dir(&config_path);
    if !root.join("v2rayN.exe").is_file() {
        return Err(format!(
            "未找到 v2rayN.exe：{}",
            root.join("v2rayN.exe").display()
        ));
    }
    let snapshot = read_db_snapshot(&root)?;
    let node = snapshot
        .rows
        .iter()
        .find(|r| r.id == node_id)
        .cloned()
        .ok_or_else(|| "未找到该节点".to_string())?;
    let gui_file = root.join("guiConfigs").join("guiNConfig.json");
    let initial_text = fs::read_to_string(&gui_file)
        .map_err(|e| format!("读取 guiNConfig.json 失败：{e}"))?;
    let initial: Value = serde_json::from_str(initial_text.trim_start_matches('\u{feff}'))
        .map_err(|e| format!("解析 guiNConfig.json 失败：{e}"))?;
    let current_id = value_string(initial.get("IndexId"));
    if current_id == node_id {
        return Ok(format!("「{}」已经是当前活动节点。", node.remarks));
    }

    let was_running = is_process_running("v2rayN.exe");
    if was_running {
        close_v2rayn_gracefully()?;
        std::thread::sleep(Duration::from_millis(450));
    }

    let original_bytes = fs::read(&gui_file).map_err(|e| format!("读取配置文件失败：{e}"))?;
    let mut gui: Value =
        serde_json::from_str(String::from_utf8_lossy(&original_bytes).trim_start_matches('\u{feff}'))
            .map_err(|e| format!("解析配置文件失败：{e}"))?;
    let old_id = value_string(gui.get("IndexId"));
    {
        let obj = gui
            .as_object_mut()
            .ok_or_else(|| "guiNConfig.json 不是 JSON 对象".to_string())?;
        obj.insert("IndexId".to_string(), Value::String(node_id.clone()));
        if obj.contains_key("PreIndexId") {
            obj.insert("PreIndexId".to_string(), Value::String(old_id));
        }
    }
    let serialized = serde_json::to_string_pretty(&gui)
        .map_err(|e| format!("序列化配置失败：{e}"))?;
    let _backup = backup_file(&gui_file)?;
    if let Err(err) = fs::write(&gui_file, serialized) {
        let _ = fs::write(&gui_file, &original_bytes);
        if was_running {
            let _ = spawn_v2rayn(&root);
        }
        return Err(format!("写入配置文件失败：{err}；已恢复原配置"));
    }
    match spawn_v2rayn(&root) {
        Ok(()) => Ok(format!(
            "已切换活动节点为「{}」并启动 v2rayN。",
            node.remarks
        )),
        Err(err) => {
            let _ = fs::write(&gui_file, &original_bytes);
            let _ = spawn_v2rayn(&root);
            Err(format!("{err}；已恢复原活动节点"))
        }
    }
}

fn show_main_window(app: &tauri::AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.show();
        let _ = window.unminimize();
        let _ = window.set_focus();
    }
}

#[tauri::command]
fn show_initial_window(app: tauri::AppHandle) {
    let start_minimized = std::env::args().any(|arg| arg == "--minimized");
    if !start_minimized || !TRAY_READY.load(Ordering::SeqCst) {
        show_main_window(&app);
    }
}

fn toggle_main_window(app: &tauri::AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        let visible = window.is_visible().unwrap_or(false);
        let minimized = window.is_minimized().unwrap_or(false);
        if visible && !minimized {
            let _ = window.hide();
        } else {
            show_main_window(app);
        }
    }
}

fn build_tray(app: &tauri::AppHandle) -> tauri::Result<()> {
    let status_item = MenuItem::with_id(app, "status", "当前节点：读取中…", false, None::<&str>)?;
    let show_item = MenuItem::with_id(app, "show", "显示主窗口", true, None::<&str>)?;
    let refresh_item = MenuItem::with_id(app, "refresh", "立即刷新", true, None::<&str>)?;
    let diagnostics_item =
        MenuItem::with_id(app, "diagnostics", "打开体检面板", true, None::<&str>)?;
    let restart_item =
        MenuItem::with_id(app, "restart-v2rayn", "重启 v2rayN 服务", true, None::<&str>)?;
    let autostart_item = CheckMenuItem::with_id(
        app,
        "autostart",
        "开机自启并最小化到托盘",
        true,
        autostart_enabled(),
        None::<&str>,
    )?;
    let quit_item = MenuItem::with_id(app, "quit", "退出 GateDock", true, None::<&str>)?;
    let menu = Menu::with_items(
        app,
        &[
            &status_item,
            &show_item,
            &refresh_item,
            &diagnostics_item,
            &restart_item,
            &autostart_item,
            &quit_item,
        ],
    )?;
    let _ = TRAY_STATUS_ITEM.set(status_item);
    let _ = TRAY_AUTOSTART_ITEM.set(autostart_item);

    let builder = if let Some(icon) = app.default_window_icon().cloned() {
        TrayIconBuilder::with_id("main-tray").icon(icon)
    } else {
        TrayIconBuilder::with_id("main-tray")
    };

    builder
        .menu(&menu)
        .show_menu_on_left_click(false)
        .tooltip("GateDock")
        .on_menu_event(|app, event| match event.id.as_ref() {
            "show" => show_main_window(app),
            "refresh" => {
                show_main_window(app);
                let _ = app.emit("refresh-dashboard", ());
            }
            "diagnostics" => {
                show_main_window(app);
                let _ = app.emit("open-panel", "diagnostics");
            }
            "restart-v2rayn" => {
                show_main_window(app);
                let _ = app.emit("tray-restart-v2rayn", ());
            }
            "autostart" => {
                let next = !autostart_enabled();
                match apply_autostart(next) {
                    Ok(value) => {
                        let _ = app.emit("autostart-changed", value);
                    }
                    Err(err) => {
                        let _ = app.emit("autostart-error", err);
                    }
                }
            }
            "quit" => {
                EXITING.store(true, Ordering::SeqCst);
                save_window_state(app);
                app.exit(0);
            }
            _ => {}
        })
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                show_main_window(tray.app_handle());
            }
        })
        .build(app)?;
    TRAY_READY.store(true, Ordering::SeqCst);
    Ok(())
}

#[cfg(target_os = "windows")]
mod win_single {
    use std::ffi::c_void;
    use std::os::windows::ffi::OsStrExt;

    #[link(name = "kernel32")]
    extern "system" {
        fn CreateMutexW(attrs: *mut c_void, owner: i32, name: *const u16) -> *mut c_void;
        fn GetLastError() -> u32;
    }

    #[link(name = "user32")]
    extern "system" {
        fn FindWindowW(class: *const u16, title: *const u16) -> *mut c_void;
        fn ShowWindow(hwnd: *mut c_void, cmd: i32) -> i32;
        fn SetForegroundWindow(hwnd: *mut c_void) -> i32;
    }

    pub fn acquire() -> bool {
        let name: Vec<u16> = std::ffi::OsStr::new("Local\\GateDock-SingleInstance-v1")
            .encode_wide()
            .chain(Some(0))
            .collect();
        unsafe {
            let handle = CreateMutexW(std::ptr::null_mut(), 1, name.as_ptr());
            if handle.is_null() {
                return true;
            }
            GetLastError() != 183
        }
    }

    pub fn focus_existing() {
        let title: Vec<u16> = std::ffi::OsStr::new("GateDock")
            .encode_wide()
            .chain(Some(0))
            .collect();
        unsafe {
            let hwnd = FindWindowW(std::ptr::null(), title.as_ptr());
            if !hwnd.is_null() {
                ShowWindow(hwnd, 9);
                SetForegroundWindow(hwnd);
            }
        }
    }
}

fn main() {
    let cli_args: Vec<String> = std::env::args().collect();
    if let Some(cmd) = cli_args.get(1) {
        if cmd == "--self-test" {
            let work = cli_args.get(2).map(String::as_str).unwrap_or(".");
            let code = standalone::run_self_test(work);
            std::process::exit(code);
        }
    }
    #[cfg(target_os = "windows")]
    {
        if !win_single::acquire() {
            win_single::focus_existing();
            return;
        }
    }

    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_notification::init())
        .plugin(
            tauri_plugin_global_shortcut::Builder::new()
                .with_handler(|app, _shortcut, event| {
                    if event.state() == ShortcutState::Pressed {
                        toggle_main_window(app);
                    }
                })
                .build(),
        )
        .setup(|app| {
            migrate_legacy_app_data(app.handle());
            apply_window_state(app.handle());
            if let Some(saved) = read_saved_path(app.handle()) {
                set_watch_root(PathBuf::from(saved));
            }
            if let Err(err) = build_tray(app.handle()) {
                eprintln!("failed to initialize tray icon: {err}");
            }
            if let Err(err) = app.global_shortcut().register("Ctrl+Alt+KeyV") {
                eprintln!("failed to register global shortcut Ctrl+Alt+V: {err}");
            }
            spawn_config_watcher(app.handle().clone());
            spawn_health_monitor(app.handle().clone());
            history::spawn_history_recorder(app.handle().clone());
            guard::spawn_guard_monitor(app.handle().clone());
            standalone::spawn_update_scheduler(app.handle().clone());
            Ok(())
        })
        .on_window_event(|window, event| {
            if let WindowEvent::CloseRequested { api, .. } = event {
                if !EXITING.load(Ordering::SeqCst) && TRAY_READY.load(Ordering::SeqCst) {
                    api.prevent_close();
                    save_window_state(window.app_handle());
                    let _ = window.emit("tray-hidden", ());
                    let _ = window.hide();
                }
            }
        })
        .invoke_handler(tauri::generate_handler![
            show_initial_window,
            get_v2rayn_path,
            set_v2rayn_path,
            get_dashboard,
            probe::test_node_delay,
            probe::test_node_url,
            open_config_dir,
            launch_v2rayn,
            run_diagnostics,
            routing::get_routing_rules,
            routing::add_direct_rule,
            routing::delete_webui_rule,
            routing::move_routing_rule,
            routing::set_routing_rule_enabled,
            routing::update_routing_rule,
            routing_diag::diagnose_routing,
            backups::get_backup_center,
            backups::preview_backup_diff,
            backups::restore_backup_entry,
            history::get_history_settings,
            history::update_history_settings,
            history::clear_history,
            history::get_history_stats,
            guard::get_guard_view,
            guard::update_guard_settings,
            guard::guard_run_check_now,
            guard::guard_clear_events,
            guard::guard_set_maintenance,
            guard::guard_rollback_last_switch,
            open_logs_dir,
            export_report_file,
            export_history_file,
            export_url_batch_file,
            get_autostart,
            set_autostart,
            get_traffic_snapshot,
            close_connection,
            get_recent_logs,
            restart_v2rayn,
            switch_active_node,
            standalone::standalone_get_view,
            standalone::standalone_import_v2rayn,
            standalone::standalone_sync_assets,
            standalone::standalone_check_config,
            standalone::standalone_start_core,
            standalone::standalone_stop_core,
            standalone::standalone_restart_core,
            standalone::standalone_update_settings,
            standalone::standalone_save_node,
            standalone::standalone_delete_node,
            standalone::standalone_set_active_node,
            standalone::standalone_test_node_delay,
            standalone::standalone_save_subscription,
            standalone::standalone_delete_subscription,
            standalone::standalone_update_subscription,
            standalone::standalone_update_all_subscriptions,
            standalone::standalone_auto_update_subscriptions,
            standalone::standalone_save_rule,
            standalone::standalone_delete_rule,
            standalone::standalone_move_rule,
            standalone::standalone_exit_ip,
            standalone::standalone_test_connectivity,
            standalone::standalone_diagnose_route,
            standalone::standalone_takeover_start,
            standalone::standalone_takeover_rollback,
            standalone::standalone_open_data_dir,
            standalone::standalone_save_proxy_group,
            standalone::standalone_delete_proxy_group,
            standalone::standalone_save_rule_provider,
            standalone::standalone_delete_rule_provider,
            standalone::standalone_update_rule_provider,
            standalone::standalone_update_all_rule_providers,
            standalone::standalone_import_clash_profile,
            standalone::standalone_export_clash_profile,
            standalone::standalone_clash_status,
            standalone::standalone_clash_select,
            standalone::standalone_clash_delay,
            standalone::standalone_clash_set_mode,
            standalone::standalone_runtime_snapshot,
            standalone::standalone_close_connection,
            standalone::standalone_list_backups,
            standalone::standalone_restore_backup,
            standalone::standalone_restart_elevated,
            standalone::standalone_runtime_sources,
            standalone::standalone_install_runtime_source,
            standalone::standalone_rollback_runtime_source
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}

