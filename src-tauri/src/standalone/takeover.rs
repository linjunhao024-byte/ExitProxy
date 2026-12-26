use super::*;

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub(super) struct ProxyBackup {
    proxy_enable: Option<String>,
    proxy_server: Option<String>,
    proxy_override: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub(super) struct TakeoverBackup {
    store: StandaloneStore,
    proxy: ProxyBackup,
    v2rayn_was_running: bool,
    created_at: u64,
}

pub(super) fn reg_query(name: &str) -> Option<String> {
    if !cfg!(target_os = "windows") {
        let _ = name;
        return None;
    }
    let mut cmd = Command::new("reg.exe");
    hide_window(&mut cmd);
    let out = cmd.args(["query", r"HKCU\Internet Settings", "/v", name]).stdin(Stdio::null()).output().ok()?;
    if !out.status.success() { return None; }
    let text = String::from_utf8_lossy(&out.stdout);
    for line in text.lines() {
        let trimmed = line.trim();
        if trimmed.starts_with(name) {
            let parts: Vec<&str> = trimmed.split_whitespace().collect();
            if parts.len() >= 3 {
                return Some(parts[2..].join(" "));
            }
        }
    }
    None
}

pub(super) fn reg_set(name: &str, value: &str, dword: bool) -> Result<(), String> {
    if !cfg!(target_os = "windows") {
        let _ = (name, value, dword);
        return Err("系统代理自动设置目前仅支持 Windows；macOS 将在后续版本接入 networksetup".to_string());
    }
    let mut cmd = Command::new("reg.exe");
    hide_window(&mut cmd);
    let out = cmd
        .args(["add", r"HKCU\Internet Settings", "/v", name, "/t", if dword { "REG_DWORD" } else { "REG_SZ" }, "/d", value, "/f"])
        .stdin(Stdio::null())
        .output()
        .map_err(|e| format!("写注册表失败：{e}"))?;
    if out.status.success() { Ok(()) } else { Err(format!("写注册表 {name} 失败：{}", String::from_utf8_lossy(&out.stderr).trim())) }
}

pub(super) fn reg_delete(name: &str) {
    if !cfg!(target_os = "windows") {
        let _ = name;
        return;
    }
    let mut cmd = Command::new("reg.exe");
    hide_window(&mut cmd);
    let _ = cmd.args(["delete", r"HKCU\Internet Settings", "/v", name, "/f"]).stdin(Stdio::null()).output();
}

#[cfg(target_os = "windows")]
pub(super) fn notify_proxy_changed() {
    #[link(name = "wininet")]
    extern "system" {
        fn InternetSetOptionW(hinternet: *mut c_void, dwoption: u32, lpbuffer: *mut c_void, dwbufferlength: u32) -> i32;
    }
    unsafe {
        InternetSetOptionW(std::ptr::null_mut(), 39, std::ptr::null_mut(), 0);
        InternetSetOptionW(std::ptr::null_mut(), 37, std::ptr::null_mut(), 0);
    }
}

#[cfg(not(target_os = "windows"))]
pub(super) fn notify_proxy_changed() {}

pub(super) fn backup_system_proxy() -> ProxyBackup {
    ProxyBackup {
        proxy_enable: reg_query("ProxyEnable"),
        proxy_server: reg_query("ProxyServer"),
        proxy_override: reg_query("ProxyOverride"),
    }
}

pub(super) fn apply_system_proxy(port: u16) -> Result<(), String> {
    let existing = reg_query("ProxyOverride").unwrap_or_default();
    let override_val = if existing.trim().is_empty() { DEFAULT_PROXY_OVERRIDE.to_string() } else { existing };
    reg_set("ProxyEnable", "1", true)?;
    reg_set("ProxyServer", &format!("127.0.0.1:{port}"), false)?;
    reg_set("ProxyOverride", &override_val, false)?;
    notify_proxy_changed();
    Ok(())
}

pub(super) fn restore_system_proxy(backup: &ProxyBackup) -> Result<(), String> {
    if !cfg!(target_os = "windows") {
        let _ = backup;
        return Ok(());
    }
    for (name, value) in [("ProxyEnable", &backup.proxy_enable), ("ProxyServer", &backup.proxy_server), ("ProxyOverride", &backup.proxy_override)] {
        match value {
            Some(v) if !v.trim().is_empty() => {
                let dword = name == "ProxyEnable" || v.trim().starts_with("0x") || v.trim().chars().all(|c| c.is_ascii_digit());
                let normalized = if dword && v.trim().starts_with("0x") {
                    u32::from_str_radix(v.trim().trim_start_matches("0x"), 16).unwrap_or(0).to_string()
                } else { v.trim().to_string() };
                reg_set(name, &normalized, dword)?;
            }
            _ => reg_delete(name),
        }
    }
    notify_proxy_changed();
    Ok(())
}

pub(super) fn wait_ports_free(ports: &[u16], timeout: Duration) -> bool {
    let deadline = Instant::now() + timeout;
    loop {
        if ports.iter().all(|p| *p == 0 || !is_port_listening(*p)) { return true; }
        if Instant::now() >= deadline { return false; }
        std::thread::sleep(Duration::from_millis(150));
    }
}

pub(super) fn wait_v2rayn_closed(timeout: Duration) -> bool {
    let deadline = Instant::now() + timeout;
    loop {
        if !is_process_running("v2rayN.exe") { return true; }
        if Instant::now() >= deadline { return false; }
        std::thread::sleep(Duration::from_millis(200));
    }
}

pub(super) fn takeover_start_internal(app: &tauri::AppHandle, root: &Path) -> Result<(), String> {
    if !cfg!(target_os = "windows") {
        return Err("正式接管当前仅支持 Windows；macOS 请先使用隔离模式与本地端口".to_string());
    }
    let store = load_store_strict(root)?;
    if store.profile == "takeover" {
        return Err("当前已处于正式接管模式，如需重新接管请先回滚".to_string());
    }
    if store.config_source == "native" {
        return Err("原生配置模式不支持正式接管；请使用本地代理端口或切换回托管配置".to_string());
    }
    if !matches!(store.core.as_str(), "sing-box" | "mihomo") {
        return Err("正式接管仅支持 sing-box / Mihomo 内核（Xray 适配不支持接管）".to_string());
    }
    if cfg!(target_os = "windows") && !is_user_admin() {
        return Err("正式接管需要启用 TUN，请先以管理员身份重启后再接管".to_string());
    }
    if !store.nodes.iter().any(|n| n.id == store.active_node_id) {
        return Err("请先选择可用节点".to_string());
    }
    let mut next = store.clone();
    next.profile = "takeover".to_string();
    next.core = store.core.clone();
    next.tun.enabled = true;
    next.inbound.proxy_port = TAKEOVER_PROXY_PORT;
    next.inbound.clash_port = TAKEOVER_CLASH_PORT;
    next.system_proxy = true;
    // 先在隔离端口上准备新配置并完整校验，校验不通过绝不关闭 v2rayN。
    let (core, text, _warnings) = generate_config(&next, root)?;
    fs::create_dir_all(runtime_dir(root)).map_err(|e| format!("创建运行时目录失败：{e}"))?;
    let cfg_file = config_path(root, &core);
    fs::write(&cfg_file, &text).map_err(|e| format!("写入接管配置失败：{e}"))?;
    let check = run_config_check(root, &core);
    cache_check(&core, &check);
    check?;
    let bak_file = takeover_backup_path(root);
    let mut backup_created = false;
    let backup = if bak_file.is_file() {
        serde_json::from_str::<TakeoverBackup>(&fs::read_to_string(&bak_file).map_err(|e| e.to_string())?).map_err(|e| format!("接管备份文件损坏：{e}"))?
    } else {
        let v2_was = is_process_running("v2rayN.exe");
        let bak = TakeoverBackup { store: store.clone(), proxy: backup_system_proxy(), v2rayn_was_running: v2_was, created_at: now_unix() };
        fs::write(&bak_file, serde_json::to_string_pretty(&bak).map_err(|e| e.to_string())?).map_err(|e| format!("写接管备份失败：{e}"))?;
        backup_created = true;
        bak
    };
    let v2_was_running = is_process_running("v2rayN.exe");
    let mut stopped_v2 = false;
    if v2_was_running {
        if let Err(e) = close_v2rayn_gracefully() {
            if backup_created { let _ = fs::remove_file(&bak_file); }
            return Err(e);
        }
        if !wait_v2rayn_closed(Duration::from_secs(6)) {
            if backup_created { let _ = fs::remove_file(&bak_file); }
            let _ = spawn_v2rayn_if_possible(app);
            return Err("v2rayN 未能在不强杀的情况下退出，已取消接管".to_string());
        }
        stopped_v2 = true;
    }
    let rollback_after_fail = |err: String| -> String {
        let _ = save_store_to(root, &store);
        let _ = restore_system_proxy(&backup.proxy);
        if stopped_v2 || backup.v2rayn_was_running {
            let _ = spawn_v2rayn_if_possible(app);
        }
        if backup_created { let _ = fs::remove_file(&bak_file); }
        format!("接管启动失败，已恢复原状：{err}")
    };
    if !wait_ports_free(&[TAKEOVER_PROXY_PORT, TAKEOVER_CLASH_PORT], Duration::from_secs(4)) {
        return Err(rollback_after_fail("端口 10808/10814 仍被占用".to_string()));
    }
    if let Err(e) = save_store_to(root, &next) {
        return Err(rollback_after_fail(e));
    }
    if let Err(e) = start_core_internal(root, &next) {
        let _ = stop_core_internal();
        return Err(rollback_after_fail(e));
    }
    if let Err(e) = apply_system_proxy(TAKEOVER_PROXY_PORT) {
        let _ = stop_core_internal();
        let _ = save_store_to(root, &store);
        let _ = restore_system_proxy(&backup.proxy);
        if stopped_v2 || backup.v2rayn_was_running { let _ = spawn_v2rayn_if_possible(app); }
        if backup_created { let _ = fs::remove_file(&bak_file); }
        return Err(format!("设置系统代理失败，已停止独立内核：{e}"));
    }
    set_last_note(format!("已正式接管：{} · TUN · 系统代理 127.0.0.1:10808", next.core));
    Ok(())
}

pub(super) fn spawn_v2rayn_if_possible(app: &tauri::AppHandle) -> Result<(), String> {
    let root = crate::resolve_v2rayn_path(app)?;
    spawn_v2rayn(&root)
}

pub(super) fn takeover_rollback_internal(app: &tauri::AppHandle, root: &Path) -> Result<String, String> {
    let bak_file = takeover_backup_path(root);
    if !bak_file.is_file() {
        return Err("没有可用的接管备份（尚未接管或已回滚）".to_string());
    }
    let backup: TakeoverBackup = serde_json::from_str(&fs::read_to_string(&bak_file).map_err(|e| e.to_string())?).map_err(|e| format!("读取接管备份失败：{e}"))?;
    let _ = stop_core_internal();
    let _ = wait_ports_free(&[TAKEOVER_PROXY_PORT, TAKEOVER_CLASH_PORT], Duration::from_secs(3));
    save_store_to(root, &backup.store)?;
    restore_system_proxy(&backup.proxy)?;
    let mut notes = vec!["已恢复接管前独立配置与系统代理".to_string()];
    if backup.v2rayn_was_running && !is_process_running("v2rayN.exe") {
        match spawn_v2rayn_if_possible(app) {
            Ok(_) => notes.push("已重新启动 v2rayN".to_string()),
            Err(e) => notes.push(format!("v2rayN 未能自动启动：{e}")),
        }
    }
    fs::remove_file(&bak_file).ok();
    set_last_note(format!("已回滚：{}", notes.join("，")));
    Ok(notes.join("；"))
}
