use super::*;

pub(super) fn value_string_list(value: Option<&Value>) -> Vec<String> {
    match value {
        Some(Value::Array(items)) => items
            .iter()
            .filter_map(|item| match item {
                Value::String(s) if !s.trim().is_empty() => Some(s.clone()),
                Value::Number(n) => Some(n.to_string()),
                _ => None,
            })
            .collect(),
        Some(Value::String(s)) if !s.trim().is_empty() => vec![s.clone()],
        _ => Vec::new(),
    }
}

pub(super) fn routing_rule_info(rule: &Value) -> RoutingRuleInfo {
    let id = value_string(rule.get("Id"));
    let outbound_tag = {
        let tag = value_string(rule.get("OutboundTag"));
        if tag.is_empty() {
            "unknown".to_string()
        } else {
            tag
        }
    };
    let enabled = rule
        .get("Enabled")
        .map(|v| value_bool(Some(v)))
        .unwrap_or(true);
    let managed = id.starts_with("webui-direct-");
    RoutingRuleInfo {
        id,
        outbound_tag,
        enabled,
        remarks: value_string(rule.get("Remarks")),
        domains: value_string_list(rule.get("Domain")),
        ips: value_string_list(rule.get("Ip")),
        ports: value_string(rule.get("Port")),
        network: value_string(rule.get("Network")),
        processes: value_string_list(rule.get("Process")),
        managed,
    }
}

pub(super) fn parse_rule_set(raw: &str) -> Result<Vec<Value>, String> {
    let trimmed = raw.trim_start_matches('\u{feff}').trim();
    if trimmed.is_empty() {
        return Ok(Vec::new());
    }
    let value: Value = serde_json::from_str(trimmed)
        .map_err(|e| format!("解析路由规则 JSON 失败：{e}"))?;
    value
        .as_array()
        .cloned()
        .ok_or_else(|| "路由规则不是 JSON 数组".to_string())
}

pub(super) fn read_active_routing(root: &Path) -> Result<(String, String, Vec<Value>), String> {
    let db_path = root.join("guiConfigs").join("guiNDB.db");
    if !db_path.is_file() {
        return Err("未找到 v2rayN 数据库".to_string());
    }
    let conn = Connection::open_with_flags(
        &db_path,
        OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX,
    )
    .map_err(|e| format!("打开数据库失败：{e}"))?;
    let _ = conn.busy_timeout(Duration::from_millis(1200));
    let mut stmt = conn
        .prepare("SELECT Id, Remarks, COALESCE(RuleSet, '[]') FROM RoutingItem WHERE IsActive = 1 ORDER BY Sort LIMIT 1")
        .map_err(|e| format!("读取路由表失败：{e}"))?;
    let mut rows = stmt
        .query([])
        .map_err(|e| format!("查询路由表失败：{e}"))?;
    let Some(row) = rows.next().map_err(|e| format!("读取路由记录失败：{e}"))? else {
        return Err("当前没有启用的路由配置".to_string());
    };
    let id = opt_text(row, 0);
    let name = opt_text(row, 1);
    let raw_ruleset = opt_text(row, 2);
    let rules = parse_rule_set(&raw_ruleset)?;
    Ok((id, name, rules))
}

pub(super) fn build_routing_view(root: &Path) -> Result<RoutingView, String> {
    let (routing_id, routing_name, rules) = read_active_routing(root)?;
    let infos = rules.iter().map(routing_rule_info).collect::<Vec<_>>();
    let issues = crate::routing_diag::detect_routing_issues(&rules);
    Ok(RoutingView {
        routing_id,
        routing_name,
        rule_num: infos.len(),
        rules: infos,
        issues,
        refreshed_at: now_unix(),
    })
}

#[tauri::command]
pub async fn get_routing_rules(config_path: String) -> Result<RoutingView, String> {
    let root = normalize_v2rayn_dir(&config_path);
    tauri::async_runtime::spawn_blocking(move || build_routing_view(&root))
        .await
        .map_err(|e| format!("读取路由规则失败：{e}"))?
}

pub(super) fn backup_file(path: &Path) -> Result<PathBuf, String> {
    let parent = path
        .parent()
        .ok_or_else(|| "无法确定备份目录".to_string())?;
    let name = path
        .file_name()
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_else(|| "file".to_string());
    let stamp = now_unix();
    let mut candidate = parent.join(format!("{}.bak-webui-{}", name, stamp));
    let mut suffix = 1u32;
    while candidate.exists() {
        candidate = parent.join(format!("{}.bak-webui-{}-{}", name, stamp, suffix));
        suffix += 1;
    }
    fs::copy(path, &candidate)
        .map_err(|e| format!("备份 {} 失败：{e}", path.display()))?;
    Ok(candidate)
}

pub(super) fn write_routing_rules(root: &Path, routing_id: &str, rules: &[Value]) -> Result<(), String> {
    let db_path = root.join("guiConfigs").join("guiNDB.db");
    let _backup = backup_file(&db_path)?;
    let serialized = serde_json::to_string(rules)
        .map_err(|e| format!("序列化路由规则失败：{e}"))?;
    let mut conn = Connection::open_with_flags(
        &db_path,
        OpenFlags::SQLITE_OPEN_READ_WRITE | OpenFlags::SQLITE_OPEN_NO_MUTEX,
    )
    .map_err(|e| format!("打开数据库写入失败：{e}"))?;
    let _ = conn.busy_timeout(Duration::from_millis(2000));
    let tx = conn
        .transaction()
        .map_err(|e| format!("开启数据库事务失败：{e}"))?;
    let changed = tx
        .execute(
            "UPDATE RoutingItem SET RuleSet = ?1, RuleNum = ?2 WHERE Id = ?3 AND IsActive = 1",
            params![serialized, rules.len() as i64, routing_id],
        )
        .map_err(|e| format!("写入路由规则失败：{e}"))?;
    if changed == 0 {
        return Err("活动路由配置不存在或已变化，请重新读取后再试".to_string());
    }
    tx.commit().map_err(|e| format!("提交路由规则失败：{e}"))?;
    Ok(())
}

pub(super) enum RouteEntry {
    Domain(String),
    Ip(String),
}

pub(super) fn validate_domain(input: &str) -> Result<String, String> {
    let mut domain = input.trim().trim_end_matches('.').to_lowercase();
    if let Some(stripped) = domain.strip_prefix("*.") {
        domain = stripped.to_string();
    }
    if domain.is_empty() || domain.len() > 253 {
        return Err("域名长度不合法".to_string());
    }
    if !domain.contains('.') {
        return Err("域名需要包含点号（例如 example.com）".to_string());
    }
    for label in domain.split('.') {
        if label.is_empty() || label.len() > 63 {
            return Err("域名标签长度不合法".to_string());
        }
        if label.starts_with('-') || label.ends_with('-') {
            return Err("域名标签不能以连字符开头或结尾".to_string());
        }
        if !label
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
        {
            return Err("域名包含不支持的字符".to_string());
        }
    }
    let tld = domain.rsplit('.').next().unwrap_or("");
    if tld.chars().all(|c| c.is_ascii_digit()) {
        return Err("看起来是 IP 地址，请直接填写 IP 或 CIDR".to_string());
    }
    Ok(domain)
}

pub(super) fn classify_route_entry(raw: &str) -> Result<RouteEntry, String> {
    let mut s = raw.trim().trim_matches('"').trim().to_lowercase();
    if s.is_empty() {
        return Err("条目为空".to_string());
    }

    let mut forced_prefix: Option<String> = None;
    if let Some(rest) = s.strip_prefix("full:") {
        forced_prefix = Some("full:".to_string());
        s = rest.to_string();
    } else if let Some(rest) = s.strip_prefix("domain:") {
        forced_prefix = Some("domain:".to_string());
        s = rest.to_string();
    }

    if let Some(idx) = s.find("://") {
        let rest = &s[idx + 3..];
        let host = rest
            .split(['/', '?', '#'])
            .next()
            .unwrap_or("")
            .to_string();
        s = if let Some(at) = host.rfind('@') {
            host[at + 1..].to_string()
        } else {
            host
        };
    } else {
        s = s.split(['?', '#']).next().unwrap_or("").to_string();
    }
    s = s.trim_matches('/').to_string();

    if s.starts_with('[') {
        if let Some(end) = s.find(']') {
            s = s[1..end].to_string();
        }
    }

    if let Some((addr_part, prefix_part)) = s.split_once('/') {
        let prefix_ok = !prefix_part.is_empty()
            && prefix_part.chars().all(|c| c.is_ascii_digit());
        if prefix_ok {
            if let Ok(ip) = addr_part.parse::<IpAddr>() {
                let prefix_num = prefix_part.parse::<u32>().unwrap_or(999);
                let max_prefix = match ip {
                    IpAddr::V4(_) => 32,
                    IpAddr::V6(_) => 128,
                };
                if prefix_num > max_prefix {
                    return Err(format!("CIDR 前缀长度超出范围（最大 /{}）", max_prefix));
                }
                return Ok(RouteEntry::Ip(format!("{}/{}", ip, prefix_num)));
            }
        }
        s = s.split('/').next().unwrap_or("").to_string();
    }

    if s.matches(':').count() == 1 {
        if let Some(colon) = s.rfind(':') {
            let tail = &s[colon + 1..];
            if !tail.is_empty() && tail.chars().all(|c| c.is_ascii_digit()) {
                s.truncate(colon);
            }
        }
    }

    if s.is_empty() {
        return Err("无法识别主机名".to_string());
    }
    if let Ok(ip) = s.parse::<IpAddr>() {
        return Ok(RouteEntry::Ip(ip.to_string()));
    }
    if let Ok(v4) = s.parse::<Ipv4Addr>() {
        return Ok(RouteEntry::Ip(v4.to_string()));
    }
    if let Ok(v6) = s.parse::<Ipv6Addr>() {
        return Ok(RouteEntry::Ip(v6.to_string()));
    }

    let domain = validate_domain(&s)?;
    let prefix = forced_prefix.unwrap_or_else(|| "domain:".to_string());
    Ok(RouteEntry::Domain(format!("{}{}", prefix, domain)))
}

#[tauri::command]
pub async fn add_direct_rule(
    config_path: String,
    routing_id: String,
    entries: String,
    remarks: String,
) -> Result<RoutingView, String> {
    tauri::async_runtime::spawn_blocking(move || {
        add_direct_rule_blocking(config_path, routing_id, entries, remarks)
    })
    .await
    .map_err(|e| format!("添加直连规则失败：{e}"))?
}

pub(super) fn add_direct_rule_blocking(
    config_path: String,
    routing_id: String,
    entries: String,
    remarks: String,
) -> Result<RoutingView, String> {
    let root = normalize_v2rayn_dir(&config_path);
    let (active_id, _active_name, mut rules) = read_active_routing(&root)?;
    if active_id != routing_id {
        return Err("活动路由配置已变化，请重新读取路由规则后再添加".to_string());
    }

    let tokens: Vec<String> = entries
        .split(|c: char| {
            c == '\n'
                || c == '\r'
                || c == ','
                || c == '，'
                || c == ';'
                || c == '；'
                || c.is_whitespace()
        })
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .collect();
    if tokens.is_empty() {
        return Err("请输入至少一个域名或 IP".to_string());
    }

    let mut existing_direct: HashSet<String> = HashSet::new();
    for rule in &rules {
        let tag = value_string(rule.get("OutboundTag")).to_lowercase();
        if tag == "direct" {
            for d in value_string_list(rule.get("Domain")) {
                existing_direct.insert(d.to_lowercase());
            }
            for ip in value_string_list(rule.get("Ip")) {
                existing_direct.insert(ip.to_lowercase());
            }
        }
    }

    let mut new_domains: Vec<String> = Vec::new();
    let mut new_ips: Vec<String> = Vec::new();
    let mut skipped: Vec<String> = Vec::new();
    let mut seen: HashSet<String> = HashSet::new();
    for token in &tokens {
        match classify_route_entry(token) {
            Ok(RouteEntry::Domain(value)) => {
                if !seen.insert(value.to_lowercase()) {
                    continue;
                }
                if existing_direct.contains(&value.to_lowercase()) {
                    skipped.push(value);
                } else {
                    new_domains.push(value);
                }
            }
            Ok(RouteEntry::Ip(value)) => {
                if !seen.insert(value.to_lowercase()) {
                    continue;
                }
                if existing_direct.contains(&value.to_lowercase()) {
                    skipped.push(value);
                } else {
                    new_ips.push(value);
                }
            }
            Err(err) => return Err(format!("无法识别条目「{}」：{}", token, err)),
        }
    }

    if new_domains.is_empty() && new_ips.is_empty() {
        return Err(format!(
            "这些条目已经在当前直连规则中：{}",
            skipped.join("、")
        ));
    }

    let rule_id = format!(
        "webui-direct-{}-{}",
        now_unix(),
        TEMP_COUNTER.fetch_add(1, Ordering::Relaxed)
    );
    let mut rule = Map::new();
    rule.insert("Id".to_string(), Value::String(rule_id));
    rule.insert(
        "Remarks".to_string(),
        Value::String(if remarks.trim().is_empty() {
            "WebUI 直连规则".to_string()
        } else {
            remarks.trim().to_string()
        }),
    );
    rule.insert(
        "OutboundTag".to_string(),
        Value::String("direct".to_string()),
    );
    if !new_domains.is_empty() {
        rule.insert(
            "Domain".to_string(),
            Value::Array(new_domains.iter().cloned().map(Value::String).collect()),
        );
    }
    if !new_ips.is_empty() {
        rule.insert(
            "Ip".to_string(),
            Value::Array(new_ips.iter().cloned().map(Value::String).collect()),
        );
    }
    rule.insert("Enabled".to_string(), Value::Bool(true));
    rules.insert(0, Value::Object(rule));
    write_routing_rules(&root, &routing_id, &rules)?;
    build_routing_view(&root)
}

#[tauri::command]
pub async fn delete_webui_rule(
    config_path: String,
    routing_id: String,
    rule_id: String,
) -> Result<RoutingView, String> {
    tauri::async_runtime::spawn_blocking(move || {
        delete_webui_rule_blocking(config_path, routing_id, rule_id)
    })
    .await
    .map_err(|e| format!("删除直连规则失败：{e}"))?
}

pub(super) fn delete_webui_rule_blocking(
    config_path: String,
    routing_id: String,
    rule_id: String,
) -> Result<RoutingView, String> {
    if !rule_id.starts_with("webui-direct-") {
        return Err("只允许删除由 WebUI 添加的直连规则".to_string());
    }
    let root = normalize_v2rayn_dir(&config_path);
    let (active_id, _active_name, mut rules) = read_active_routing(&root)?;
    if active_id != routing_id {
        return Err("活动路由配置已变化，请重新读取路由规则后再操作".to_string());
    }
    let before = rules.len();
    rules.retain(|rule| value_string(rule.get("Id")) != rule_id);
    if rules.len() == before {
        return Err("未找到该 WebUI 直连规则，可能已被删除".to_string());
    }
    write_routing_rules(&root, &routing_id, &rules)?;
    build_routing_view(&root)
}

pub(super) fn split_rule_lines(values: &[String]) -> Vec<String> {
    values
        .iter()
        .flat_map(|value| value.split(['\n', '\r', ',', '，']))
        .map(|value| value.trim().to_string())
        .filter(|value| !value.is_empty())
        .collect()
}

pub(super) fn normalize_rule_domains(values: &[String]) -> Result<Vec<String>, String> {
    let mut result = Vec::new();
    let mut seen = HashSet::new();
    for raw in split_rule_lines(values) {
        let lower = raw.to_lowercase();
        let prefixed = ["domain:", "full:", "regexp:", "keyword:", "geosite:", "ext:", "rule_set:"]
            .iter()
            .any(|prefix| lower.starts_with(prefix));
        let normalized = if prefixed {
            raw
        } else {
            match classify_route_entry(&raw) {
                Ok(RouteEntry::Domain(value)) => value,
                Ok(RouteEntry::Ip(_)) => {
                    return Err(format!("域名条目不能是 IP 地址：{raw}"));
                }
                Err(err) => return Err(format!("域名条目「{raw}」无效：{err}")),
            }
        };
        if seen.insert(normalized.to_lowercase()) {
            result.push(normalized);
        }
    }
    Ok(result)
}

pub(super) fn normalize_rule_ips(values: &[String]) -> Result<Vec<String>, String> {
    let mut result = Vec::new();
    let mut seen = HashSet::new();
    for raw in split_rule_lines(values) {
        let lower = raw.to_lowercase();
        let prefixed = ["geoip:", "ext:", "rule_set:"]
            .iter()
            .any(|prefix| lower.starts_with(prefix));
        let normalized = if prefixed {
            raw
        } else {
            match classify_route_entry(&raw) {
                Ok(RouteEntry::Ip(value)) => value,
                Ok(RouteEntry::Domain(_)) => {
                    return Err(format!("IP 条目不能是域名：{raw}"));
                }
                Err(err) => return Err(format!("IP 条目「{raw}」无效：{err}")),
            }
        };
        if seen.insert(normalized.to_lowercase()) {
            result.push(normalized);
        }
    }
    Ok(result)
}

pub(super) fn apply_rule_patch(rule: &mut Value, patch: &RoutingRulePatch) -> Result<(), String> {
    let outbound = patch.outbound_tag.trim().to_lowercase();
    if outbound.is_empty()
        || outbound
            .chars()
            .any(|c| c.is_whitespace() || !(c.is_ascii_alphanumeric() || c == '-' || c == '_'))
    {
        return Err("出站标签不能为空，且只能包含字母、数字、连字符或下划线".to_string());
    }
    let domains = normalize_rule_domains(&patch.domains)?;
    let ips = normalize_rule_ips(&patch.ips)?;
    let ports = patch.ports.trim().to_string();
    let network = patch.network.trim().to_lowercase();
    if !network.is_empty()
        && !network
            .split(',')
            .all(|part| matches!(part.trim(), "tcp" | "udp"))
    {
        return Err("网络类型只能是 TCP、UDP 或两者（用逗号分隔）".to_string());
    }
    let processes: Vec<String> = split_rule_lines(&patch.processes);

    let obj = rule
        .as_object_mut()
        .ok_or_else(|| "路由规则不是 JSON 对象".to_string())?;
    // Only touch the fields edited in the form; keep unknown/advanced fields intact.
    obj.insert("Remarks".to_string(), Value::String(patch.remarks.trim().to_string()));
    obj.insert("OutboundTag".to_string(), Value::String(outbound));
    obj.insert("Enabled".to_string(), Value::Bool(patch.enabled));
    if domains.is_empty() {
        obj.remove("Domain");
    } else {
        obj.insert(
            "Domain".to_string(),
            Value::Array(domains.into_iter().map(Value::String).collect()),
        );
    }
    if ips.is_empty() {
        obj.remove("Ip");
    } else {
        obj.insert(
            "Ip".to_string(),
            Value::Array(ips.into_iter().map(Value::String).collect()),
        );
    }
    if ports.is_empty() {
        obj.remove("Port");
    } else {
        obj.insert("Port".to_string(), Value::String(ports));
    }
    if network.is_empty() {
        obj.remove("Network");
    } else {
        obj.insert("Network".to_string(), Value::String(network));
    }
    if processes.is_empty() {
        obj.remove("Process");
    } else {
        obj.insert(
            "Process".to_string(),
            Value::Array(processes.into_iter().map(Value::String).collect()),
        );
    }
    Ok(())
}

#[tauri::command]
pub async fn move_routing_rule(
    config_path: String,
    routing_id: String,
    index: usize,
    direction: String,
) -> Result<RoutingView, String> {
    tauri::async_runtime::spawn_blocking(move || {
        move_routing_rule_blocking(config_path, routing_id, index, direction)
    })
    .await
    .map_err(|e| format!("调整规则顺序失败：{e}"))?
}

pub(super) fn move_routing_rule_blocking(
    config_path: String,
    routing_id: String,
    index: usize,
    direction: String,
) -> Result<RoutingView, String> {
    let root = normalize_v2rayn_dir(&config_path);
    let (active_id, _name, mut rules) = read_active_routing(&root)?;
    if active_id != routing_id {
        return Err("活动路由配置已变化，请重新读取路由规则后再操作".to_string());
    }
    if index >= rules.len() {
        return Err("规则位置已变化，请重新读取路由规则后再试".to_string());
    }
    let target = match direction.as_str() {
        "up" if index > 0 => index - 1,
        "up" => return Err("这条规则已经在列表顶部".to_string()),
        "down" if index + 1 < rules.len() => index + 1,
        "down" => return Err("这条规则已经在列表底部".to_string()),
        _ => return Err("不支持的移动方向".to_string()),
    };
    rules.swap(index, target);
    write_routing_rules(&root, &routing_id, &rules)?;
    build_routing_view(&root)
}

#[tauri::command]
pub async fn set_routing_rule_enabled(
    config_path: String,
    routing_id: String,
    index: usize,
    enabled: bool,
) -> Result<RoutingView, String> {
    tauri::async_runtime::spawn_blocking(move || {
        set_routing_rule_enabled_blocking(config_path, routing_id, index, enabled)
    })
    .await
    .map_err(|e| format!("切换规则状态失败：{e}"))?
}

pub(super) fn set_routing_rule_enabled_blocking(
    config_path: String,
    routing_id: String,
    index: usize,
    enabled: bool,
) -> Result<RoutingView, String> {
    let root = normalize_v2rayn_dir(&config_path);
    let (active_id, _name, mut rules) = read_active_routing(&root)?;
    if active_id != routing_id {
        return Err("活动路由配置已变化，请重新读取路由规则后再操作".to_string());
    }
    let changed = {
        let rule = rules
            .get_mut(index)
            .ok_or_else(|| "规则位置已变化，请重新读取路由规则后再试".to_string())?;
        let obj = rule
            .as_object_mut()
            .ok_or_else(|| "路由规则不是 JSON 对象".to_string())?;
        let current = obj
            .get("Enabled")
            .map(|value| value_bool(Some(value)))
            .unwrap_or(true);
        if current != enabled {
            obj.insert("Enabled".to_string(), Value::Bool(enabled));
            true
        } else {
            false
        }
    };
    if changed {
        write_routing_rules(&root, &routing_id, &rules)?;
    }
    build_routing_view(&root)
}

#[tauri::command]
pub async fn update_routing_rule(
    config_path: String,
    routing_id: String,
    index: usize,
    rule: RoutingRulePatch,
) -> Result<RoutingView, String> {
    tauri::async_runtime::spawn_blocking(move || {
        update_routing_rule_blocking(config_path, routing_id, index, rule)
    })
    .await
    .map_err(|e| format!("保存规则修改失败：{e}"))?
}

pub(super) fn update_routing_rule_blocking(
    config_path: String,
    routing_id: String,
    index: usize,
    patch: RoutingRulePatch,
) -> Result<RoutingView, String> {
    let root = normalize_v2rayn_dir(&config_path);
    let (active_id, _name, mut rules) = read_active_routing(&root)?;
    if active_id != routing_id {
        return Err("活动路由配置已变化，请重新读取路由规则后再操作".to_string());
    }
    {
        let rule = rules
            .get_mut(index)
            .ok_or_else(|| "规则位置已变化，请重新读取路由规则后再试".to_string())?;
        apply_rule_patch(rule, &patch)?;
    }
    write_routing_rules(&root, &routing_id, &rules)?;
    build_routing_view(&root)
}

