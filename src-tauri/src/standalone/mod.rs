use super::{
    backup_file, build_outbound, close_v2rayn_gracefully, has_v2rayn_data, hide_window,
    is_port_listening, is_process_running, json_text_field, normalize_v2rayn_dir, now_unix,
    protocol_name, read_db_snapshot, read_gui_config, spawn_v2rayn, value_bool, value_i64,
    value_string, value_string_list, ProfileRow,
};
use base64::Engine as _;
use regex::Regex;
use rusqlite::{Connection, OpenFlags};
use serde::{Deserialize, Serialize};
use serde_json::{json, Map, Value};
use std::collections::{HashMap, HashSet};
use std::ffi::c_void;
use std::fs::{self, OpenOptions};
use std::io::{Read, Write};
use std::net::{IpAddr, SocketAddr, TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use tauri::Manager;
use tauri::Emitter;

mod commands;
mod config;
mod native;
mod parser;
mod runtime;
mod runtime_sources;
mod selftest;
mod takeover;
#[cfg(test)]
mod tests;

pub use commands::*;
use config::*;
use native::*;
use parser::*;
pub use runtime::*;
pub use runtime_sources::*;
pub use selftest::run_self_test;
use takeover::*;

pub(crate) fn restore_store_backup_for_unified(root: &Path, file_name: &str) -> Result<(), String> {
    let _guard = runtime::op_lock().lock().map_err(|_| "操作锁异常".to_string())?;
    commands::restore_store_backup_internal(root, file_name)
}


const SAFE_PROXY_PORT: u16 = 20808;
const SAFE_CLASH_PORT: u16 = 20814;
const TAKEOVER_PROXY_PORT: u16 = 10808;
const TAKEOVER_CLASH_PORT: u16 = 10814;
const DEFAULT_TUN_NAME: &str = "v2ui_tun";
const DEFAULT_TUN_ADDR: &str = "172.19.0.1/30";
/// TUN 自动路由时始终绕开的网段：100.64.0.0/10 为 Tailscale/运营商级 NAT 地址，
/// 避免开启 TUN 后把 Tailscale 管理流量（SSH/桌面远控）劫持进代理导致断连。
const TUN_ROUTE_EXCLUDE: &[&str] = &["100.64.0.0/10"];
const DEFAULT_PROXY_OVERRIDE: &str = "localhost;127.*;10.*;172.16.*;172.17.*;172.18.*;172.19.*;172.20.*;172.21.*;172.22.*;172.23.*;172.24.*;172.25.*;172.26.*;172.27.*;172.28.*;172.29.*;172.30.*;172.31.*;192.168.*;100.*";
static ID_COUNTER: AtomicU64 = AtomicU64::new(1);

fn next_id(prefix: &str) -> String {
    let ms = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as u64;
    format!("{prefix}-{ms}-{}", ID_COUNTER.fetch_add(1, Ordering::Relaxed))
}

fn parse_bool_text(s: &str) -> bool {
    matches!(s.trim().to_lowercase().as_str(), "true" | "1" | "yes")
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct StandaloneNode {
    pub id: String,
    pub remarks: String,
    pub protocol: String,
    pub address: String,
    pub port: u16,
    pub secret: String,
    pub network: String,
    pub security: String,
    pub sni: String,
    pub flow: String,
    pub encryption: String,
    pub vmess_security: String,
    pub ss_method: String,
    pub alter_id: u32,
    pub fingerprint: String,
    pub public_key: String,
    pub short_id: String,
    pub spider_x: String,
    pub mldsa65_verify: String,
    pub transport_host: String,
    pub transport_path: String,
    pub allow_insecure: bool,
    pub alpn: String,
    pub ech_config_list: String,
    pub verify_peer_cert_by_name: String,
    pub header_type: String,
    pub obfs_type: String,
    pub obfs_password: String,
    pub tuic_password: String,
    pub sub_id: String,
    pub sort_order: i64,
}

impl Default for StandaloneNode {
    fn default() -> Self {
        Self {
            id: String::new(),
            remarks: String::new(),
            protocol: "vless".to_string(),
            address: String::new(),
            port: 443,
            secret: String::new(),
            network: "raw".to_string(),
            security: "reality".to_string(),
            sni: String::new(),
            flow: "xtls-rprx-vision".to_string(),
            encryption: "none".to_string(),
            vmess_security: "auto".to_string(),
            ss_method: "aes-128-gcm".to_string(),
            alter_id: 0,
            fingerprint: "chrome".to_string(),
            public_key: String::new(),
            short_id: String::new(),
            spider_x: "/".to_string(),
            mldsa65_verify: String::new(),
            transport_host: String::new(),
            transport_path: String::new(),
            allow_insecure: false,
            alpn: String::new(),
            ech_config_list: String::new(),
            verify_peer_cert_by_name: String::new(),
            header_type: "none".to_string(),
            obfs_type: String::new(),
            obfs_password: String::new(),
            tuic_password: String::new(),
            sub_id: String::new(),
            sort_order: 9999,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct StandaloneSubscription {
    pub id: String,
    pub remarks: String,
    pub url: String,
    pub enabled: bool,
    pub via_proxy: bool,
    pub auto_update_interval_hours: u32,
    pub update_mode: String,
    pub updated_at: u64,
    pub last_error: String,
    pub node_count: usize,
}

impl Default for StandaloneSubscription {
    fn default() -> Self {
        Self {
            id: String::new(),
            remarks: String::new(),
            url: String::new(),
            enabled: true,
            via_proxy: true,
            auto_update_interval_hours: 0,
            update_mode: "nodes".to_string(),
            updated_at: 0,
            last_error: String::new(),
            node_count: 0,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct StandaloneRule {
    pub id: String,
    pub remarks: String,
    pub outbound: String,
    pub group_id: String,
    pub enabled: bool,
    pub domains: Vec<String>,
    pub ips: Vec<String>,
    pub ports: String,
    pub networks: Vec<String>,
    pub processes: Vec<String>,
    pub source: String,
}

impl Default for StandaloneRule {
    fn default() -> Self {
        Self {
            id: String::new(),
            remarks: String::new(),
            outbound: "direct".to_string(),
            group_id: String::new(),
            enabled: true,
            domains: Vec::new(),
            ips: Vec::new(),
            ports: String::new(),
            networks: Vec::new(),
            processes: Vec::new(),
            source: String::new(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct StandaloneProxyGroup {
    pub id: String,
    pub name: String,
    pub kind: String,
    pub members: Vec<String>,
    pub url: String,
    pub interval: u32,
    pub tolerance: u32,
    pub strategy: String,
    pub lazy: bool,
    pub source: String,
}

impl Default for StandaloneProxyGroup {
    fn default() -> Self {
        Self {
            id: String::new(),
            name: String::new(),
            kind: "select".to_string(),
            members: Vec::new(),
            url: "https://www.gstatic.com/generate_204".to_string(),
            interval: 300,
            tolerance: 50,
            strategy: "consistent-hashing".to_string(),
            lazy: true,
            source: String::new(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct StandaloneRuleProvider {
    pub id: String,
    pub name: String,
    pub kind: String,
    pub behavior: String,
    pub format: String,
    pub url: String,
    pub path: String,
    pub interval: u32,
    pub proxy: String,
    pub enabled: bool,
    pub updated_at: u64,
    pub last_error: String,
    pub source: String,
}

impl Default for StandaloneRuleProvider {
    fn default() -> Self {
        Self {
            id: String::new(),
            name: String::new(),
            kind: "http".to_string(),
            behavior: "domain".to_string(),
            format: "yaml".to_string(),
            url: String::new(),
            path: String::new(),
            interval: 86400,
            proxy: "DIRECT".to_string(),
            enabled: true,
            updated_at: 0,
            last_error: String::new(),
            source: String::new(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct DnsSettings {
    pub direct_dns: String,
    pub remote_dns: String,
    pub bootstrap_dns: String,
    pub fake_ip: bool,
}

impl Default for DnsSettings {
    fn default() -> Self {
        Self {
            direct_dns: "local".to_string(),
            remote_dns: "https://cloudflare-dns.com/dns-query".to_string(),
            bootstrap_dns: "local".to_string(),
            fake_ip: false,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct TunSettings {
    pub enabled: bool,
    pub auto_route: bool,
    pub strict_route: bool,
    pub stack: String,
    pub mtu: u16,
    pub interface_name: String,
    pub address: String,
    pub ipv6: bool,
}

impl Default for TunSettings {
    fn default() -> Self {
        Self {
            enabled: false,
            auto_route: true,
            strict_route: true,
            stack: "gvisor".to_string(),
            mtu: 9000,
            interface_name: DEFAULT_TUN_NAME.to_string(),
            address: DEFAULT_TUN_ADDR.to_string(),
            ipv6: false,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct InboundSettings {
    pub proxy_port: u16,
    pub clash_port: u16,
    pub allow_lan: bool,
}

impl Default for InboundSettings {
    fn default() -> Self {
        Self {
            proxy_port: SAFE_PROXY_PORT,
            clash_port: SAFE_CLASH_PORT,
            allow_lan: false,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct NativeProfile {
    pub id: String,
    pub name: String,
    pub core: String,
    pub source_path: String,
    pub file_name: String,
    pub format: String,
    pub imported_at: u64,
    pub proxy_port: u16,
    pub clash_port: u16,
    pub tun: bool,
    pub size_bytes: u64,
    pub sha256: String,
}

impl Default for NativeProfile {
    fn default() -> Self {
        Self {
            id: String::new(),
            name: String::new(),
            core: "sing-box".to_string(),
            source_path: String::new(),
            file_name: String::new(),
            format: "json".to_string(),
            imported_at: 0,
            proxy_port: SAFE_PROXY_PORT,
            clash_port: SAFE_CLASH_PORT,
            tun: false,
            size_bytes: 0,
            sha256: String::new(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct StandaloneStore {
    pub schema_version: u32,
    pub config_source: String,
    pub active_native_profile_id: String,
    pub native_profiles: Vec<NativeProfile>,
    pub imported_from: String,
    pub imported_at: u64,
    pub updated_at: u64,
    pub core: String,
    pub mode: String,
    pub profile: String,
    pub active_node_id: String,
    pub nodes: Vec<StandaloneNode>,
    pub subscriptions: Vec<StandaloneSubscription>,
    pub rules: Vec<StandaloneRule>,
    pub final_outbound: String,
    pub domain_strategy: String,
    pub dns: DnsSettings,
    pub tun: TunSettings,
    pub inbound: InboundSettings,
    pub proxy_groups: Vec<StandaloneProxyGroup>,
    pub rule_providers: Vec<StandaloneRuleProvider>,
    pub system_proxy: bool,
}

impl Default for StandaloneStore {
    fn default() -> Self {
        Self {
            schema_version: 1,
            config_source: "managed".to_string(),
            active_native_profile_id: String::new(),
            native_profiles: Vec::new(),
            imported_from: String::new(),
            imported_at: 0,
            updated_at: 0,
            core: "sing-box".to_string(),
            mode: "rule".to_string(),
            profile: "isolated".to_string(),
            active_node_id: String::new(),
            nodes: Vec::new(),
            subscriptions: Vec::new(),
            rules: Vec::new(),
            final_outbound: "proxy".to_string(),
            domain_strategy: "AsIs".to_string(),
            dns: DnsSettings::default(),
            tun: TunSettings::default(),
            inbound: InboundSettings::default(),
            proxy_groups: Vec::new(),
            rule_providers: Vec::new(),
            system_proxy: false,
        }
    }
}

impl StandaloneStore {
    fn import_from_v2rayn(root: &Path) -> Result<Self, String> {
        let snapshot = read_db_snapshot(root)?;
        let gui = read_gui_config(root).unwrap_or(Value::Null);
        let mut store = Self::default();
        store.imported_from = root.to_string_lossy().to_string();
        store.imported_at = now_unix();
        store.updated_at = store.imported_at;
        for row in &snapshot.rows {
            store.nodes.push(node_from_profile(row));
        }
        store
            .nodes
            .sort_by(|a, b| a.sort_order.cmp(&b.sort_order).then_with(|| a.remarks.cmp(&b.remarks)));
        let gui_active = value_string(gui.get("IndexId"));
        store.active_node_id = if store.nodes.iter().any(|n| n.id == gui_active) {
            gui_active
        } else {
            store.nodes.first().map(|n| n.id.clone()).unwrap_or_default()
        };
        if let Some(dns) = gui.get("SimpleDNSItem") {
            let remote = value_string(dns.get("RemoteDNS"));
            if !remote.trim().is_empty() {
                store.dns.remote_dns = remote;
            }
            store.dns.fake_ip = value_bool(dns.get("FakeIP"));
        }
        if let Some(tun) = gui.get("TunModeItem") {
            store.tun.auto_route = tun.get("AutoRoute").map(|v| value_bool(Some(v))).unwrap_or(true);
            store.tun.strict_route = tun.get("StrictRoute").map(|v| value_bool(Some(v))).unwrap_or(true);
            let stack = value_string(tun.get("Stack"));
            if !stack.trim().is_empty() {
                store.tun.stack = stack;
            }
            let mtu = value_i64(tun.get("Mtu"));
            if (1280..=9000).contains(&mtu) {
                store.tun.mtu = mtu as u16;
            }
            // 安全默认：独立模式的 TUN 始终使用自己的网卡名与地址，避免与 v2rayN 冲突。
            store.tun.enabled = false;
            store.tun.interface_name = DEFAULT_TUN_NAME.to_string();
            store.tun.address = DEFAULT_TUN_ADDR.to_string();
        }
        if let Ok((_rid, _rname, rules)) = super::read_active_routing(root) {
            for (i, rule) in rules.iter().enumerate() {
                store.rules.push(rule_from_value(rule, i));
            }
        }
        // 只读导入已配置 URL 的订阅；空的本地分组不导入。
        let db = root.join("guiConfigs").join("guiNDB.db");
        if let Ok(conn) = Connection::open_with_flags(&db, OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX) {
            if let Ok(mut stmt) = conn.prepare("SELECT Id, Remarks, Url, Enabled, UpdateTime, AutoUpdateInterval FROM SubItem ORDER BY Sort") {
                if let Ok(rows) = stmt.query_map([], |row| {
                    let id: String = row.get::<_, Option<String>>(0).ok().flatten().unwrap_or_default();
                    let remarks: String = row.get::<_, Option<String>>(1).ok().flatten().unwrap_or_default();
                    let url: String = row.get::<_, Option<String>>(2).ok().flatten().unwrap_or_default();
                    let enabled: i64 = row.get::<_, Option<i64>>(3).ok().flatten().unwrap_or(1);
                    let updated: i64 = row.get::<_, Option<i64>>(4).ok().flatten().unwrap_or(0);
                    let interval: i64 = row.get::<_, Option<i64>>(5).ok().flatten().unwrap_or(0);
                    Ok((id, remarks, url, enabled, updated, interval))
                }) {
                    for item in rows.flatten() {
                        if item.2.trim().is_empty() {
                            continue;
                        }
                        let sub_id = if item.0.is_empty() { next_id("sub") } else { item.0.clone() };
                        let node_count = store.nodes.iter().filter(|n| n.sub_id == sub_id).count();
                        store.subscriptions.push(StandaloneSubscription {
                            id: sub_id,
                            remarks: item.1,
                            url: item.2,
                            enabled: item.3 != 0,
                            via_proxy: true,
                            auto_update_interval_hours: ((item.5.max(0) as u32) + 59) / 60,
                            update_mode: "nodes".to_string(),
                            updated_at: item.4.max(0) as u64,
                            last_error: String::new(),
                            node_count,
                        });
                    }
                }
            }
        }
        Ok(store)
    }
}

fn node_from_profile(row: &ProfileRow) -> StandaloneNode {
    let protocol = match row.config_type {
        5 => "vless".to_string(),
        1 => "vmess".to_string(),
        6 => "trojan".to_string(),
        3 => "shadowsocks".to_string(),
        _ => protocol_name(row.config_type).to_lowercase(),
    };
    let flow = {
        let v = json_text_field(&row.proto_extra, "Flow");
        if v.is_empty() { row.flow.clone() } else { v }
    };
    let transport_host = {
        let v = json_text_field(&row.transport_extra, "Host");
        if v.is_empty() { row.request_host.clone() } else { v }
    };
    let transport_path = {
        let v = json_text_field(&row.transport_extra, "Path");
        if v.is_empty() { row.path.clone() } else { v }
    };
    let vmess_security = {
        let v = json_text_field(&row.proto_extra, "VmessSecurity");
        if v.is_empty() { "auto".to_string() } else { v }
    };
    let ss_method = {
        let v = json_text_field(&row.proto_extra, "SsMethod");
        if v.is_empty() { "aes-128-gcm".to_string() } else { v }
    };
    let encryption = {
        let v = json_text_field(&row.proto_extra, "VlessEncryption");
        if v.is_empty() { "none".to_string() } else { v }
    };
    StandaloneNode {
        id: row.id.clone(),
        remarks: row.remarks.clone(),
        protocol,
        address: row.address.clone(),
        port: row.port,
        secret: row.password.clone(),
        network: if row.network.trim().is_empty() { "raw".to_string() } else { row.network.clone() },
        security: row.stream_security.clone(),
        sni: row.sni.clone(),
        flow,
        encryption,
        vmess_security,
        ss_method,
        alter_id: json_text_field(&row.proto_extra, "AlterId").parse::<u32>().unwrap_or(0),
        fingerprint: if row.fingerprint.trim().is_empty() { "chrome".to_string() } else { row.fingerprint.clone() },
        public_key: row.public_key.clone(),
        short_id: row.short_id.clone(),
        spider_x: if row.spider_x.trim().is_empty() { "/".to_string() } else { row.spider_x.clone() },
        mldsa65_verify: row.mldsa65_verify.clone(),
        transport_host,
        transport_path,
        allow_insecure: parse_bool_text(&row.allow_insecure),
        alpn: row.alpn.clone(),
        ech_config_list: row.ech_config_list.clone(),
        verify_peer_cert_by_name: row.verify_peer_cert_by_name.clone(),
        header_type: "none".to_string(),
        obfs_type: String::new(),
        obfs_password: String::new(),
        tuic_password: String::new(),
        sub_id: row.subid.clone(),
        sort_order: row.sort_order,
    }
}

fn rule_from_value(v: &Value, idx: usize) -> StandaloneRule {
    let outbound = match value_string(v.get("OutboundTag")).as_str() {
        "direct" => "direct",
        "block" => "block",
        _ => "proxy",
    }
    .to_string();
    let networks = value_string(v.get("Network"))
        .split(|c| c == ',' || c == ' ')
        .map(|s| s.trim().to_lowercase())
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>();
    StandaloneRule {
        id: {
            let id = value_string(v.get("Id"));
            if id.is_empty() { format!("rule-{}", idx) } else { id }
        },
        remarks: value_string(v.get("Remarks")),
        outbound,
        group_id: String::new(),
        enabled: v.get("Enabled").map(|x| value_bool(Some(x))).unwrap_or(true),
        domains: value_string_list(v.get("Domain")),
        ips: value_string_list(v.get("Ip")),
        ports: value_string(v.get("Port")),
        networks,
        processes: value_string_list(v.get("Process")),
        source: String::new(),
    }
}

fn standalone_root(app: &tauri::AppHandle) -> Result<PathBuf, String> {
    let base = crate::app_config_dir(app)
        .ok_or_else(|| "无法定位应用配置目录".to_string())?;
    let root = base.join("standalone");
    let _ = runtime_sources::ensure_bundled_cores(&root);
    Ok(root)
}

/// Applies bundled-core provisioning during application startup rather than waiting
/// for the first standalone view refresh or subscription scheduler tick.
pub(crate) fn prepare_runtime_root(app: &tauri::AppHandle) {
    if let Ok(root) = standalone_root(app) {
        let _ = fs::create_dir_all(&root);
    }
}

fn store_path(root: &Path) -> PathBuf {
    root.join("store.json")
}

fn runtime_dir(root: &Path) -> PathBuf {
    root.join("runtime")
}

fn rulesets_dir(root: &Path) -> PathBuf {
    root.join("rulesets")
}

fn normalize_core(core: &str) -> &'static str {
    match core.trim().to_ascii_lowercase().as_str() {
        "xray" => "xray",
        "mihomo" | "clash" => "mihomo",
        _ => "sing-box",
    }
}

fn core_exe(root: &Path, core: &str) -> PathBuf {
    match normalize_core(core) {
        "xray" => root.join("cores").join("xray").join("xray.exe"),
        "mihomo" => root.join("cores").join("mihomo").join("mihomo.exe"),
        _ => root.join("cores").join("sing-box").join("sing-box.exe"),
    }
}

fn config_path(root: &Path, core: &str) -> PathBuf {
    let core = normalize_core(core);
    let ext = if core == "mihomo" { "yaml" } else { "json" };
    runtime_dir(root).join(format!("config-{core}.{ext}"))
}

fn core_home_dir(root: &Path, core: &str) -> PathBuf {
    let core = normalize_core(core);
    if core == "mihomo" {
        // Mihomo 会校验 rule-providers / Geo 数据必须位于 home 目录内；
        // 以整个独立数据目录为 home，providers 与根目录下的 Geo 数据都可直接使用。
        root.to_path_buf()
    } else {
        root.join("cores").join(core)
    }
}

fn effective_proxy_groups(store: &StandaloneStore) -> Vec<StandaloneProxyGroup> {
    if !store.proxy_groups.is_empty() {
        return store.proxy_groups.clone();
    }
    let mut members: Vec<String> = Vec::new();
    if let Some(active) = store.nodes.iter().find(|n| n.id == store.active_node_id) {
        members.push(format!("node:{}", active.id));
    }
    for n in &store.nodes {
        let token = format!("node:{}", n.id);
        if !members.contains(&token) {
            members.push(token);
        }
    }
    if members.is_empty() {
        members.push("DIRECT".to_string());
    } else if !members.iter().any(|m| m == "DIRECT") {
        members.push("DIRECT".to_string());
    }
    vec![StandaloneProxyGroup {
        id: "group-default".to_string(),
        name: "PROXY".to_string(),
        kind: "select".to_string(),
        members,
        ..Default::default()
    }]
}

fn log_path(root: &Path) -> PathBuf {
    runtime_dir(root).join("core.log")
}

fn takeover_backup_path(root: &Path) -> PathBuf {
    root.join("takeover-backup.json")
}

fn read_store_from(root: &Path) -> Option<StandaloneStore> {
    let file = store_path(root);
    let text = fs::read_to_string(file).ok()?;
    serde_json::from_str(text.trim_start_matches('\u{feff}')).ok()
}

fn save_store_to(root: &Path, store: &StandaloneStore) -> Result<(), String> {
    fs::create_dir_all(root).map_err(|e| format!("创建独立数据目录失败：{e}"))?;
    let file = store_path(root);
    if file.is_file() {
        let bak = root.join(format!("store.json.bak-webui-{}", now_unix()));
        let _ = fs::copy(&file, bak);
    }
    let data = serde_json::to_string_pretty(store).map_err(|e| e.to_string())?;
    fs::write(&file, data).map_err(|e| format!("保存独立配置失败：{e}"))
}

fn load_store_strict(root: &Path) -> Result<StandaloneStore, String> {
    read_store_from(root).ok_or_else(|| "独立内核配置尚未初始化，请先只读导入 v2rayN 配置".to_string())
}

fn copy_if_needed(src: &Path, dst: &Path, force: bool) -> Result<bool, String> {
    if !src.is_file() {
        return Ok(false);
    }
    if !force && dst.is_file() {
        let sl = fs::metadata(src).ok();
        let dl = fs::metadata(dst).ok();
        if let (Some(s), Some(d)) = (sl, dl) {
            if s.len() == d.len() && d.modified().ok() >= s.modified().ok() {
                return Ok(false);
            }
        }
    }
    if let Some(parent) = dst.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("创建目录失败：{}：{e}", parent.display()))?;
    }
    fs::copy(src, dst).map_err(|e| format!("复制 {} 失败：{e}", src.display()))?;
    Ok(true)
}

fn sync_core_assets(root: &Path, data_root: &Path, force: bool) -> Result<Vec<String>, String> {
    let mut warnings = Vec::new();
    let pairs = [
        (root.join("bin").join("sing_box").join("sing-box.exe"), data_root.join("cores").join("sing-box").join("sing-box.exe")),
        (root.join("bin").join("sing_box").join("libcronet.dll"), data_root.join("cores").join("sing-box").join("libcronet.dll")),
        (root.join("bin").join("xray").join("xray.exe"), data_root.join("cores").join("xray").join("xray.exe")),
        (root.join("bin").join("xray").join("wintun.dll"), data_root.join("cores").join("xray").join("wintun.dll")),
        (root.join("bin").join("geoip.dat"), data_root.join("cores").join("xray").join("geoip.dat")),
        (root.join("bin").join("geosite.dat"), data_root.join("cores").join("xray").join("geosite.dat")),
        (root.join("bin").join("mihomo").join("mihomo.exe"), data_root.join("cores").join("mihomo").join("mihomo.exe")),
        (root.join("bin").join("Country.mmdb"), data_root.join("cores").join("mihomo").join("Country.mmdb")),
        (root.join("bin").join("geoip.metadb"), data_root.join("cores").join("mihomo").join("geoip.metadb")),
        (root.join("bin").join("geosite.dat"), data_root.join("cores").join("mihomo").join("geosite.dat")),
        // Mihomo home 为独立数据根目录：同步一份 Geo 数据到根目录供 Mihomo 直接加载。
        (root.join("bin").join("Country.mmdb"), data_root.join("Country.mmdb")),
        (root.join("bin").join("geoip.metadb"), data_root.join("geoip.metadb")),
        (root.join("bin").join("geosite.dat"), data_root.join("geosite.dat")),
    ];
    for (src, dst) in pairs {
        if !copy_if_needed(&src, &dst, force)? && !dst.is_file() {
            warnings.push(format!("源目录缺少 {}，对应能力不可用", src.file_name().unwrap_or_default().to_string_lossy()));
        }
    }
    let srs_src = root.join("bin").join("srss");
    let srs_dst = rulesets_dir(data_root);
    fs::create_dir_all(&srs_dst).map_err(|e| format!("创建规则集目录失败：{e}"))?;
    let mut copied_rulesets = 0usize;
    if let Ok(entries) = fs::read_dir(&srs_src) {
        for entry in entries.flatten() {
            let p = entry.path();
            if p.extension().map(|e| e.eq_ignore_ascii_case("srs")).unwrap_or(false) {
                let name = p.file_name().unwrap_or_default().to_os_string();
                copy_if_needed(&p, &srs_dst.join(name), force)?;
                copied_rulesets += 1;
            }
        }
    }
    if copied_rulesets == 0 {
        warnings.push("未找到 v2rayN 的 .srs 规则集，geosite/geoip 规则会被跳过".to_string());
    }
    if !core_exe(data_root, "sing-box").is_file() {
        warnings.push("未找到可用的 sing-box 内核".to_string());
    }
    if !core_exe(data_root, "xray").is_file() {
        warnings.push("未找到可用的 Xray 内核".to_string());
    }
    if !core_exe(data_root, "mihomo").is_file() {
        warnings.push("未找到可用的 Mihomo（Clash Meta）内核".to_string());
    }
    Ok(warnings)
}

fn available_rulesets(data_root: &Path) -> HashMap<String, PathBuf> {
    let mut map = HashMap::new();
    if let Ok(entries) = fs::read_dir(rulesets_dir(data_root)) {
        for entry in entries.flatten() {
            let path = entry.path();
            if path.extension().map(|e| e.eq_ignore_ascii_case("srs")).unwrap_or(false) {
                if let Some(stem) = path.file_stem().and_then(|s| s.to_str()) {
                    map.insert(stem.to_string(), path);
                }
            }
        }
    }
    map
}


fn free_local_port() -> u16 {
    TcpListener::bind(("127.0.0.1", 0)).ok().and_then(|l| l.local_addr().ok()).map(|a| a.port()).unwrap_or(20808)
}

fn tcp_proxy_probe(port: u16) -> Result<u32, String> {
    let addr: SocketAddr = format!("127.0.0.1:{port}").parse().map_err(|e| format!("地址无效：{e}"))?;
    let start = Instant::now();
    let mut stream = TcpStream::connect_timeout(&addr, Duration::from_secs(4)).map_err(|e| format!("连接本地代理失败：{e}"))?;
    let _ = stream.set_read_timeout(Some(Duration::from_secs(6)));
    let _ = stream.set_write_timeout(Some(Duration::from_secs(4)));
    stream.write_all(b"GET http://www.gstatic.com/generate_204 HTTP/1.1\r\nHost: www.gstatic.com\r\nConnection: close\r\n\r\n").map_err(|e| format!("写入探测请求失败：{e}"))?;
    let mut buf = [0u8; 1024];
    let n = stream.read(&mut buf).map_err(|e| format!("等待探测响应超时：{e}"))?;
    if n == 0 { return Err("代理未返回数据".to_string()); }
    let text = String::from_utf8_lossy(&buf[..n]);
    let first = text.lines().next().unwrap_or("");
    if first.contains(" 204") || first.contains(" 200") {
        Ok(start.elapsed().as_millis().max(1) as u32)
    } else {
        Err(format!("探测返回异常：{}", first.chars().take(120).collect::<String>()))
    }
}

fn run_curl_text(args: &[String]) -> Result<String, String> {
    let mut cmd = Command::new(crate::platform::curl_program());
    hide_window(&mut cmd);
    cmd.args(args).stdin(Stdio::null());
    let out = cmd.output().map_err(|e| format!("调用 curl.exe 失败：{e}"))?;
    let stdout = String::from_utf8_lossy(&out.stdout).trim().to_string();
    let stderr = String::from_utf8_lossy(&out.stderr).trim().to_string();
    if out.status.success() {
        Ok(stdout)
    } else if !stderr.is_empty() {
        Err(truncate_text(&stderr, 800))
    } else {
        Err(format!("curl 退出码 {}", out.status.code().unwrap_or(-1)))
    }
}
