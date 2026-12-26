use super::*;

pub(super) struct ManagedRuntime {
    child: Child,
    pid: u32,
    core: String,
    profile: String,
    started_at: u64,
    proxy_port: u16,
    clash_port: u16,
    config_path: PathBuf,
    applied_updated_at: u64,
}

pub(super) fn runtime_slot() -> &'static Mutex<Option<ManagedRuntime>> {
    static SLOT: OnceLock<Mutex<Option<ManagedRuntime>>> = OnceLock::new();
    SLOT.get_or_init(|| Mutex::new(None))
}

pub(super) fn last_note_slot() -> &'static Mutex<String> {
    static SLOT: OnceLock<Mutex<String>> = OnceLock::new();
    SLOT.get_or_init(|| Mutex::new(String::new()))
}

pub(super) fn set_last_note(s: impl Into<String>) {
    if let Ok(mut guard) = last_note_slot().lock() { *guard = s.into(); }
}

pub(super) fn get_last_note() -> String {
    last_note_slot().lock().map(|g| g.clone()).unwrap_or_default()
}

pub(super) fn op_lock() -> &'static Mutex<()> {
    static LOCK: OnceLock<Mutex<()>> = OnceLock::new();
    LOCK.get_or_init(|| Mutex::new(()))
}

pub(super) fn stop_core_internal() -> Result<bool, String> {
    let taken = runtime_slot().lock().map_err(|_| "内核状态锁异常".to_string())?.take();
    if let Some(mut rt) = taken {
        let pid = rt.pid;
        let _ = rt.child.kill();
        let _ = rt.child.wait();
        set_last_note(format!("已停止独立内核（PID {pid}）"));
        Ok(true)
    } else {
        set_last_note("独立内核未运行".to_string());
        Ok(false)
    }
}

pub(super) fn read_log_tail(path: &Path, max_chars: usize) -> String {
    let text = fs::read_to_string(path).unwrap_or_default();
    let trimmed = text.trim();
    if trimmed.is_empty() {
        return String::new();
    }
    let total = trimmed.chars().count();
    if total <= max_chars { trimmed.to_string() } else { trimmed.chars().skip(total - max_chars).collect::<String>() }
}

pub(super) fn tail_log_tail(path: &Path, bytes: usize) -> String {
    let Ok(mut f) = fs::File::open(path) else { return String::new(); };
    let len = f.metadata().map(|m| m.len()).unwrap_or(0);
    use std::io::Seek;
    if len > bytes as u64 { let _ = f.seek(std::io::SeekFrom::End(-(bytes as i64))); }
    let mut buf = Vec::new();
    let _ = f.read_to_end(&mut buf);
    truncate_text(&String::from_utf8_lossy(&buf), 1600)
}

pub(super) fn is_user_admin() -> bool {
    static CACHE: OnceLock<bool> = OnceLock::new();
    *CACHE.get_or_init(|| {
        if !cfg!(target_os = "windows") {
            return false;
        }
        let mut cmd = Command::new("whoami.exe");
        hide_window(&mut cmd);
        match cmd.args(["/groups"]).stdin(Stdio::null()).output() {
            Ok(out) => {
                let text = String::from_utf8_lossy(&out.stdout);
                text.contains("S-1-16-12288") || text.contains("S-1-16-16384")
            }
            Err(_) => false,
        }
    })
}

pub(super) fn start_core_internal(root: &Path, store: &StandaloneStore) -> Result<(), String> {
    start_core_internal_with_admin(root, store, None)
}

pub(super) fn start_core_internal_with_admin(root: &Path, store: &StandaloneStore, admin_override: Option<bool>) -> Result<(), String> {
    let effective = super::native::native_runtime_store(root, store);
    let store = &effective;
    let core = normalize_core(&store.core);
    if core == "xray" && store.tun.enabled {
        return Err("Xray 适配不支持 TUN；请切换到 sing-box / Mihomo 内核或关闭 TUN".to_string());
    }
    let is_admin = admin_override.unwrap_or_else(is_user_admin);
    if store.tun.enabled && cfg!(target_os = "windows") && !is_admin {
        return Err("TUN 模式需要管理员权限：请先点击“以管理员身份重启”，授权后再启动内核".to_string());
    }
    let _ = stop_core_internal();
    let exe = core_exe(root, core);
    if !exe.is_file() {
        return Err(format!("未找到 {core} 内核，请先在“内核与组件”中启用内置内核或安装下载内核"));
    }
    let (_c, cfg_file, warnings, _msg) = check_config_for_store(root, store)?;
    let proxy_port = store.inbound.proxy_port.max(1);
    let clash_port = store.inbound.clash_port;
    if is_port_listening(proxy_port) {
        return Err(format!("本地代理端口 {proxy_port} 已被占用，请关闭占用进程（接管模式会自动关闭 v2rayN）或更换端口"));
    }
    if clash_port > 0 && is_port_listening(clash_port) {
        return Err(format!("Clash API 端口 {clash_port} 已被占用，请更换端口"));
    }
    let log_file = log_path(root);
    let out = OpenOptions::new().create(true).write(true).truncate(true).open(&log_file).map_err(|e| format!("打开内核日志失败：{e}"))?;
    let err = out.try_clone().map_err(|e| format!("复制日志句柄失败：{e}"))?;
    let mut cmd = Command::new(&exe);
    hide_window(&mut cmd);
    if core == "mihomo" {
        cmd.arg("-d").arg(core_home_dir(root, core)).arg("-f").arg(&cfg_file);
    } else {
        cmd.args(["run", "-c"]).arg(&cfg_file);
    }
    cmd.current_dir(exe.parent().unwrap_or(root)).stdin(Stdio::null()).stdout(Stdio::from(out)).stderr(Stdio::from(err));
    let mut child = cmd.spawn().map_err(|e| format!("启动 {core} 失败：{e}"))?;
    let pid = child.id();
    let deadline = Instant::now() + Duration::from_secs(8);
    let mut listening = false;
    while Instant::now() < deadline {
        if let Ok(Some(status)) = child.try_wait() {
            let tail = tail_log_tail(&log_file, 1800);
            return Err(format!("{core} 启动后立即退出（{status}）\n{tail}"));
        }
        if is_port_listening(proxy_port) { listening = true; break; }
        std::thread::sleep(Duration::from_millis(120));
    }
    if !listening {
        let _ = child.kill();
        let _ = child.wait();
        let tail = tail_log_tail(&log_file, 1800);
        return Err(format!("等待本地代理端口 {proxy_port} 监听超时\n{tail}"));
    }
    std::thread::sleep(Duration::from_millis(250));
    let cfg_path = config_path(root, core);
    let rt = ManagedRuntime { child, pid, core: core.to_string(), profile: store.profile.clone(), started_at: now_unix(), proxy_port, clash_port, config_path: cfg_path, applied_updated_at: store.updated_at };
    if let Ok(mut guard) = runtime_slot().lock() { *guard = Some(rt); }
    let note = if warnings.is_empty() { format!("已启动 {core}（PID {pid}）") } else { format!("已启动 {core}（PID {pid}），注意：{}", warnings.join("；")) };
    set_last_note(note);
    Ok(())
}

#[derive(Debug, Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct StandaloneRuntimeView {
    pub running: bool,
    pub pid: Option<u32>,
    pub core: String,
    pub profile: String,
    pub started_at: u64,
    pub proxy_port: u16,
    pub proxy_listening: bool,
    pub clash_listening: bool,
    pub tun_active: bool,
    pub config_dirty: bool,
    pub config_path: String,
    pub log_path: String,
    pub message: String,
}

#[derive(Debug, Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct CoreCapabilities {
    pub groups: bool,
    pub group_kinds: Vec<String>,
    pub rule_providers: bool,
    pub tun: bool,
    pub takeover: bool,
    pub mode_switch: bool,
    pub protocols: Vec<String>,
}

pub(super) fn core_capabilities(core: &str) -> CoreCapabilities {
    match normalize_core(core) {
        "mihomo" => CoreCapabilities {
            groups: true,
            group_kinds: vec!["select".into(), "url-test".into(), "fallback".into(), "load-balance".into()],
            rule_providers: true,
            tun: true,
            takeover: true,
            mode_switch: true,
            protocols: vec!["vless".into(), "vmess".into(), "trojan".into(), "shadowsocks".into(), "hysteria2".into(), "tuic".into(), "anytls".into()],
        },
        "xray" => CoreCapabilities {
            groups: false,
            group_kinds: Vec::new(),
            rule_providers: false,
            tun: false,
            takeover: false,
            mode_switch: false,
            protocols: vec!["vless".into(), "vmess".into(), "trojan".into(), "shadowsocks".into()],
        },
        _ => CoreCapabilities {
            groups: true,
            group_kinds: vec!["select".into(), "url-test".into()],
            rule_providers: false,
            tun: true,
            takeover: true,
            mode_switch: false,
            protocols: vec!["vless".into(), "vmess".into(), "trojan".into(), "shadowsocks".into(), "hysteria2".into(), "tuic".into(), "anytls".into()],
        },
    }
}

#[derive(Debug, Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct StandaloneAssets {
    pub sing_box: bool,
    pub xray: bool,
    pub mihomo: bool,
    pub wintun: bool,
    pub geo_data: bool,
    pub clash_mmdb: bool,
    pub rulesets: usize,
}

#[derive(Debug, Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct StandaloneView {
    pub initialized: bool,
    pub store_path: String,
    pub data_dir: String,
    pub imported_from: String,
    pub imported_at: u64,
    pub updated_at: u64,
    pub core: String,
    pub mode: String,
    pub is_admin: bool,
    pub capabilities: CoreCapabilities,
    pub profile: String,
    pub core_installed: bool,
    pub core_path: String,
    pub core_version: String,
    pub active_node_id: String,
    pub active_node_name: String,
    pub active_node_endpoint: String,
    pub nodes: Vec<StandaloneNode>,
    pub subscriptions: Vec<StandaloneSubscription>,
    pub rules: Vec<StandaloneRule>,
    pub routing_rule_count: usize,
    pub final_outbound: String,
    pub domain_strategy: String,
    pub dns: DnsSettings,
    pub tun: TunSettings,
    pub inbound: InboundSettings,
    pub proxy_groups: Vec<StandaloneProxyGroup>,
    pub rule_providers: Vec<StandaloneRuleProvider>,
    pub native_profiles: Vec<NativeProfile>,
    pub config_source: String,
    pub active_native_profile_id: String,
    pub system_proxy: bool,
    pub proxy_port: u16,
    pub clash_port: u16,
    pub runtime: StandaloneRuntimeView,
    pub config_ok: Option<bool>,
    pub config_message: String,
    pub assets: StandaloneAssets,
    pub runtime_sources: Vec<RuntimeSourceView>,
    pub warnings: Vec<String>,
}

#[derive(Debug, Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct StandaloneCheckResult {
    pub ok: bool,
    pub core: String,
    pub message: String,
    pub config_path: String,
    pub warnings: Vec<String>,
}

#[derive(Debug, Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct StandaloneDelayResult {
    pub node_id: String,
    pub delay: i32,
    pub ok: bool,
    pub error: Option<String>,
    pub tested_at: u64,
}

#[derive(Debug, Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct RouteDiagnosis {
    pub target: String,
    pub kind: String,
    pub outbound: String,
    pub matched_rule_id: String,
    pub matched_remarks: String,
    pub matched_reason: String,
    pub summary: String,
    pub evaluated_rules: usize,
    pub skipped_rules: usize,
}

#[derive(Debug, Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct ExitIpResult {
    pub ok: bool,
    pub ip: String,
    pub latency_ms: u64,
    pub proxy_port: u16,
    pub error: Option<String>,
    pub checked_at: u64,
}

#[derive(Debug, Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct ConnectivityResult {
    pub ok: bool,
    pub status: u16,
    pub latency_ms: u64,
    pub detail: String,
    pub proxy_port: u16,
}

fn core_version_cache() -> &'static Mutex<HashMap<PathBuf, ((u64, u64), String)>> {
    static CACHE: OnceLock<Mutex<HashMap<PathBuf, ((u64, u64), String)>>> = OnceLock::new();
    CACHE.get_or_init(|| Mutex::new(HashMap::new()))
}

pub(super) fn clear_core_version_cache() {
    if let Ok(mut guard) = core_version_cache().lock() {
        guard.clear();
    }
}

pub(super) fn core_version(exe: &Path) -> String {
    let Ok(meta) = fs::metadata(exe) else { return String::new(); };
    if !meta.is_file() { return String::new(); }
    let key_path = fs::canonicalize(exe).unwrap_or_else(|_| exe.to_path_buf());
    let mtime_nanos = meta.modified().ok()
        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .map(|d| d.as_nanos() as u64)
        .unwrap_or(0);
    let stamp = (mtime_nanos, meta.len());
    if let Ok(guard) = core_version_cache().lock() {
        if let Some((cached_stamp, version)) = guard.get(&key_path) {
            if *cached_stamp == stamp {
                return version.clone();
            }
        }
    }
    let mut cmd = Command::new(exe);
    hide_window(&mut cmd);
    if exe.file_name().map(|n| n.to_string_lossy().eq_ignore_ascii_case("mihomo.exe")).unwrap_or(false) {
        cmd.arg("-v");
    } else {
        cmd.arg("version");
    }
    cmd.stdin(Stdio::null());
    let version = match cmd.output() {
        Ok(out) => String::from_utf8_lossy(&out.stdout)
            .lines()
            .next()
            .unwrap_or("")
            .trim()
            .to_string(),
        Err(_) => String::new(),
    };
    if let Ok(mut guard) = core_version_cache().lock() {
        guard.insert(key_path, (stamp, version.clone()));
    }
    version
}

pub(super) fn build_view(app: &tauri::AppHandle, root: &Path, config_path_hint: Option<String>) -> Result<StandaloneView, String> {
    let store_opt = read_store_from(root);
    let initialized = store_opt.is_some();
    let raw_store = store_opt.unwrap_or_default();
    let store = super::native::native_runtime_store(root, &raw_store);
    let core = normalize_core(&store.core);
    let exe = core_exe(root, core);
    let core_installed = exe.is_file();
    let proxy_port = if store.inbound.proxy_port == 0 { SAFE_PROXY_PORT } else { store.inbound.proxy_port };
    let clash_port = store.inbound.clash_port;
    let mut running = false;
    let mut pid = None;
    let mut started_at = 0u64;
    let mut rt_core = core.to_string();
    let mut rt_profile = store.profile.clone();
    let mut rt_proxy = proxy_port;
    let mut rt_clash = clash_port;
    let mut ended_note: Option<String> = None;
    let mut clear = false;
    let mut applied_updated_at = 0u64;
    let mut snapshot: Option<(u32, String, String, u64, u16, u16)> = None;
    if let Ok(mut guard) = runtime_slot().lock() {
        if let Some(rt) = guard.as_mut() {
            match rt.child.try_wait() {
                Ok(Some(status)) => { ended_note = Some(format!("{} 已退出：{}", rt.core, status)); clear = true; }
                Ok(None) => {
                    running = true;
                    pid = Some(rt.pid);
                    started_at = rt.started_at;
                    rt_core = rt.core.clone();
                    rt_profile = rt.profile.clone();
                    rt_proxy = rt.proxy_port;
                    rt_clash = rt.clash_port;
                    applied_updated_at = rt.applied_updated_at;
                    snapshot = Some((rt.pid, rt.core.clone(), rt.profile.clone(), rt.started_at, rt.proxy_port, rt.clash_port));
                }
                Err(e) => { ended_note = Some(format!("读取内核状态失败：{e}")); }
            }
        }
        if clear {
            *guard = None;
        }
    }
    let _ = snapshot;
    let config_dirty = running && applied_updated_at != 0 && applied_updated_at != store.updated_at;
    if let Some(note) = ended_note { set_last_note(note); }
    let note = get_last_note();
    let tun_name = if store.tun.interface_name.trim().is_empty() { DEFAULT_TUN_NAME } else { store.tun.interface_name.trim() };
    let _ = tun_name;
    let tun_active = running && store.tun.enabled && crate::is_tun_adapter_present();
    let runtime = StandaloneRuntimeView {
        running,
        pid,
        core: rt_core,
        profile: rt_profile,
        started_at,
        proxy_port: rt_proxy,
        proxy_listening: is_port_listening(rt_proxy),
        clash_listening: rt_clash > 0 && is_port_listening(rt_clash),
        tun_active,
        config_dirty,
        config_path: config_path(root, core).to_string_lossy().to_string(),
        log_path: log_path(root).to_string_lossy().to_string(),
        message: if note.is_empty() {
            if running { "独立内核正在运行".to_string() }
            else if initialized { "尚未启动独立内核".to_string() }
            else { "尚未导入配置".to_string() }
        } else { note },
    };
    let active_node = store.nodes.iter().find(|n| n.id == store.active_node_id).or_else(|| store.nodes.first());
    let rulesets_count = fs::read_dir(rulesets_dir(root)).map(|it| it.flatten().filter(|e| e.path().extension().map(|x| x.eq_ignore_ascii_case("srs")).unwrap_or(false)).count()).unwrap_or(0);
    let assets = StandaloneAssets {
        sing_box: core_exe(root, "sing-box").is_file(),
        xray: core_exe(root, "xray").is_file(),
        mihomo: core_exe(root, "mihomo").is_file(),
        wintun: [
            root.join("wintun.dll"),
            root.join("cores").join("sing-box").join("wintun.dll"),
            root.join("cores").join("xray").join("wintun.dll"),
            root.join("cores").join("mihomo").join("wintun.dll"),
        ]
        .iter()
        .any(|path| path.is_file()),
        geo_data: root.join("cores").join("xray").join("geosite.dat").is_file() && root.join("cores").join("xray").join("geoip.dat").is_file(),
        clash_mmdb: root.join("cores").join("mihomo").join("Country.mmdb").is_file() || root.join("cores").join("mihomo").join("geoip.metadb").is_file(),
        rulesets: rulesets_count,
    };
    let (config_ok, config_message) = match last_check_slot().lock().ok().and_then(|g| g.clone()) {
        Some(c) if c.core == core => (Some(c.ok), c.message),
        _ => (None, "尚未校验配置".to_string()),
    };
    let mut warnings = Vec::new();
    if initialized {
        let mut temp = Vec::new();
        if let Ok((_c, _t, mut w)) = generate_config(&store, root) {
            temp.append(&mut w);
            for w in temp {
                warnings_push_once(&mut warnings, w);
            }
        }
        if store.subscriptions.iter().any(|s| !s.last_error.is_empty()) {
            warnings.push("有订阅更新失败，请查看“节点与订阅”".to_string());
        }
        if !core_installed {
            warnings.push(format!("{core} 内核文件不存在，请在“内核与组件”中启用或安装内核"));
        }
    } else if config_path_hint.as_deref().map(|p| !p.trim().is_empty()).unwrap_or(false) && !root.exists() {
        warnings.push("独立数据目录尚未创建，首次导入会自动复制核心与规则集".to_string());
    }
    let native_active = store.config_source == "native" && store.native_profiles.iter().any(|p| p.id == store.active_native_profile_id);
    let mut capabilities = core_capabilities(core);
    if native_active {
        capabilities.takeover = false;
    }
    Ok(StandaloneView {
        initialized,
        store_path: store_path(root).to_string_lossy().to_string(),
        data_dir: root.to_string_lossy().to_string(),
        imported_from: store.imported_from.clone(),
        imported_at: store.imported_at,
        updated_at: store.updated_at,
        core: core.to_string(),
        mode: if matches!(store.mode.as_str(), "rule" | "global" | "direct") { store.mode.clone() } else { "rule".to_string() },
        is_admin: is_user_admin(),
        capabilities,
        profile: store.profile.clone(),
        core_installed,
        core_path: exe.to_string_lossy().to_string(),
        core_version: core_version(&exe),
        active_node_id: active_node.map(|n| n.id.clone()).unwrap_or_default(),
        active_node_name: active_node.map(|n| n.remarks.clone()).unwrap_or_default(),
        active_node_endpoint: active_node.map(|n| format!("{}:{}", n.address, n.port)).unwrap_or_default(),
        nodes: store.nodes.clone(),
        subscriptions: store.subscriptions.clone(),
        rules: store.rules.clone(),
        routing_rule_count: store.rules.len(),
        final_outbound: store.final_outbound.clone(),
        domain_strategy: store.domain_strategy.clone(),
        dns: store.dns.clone(),
        tun: store.tun.clone(),
        inbound: store.inbound.clone(),
        proxy_groups: effective_proxy_groups(&store),
        rule_providers: store.rule_providers.clone(),
        native_profiles: store.native_profiles.clone(),
        config_source: store.config_source.clone(),
        active_native_profile_id: store.active_native_profile_id.clone(),
        system_proxy: store.system_proxy,
        proxy_port,
        clash_port,
        runtime,
        config_ok,
        config_message,
        assets,
        runtime_sources: runtime_sources::build_runtime_sources_view(root),
        warnings,
    })
}

pub(super) fn url_encode_component(s: &str) -> String {
    let mut out = String::new();
    for b in s.as_bytes() {
        if b.is_ascii_alphanumeric() || matches!(*b, b'-' | b'_' | b'.' | b'~') {
            out.push(*b as char);
        } else {
            out.push_str(&format!("%{:02X}", b));
        }
    }
    out
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ClashGroupMember {
    pub name: String,
    pub kind: String,
    pub delay: i32,
    pub selected: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ClashGroupView {
    pub name: String,
    pub kind: String,
    pub now: String,
    pub members: Vec<ClashGroupMember>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ClashStatus {
    pub available: bool,
    pub api_port: u16,
    pub mode: String,
    pub groups: Vec<ClashGroupView>,
    pub message: String,
}

pub(super) fn clash_group_kind_label(raw: &str) -> String {
    match raw.trim().to_ascii_lowercase().as_str() {
        "selector" | "select" => "select".to_string(),
        "urltest" | "url-test" => "url-test".to_string(),
        "fallback" => "fallback".to_string(),
        "loadbalance" | "load-balance" => "load-balance".to_string(),
        other => other.to_string(),
    }
}

pub(super) fn clash_status_internal(store: &StandaloneStore) -> ClashStatus {
    let port = store.inbound.clash_port;
    let mut status = ClashStatus {
        available: false,
        api_port: port,
        mode: "rule".to_string(),
        groups: Vec::new(),
        message: "Clash API 未启用".to_string(),
    };
    if port == 0 {
        status.message = "未配置 Clash API 端口".to_string();
        return status;
    }
    if !is_port_listening(port) {
        status.message = "Clash API 未监听（请先启动内核）".to_string();
        return status;
    }
    let base = format!("http://127.0.0.1:{port}");
    let text = match run_curl_text(&["--silent".into(), "--show-error".into(), "--max-time".into(), "3".into(), format!("{base}/proxies")]) {
        Ok(t) => t,
        Err(e) => {
            status.message = format!("读取 Clash API 失败：{e}");
            return status;
        }
    };
    let doc: Value = match serde_json::from_str(&text) {
        Ok(v) => v,
        Err(e) => {
            status.message = format!("解析 Clash API 响应失败：{e}");
            return status;
        }
    };
    if let Ok(cfg_text) = run_curl_text(&["--silent".into(), "--show-error".into(), "--max-time".into(), "3".into(), format!("{base}/configs")]) {
        if let Ok(cfg) = serde_json::from_str::<Value>(&cfg_text) {
            let mode = json_text_value(cfg.get("mode"));
            if !mode.is_empty() {
                status.mode = mode;
            }
        }
    }
    let Some(proxies) = doc.get("proxies").and_then(Value::as_object) else {
        status.message = "Clash API 响应缺少 proxies".to_string();
        return status;
    };
    let mut groups = Vec::new();
    for (name, info) in proxies {
        if name == "GLOBAL" {
            continue;
        }
        let Some(all) = info.get("all").and_then(Value::as_array) else {
            continue;
        };
        let now = json_text_value(info.get("now"));
        let kind = clash_group_kind_label(&json_text_value(info.get("type")));
        let mut members = Vec::new();
        for m in all {
            let member = json_text_value(Some(m));
            if member.is_empty() {
                continue;
            }
            let member_info = proxies.get(&member);
            let member_kind = member_info
                .map(|x| {
                    let t = json_text_value(x.get("type"));
                    if x.get("all").is_some() { "group".to_string() } else { clash_group_kind_label(&t) }
                })
                .unwrap_or_default();
            let delay = member_info
                .and_then(|x| x.get("history").and_then(Value::as_array))
                .and_then(|h| h.last())
                .map(|last| clash_u64(last.get("delay")).min(i32::MAX as u64) as i32)
                .unwrap_or(0);
            members.push(ClashGroupMember {
                name: member.clone(),
                kind: member_kind,
                delay,
                selected: member == now,
            });
        }
        groups.push(ClashGroupView {
            name: name.clone(),
            kind,
            now,
            members,
        });
    }
    groups.sort_by(|a, b| {
        let pa = if a.name == "PROXY" { 0 } else { 1 };
        let pb = if b.name == "PROXY" { 0 } else { 1 };
        pa.cmp(&pb).then_with(|| a.name.cmp(&b.name))
    });
    status.available = true;
    status.groups = groups;
    status.message = if status.groups.is_empty() {
        "Clash API 已连接，但当前内核没有返回策略组".to_string()
    } else {
        format!("Clash API 已连接：{} 个策略组", status.groups.len())
    };
    status
}

pub(super) fn clash_select_internal(store: &StandaloneStore, group: &str, member: &str) -> Result<ClashStatus, String> {
    let port = store.inbound.clash_port;
    if port == 0 || !is_port_listening(port) {
        return Err("Clash API 未监听，请先启动内核".to_string());
    }
    let base = format!("http://127.0.0.1:{port}");
    let text = run_curl_text(&["--silent".into(), "--show-error".into(), "--max-time".into(), "3".into(), format!("{base}/proxies")])?;
    let doc: Value = serde_json::from_str(&text).map_err(|e| format!("解析 Clash API 响应失败：{e}"))?;
    let proxies = doc.get("proxies").and_then(Value::as_object).ok_or_else(|| "Clash API 响应缺少 proxies".to_string())?;
    let group_info = proxies.get(group).ok_or_else(|| format!("未找到策略组 {group}"))?;
    let allowed = group_info
        .get("all")
        .and_then(Value::as_array)
        .map(|arr| arr.iter().any(|x| json_text_value(Some(x)) == member))
        .unwrap_or(false);
    if !allowed {
        return Err(format!("策略组 {group} 不包含成员 {member}"));
    }
    let body = json!({"name": member}).to_string();
    let url = format!("{base}/proxies/{}", url_encode_component(group));
    run_curl_text(&[
        "--silent".into(),
        "--show-error".into(),
        "--max-time".into(),
        "5".into(),
        "-X".into(),
        "PUT".into(),
        "-H".into(),
        "Content-Type: application/json".into(),
        "-d".into(),
        body,
        url,
    ])?;
    Ok(clash_status_internal(store))
}

pub(super) fn clash_delay_internal(store: &StandaloneStore, name: &str, url: Option<String>) -> Result<u32, String> {
    let port = store.inbound.clash_port;
    if port == 0 || !is_port_listening(port) {
        return Err("Clash API 未监听，请先启动内核".to_string());
    }
    let test_url = url.filter(|s| !s.trim().is_empty()).unwrap_or_else(|| "https://www.gstatic.com/generate_204".to_string());
    let req = format!(
        "http://127.0.0.1:{port}/proxies/{}/delay?timeout=5000&url={}",
        url_encode_component(name),
        url_encode_component(&test_url)
    );
    let text = run_curl_text(&["--silent".into(), "--show-error".into(), "--max-time".into(), "10".into(), req])?;
    let doc: Value = serde_json::from_str(&text).map_err(|e| format!("解析延迟结果失败：{e}"))?;
    if let Some(delay) = doc.get("delay").and_then(Value::as_u64) {
        return Ok(delay.min(u32::MAX as u64) as u32);
    }
    let msg = json_text_value(doc.get("message"));
    Err(if msg.is_empty() { format!("测速失败：{}", truncate_text(&text, 200)) } else { msg })
}

pub(super) fn normalize_clash_mode(mode: &str) -> Result<&'static str, String> {
    match mode.trim().to_ascii_lowercase().as_str() {
        "rule" => Ok("rule"),
        "global" => Ok("global"),
        "direct" => Ok("direct"),
        other => Err(format!("不支持的 Mihomo 模式：{other}（可用 rule / global / direct）")),
    }
}

pub(super) fn clash_set_mode_internal(store: &StandaloneStore, mode: &str) -> Result<(), String> {
    let mode = normalize_clash_mode(mode)?;
    let port = store.inbound.clash_port;
    if port == 0 || !is_port_listening(port) {
        return Err("Clash API 未监听，请先启动内核".to_string());
    }
    let body = format!("{{\"mode\":\"{}\"}}", mode);
    run_curl_text(&[
        "--silent".into(),
        "--show-error".into(),
        "--fail".into(),
        "--max-time".into(),
        "4".into(),
        "-X".into(),
        "PATCH".into(),
        "-H".into(),
        "Content-Type: application/json".into(),
        "-d".into(),
        body,
        format!("http://127.0.0.1:{port}/configs"),
    ])?;
    Ok(())
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RuntimeConnection {
    pub id: String,
    pub host: String,
    pub destination: String,
    pub network: String,
    pub rule: String,
    pub rule_payload: String,
    pub chains: Vec<String>,
    pub upload: i64,
    pub download: i64,
    pub start: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RuntimeSnapshot {
    pub available: bool,
    pub api_port: u16,
    pub mode: String,
    pub upload_total: i64,
    pub download_total: i64,
    pub connections: Vec<RuntimeConnection>,
    pub log_tail: String,
    pub message: String,
}

pub(super) fn runtime_snapshot_internal(root: &Path, store: &StandaloneStore) -> RuntimeSnapshot {
    let port = store.inbound.clash_port;
    let log_tail = read_log_tail(&log_path(root), 4000);
    let mut snap = RuntimeSnapshot {
        available: false,
        api_port: port,
        mode: store.mode.clone(),
        upload_total: 0,
        download_total: 0,
        connections: Vec::new(),
        log_tail,
        message: "Clash API 未监听（请先启动内核）".to_string(),
    };
    if port == 0 || !is_port_listening(port) {
        return snap;
    }
    let base = format!("http://127.0.0.1:{port}");
    let text = match run_curl_text(&["--silent".into(), "--show-error".into(), "--max-time".into(), "3".into(), format!("{base}/connections")]) {
        Ok(t) => t,
        Err(e) => {
            snap.message = format!("读取运行快照失败：{e}");
            return snap;
        }
    };
    let doc: Value = match serde_json::from_str(&text) {
        Ok(v) => v,
        Err(e) => {
            snap.message = format!("解析运行快照失败：{e}");
            return snap;
        }
    };
    snap.available = true;
    snap.message = "运行中".to_string();
    snap.upload_total = value_i64(doc.get("uploadTotal")).max(0);
    snap.download_total = value_i64(doc.get("downloadTotal")).max(0);
    if let Some(conns) = doc.get("connections").and_then(Value::as_array) {
        for c in conns {
            let meta = c.get("metadata").cloned().unwrap_or(Value::Null);
            let host = json_text_value(meta.get("host"));
            let dest_ip = json_text_value(meta.get("destinationIP"));
            let dest_port = json_text_value(meta.get("destinationPort"));
            let display_host = if host.is_empty() { dest_ip.clone() } else { host.clone() };
            let destination = if dest_port.is_empty() { display_host.clone() } else { format!("{display_host}:{dest_port}") };
            let chains = c.get("chains").and_then(Value::as_array).map(|arr| arr.iter().map(|v| json_text_value(Some(v))).filter(|s| !s.is_empty()).collect::<Vec<_>>()).unwrap_or_default();
            snap.connections.push(RuntimeConnection {
                id: json_text_value(c.get("id")),
                host: display_host,
                destination,
                network: {
                    let n = json_text_value(meta.get("network"));
                    if n.is_empty() { json_text_value(meta.get("type")) } else { n }
                },
                rule: json_text_value(c.get("rule")),
                rule_payload: json_text_value(c.get("rulePayload")),
                chains,
                upload: value_i64(c.get("upload")).max(0),
                download: value_i64(c.get("download")).max(0),
                start: json_text_value(c.get("start")),
            });
        }
    }
    snap
}

pub(super) fn close_connection_internal(store: &StandaloneStore, id: &str) -> Result<(), String> {
    let port = store.inbound.clash_port;
    if port == 0 || !is_port_listening(port) {
        return Err("Clash API 未监听".to_string());
    }
    let id = id.trim();
    if id.is_empty() {
        return Err("连接 ID 为空".to_string());
    }
    run_curl_text(&[
        "--silent".into(),
        "--show-error".into(),
        "--fail".into(),
        "--max-time".into(),
        "3".into(),
        "-X".into(),
        "DELETE".into(),
        format!("http://127.0.0.1:{port}/connections/{}", url_encode_component(id)),
    ])?;
    Ok(())
}

pub(super) fn backup_file_modified_secs(path: &Path) -> u64 {
    fs::metadata(path)
        .ok()
        .and_then(|m| m.modified().ok())
        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StoreBackupEntry {
    pub name: String,
    pub path: String,
    pub size: u64,
    pub modified_at: u64,
}

pub(super) fn list_store_backups_internal(root: &Path) -> Vec<StoreBackupEntry> {
    let mut out = Vec::new();
    if let Ok(rd) = fs::read_dir(root) {
        for entry in rd.flatten() {
            let path = entry.path();
            if !path.is_file() { continue; }
            let name = entry.file_name().to_string_lossy().to_string();
            if !name.starts_with("store.json.bak-webui-") { continue; }
            let meta = entry.metadata().ok();
            out.push(StoreBackupEntry {
                name: name.clone(),
                path: path.to_string_lossy().to_string(),
                size: meta.as_ref().map(|m| m.len()).unwrap_or(0),
                modified_at: backup_file_modified_secs(&path),
            });
        }
    }
    out.sort_by(|a, b| b.name.cmp(&a.name));
    out
}
