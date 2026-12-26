use super::*;

pub fn spawn_update_scheduler(app: tauri::AppHandle) {
    std::thread::spawn(move || {
        let mut attempts: HashMap<String, u64> = HashMap::new();
        loop {
            std::thread::sleep(Duration::from_secs(45));
            let changed = (|| -> bool {
                let Ok(root) = standalone_root(&app) else { return false; };
                let Ok(_guard) = op_lock().lock() else { return false; };
                let Some(mut store) = read_store_from(&root) else { return false; };
                let now = now_unix();
                let mut changed = false;
                let subs = store.subscriptions.clone();
                for sub in subs {
                    if !sub.enabled || sub.auto_update_interval_hours == 0 || sub.url.trim().is_empty() { continue; }
                    let due = sub.updated_at == 0 || now.saturating_sub(sub.updated_at) >= sub.auto_update_interval_hours as u64 * 3600;
                    if !due { continue; }
                    let key = format!("sub:{}", sub.id);
                    if now.saturating_sub(attempts.get(&key).copied().unwrap_or(0)) < 300 { continue; }
                    attempts.insert(key, now);
                    let before_updated = sub.updated_at;
                    let before_err = sub.last_error.clone();
                    let _ = refresh_subscription(&root, &mut store, &sub.id);
                    if let Some(after) = store.subscriptions.iter().find(|s| s.id == sub.id) {
                        if after.updated_at != before_updated || after.last_error != before_err {
                            changed = true;
                        }
                    }
                }
                let providers = store.rule_providers.clone();
                for snap in providers {
                    if !snap.enabled || snap.kind != "http" || snap.url.trim().is_empty() { continue; }
                    let interval = snap.interval.max(60) as u64;
                    let due = snap.updated_at == 0 || now.saturating_sub(snap.updated_at) >= interval;
                    if !due { continue; }
                    let key = format!("prov:{}", snap.id);
                    if now.saturating_sub(attempts.get(&key).copied().unwrap_or(0)) < 60 { continue; }
                    attempts.insert(key, now);
                    if let Some(provider) = store.rule_providers.iter_mut().find(|p| p.id == snap.id) {
                        let result = download_rule_provider_internal(&root, provider);
                        let new_err = match result {
                            Ok(()) => { provider.updated_at = now_unix(); String::new() },
                            Err(e) => truncate_text(&e, 600),
                        };
                        if new_err != snap.last_error || provider.updated_at != snap.updated_at {
                            provider.last_error = new_err;
                            changed = true;
                        }
                    }
                }
                if changed {
                    store.updated_at = now_unix();
                    let _ = save_store_to(&root, &store);
                    let _ = check_config_for_store(&root, &store);
                }
                changed
            })();
            if changed {
                let _ = app.emit("standalone-updated", ());
            }
        }
    });
}

// ── Native config commands ──────────────────────────────────────────────────

fn ensure_stopped_and_managed(root: &Path, action: &str) -> Result<(), String> {
    if runtime_slot().lock().map(|g| g.is_some()).unwrap_or(false) {
        return Err(format!("独立内核正在运行，请先停止内核再{action}"));
    }
    let store = load_store_strict(root)?;
    if store.profile == "takeover" {
        return Err(format!("正式接管模式中请先回滚，再{action}"));
    }
    Ok(())
}

#[tauri::command]
pub async fn standalone_import_native_profile(app: tauri::AppHandle, path: String, core: Option<String>) -> Result<StandaloneView, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let _guard = op_lock().lock().map_err(|_| "操作锁异常".to_string())?;
        let root = standalone_root(&app)?;
        ensure_stopped_and_managed(&root, "导入原生配置")?;
        let source = PathBuf::from(path.trim());
        if !source.is_file() {
            return Err("配置文件不存在".to_string());
        }
        let meta = fs::metadata(&source).map_err(|e| format!("读取配置文件失败：{e}"))?;
        if meta.len() > MAX_NATIVE_CONFIG_BYTES {
            return Err("配置文件超过 2 MB 限制".to_string());
        }
        let raw = fs::read_to_string(&source).map_err(|e| format!("读取配置文件失败：{e}"))?;
        let requested = core.as_deref().map(str::trim).unwrap_or("");
        let detected = detect_core(Some(source.as_path()), &raw);
        let selected = if requested.is_empty() || requested == "auto" {
            detected?
        } else if matches!(requested, "sing-box" | "xray" | "mihomo") {
            if let Ok(hint) = &detected {
                if hint != requested {
                    return Err(format!("配置内容看起来是 {hint} 配置，与所选内核 {requested} 不一致"));
                }
            }
            requested.to_string()
        } else {
            return Err("内核只能是 sing-box、xray 或 mihomo".into());
        };
        let prepared = prepare_native_config(&selected, &raw, SAFE_PROXY_PORT, SAFE_CLASH_PORT)?;
        let mut store = load_store_strict(&root)?;
        let profile = describe_native_profile(&source, &raw, &prepared, &selected)?;
        let target = root.join(&profile.file_name);
        if let Some(parent) = target.parent() {
            fs::create_dir_all(parent).map_err(|e| format!("创建原生配置目录失败：{e}"))?;
        }
        fs::write(&target, raw.as_bytes()).map_err(|e| format!("保存原生配置失败：{e}"))?;
        store.native_profiles.retain(|p| p.id != profile.id);
        store.native_profiles.insert(0, profile.clone());
        store.config_source = "native".to_string();
        store.active_native_profile_id = profile.id.clone();
        store.updated_at = now_unix();
        if core_exe(&root, &selected).is_file() {
            if let Err(err) = check_config_for_store(&root, &store) {
                let _ = fs::remove_file(&target);
                return Err(format!("配置校验失败：{err}"));
            }
        }
        save_store_to(&root, &store)?;
        build_view(&app, &root, None)
    })
    .await
    .map_err(|e| format!("导入原生配置失败：{e}"))?
}

#[tauri::command]
pub async fn standalone_activate_native_profile(app: tauri::AppHandle, profile_id: String) -> Result<StandaloneView, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let _guard = op_lock().lock().map_err(|_| "操作锁异常".to_string())?;
        let root = standalone_root(&app)?;
        ensure_stopped_and_managed(&root, "切换原生配置")?;
        let mut store = load_store_strict(&root)?;
        let profile = store.native_profiles.iter().find(|p| p.id == profile_id).cloned()
            .ok_or_else(|| "原生配置不存在".to_string())?;
        store.config_source = "native".to_string();
        store.active_native_profile_id = profile.id.clone();
        store.updated_at = now_unix();
        if core_exe(&root, normalize_core(&profile.core)).is_file() {
            if let Err(err) = check_config_for_store(&root, &store) {
                return Err(format!("配置校验失败（{}）：{err}", profile.name));
            }
        }
        save_store_to(&root, &store)?;
        build_view(&app, &root, None)
    })
    .await
    .map_err(|e| format!("切换原生配置失败：{e}"))?
}

#[tauri::command]
pub async fn standalone_use_managed_config(app: tauri::AppHandle) -> Result<StandaloneView, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let _guard = op_lock().lock().map_err(|_| "操作锁异常".to_string())?;
        let root = standalone_root(&app)?;
        ensure_stopped_and_managed(&root, "切换到托管配置")?;
        let mut store = load_store_strict(&root)?;
        store.config_source = "managed".to_string();
        store.active_native_profile_id.clear();
        store.updated_at = now_unix();
        let _ = check_config_for_store(&root, &store);
        save_store_to(&root, &store)?;
        build_view(&app, &root, None)
    })
    .await
    .map_err(|e| format!("切换托管配置失败：{e}"))?
}

#[tauri::command]
pub async fn standalone_delete_native_profile(app: tauri::AppHandle, profile_id: String) -> Result<StandaloneView, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let _guard = op_lock().lock().map_err(|_| "操作锁异常".to_string())?;
        let root = standalone_root(&app)?;
        ensure_stopped_and_managed(&root, "删除原生配置")?;
        let mut store = load_store_strict(&root)?;
        let Some(pos) = store.native_profiles.iter().position(|p| p.id == profile_id) else {
            return Err("原生配置不存在".to_string());
        };
        let removed = store.native_profiles.remove(pos);
        if store.active_native_profile_id == removed.id {
            store.active_native_profile_id.clear();
            store.config_source = "managed".to_string();
        }
        store.updated_at = now_unix();
        save_store_to(&root, &store)?;
        let path = root.join(&removed.file_name);
        let _ = fs::remove_file(path);
        build_view(&app, &root, None)
    })
    .await
    .map_err(|e| format!("删除原生配置失败：{e}"))?
}

// ── Tauri commands ─────────────────────────────────────────────────────────

#[tauri::command]
pub fn standalone_get_view(app: tauri::AppHandle, config_path: Option<String>) -> Result<StandaloneView, String> {
    let root = standalone_root(&app)?;
    build_view(&app, &root, config_path)
}

#[tauri::command]
pub async fn standalone_import_v2rayn(app: tauri::AppHandle, config_path: String) -> Result<StandaloneView, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let _guard = op_lock().lock().map_err(|_| "操作锁异常".to_string())?;
        let data_root = standalone_root(&app)?;
        if runtime_slot().lock().map(|g| g.is_some()).unwrap_or(false) {
            return Err("独立内核正在运行，请先停止内核再重新导入".to_string());
        }
        if let Some(existing) = read_store_from(&data_root) {
            if existing.profile == "takeover" {
                return Err("正式接管模式中请先回滚，再重新导入".to_string());
            }
        }
        let root = PathBuf::from(config_path.trim());
        if !has_v2rayn_data(&root) {
            return Err("所选目录缺少 v2rayN 的 guiConfigs/guiNDB.db".to_string());
        }
        let mut store = StandaloneStore::import_from_v2rayn(&root)?;
        let warnings = sync_core_assets(&root, &data_root, false)?;
        store.updated_at = now_unix();
        save_store_to(&data_root, &store)?;
        let _ = check_config_for_store(&data_root, &store);
        let mut view = build_view(&app, &data_root, Some(root.to_string_lossy().to_string()))?;
        for w in warnings { warnings_push_once(&mut view.warnings, w); }
        Ok(view)
    })
    .await
    .map_err(|e| format!("导入任务失败：{e}"))?
}

#[tauri::command]
pub async fn standalone_sync_assets(app: tauri::AppHandle, config_path: Option<String>) -> Result<StandaloneView, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let _guard = op_lock().lock().map_err(|_| "操作锁异常".to_string())?;
        let data_root = standalone_root(&app)?;
        if runtime_slot().lock().map(|g| g.is_some()).unwrap_or(false) {
            return Err("独立内核正在运行，请先停止内核再同步核心与规则集".to_string());
        }
        let store = load_store_strict(&data_root)?;
        let root_text = if let Some(p) = config_path.filter(|p| !p.trim().is_empty()) { p } else { store.imported_from.clone() };
        let root = PathBuf::from(root_text.trim());
        if !root.is_dir() {
            return Err("找不到 v2rayN 目录，无法同步核心与规则集".to_string());
        }
        let warnings = sync_core_assets(&root, &data_root, true)?;
        let mut view = build_view(&app, &data_root, None)?;
        for w in warnings { warnings_push_once(&mut view.warnings, w); }
        Ok(view)
    })
    .await
    .map_err(|e| format!("同步任务失败：{e}"))?
}

#[tauri::command]
pub async fn standalone_check_config(app: tauri::AppHandle) -> Result<StandaloneCheckResult, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let root = standalone_root(&app)?;
        let store = load_store_strict(&root)?;
        fs::create_dir_all(runtime_dir(&root)).map_err(|e| format!("创建运行时目录失败：{e}"))?;
        let (core, text, warnings) = generate_config(&store, &root)?;
        let file = config_path(&root, &core);
        fs::write(&file, text).map_err(|e| format!("写入内核配置失败：{e}"))?;
        let res = run_config_check(&root, &core);
        cache_check(&core, &res);
        let config_path = file.to_string_lossy().to_string();
        match res {
            Ok(message) => Ok(StandaloneCheckResult { ok: true, core, message, config_path, warnings }),
            Err(message) => Ok(StandaloneCheckResult { ok: false, core: core.clone(), message, config_path, warnings }),
        }
    })
    .await
    .map_err(|e| format!("校验任务失败：{e}"))?
}

#[tauri::command]
pub async fn standalone_start_core(app: tauri::AppHandle) -> Result<StandaloneView, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let _guard = op_lock().lock().map_err(|_| "操作锁异常".to_string())?;
        let root = standalone_root(&app)?;
        let store = load_store_strict(&root)?;
        start_core_internal(&root, &store)?;
        build_view(&app, &root, None)
    })
    .await
    .map_err(|e| format!("启动任务失败：{e}"))?
}

#[tauri::command]
pub async fn standalone_stop_core(app: tauri::AppHandle) -> Result<StandaloneView, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let _guard = op_lock().lock().map_err(|_| "操作锁异常".to_string())?;
        let root = standalone_root(&app)?;
        stop_core_internal()?;
        build_view(&app, &root, None)
    })
    .await
    .map_err(|e| format!("停止任务失败：{e}"))?
}

#[tauri::command]
pub async fn standalone_restart_core(app: tauri::AppHandle) -> Result<StandaloneView, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let _guard = op_lock().lock().map_err(|_| "操作锁异常".to_string())?;
        let root = standalone_root(&app)?;
        let store = load_store_strict(&root)?;
        let _ = stop_core_internal();
        start_core_internal(&root, &store)?;
        build_view(&app, &root, None)
    })
    .await
    .map_err(|e| format!("重启任务失败：{e}"))?
}

#[tauri::command]
pub async fn standalone_update_settings(app: tauri::AppHandle, settings: Value) -> Result<StandaloneView, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let _guard = op_lock().lock().map_err(|_| "操作锁异常".to_string())?;
        let root = standalone_root(&app)?;
        let mut store = load_store_strict(&root)?;
        if store.profile == "takeover" {
            return Err("正式接管模式下端口/内核/TUN 已锁定，请先回滚到隔离模式再修改".to_string());
        }
        if store.config_source == "native" {
            return Err("当前正在使用原生配置，设置由配置文件决定；请先切换到托管配置".to_string());
        }
        #[derive(Deserialize)]
        #[serde(rename_all = "camelCase")]
        struct Patch {
            core: String,
            final_outbound: String,
            domain_strategy: String,
            dns: DnsSettings,
            tun: TunSettings,
            inbound: InboundSettings,
        }
        let patch: Patch = serde_json::from_value(settings).map_err(|e| format!("设置内容无效：{e}"))?;
        let core = match patch.core.as_str() {
            "xray" => "xray",
            "sing-box" => "sing-box",
            "mihomo" => "mihomo",
            _ => return Err("内核只能是 sing-box、xray 或 mihomo".into()),
        };
        let final_outbound = if patch.final_outbound == "direct" { "direct" } else if patch.final_outbound == "proxy" { "proxy" } else { return Err("最终出站只能是 proxy 或 direct".into()); };
        let domain_strategy = match patch.domain_strategy.as_str() { "AsIs" | "IPIfNonMatch" | "IPOnDemand" => patch.domain_strategy, _ => return Err("domainStrategy 无效".into()) };
        let mut inbound = patch.inbound;
        if inbound.proxy_port == 0 || inbound.proxy_port == 10808 {
            return Err(format!("隔离模式不能使用 10808；请使用安全端口（默认 {SAFE_PROXY_PORT}）"));
        }
        if inbound.clash_port == inbound.proxy_port {
            return Err("代理端口与 Clash API 端口不能相同".into());
        }
        if inbound.clash_port == 10814 && inbound.clash_port != 0 {
            return Err("隔离模式不能占用 v2rayN 的 10814 端口".into());
        }
        let mut tun = patch.tun;
        if tun.interface_name.trim().is_empty() { tun.interface_name = DEFAULT_TUN_NAME.into(); }
        if tun.address.trim().is_empty() { tun.address = DEFAULT_TUN_ADDR.into(); }
        tun.mtu = tun.mtu.clamp(1280, 9000);
        if !matches!(tun.stack.as_str(), "gvisor" | "system" | "mixed") { tun.stack = "gvisor".into(); }
        let dns = patch.dns;
        if dns.direct_dns.trim().is_empty() || dns.remote_dns.trim().is_empty() || dns.bootstrap_dns.trim().is_empty() {
            return Err("DNS 地址不能为空".into());
        }
        store.core = core.to_string();
        store.final_outbound = final_outbound.to_string();
        store.domain_strategy = domain_strategy;
        store.dns = dns;
        store.tun = tun;
        store.inbound = inbound;
        store.updated_at = now_unix();
        save_store_to(&root, &store)?;
        let _ = check_config_for_store(&root, &store);
        build_view(&app, &root, None)
    })
    .await
    .map_err(|e| format!("保存设置失败：{e}"))?
}

#[tauri::command]
pub async fn standalone_save_node(app: tauri::AppHandle, mut node: StandaloneNode) -> Result<StandaloneView, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let _guard = op_lock().lock().map_err(|_| "操作锁异常".to_string())?;
        let root = standalone_root(&app)?;
        let mut store = load_store_strict(&root)?;
        node.remarks = node.remarks.trim().to_string();
        node.address = node.address.trim().to_string();
        node.protocol = node.protocol.trim().to_lowercase();
        if node.address.is_empty() { return Err("节点地址不能为空".into()); }
        if node.port == 0 { return Err("节点端口必须在 1-65535 之间".into()); }
        if node.secret.trim().is_empty() { return Err("节点 UUID/密码不能为空".into()); }
        if node.protocol == "ss" { node.protocol = "shadowsocks".into(); }
        if node.protocol == "hy2" { node.protocol = "hysteria2".into(); }
        if !matches!(node.protocol.as_str(), "vless" | "vmess" | "trojan" | "shadowsocks" | "hysteria2" | "tuic" | "anytls") {
            return Err("协议仅支持 vless / vmess / trojan / shadowsocks / hysteria2 / tuic / anytls".into());
        }
        if node.protocol == "tuic" && node.tuic_password.trim().is_empty() {
            return Err("TUIC 节点必须填写密码".into());
        }
        if node.protocol == "hysteria2" && !node.obfs_type.trim().is_empty() && !node.obfs_type.eq_ignore_ascii_case("none") && node.obfs_password.trim().is_empty() {
            return Err("Hysteria2 启用混淆时必须填写混淆密码".into());
        }
        if node.remarks.is_empty() { node.remarks = format!("{}:{}", node.address, node.port); }
        if node.id.is_empty() {
            node.id = next_id("node");
            node.sort_order = node.sort_order.max(9000);
            store.nodes.push(node.clone());
        } else {
            if let Some(existing) = store.nodes.iter_mut().find(|n| n.id == node.id) {
                *existing = node.clone();
            } else {
                store.nodes.push(node.clone());
            }
        }
        if store.active_node_id.is_empty() { store.active_node_id = node.id.clone(); }
        store.updated_at = now_unix();
        save_store_to(&root, &store)?;
        let _ = check_config_for_store(&root, &store);
        build_view(&app, &root, None)
    })
    .await
    .map_err(|e| format!("保存节点失败：{e}"))?
}

#[tauri::command]
pub async fn standalone_delete_node(app: tauri::AppHandle, node_id: String) -> Result<StandaloneView, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let _guard = op_lock().lock().map_err(|_| "操作锁异常".to_string())?;
        let root = standalone_root(&app)?;
        let mut store = load_store_strict(&root)?;
        store.nodes.retain(|n| n.id != node_id);
        if store.active_node_id == node_id || !store.nodes.iter().any(|n| n.id == store.active_node_id) {
            store.active_node_id = store.nodes.first().map(|n| n.id.clone()).unwrap_or_default();
        }
        for sub in &mut store.subscriptions {
            sub.node_count = store.nodes.iter().filter(|n| n.sub_id == sub.id).count();
        }
        store.updated_at = now_unix();
        save_store_to(&root, &store)?;
        build_view(&app, &root, None)
    })
    .await
    .map_err(|e| format!("删除节点失败：{e}"))?
}

#[tauri::command]
pub async fn standalone_set_active_node(app: tauri::AppHandle, node_id: String) -> Result<StandaloneView, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let _guard = op_lock().lock().map_err(|_| "操作锁异常".to_string())?;
        let root = standalone_root(&app)?;
        let mut store = load_store_strict(&root)?;
        if !store.nodes.iter().any(|n| n.id == node_id) { return Err("未找到该节点".into()); }
        if store.profile == "takeover" {
            return Err("接管模式下请先回滚再切换节点".into());
        }
        store.active_node_id = node_id;
        store.updated_at = now_unix();
        save_store_to(&root, &store)?;
        build_view(&app, &root, None)
    })
    .await
    .map_err(|e| format!("切换节点失败：{e}"))?
}

#[tauri::command]
pub async fn standalone_test_node_delay(app: tauri::AppHandle, node_id: String) -> Result<StandaloneDelayResult, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let root = standalone_root(&app)?;
        let store = load_store_strict(&root)?;
        let node = store.nodes.iter().find(|n| n.id == node_id).cloned().ok_or_else(|| "未找到该节点".to_string())?;
        Ok(test_node_delay_inner(&root, &store, &node))
    })
    .await
    .map_err(|e| format!("测速任务失败：{e}"))?
}

#[tauri::command]
pub async fn standalone_save_subscription(app: tauri::AppHandle, mut subscription: StandaloneSubscription) -> Result<StandaloneView, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let _guard = op_lock().lock().map_err(|_| "操作锁异常".to_string())?;
        let root = standalone_root(&app)?;
        let mut store = load_store_strict(&root)?;
        subscription.url = subscription.url.trim().to_string();
        subscription.remarks = subscription.remarks.trim().to_string();
        if !subscription.url.starts_with("http://") && !subscription.url.starts_with("https://") {
            return Err("订阅地址必须以 http:// 或 https:// 开头".into());
        }
        if subscription.remarks.is_empty() { subscription.remarks = "未命名订阅".into(); }
        subscription.update_mode = if subscription.update_mode.eq_ignore_ascii_case("full") { "full".to_string() } else { "nodes".to_string() };
        if subscription.id.is_empty() {
            subscription.id = next_id("sub");
            subscription.node_count = 0;
            subscription.last_error.clear();
            store.subscriptions.push(subscription);
        } else if let Some(existing) = store.subscriptions.iter_mut().find(|s| s.id == subscription.id) {
            let keep_count = existing.node_count;
            let keep_updated = existing.updated_at;
            let keep_error = existing.last_error.clone();
            *existing = subscription;
            existing.node_count = keep_count;
            existing.updated_at = keep_updated;
            existing.last_error = keep_error;
        } else {
            store.subscriptions.push(subscription);
        }
        store.updated_at = now_unix();
        save_store_to(&root, &store)?;
        build_view(&app, &root, None)
    })
    .await
    .map_err(|e| format!("保存订阅失败：{e}"))?
}

#[tauri::command]
pub async fn standalone_delete_subscription(app: tauri::AppHandle, subscription_id: String) -> Result<StandaloneView, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let _guard = op_lock().lock().map_err(|_| "操作锁异常".to_string())?;
        let root = standalone_root(&app)?;
        let mut store = load_store_strict(&root)?;
        store.subscriptions.retain(|s| s.id != subscription_id);
        let removed_active = store.nodes.iter().any(|n| n.id == store.active_node_id && n.sub_id == subscription_id);
        store.nodes.retain(|n| n.sub_id != subscription_id);
        store.proxy_groups.retain(|g| g.source != subscription_id);
        store.rules.retain(|r| r.source != subscription_id);
        store.rule_providers.retain(|p| p.source != subscription_id);
        if removed_active || !store.nodes.iter().any(|n| n.id == store.active_node_id) {
            store.active_node_id = store.nodes.first().map(|n| n.id.clone()).unwrap_or_default();
        }
        store.updated_at = now_unix();
        save_store_to(&root, &store)?;
        build_view(&app, &root, None)
    })
    .await
    .map_err(|e| format!("删除订阅失败：{e}"))?
}

#[tauri::command]
pub async fn standalone_update_subscription(app: tauri::AppHandle, subscription_id: String) -> Result<StandaloneView, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let _guard = op_lock().lock().map_err(|_| "操作锁异常".to_string())?;
        let root = standalone_root(&app)?;
        let mut store = load_store_strict(&root)?;
        let result = refresh_subscription(&root, &mut store, &subscription_id);
        store.updated_at = now_unix();
        save_store_to(&root, &store)?;
        result?;
        let _ = check_config_for_store(&root, &store);
        build_view(&app, &root, None)
    })
    .await
    .map_err(|e| format!("更新订阅失败：{e}"))?
}

#[tauri::command]
pub async fn standalone_update_all_subscriptions(app: tauri::AppHandle) -> Result<StandaloneView, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let _guard = op_lock().lock().map_err(|_| "操作锁异常".to_string())?;
        let root = standalone_root(&app)?;
        let mut store = load_store_strict(&root)?;
        let ids = store.subscriptions.iter().filter(|s| s.enabled && !s.url.trim().is_empty()).map(|s| s.id.clone()).collect::<Vec<_>>();
        if ids.is_empty() { return Err("没有启用且带地址的订阅".into()); }
        let mut last_err: Option<String> = None;
        for id in ids {
            if let Err(e) = refresh_subscription(&root, &mut store, &id) {
                last_err = Some(e);
            }
        }
        store.updated_at = now_unix();
        save_store_to(&root, &store)?;
        let _ = check_config_for_store(&root, &store);
        let view = build_view(&app, &root, None)?;
        if let Some(e) = last_err {
            let fails = store.subscriptions.iter().filter(|s| !s.last_error.is_empty()).count();
            if fails >= store.subscriptions.len() {
                return Err(format!("全部订阅更新失败：{e}"));
            }
        }
        Ok(view)
    })
    .await
    .map_err(|e| format!("批量更新订阅失败：{e}"))?
}

#[tauri::command]
pub async fn standalone_auto_update_subscriptions(app: tauri::AppHandle) -> Result<StandaloneView, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let _guard = op_lock().lock().map_err(|_| "操作锁异常".to_string())?;
        let root = standalone_root(&app)?;
        let Some(mut store) = read_store_from(&root) else {
            return build_view(&app, &root, None);
        };
        let now = now_unix();
        let due = store
            .subscriptions
            .iter()
            .filter(|s| {
                s.enabled
                    && s.auto_update_interval_hours > 0
                    && !s.url.trim().is_empty()
                    && (s.updated_at == 0 || now.saturating_sub(s.updated_at) >= s.auto_update_interval_hours as u64 * 3600)
            })
            .map(|s| s.id.clone())
            .collect::<Vec<_>>();
        if due.is_empty() {
            return build_view(&app, &root, None);
        }
        for id in due {
            let _ = refresh_subscription(&root, &mut store, &id);
        }
        store.updated_at = now_unix();
        save_store_to(&root, &store)?;
        let _ = check_config_for_store(&root, &store);
        build_view(&app, &root, None)
    })
    .await
    .map_err(|e| format!("自动更新订阅失败：{e}"))?
}

#[tauri::command]
pub async fn standalone_save_rule(app: tauri::AppHandle, rule: StandaloneRule) -> Result<StandaloneView, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let _guard = op_lock().lock().map_err(|_| "操作锁异常".to_string())?;
        let root = standalone_root(&app)?;
        let mut store = load_store_strict(&root)?;
        let mut normalized = normalize_rule(rule)?;
        if let Some(existing) = store.rules.iter_mut().find(|r| r.id == normalized.id) {
            normalized.source = existing.source.clone();
            *existing = normalized;
        } else {
            normalized.source = "manual".to_string();
            store.rules.push(normalized);
        }
        store.updated_at = now_unix();
        save_store_to(&root, &store)?;
        let _ = check_config_for_store(&root, &store);
        build_view(&app, &root, None)
    })
    .await
    .map_err(|e| format!("保存规则失败：{e}"))?
}

#[tauri::command]
pub async fn standalone_delete_rule(app: tauri::AppHandle, rule_id: String) -> Result<StandaloneView, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let _guard = op_lock().lock().map_err(|_| "操作锁异常".to_string())?;
        let root = standalone_root(&app)?;
        let mut store = load_store_strict(&root)?;
        store.rules.retain(|r| r.id != rule_id);
        store.updated_at = now_unix();
        save_store_to(&root, &store)?;
        let _ = check_config_for_store(&root, &store);
        build_view(&app, &root, None)
    })
    .await
    .map_err(|e| format!("删除规则失败：{e}"))?
}

#[tauri::command]
pub async fn standalone_move_rule(app: tauri::AppHandle, rule_id: String, direction: String) -> Result<StandaloneView, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let _guard = op_lock().lock().map_err(|_| "操作锁异常".to_string())?;
        let root = standalone_root(&app)?;
        let mut store = load_store_strict(&root)?;
        let Some(index) = store.rules.iter().position(|r| r.id == rule_id) else { return Err("未找到该规则".into()); };
        let target = if direction == "up" {
            if index == 0 { None } else { Some(index - 1) }
        } else if index + 1 >= store.rules.len() { None } else { Some(index + 1) };
        if let Some(other) = target {
            store.rules.swap(index, other);
            store.updated_at = now_unix();
            save_store_to(&root, &store)?;
            let _ = check_config_for_store(&root, &store);
        }
        build_view(&app, &root, None)
    })
    .await
    .map_err(|e| format!("移动规则失败：{e}"))?
}

#[tauri::command]
pub async fn standalone_exit_ip(app: tauri::AppHandle) -> Result<ExitIpResult, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let root = standalone_root(&app)?;
        let store = load_store_strict(&root)?;
        let port = store.inbound.proxy_port.max(1);
        Ok(run_exit_ip(port))
    })
    .await
    .map_err(|e| format!("出口 IP 查询失败：{e}"))?
}

#[tauri::command]
pub async fn standalone_test_connectivity(app: tauri::AppHandle) -> Result<ConnectivityResult, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let root = standalone_root(&app)?;
        let store = load_store_strict(&root)?;
        let port = store.inbound.proxy_port.max(1);
        Ok(run_connectivity(port))
    })
    .await
    .map_err(|e| format!("连通性测试失败：{e}"))?
}

#[tauri::command]
pub async fn standalone_diagnose_route(app: tauri::AppHandle, target: String) -> Result<RouteDiagnosis, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let root = standalone_root(&app)?;
        let store = load_store_strict(&root)?;
        diagnose_route_inner(&store, &target)
    })
    .await
    .map_err(|e| format!("路由诊断失败：{e}"))?
}

#[tauri::command]
pub async fn standalone_takeover_start(app: tauri::AppHandle) -> Result<StandaloneView, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let _guard = op_lock().lock().map_err(|_| "操作锁异常".to_string())?;
        let root = standalone_root(&app)?;
        takeover_start_internal(&app, &root)?;
        build_view(&app, &root, None)
    })
    .await
    .map_err(|e| format!("接管任务失败：{e}"))?
}

#[tauri::command]
pub async fn standalone_takeover_rollback(app: tauri::AppHandle) -> Result<StandaloneView, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let _guard = op_lock().lock().map_err(|_| "操作锁异常".to_string())?;
        let root = standalone_root(&app)?;
        takeover_rollback_internal(&app, &root)?;
        build_view(&app, &root, None)
    })
    .await
    .map_err(|e| format!("回滚任务失败：{e}"))?
}

#[tauri::command]
pub fn standalone_open_data_dir(app: tauri::AppHandle) -> Result<String, String> {
    let root = standalone_root(&app)?;
    fs::create_dir_all(&root).map_err(|e| format!("创建独立数据目录失败：{e}"))?;
    crate::platform::open_path(&root)?;
    Ok(root.to_string_lossy().to_string())
}

#[tauri::command]
pub async fn standalone_save_proxy_group(app: tauri::AppHandle, group: StandaloneProxyGroup) -> Result<StandaloneView, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let _guard = op_lock().lock().map_err(|_| "操作锁异常".to_string())?;
        let root = standalone_root(&app)?;
        let mut store = load_store_strict(&root)?;
        let mut normalized = normalize_proxy_group(group, &store)?;
        if let Some(existing) = store.proxy_groups.iter_mut().find(|g| g.id == normalized.id) {
            normalized.source = existing.source.clone();
            *existing = normalized;
        } else {
            normalized.source = "manual".to_string();
            store.proxy_groups.push(normalized);
        }
        store.updated_at = now_unix();
        save_store_to(&root, &store)?;
        let _ = check_config_for_store(&root, &store);
        build_view(&app, &root, None)
    })
    .await
    .map_err(|e| format!("保存策略组失败：{e}"))?
}

#[tauri::command]
pub async fn standalone_delete_proxy_group(app: tauri::AppHandle, group_id: String) -> Result<StandaloneView, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let _guard = op_lock().lock().map_err(|_| "操作锁异常".to_string())?;
        let root = standalone_root(&app)?;
        let mut store = load_store_strict(&root)?;
        store.proxy_groups.retain(|g| g.id != group_id);
        for rule in store.rules.iter_mut() {
            if rule.group_id == group_id {
                rule.group_id.clear();
            }
        }
        store.updated_at = now_unix();
        save_store_to(&root, &store)?;
        let _ = check_config_for_store(&root, &store);
        build_view(&app, &root, None)
    })
    .await
    .map_err(|e| format!("删除策略组失败：{e}"))?
}

#[tauri::command]
pub async fn standalone_save_rule_provider(app: tauri::AppHandle, provider: StandaloneRuleProvider) -> Result<StandaloneView, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let _guard = op_lock().lock().map_err(|_| "操作锁异常".to_string())?;
        let root = standalone_root(&app)?;
        let mut store = load_store_strict(&root)?;
        let mut normalized = normalize_rule_provider(provider, &root, &store)?;
        if let Some(existing) = store.rule_providers.iter_mut().find(|p| p.id == normalized.id) {
            normalized.source = existing.source.clone();
            *existing = normalized;
        } else {
            normalized.source = "manual".to_string();
            store.rule_providers.push(normalized);
        }
        store.updated_at = now_unix();
        save_store_to(&root, &store)?;
        let _ = check_config_for_store(&root, &store);
        build_view(&app, &root, None)
    })
    .await
    .map_err(|e| format!("保存规则提供者失败：{e}"))?
}

#[tauri::command]
pub async fn standalone_delete_rule_provider(app: tauri::AppHandle, provider_id: String) -> Result<StandaloneView, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let _guard = op_lock().lock().map_err(|_| "操作锁异常".to_string())?;
        let root = standalone_root(&app)?;
        let mut store = load_store_strict(&root)?;
        store.rule_providers.retain(|p| p.id != provider_id);
        store.updated_at = now_unix();
        save_store_to(&root, &store)?;
        let _ = check_config_for_store(&root, &store);
        build_view(&app, &root, None)
    })
    .await
    .map_err(|e| format!("删除规则提供者失败：{e}"))?
}

#[tauri::command]
pub async fn standalone_update_rule_provider(app: tauri::AppHandle, provider_id: String) -> Result<StandaloneView, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let _guard = op_lock().lock().map_err(|_| "操作锁异常".to_string())?;
        let root = standalone_root(&app)?;
        let mut store = load_store_strict(&root)?;
        if let Some(provider) = store.rule_providers.iter_mut().find(|p| p.id == provider_id) {
            let result = download_rule_provider_internal(&root, provider);
            if let Err(e) = result {
                provider.last_error = truncate_text(&e, 600);
            } else {
                provider.last_error.clear();
            }
        } else {
            return Err("未找到该规则提供者".to_string());
        }
        store.updated_at = now_unix();
        save_store_to(&root, &store)?;
        let _ = check_config_for_store(&root, &store);
        build_view(&app, &root, None)
    })
    .await
    .map_err(|e| format!("更新规则提供者失败：{e}"))?
}

#[tauri::command]
pub async fn standalone_update_all_rule_providers(app: tauri::AppHandle) -> Result<StandaloneView, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let _guard = op_lock().lock().map_err(|_| "操作锁异常".to_string())?;
        let root = standalone_root(&app)?;
        let mut store = load_store_strict(&root)?;
        for provider in store.rule_providers.iter_mut() {
            if !provider.enabled || provider.kind != "http" {
                continue;
            }
            let result = download_rule_provider_internal(&root, provider);
            if let Err(e) = result {
                provider.last_error = truncate_text(&e, 600);
            } else {
                provider.last_error.clear();
            }
        }
        store.updated_at = now_unix();
        save_store_to(&root, &store)?;
        let _ = check_config_for_store(&root, &store);
        build_view(&app, &root, None)
    })
    .await
    .map_err(|e| format!("批量更新规则提供者失败：{e}"))?
}

#[tauri::command]
pub async fn standalone_import_clash_profile(app: tauri::AppHandle, path: String, replace: bool) -> Result<StandaloneImportResult, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let _guard = op_lock().lock().map_err(|_| "操作锁异常".to_string())?;
        let root = standalone_root(&app)?;
        let (store, nodes_added, groups_added, rules_added, providers_added, skipped_proxies, warnings) =
            import_clash_profile_internal(&root, &path, replace)?;
        let _ = check_config_for_store(&root, &store);
        let view = build_view(&app, &root, None)?;
        Ok(StandaloneImportResult {
            view,
            nodes_added,
            groups_added,
            rules_added,
            providers_added,
            skipped_proxies,
            warnings,
        })
    })
    .await
    .map_err(|e| format!("导入 Clash 配置失败：{e}"))?
}

#[tauri::command]
pub async fn standalone_export_clash_profile(app: tauri::AppHandle) -> Result<String, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let _guard = op_lock().lock().map_err(|_| "操作锁异常".to_string())?;
        let root = standalone_root(&app)?;
        export_clash_profile_internal(&root)
    })
    .await
    .map_err(|e| format!("导出 Clash 配置失败：{e}"))?
}

#[tauri::command]
pub async fn standalone_clash_status(app: tauri::AppHandle) -> Result<ClashStatus, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let root = standalone_root(&app)?;
        let store = load_store_strict(&root)?;
        Ok(clash_status_internal(&store))
    })
    .await
    .map_err(|e| format!("读取 Clash 状态失败：{e}"))?
}

#[tauri::command]
pub async fn standalone_clash_select(app: tauri::AppHandle, group: String, member: String) -> Result<ClashStatus, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let root = standalone_root(&app)?;
        let store = load_store_strict(&root)?;
        clash_select_internal(&store, &group, &member)
    })
    .await
    .map_err(|e| format!("切换策略组失败：{e}"))?
}

#[tauri::command]
pub async fn standalone_clash_delay(app: tauri::AppHandle, name: String, url: Option<String>) -> Result<u32, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let root = standalone_root(&app)?;
        let store = load_store_strict(&root)?;
        clash_delay_internal(&store, &name, url)
    })
    .await
    .map_err(|e| format!("策略组测速失败：{e}"))?
}

#[tauri::command]
pub async fn standalone_clash_set_mode(app: tauri::AppHandle, mode: String) -> Result<StandaloneView, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let _guard = op_lock().lock().map_err(|_| "操作锁异常".to_string())?;
        let root = standalone_root(&app)?;
        let mut store = load_store_strict(&root)?;
        if normalize_core(&store.core) != "mihomo" {
            return Err("模式切换仅支持 Mihomo 内核".to_string());
        }
        let next_mode = normalize_clash_mode(&mode)?.to_string();
        let running = runtime_slot().lock().map(|g| g.is_some()).unwrap_or(false);
        if running {
            clash_set_mode_internal(&store, &next_mode)?;
        }
        store.mode = next_mode;
        if !running {
            store.updated_at = now_unix();
        }
        save_store_to(&root, &store)?;
        build_view(&app, &root, None)
    })
    .await
    .map_err(|e| format!("切换 Mihomo 模式失败：{e}"))?
}

#[tauri::command]
pub async fn standalone_runtime_snapshot(app: tauri::AppHandle) -> Result<RuntimeSnapshot, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let root = standalone_root(&app)?;
        let store = read_store_from(&root).unwrap_or_default();
        Ok(runtime_snapshot_internal(&root, &store))
    })
    .await
    .map_err(|e| format!("读取运行快照失败：{e}"))?
}

#[tauri::command]
pub async fn standalone_close_connection(app: tauri::AppHandle, id: String) -> Result<RuntimeSnapshot, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let root = standalone_root(&app)?;
        let store = read_store_from(&root).unwrap_or_default();
        close_connection_internal(&store, &id)?;
        Ok(runtime_snapshot_internal(&root, &store))
    })
    .await
    .map_err(|e| format!("关闭连接失败：{e}"))?
}

#[tauri::command]
pub async fn standalone_list_backups(app: tauri::AppHandle) -> Result<Vec<StoreBackupEntry>, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let root = standalone_root(&app)?;
        Ok(list_store_backups_internal(&root))
    })
    .await
    .map_err(|e| format!("读取备份列表失败：{e}"))?
}

pub(super) fn restore_store_backup_internal(root: &Path, file_name: &str) -> Result<(), String> {
    let current = load_store_strict(root)?;
    if current.profile == "takeover" {
        return Err("正式接管模式中请先回滚，再恢复配置备份".to_string());
    }
    if !file_name.starts_with("store.json.bak-webui-")
        || file_name.len() <= "store.json.bak-webui-".len()
        || file_name.contains(['/', '\\'])
        || file_name.contains("..")
    {
        return Err("备份文件无效".to_string());
    }
    let file = root.join(file_name);
    if !file.is_file() {
        return Err("备份文件不存在".to_string());
    }
    let text = fs::read_to_string(&file).map_err(|e| format!("读取备份文件失败：{e}"))?;
    let mut restored: StandaloneStore = serde_json::from_str(text.trim_start_matches('\u{feff}'))
        .map_err(|e| format!("备份内容损坏：{e}"))?;
    if restored.profile == "takeover" {
        return Err("该备份来自接管模式，不能直接恢复".to_string());
    }
    restored.updated_at = now_unix();
    save_store_to(root, &restored)?;
    let _ = check_config_for_store(root, &restored);
    Ok(())
}

#[tauri::command]
pub async fn standalone_restore_backup(app: tauri::AppHandle, path: String) -> Result<StandaloneView, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let _guard = op_lock().lock().map_err(|_| "操作锁异常".to_string())?;
        let root = standalone_root(&app)?;
        let candidate = PathBuf::from(path.trim());
        let file_name = candidate.file_name().and_then(|s| s.to_str()).unwrap_or("").to_string();
        restore_store_backup_internal(&root, &file_name)?;
        build_view(&app, &root, None)
    })
    .await
    .map_err(|e| format!("恢复备份失败：{e}"))?
}

#[tauri::command]
pub fn standalone_restart_elevated(app: tauri::AppHandle) -> Result<String, String> {
    if !cfg!(target_os = "windows") {
        return Err("仅 Windows 支持以管理员身份重启".to_string());
    }
    if is_user_admin() {
        return Err("当前已是管理员权限，无需重启".to_string());
    }
    let exe = std::env::current_exe().map_err(|e| format!("读取程序路径失败：{e}"))?;
    let exe_text = exe.to_string_lossy().replace('\'', "''");
    let script = format!("Start-Sleep -Milliseconds 900; Start-Process -FilePath '{}' -Verb RunAs", exe_text);
    let mut cmd = Command::new("powershell.exe");
    hide_window(&mut cmd);
    cmd.args(["-NoProfile", "-WindowStyle", "Hidden", "-Command", &script]).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
    cmd.spawn().map_err(|e| format!("启动提权请求失败：{e}"))?;
    std::thread::sleep(Duration::from_millis(250));
    app.exit(0);
    Ok("已请求管理员权限并重启".to_string())
}
