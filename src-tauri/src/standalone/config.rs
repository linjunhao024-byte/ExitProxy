use super::*;

pub(super) fn warnings_push_once(warnings: &mut Vec<String>, message: String) {
    if !warnings.iter().any(|w| w == &message) {
        warnings.push(message);
    }
}

pub(super) fn split_host_port(input: &str, default_port: u16) -> (String, u16) {
    let s = input.trim();
    if s.starts_with('[') {
        if let Some(end) = s.find(']') {
            let host = s[1..end].to_string();
            let rest = s[end + 1..].trim_start_matches(':');
            let port = rest.parse::<u16>().unwrap_or(default_port);
            return (host, port);
        }
    }
    if s.parse::<IpAddr>().is_ok() {
        return (s.to_string(), default_port);
    }
    if let Some((h, p)) = s.rsplit_once(':') {
        if let Ok(port) = p.parse::<u16>() {
            return (h.to_string(), port);
        }
    }
    (s.to_string(), default_port)
}

pub(super) fn dns_server_value(raw: &str, tag: &str, detour: Option<&str>, resolver: Option<&str>) -> Value {
    let s = raw.trim();
    if s.is_empty() || s.eq_ignore_ascii_case("local") || s.eq_ignore_ascii_case("system") {
        return json!({"type": "local", "tag": tag});
    }
    let (scheme, rest) = if let Some(v) = s.strip_prefix("https://") {
        ("https", v)
    } else if let Some(v) = s.strip_prefix("http://") {
        ("http", v)
    } else if let Some(v) = s.strip_prefix("tls://") {
        ("tls", v)
    } else if let Some(v) = s.strip_prefix("quic://") {
        ("quic", v)
    } else {
        ("udp", s.strip_prefix("udp://").unwrap_or(s))
    };
    if scheme == "udp" {
        let (host, port) = split_host_port(rest, 53);
        let mut m = Map::new();
        m.insert("type".into(), Value::String("udp".into()));
        m.insert("tag".into(), Value::String(tag.into()));
        m.insert("server".into(), Value::String(host));
        if port != 53 {
            m.insert("server_port".into(), Value::Number(port.into()));
        }
        return Value::Object(m);
    }
    let (hostport, path) = match rest.find('/') {
        Some(i) => (&rest[..i], Some(rest[i..].to_string())),
        None => (rest, None),
    };
    let default_port = if scheme == "http" { 80 } else if scheme == "quic" { 853 } else if scheme == "tls" { 853 } else { 443 };
    let (host, port) = split_host_port(hostport, default_port);
    let mut m = Map::new();
    m.insert("type".into(), Value::String(scheme.to_string()));
    m.insert("tag".into(), Value::String(tag.into()));
    m.insert("server".into(), Value::String(host.clone()));
    if port != default_port {
        m.insert("server_port".into(), Value::Number(port.into()));
    }
    if matches!(scheme, "https" | "http") {
        m.insert("path".into(), Value::String(path.unwrap_or_else(|| "/dns-query".to_string())));
    }
    if let Some(d) = detour {
        m.insert("detour".into(), Value::String(d.to_string()));
    }
    if host.parse::<IpAddr>().is_err() {
        if let Some(r) = resolver {
            m.insert("domain_resolver".into(), Value::String(r.to_string()));
        }
    }
    Value::Object(m)
}

pub(super) fn add_domain_conditions(entries: &[String], rulesets: &HashMap<String, PathBuf>, warnings: &mut Vec<String>, map: &mut Map<String, Value>) {
    let mut suffix = Vec::new();
    let mut exact = Vec::new();
    let mut keyword = Vec::new();
    let mut regex = Vec::new();
    let mut rs_tags = Vec::new();
    for raw in entries {
        let s = raw.trim();
        if s.is_empty() { continue; }
        if let Some(v) = s.strip_prefix("domain:") {
            if !v.is_empty() { suffix.push(v.to_string()); }
        } else if let Some(v) = s.strip_prefix("full:") {
            if !v.is_empty() { exact.push(v.to_string()); }
        } else if let Some(v) = s.strip_prefix("keyword:") {
            if !v.is_empty() { keyword.push(v.to_string()); }
        } else if let Some(v) = s.strip_prefix("regexp:") {
            if !v.is_empty() { regex.push(v.to_string()); }
        } else if let Some(v) = s.strip_prefix("geosite:") {
            let tag = format!("geosite-{v}");
            if rulesets.contains_key(&tag) {
                if !rs_tags.contains(&tag) { rs_tags.push(tag); }
            } else {
                warnings_push_once(warnings, format!("规则集 {tag} 不存在，已跳过"));
            }
        } else if s.starts_with("geosite-") {
            if rulesets.contains_key(s) {
                if !rs_tags.contains(&s.to_string()) { rs_tags.push(s.to_string()); }
            } else {
                warnings_push_once(warnings, format!("规则集 {s} 不存在，已跳过"));
            }
        } else {
            suffix.push(s.trim_start_matches('.').to_string());
        }
    }
    if !suffix.is_empty() {
        map.insert("domain_suffix".into(), Value::Array(suffix.into_iter().map(Value::String).collect()));
    }
    if !exact.is_empty() {
        map.insert("domain".into(), Value::Array(exact.into_iter().map(Value::String).collect()));
    }
    if !keyword.is_empty() {
        map.insert("domain_keyword".into(), Value::Array(keyword.into_iter().map(Value::String).collect()));
    }
    if !regex.is_empty() {
        map.insert("domain_regex".into(), Value::Array(regex.into_iter().map(Value::String).collect()));
    }
    if !rs_tags.is_empty() {
        map.insert("rule_set".into(), Value::Array(rs_tags.into_iter().map(Value::String).collect()));
    }
}

pub(super) fn add_ip_conditions(entries: &[String], rulesets: &HashMap<String, PathBuf>, warnings: &mut Vec<String>, map: &mut Map<String, Value>) {
    let mut cidrs = Vec::new();
    let mut rs_tags = Vec::new();
    let mut private = false;
    for raw in entries {
        let s = raw.trim();
        if s.is_empty() { continue; }
        if let Some(v) = s.strip_prefix("geoip:") {
            if v == "private" {
                private = true;
            } else {
                let tag = format!("geoip-{v}");
                if rulesets.contains_key(&tag) {
                    if !rs_tags.contains(&tag) { rs_tags.push(tag); }
                } else {
                    warnings_push_once(warnings, format!("规则集 {tag} 不存在，已跳过"));
                }
            }
        } else if s.starts_with("geoip-") {
            if rulesets.contains_key(s) {
                if !rs_tags.contains(&s.to_string()) { rs_tags.push(s.to_string()); }
            } else {
                warnings_push_once(warnings, format!("规则集 {s} 不存在，已跳过"));
            }
        } else {
            cidrs.push(s.to_string());
        }
    }
    if private { map.insert("ip_is_private".into(), Value::Bool(true)); }
    if !cidrs.is_empty() { map.insert("ip_cidr".into(), Value::Array(cidrs.into_iter().map(Value::String).collect())); }
    if !rs_tags.is_empty() {
        let existing = map.get("rule_set").and_then(|v| v.as_array()).cloned().unwrap_or_default();
        let mut out = existing;
        for tag in rs_tags {
            if !out.iter().any(|v| v.as_str() == Some(&tag)) {
                out.push(Value::String(tag));
            }
        }
        map.insert("rule_set".into(), Value::Array(out));
    }
}

pub(super) fn add_ports(rule: &StandaloneRule, map: &mut Map<String, Value>) {
    let mut ports = Vec::new();
    let mut ranges = Vec::new();
    for token in rule.ports.split(|c| c == ',' || c == ' ' || c == ';').map(|s| s.trim()).filter(|s| !s.is_empty()) {
        if let Ok(port) = token.parse::<u16>() {
            if !ports.contains(&port) { ports.push(port); }
        } else if let Some((a, b)) = token.split_once('-') {
            if let (Ok(pa), Ok(pb)) = (a.trim().parse::<u16>(), b.trim().parse::<u16>()) {
                if pa <= pb { ranges.push(format!("{pa}:{pb}")); }
            }
        }
    }
    if !ports.is_empty() {
        map.insert("port".into(), Value::Array(ports.into_iter().map(|p| Value::Number(p.into())).collect()));
    }
    if !ranges.is_empty() {
        map.insert("port_range".into(), Value::Array(ranges.into_iter().map(Value::String).collect()));
    }
}

pub(super) fn build_singbox_outbound(node: &StandaloneNode) -> Result<Value, String> {
    build_singbox_outbound_tagged(node, "proxy")
}

pub(super) fn build_singbox_outbound_tagged(node: &StandaloneNode, tag: &str) -> Result<Value, String> {
    let protocol = node.protocol.trim().to_lowercase();
    if node.address.trim().is_empty() || node.port == 0 {
        return Err("节点地址或端口无效".to_string());
    }
    if node.secret.trim().is_empty() {
        return Err("节点凭证为空".to_string());
    }
    let mut out = Map::new();
    out.insert("tag".into(), Value::String(tag.to_string()));
    out.insert("server".into(), Value::String(node.address.trim().to_string()));
    out.insert("server_port".into(), Value::Number(node.port.into()));
    match protocol.as_str() {
        "vless" => {
            out.insert("type".into(), Value::String("vless".into()));
            out.insert("uuid".into(), Value::String(node.secret.trim().to_string()));
            if !node.flow.trim().is_empty() {
                out.insert("flow".into(), Value::String(node.flow.trim().to_string()));
            }
            out.insert("packet_encoding".into(), Value::String("xudp".into()));
        }
        "vmess" => {
            out.insert("type".into(), Value::String("vmess".into()));
            out.insert("uuid".into(), Value::String(node.secret.trim().to_string()));
            out.insert("security".into(), Value::String(if node.vmess_security.trim().is_empty() { "auto".into() } else { node.vmess_security.trim().to_string() }));
            out.insert("alter_id".into(), Value::Number(node.alter_id.into()));
        }
        "trojan" => {
            out.insert("type".into(), Value::String("trojan".into()));
            out.insert("password".into(), Value::String(node.secret.trim().to_string()));
        }
        "shadowsocks" | "ss" => {
            out.insert("type".into(), Value::String("shadowsocks".into()));
            out.insert("method".into(), Value::String(if node.ss_method.trim().is_empty() { "aes-128-gcm".into() } else { node.ss_method.trim().to_string() }));
            out.insert("password".into(), Value::String(node.secret.trim().to_string()));
        }
        "hysteria2" | "hy2" => {
            out.insert("type".into(), Value::String("hysteria2".into()));
            out.insert("password".into(), Value::String(node.secret.trim().to_string()));
            let obfs = node.obfs_type.trim().to_lowercase();
            if !obfs.is_empty() && obfs != "none" {
                if node.obfs_password.trim().is_empty() {
                    return Err("Hysteria2 混淆已启用但缺少混淆密码".to_string());
                }
                out.insert("obfs".into(), json!({"type": obfs, "password": node.obfs_password.trim()}));
            }
        }
        "tuic" => {
            if node.tuic_password.trim().is_empty() {
                return Err("TUIC 节点缺少密码".to_string());
            }
            out.insert("type".into(), Value::String("tuic".into()));
            out.insert("uuid".into(), Value::String(node.secret.trim().to_string()));
            out.insert("password".into(), Value::String(node.tuic_password.trim().to_string()));
            out.insert("congestion_control".into(), Value::String("bbr".into()));
            out.insert("udp_relay_mode".into(), Value::String("native".into()));
        }
        "anytls" => {
            out.insert("type".into(), Value::String("anytls".into()));
            out.insert("password".into(), Value::String(node.secret.trim().to_string()));
        }
        _ => return Err(format!("{protocol} 协议暂不支持独立内核输出")),
    }
    let security = node.security.trim().to_lowercase();
    let legacy_tls = matches!(protocol.as_str(), "vless" | "vmess" | "trojan");
    let always_tls = matches!(protocol.as_str(), "hysteria2" | "hy2" | "tuic" | "anytls");
    let tls_enabled = always_tls || (legacy_tls && (security == "tls" || security == "reality"));
    if tls_enabled {
        let mut tls = Map::new();
        tls.insert("enabled".into(), Value::Bool(true));
        let server_name = if node.sni.trim().is_empty() { node.address.trim().to_string() } else { node.sni.trim().to_string() };
        tls.insert("server_name".into(), Value::String(server_name));
        let fp = if node.fingerprint.trim().is_empty() { "chrome".to_string() } else { node.fingerprint.trim().to_string() };
        if legacy_tls || protocol == "anytls" {
            tls.insert("utls".into(), json!({"enabled": true, "fingerprint": fp}));
        }
        if legacy_tls && security == "reality" {
            if node.public_key.trim().is_empty() {
                return Err("Reality 节点缺少 Public Key".to_string());
            }
            let mut reality = Map::new();
            reality.insert("enabled".into(), Value::Bool(true));
            reality.insert("public_key".into(), Value::String(node.public_key.trim().to_string()));
            reality.insert("short_id".into(), Value::String(node.short_id.trim().to_string()));
            tls.insert("reality".into(), Value::Object(reality));
        } else {
            if node.allow_insecure {
                tls.insert("insecure".into(), Value::Bool(true));
            }
            let alpn = node.alpn.split(',').map(|s| s.trim()).filter(|s| !s.is_empty()).map(|s| Value::String(s.to_string())).collect::<Vec<_>>();
            if !alpn.is_empty() {
                tls.insert("alpn".into(), Value::Array(alpn));
            }
        }
        out.insert("tls".into(), Value::Object(tls));
    }
    if !legacy_tls {
        return Ok(Value::Object(out));
    }
    let net = node.network.trim().to_lowercase();
    let path = if node.transport_path.trim().is_empty() { "/".to_string() } else { node.transport_path.trim().to_string() };
    let mut headers = Map::new();
    if !node.transport_host.trim().is_empty() {
        headers.insert("Host".into(), Value::String(node.transport_host.trim().to_string()));
    }
    match net.as_str() {
        "ws" | "websocket" => {
            let mut t = Map::new();
            t.insert("type".into(), Value::String("ws".into()));
            t.insert("path".into(), Value::String(path));
            if !headers.is_empty() { t.insert("headers".into(), Value::Object(headers)); }
            out.insert("transport".into(), Value::Object(t));
        }
        "grpc" => {
            let mut t = Map::new();
            t.insert("type".into(), Value::String("grpc".into()));
            t.insert("service_name".into(), Value::String(node.transport_path.trim().to_string()));
            out.insert("transport".into(), Value::Object(t));
        }
        "httpupgrade" => {
            let mut t = Map::new();
            t.insert("type".into(), Value::String("httpupgrade".into()));
            t.insert("path".into(), Value::String(path));
            if !headers.is_empty() { t.insert("headers".into(), Value::Object(headers)); }
            out.insert("transport".into(), Value::Object(t));
        }
        "http" => {
            let mut t = Map::new();
            t.insert("type".into(), Value::String("http".into()));
            t.insert("path".into(), Value::String(path));
            if !headers.is_empty() { t.insert("headers".into(), Value::Object(headers)); }
            out.insert("transport".into(), Value::Object(t));
        }
        _ => {}
    }
    Ok(Value::Object(out))
}

pub(super) fn build_singbox_config(store: &StandaloneStore, data_root: &Path) -> Result<(Value, Vec<String>), String> {
    let active_node = store
        .nodes
        .iter()
        .find(|n| n.id == store.active_node_id)
        .or_else(|| store.nodes.first())
        .ok_or_else(|| "没有可用节点".to_string())?;
    let rulesets = available_rulesets(data_root);
    let mut warnings = Vec::new();
    let mut outbounds: Vec<Value> = Vec::new();
    let mut node_tags: HashMap<String, String> = HashMap::new();
    let active_tag = "proxy".to_string();
    for (idx, node) in store.nodes.iter().enumerate() {
        let tag = if node.id == active_node.id { active_tag.clone() } else { format!("node-{}", idx + 1) };
        node_tags.insert(node.id.clone(), tag.clone());
        match build_singbox_outbound_tagged(node, &tag) {
            Ok(v) => outbounds.push(v),
            Err(e) => warnings_push_once(&mut warnings, format!("sing-box 跳过节点 {}：{e}", node.remarks)),
        }
    }
    let groups = effective_proxy_groups(store);
    let mut group_tags: HashMap<String, String> = HashMap::new();
    let mut group_names: HashMap<String, String> = HashMap::new();
    let mut used_group_names: HashSet<String> = HashSet::new();
    for (idx, g) in groups.iter().enumerate() {
        let base = if g.name.trim().is_empty() { format!("Group {}", idx + 1) } else { g.name.trim().to_string() };
        let mut gname = base.clone();
        let mut n = 2;
        while used_group_names.contains(&gname) {
            gname = format!("{base} {n}");
            n += 1;
        }
        used_group_names.insert(gname.clone());
        group_tags.insert(g.id.clone(), format!("group-{}", idx + 1));
        group_names.insert(g.id.clone(), gname);
    }
    let mut supported_group_ids: HashSet<String> = HashSet::new();
    for g in &groups {
        let kind_raw = g.kind.trim().to_ascii_lowercase();
        let kind = match kind_raw.as_str() {
            "select" | "url-test" | "urltest" => if kind_raw == "urltest" { "url-test".to_string() } else { kind_raw.clone() },
            other => {
                warnings_push_once(&mut warnings, format!("sing-box 策略组 {} 的类型 {other} 暂不支持，已跳过（可用 select / url-test）", g.name));
                continue;
            }
        };
        let mut resolved: Vec<String> = Vec::new();
        for token in &g.members {
            let token = token.trim();
            let target: Option<String> = if token == "DIRECT" || token.eq_ignore_ascii_case("direct") {
                Some("direct".to_string())
            } else if token == "REJECT" || token.eq_ignore_ascii_case("reject") {
                warnings_push_once(&mut warnings, format!("sing-box 策略组 {} 的 REJECT 成员已忽略", g.name));
                None
            } else if let Some(id) = token.strip_prefix("node:") {
                node_tags.get(id).cloned()
            } else if let Some(id) = token.strip_prefix("group:") {
                if id == g.id { None } else { group_tags.get(id).cloned() }
            } else if let Some(name) = token.strip_prefix("name:") {
                store.nodes.iter().find(|n| n.remarks.trim() == name).and_then(|n| node_tags.get(&n.id).cloned()).or_else(|| group_names.iter().find(|(_, v)| v.as_str() == name).and_then(|(id, _)| group_tags.get(id).cloned()))
            } else {
                None
            };
            if let Some(t) = target {
                if !resolved.contains(&t) {
                    resolved.push(t);
                }
            }
        }
        if resolved.is_empty() {
            warnings_push_once(&mut warnings, format!("sing-box 策略组 {} 没有可用成员，已跳过", g.name));
            continue;
        }
        supported_group_ids.insert(g.id.clone());
        let tag = group_tags.get(&g.id).cloned().unwrap_or_else(|| format!("group-{}", g.id));
        let mut obj = Map::new();
        obj.insert("tag".into(), Value::String(tag));
        if kind == "url-test" {
            obj.insert("type".into(), Value::String("urltest".into()));
            let url = if g.url.trim().is_empty() { "https://www.gstatic.com/generate_204" } else { g.url.trim() };
            obj.insert("url".into(), Value::String(url.to_string()));
            obj.insert("interval".into(), Value::String(format!("{}s", g.interval.max(1))));
            obj.insert("tolerance".into(), Value::Number(g.tolerance.into()));
        } else {
            obj.insert("type".into(), Value::String("selector".into()));
        }
        obj.insert("outbounds".into(), Value::Array(resolved.into_iter().map(Value::String).collect()));
        outbounds.push(Value::Object(obj));
    }
    let primary_tag = groups
        .iter()
        .find(|g| supported_group_ids.contains(&g.id) && g.name.trim().eq_ignore_ascii_case("PROXY"))
        .or_else(|| groups.iter().find(|g| supported_group_ids.contains(&g.id)))
        .and_then(|g| group_tags.get(&g.id).cloned())
        .unwrap_or_else(|| active_tag.clone());
    outbounds.push(json!({"type": "direct", "tag": "direct"}));
    let proxy_port = store.inbound.proxy_port.max(1);
    let clash_port = store.inbound.clash_port;
    let mut inbounds = vec![json!({
        "type": "mixed",
        "tag": "mixed-in",
        "listen": if store.inbound.allow_lan { "0.0.0.0" } else { "127.0.0.1" },
        "listen_port": proxy_port
    })];
    if store.tun.enabled {
        let addr = if store.tun.address.trim().is_empty() { DEFAULT_TUN_ADDR } else { store.tun.address.trim() };
        let iface = if store.tun.interface_name.trim().is_empty() { DEFAULT_TUN_NAME } else { store.tun.interface_name.trim() };
        inbounds.push(json!({
            "type": "tun",
            "tag": "tun-in",
            "interface_name": iface,
            "address": [addr],
            "mtu": store.tun.mtu.clamp(1280, 9000),
            "auto_route": store.tun.auto_route,
            "strict_route": store.tun.strict_route,
            "route_exclude_address": TUN_ROUTE_EXCLUDE,
            "stack": if store.tun.stack.trim().is_empty() { "gvisor" } else { store.tun.stack.trim() }
        }));
    }
    let mut servers = Vec::new();
    let bootstrap_raw = if store.dns.bootstrap_dns.trim().is_empty() { "local" } else { store.dns.bootstrap_dns.trim() };
    servers.push(dns_server_value(bootstrap_raw, "bootstrap-dns", None, None));
    let direct_raw = if store.dns.direct_dns.trim().is_empty() { "local" } else { store.dns.direct_dns.trim() };
    servers.push(dns_server_value(direct_raw, "direct-dns", None, Some("bootstrap-dns")));
    let remote_raw = if store.dns.remote_dns.trim().is_empty() { "https://cloudflare-dns.com/dns-query" } else { store.dns.remote_dns.trim() };
    servers.push(dns_server_value(remote_raw, "remote-dns", Some(primary_tag.as_str()), Some("bootstrap-dns")));
    let mut dns_rules = Vec::new();
    let mut route_rules = Vec::new();
    if store.tun.enabled {
        route_rules.push(json!({"action": "sniff"}));
        route_rules.push(json!({"protocol": "dns", "action": "hijack-dns"}));
        route_rules.push(json!({"port": 53, "action": "hijack-dns"}));
    } else {
        route_rules.push(json!({"action": "sniff"}));
    }
    for rule in &store.rules {
        if !rule.enabled { continue; }
        if !rule.domains.is_empty() && rule.outbound != "block" {
            let mut dns_map = Map::new();
            add_domain_conditions(&rule.domains, &rulesets, &mut warnings, &mut dns_map);
            if !dns_map.is_empty() {
                dns_map.insert("server".into(), Value::String(if rule.outbound == "direct" { "direct-dns".into() } else { "remote-dns".into() }));
                dns_rules.push(Value::Object(dns_map));
            }
        }
        let mut m = Map::new();
        add_domain_conditions(&rule.domains, &rulesets, &mut warnings, &mut m);
        add_ip_conditions(&rule.ips, &rulesets, &mut warnings, &mut m);
        add_ports(rule, &mut m);
        let mut nets = rule.networks.iter().map(|s| s.trim().to_lowercase()).filter(|s| s == "tcp" || s == "udp").collect::<Vec<_>>();
        nets.sort();
        nets.dedup();
        if !nets.is_empty() {
            m.insert("network".into(), Value::Array(nets.into_iter().map(Value::String).collect()));
        }
        let procs = rule.processes.iter().map(|s| s.trim()).filter(|s| !s.is_empty()).map(|s| Value::String(s.to_string())).collect::<Vec<_>>();
        if !procs.is_empty() {
            m.insert("process_path".into(), Value::Array(procs));
        }
        if !m.is_empty() {
            if rule.outbound == "block" {
                m.insert("action".into(), Value::String("reject".into()));
            } else {
                let target = if rule.outbound == "direct" {
                    "direct".to_string()
                } else if !rule.group_id.trim().is_empty() {
                    if supported_group_ids.contains(rule.group_id.trim()) {
                        group_tags.get(rule.group_id.trim()).cloned().unwrap_or_else(|| primary_tag.clone())
                    } else {
                        warnings_push_once(&mut warnings, format!("sing-box 规则 {} 引用的策略组不受支持，已回退到主策略组", rule.remarks));
                        primary_tag.clone()
                    }
                } else {
                    primary_tag.clone()
                };
                m.insert("outbound".into(), Value::String(target));
            }
            route_rules.push(Value::Object(m));
        }
    }
    dns_rules.push(json!({"server": "remote-dns"}));
    let mut referenced: Vec<String> = Vec::new();
    for r in route_rules.iter().chain(dns_rules.iter()) {
        if let Some(arr) = r.get("rule_set").and_then(|v| v.as_array()) {
            for item in arr {
                if let Some(tag) = item.as_str() {
                    if !referenced.contains(&tag.to_string()) {
                        referenced.push(tag.to_string());
                    }
                }
            }
        }
    }
    let rule_sets = referenced
        .iter()
        .filter_map(|tag| rulesets.get(tag).map(|path| json!({
            "tag": tag,
            "type": "local",
            "format": "binary",
            "path": path.to_string_lossy().to_string()
        })))
        .collect::<Vec<_>>();
    let final_outbound = if store.final_outbound == "direct" { "direct".to_string() } else { primary_tag.clone() };
    let mut route = Map::new();
    route.insert("auto_detect_interface".into(), Value::Bool(true));
    route.insert("default_domain_resolver".into(), json!({"server": "direct-dns"}));
    route.insert("rules".into(), Value::Array(route_rules));
    route.insert("final".into(), Value::String(final_outbound));
    if !rule_sets.is_empty() {
        route.insert("rule_set".into(), Value::Array(rule_sets));
    }
    let mut cfg = json!({
        "log": {"level": "info", "timestamp": true},
        "dns": {"servers": servers, "rules": dns_rules, "final": "remote-dns"},
        "inbounds": inbounds,
        "outbounds": outbounds,
        "route": Value::Object(route)
    });
    if clash_port > 0 || store.dns.fake_ip {
        let mut exp = Map::new();
        if store.dns.fake_ip {
            let cache = runtime_dir(data_root).join("cache.db");
            exp.insert("cache_file".into(), json!({"enabled": true, "path": cache.to_string_lossy().to_string(), "store_fakeip": true}));
        }
        if clash_port > 0 {
            exp.insert("clash_api".into(), json!({"external_controller": format!("127.0.0.1:{clash_port}")}));
        }
        cfg.as_object_mut().unwrap().insert("experimental".into(), Value::Object(exp));
    }
    Ok((cfg, warnings))
}

pub(super) fn standalone_node_to_profile(node: &StandaloneNode) -> Result<ProfileRow, String> {
    let config_type = match node.protocol.trim().to_lowercase().as_str() {
        "vless" => 5,
        "vmess" => 1,
        "trojan" => 6,
        "shadowsocks" | "ss" => 3,
        other => return Err(format!("Xray 适配不支持协议：{other}")),
    };
    let proto_extra = json!({
        "Flow": node.flow,
        "VlessEncryption": if node.encryption.trim().is_empty() { "none" } else { node.encryption.trim() },
        "VmessSecurity": if node.vmess_security.trim().is_empty() { "auto" } else { node.vmess_security.trim() },
        "SsMethod": if node.ss_method.trim().is_empty() { "aes-128-gcm" } else { node.ss_method.trim() },
        "AlterId": node.alter_id.to_string()
    })
    .to_string();
    let transport_extra = json!({
        "Host": node.transport_host,
        "Path": node.transport_path,
        "XhttpMode": "auto"
    })
    .to_string();
    Ok(ProfileRow {
        id: node.id.clone(),
        config_type,
        remarks: node.remarks.clone(),
        address: node.address.clone(),
        port: node.port,
        network: if node.network.trim().is_empty() { "raw".into() } else { node.network.clone() },
        stream_security: node.security.clone(),
        sni: node.sni.clone(),
        flow: node.flow.clone(),
        password: node.secret.clone(),
        username: String::new(),
        fingerprint: node.fingerprint.clone(),
        public_key: node.public_key.clone(),
        short_id: node.short_id.clone(),
        spider_x: node.spider_x.clone(),
        mldsa65_verify: node.mldsa65_verify.clone(),
        proto_extra,
        transport_extra,
        subid: node.sub_id.clone(),
        request_host: node.transport_host.clone(),
        path: node.transport_path.clone(),
        allow_insecure: if node.allow_insecure { "true".into() } else { "false".into() },
        alpn: node.alpn.clone(),
        ech_config_list: node.ech_config_list.clone(),
        verify_peer_cert_by_name: node.verify_peer_cert_by_name.clone(),
        sort_order: node.sort_order,
    })
}

pub(super) fn build_xray_config(store: &StandaloneStore, _data_root: &Path) -> Result<(Value, Vec<String>), String> {
    let node = store
        .nodes
        .iter()
        .find(|n| n.id == store.active_node_id)
        .or_else(|| store.nodes.first())
        .ok_or_else(|| "没有可用节点".to_string())?;
    let row = standalone_node_to_profile(node)?;
    let proxy_out = build_outbound(&row)?;
    let mut warnings = Vec::new();
    if store.tun.enabled {
        warnings.push("Xray 适配当前仅生成 本地代理 + 系统代理，不包含 TUN 入站".to_string());
    }
    if store.dns.fake_ip {
        warnings.push("Xray 适配忽略 FakeIP 设置".to_string());
    }
    let proxy_port = store.inbound.proxy_port.max(1);
    let inbound = json!({
        "tag": "mixed-in",
        "port": proxy_port,
        "listen": if store.inbound.allow_lan { "0.0.0.0" } else { "127.0.0.1" },
        "protocol": "mixed",
        "sniffing": {"enabled": true, "destOverride": ["http", "tls"], "routeOnly": false},
        "settings": {"auth": "noauth", "udp": true, "allowTransparent": false}
    });
    let mut routing_rules = Vec::new();
    for rule in &store.rules {
        if !rule.enabled { continue; }
        let mut obj = Map::new();
        if !rule.domains.is_empty() {
            obj.insert("domain".into(), Value::Array(rule.domains.iter().map(|s| Value::String(s.clone())).collect()));
        }
        if !rule.ips.is_empty() {
            obj.insert("ip".into(), Value::Array(rule.ips.iter().map(|s| Value::String(s.clone())).collect()));
        }
        if !rule.ports.trim().is_empty() {
            obj.insert("port".into(), Value::String(rule.ports.trim().to_string()));
        }
        let nets = rule.networks.iter().map(|s| s.trim().to_lowercase()).filter(|s| s == "tcp" || s == "udp").collect::<Vec<_>>();
        if !nets.is_empty() {
            obj.insert("network".into(), Value::String(nets.join(",")));
        }
        if !rule.processes.is_empty() {
            obj.insert("process".into(), Value::Array(rule.processes.iter().map(|s| Value::String(s.clone())).collect()));
        }
        if obj.is_empty() { continue; }
        obj.insert("outboundTag".into(), Value::String(match rule.outbound.as_str() {
            "direct" => "direct".into(),
            "block" => "block".into(),
            _ => "proxy".into(),
        }));
        routing_rules.push(Value::Object(obj));
    }
    let direct_raw = if store.dns.direct_dns.trim().is_empty() { "local" } else { store.dns.direct_dns.trim() };
    let direct_dns = if direct_raw.eq_ignore_ascii_case("local") || direct_raw.eq_ignore_ascii_case("system") {
        "localhost".to_string()
    } else {
        direct_raw.to_string()
    };
    let remote_dns = if store.dns.remote_dns.trim().is_empty() { "https://cloudflare-dns.com/dns-query".to_string() } else { store.dns.remote_dns.trim().to_string() };
    let mut direct_domains = Vec::new();
    let mut remote_domains = Vec::new();
    for rule in &store.rules {
        if !rule.enabled { continue; }
        match rule.outbound.as_str() {
            "direct" => direct_domains.extend(rule.domains.iter().cloned()),
            "proxy" => remote_domains.extend(rule.domains.iter().cloned()),
            _ => {}
        }
    }
    let mut dns_servers = Vec::new();
    if !direct_domains.is_empty() {
        dns_servers.push(json!({"address": direct_dns.clone(), "domains": direct_domains, "skipFallback": true, "finalQuery": true, "tag": "direct-dns"}));
    }
    if !remote_domains.is_empty() {
        dns_servers.push(json!({"address": remote_dns.clone(), "domains": remote_domains, "skipFallback": true, "finalQuery": true, "tag": "remote-dns"}));
    }
    dns_servers.push(json!(remote_dns));
    let domain_strategy = match store.domain_strategy.as_str() {
        "IPIfNonMatch" | "IPOnDemand" | "AsIs" => store.domain_strategy.clone(),
        _ => "AsIs".to_string(),
    };
    let config = json!({
        "log": {"loglevel": "info"},
        "dns": {"servers": dns_servers, "disableFallbackIfMatch": true, "tag": "dns-module"},
        "inbounds": [inbound],
        "outbounds": [
            proxy_out,
            {"tag": "direct", "protocol": "freedom"},
            {"tag": "block", "protocol": "blackhole"}
        ],
        "routing": {"domainStrategy": domain_strategy, "rules": routing_rules}
    });
    Ok((config, warnings))
}

// ── Mihomo (Clash Meta) adapter ─────────────────────────────────────────────

pub(super) fn json_text_value(v: Option<&Value>) -> String {
    match v {
        Some(Value::String(s)) => s.trim().to_string(),
        Some(Value::Number(n)) => n.to_string(),
        Some(Value::Bool(b)) => b.to_string(),
        _ => String::new(),
    }
}

pub(super) fn clash_proxy_names(store: &StandaloneStore, groups: &[StandaloneProxyGroup]) -> (HashMap<String, String>, HashMap<String, String>) {
    let mut used: HashSet<String> = ["DIRECT", "REJECT", "REJECT-DROP", "PASS", "GLOBAL"].iter().map(|s| s.to_string()).collect();
    let mut node_names = HashMap::new();
    for node in &store.nodes {
        let raw = if node.remarks.trim().is_empty() {
            format!("{}:{}", node.address, node.port)
        } else {
            node.remarks.trim().to_string()
        };
        let base = raw.replace([',', '\n', '\r'], " ");
        let base = if base.trim().is_empty() { "Node".to_string() } else { base.trim().to_string() };
        let mut name = base.clone();
        let mut i = 2;
        while used.contains(&name) {
            name = format!("{base} #{i}");
            i += 1;
        }
        used.insert(name.clone());
        node_names.insert(node.id.clone(), name);
    }
    let mut group_names = HashMap::new();
    for group in groups {
        let raw = group.name.trim().replace([',', '\n', '\r'], " ");
        let base = if raw.trim().is_empty() { "Group".to_string() } else { raw.trim().to_string() };
        let mut name = base.clone();
        let mut i = 2;
        while used.contains(&name) {
            name = format!("{base} #{i}");
            i += 1;
        }
        used.insert(name.clone());
        group_names.insert(group.id.clone(), name);
    }
    (node_names, group_names)
}

pub(super) fn clash_transport_fields(node: &StandaloneNode, m: &mut Map<String, Value>) {
    let raw_net = node.network.trim().to_ascii_lowercase();
    let (network, http_upgrade) = match raw_net.as_str() {
        "ws" | "websocket" => ("ws", false),
        "httpupgrade" => ("ws", true),
        "grpc" => ("grpc", false),
        "http" | "h2" => ("http", false),
        _ => ("tcp", false),
    };
    m.insert("network".into(), Value::String(network.into()));
    match network {
        "ws" => {
            let mut ws = Map::new();
            let path = if node.transport_path.trim().is_empty() { "/" } else { node.transport_path.trim() };
            ws.insert("path".into(), Value::String(path.into()));
            if !node.transport_host.trim().is_empty() {
                ws.insert("headers".into(), json!({"Host": node.transport_host.trim()}));
            }
            if http_upgrade {
                ws.insert("v2ray-http-upgrade".into(), Value::Bool(true));
            }
            m.insert("ws-opts".into(), Value::Object(ws));
        }
        "grpc" => {
            let mut grpc = Map::new();
            grpc.insert("grpc-service-name".into(), Value::String(node.transport_path.trim().to_string()));
            m.insert("grpc-opts".into(), Value::Object(grpc));
        }
        "http" => {
            let mut http = Map::new();
            let path = if node.transport_path.trim().is_empty() { "/".to_string() } else { node.transport_path.trim().to_string() };
            http.insert("path".into(), json!([path]));
            if !node.transport_host.trim().is_empty() {
                http.insert("headers".into(), json!({"Host": [node.transport_host.trim()]}));
            }
            m.insert("http-opts".into(), Value::Object(http));
        }
        _ => {}
    }
}

pub(super) fn clash_tls_fields(node: &StandaloneNode, reality: bool, m: &mut Map<String, Value>) {
    m.insert("tls".into(), Value::Bool(true));
    let sni = if node.sni.trim().is_empty() { node.address.trim() } else { node.sni.trim() };
    if !sni.is_empty() {
        m.insert("servername".into(), Value::String(sni.to_string()));
    }
    if node.allow_insecure {
        m.insert("skip-cert-verify".into(), Value::Bool(true));
    }
    let fp = if node.fingerprint.trim().is_empty() { "chrome" } else { node.fingerprint.trim() };
    if !fp.is_empty() {
        m.insert("client-fingerprint".into(), Value::String(fp.to_string()));
    }
    let alpn: Vec<String> = node.alpn.split(',').map(|s| s.trim().to_string()).filter(|s| !s.is_empty()).collect();
    if !alpn.is_empty() {
        m.insert("alpn".into(), json!(alpn));
    }
    if reality {
        let mut ro = Map::new();
        ro.insert("public-key".into(), Value::String(node.public_key.trim().to_string()));
        ro.insert("short-id".into(), Value::String(node.short_id.trim().to_string()));
        m.insert("reality-opts".into(), Value::Object(ro));
    }
}

pub(super) fn clash_proxy_value(node: &StandaloneNode, name: &str) -> Result<Value, String> {
    let mut m = Map::new();
    m.insert("name".into(), Value::String(name.to_string()));
    m.insert("server".into(), Value::String(node.address.trim().to_string()));
    m.insert("port".into(), json!(node.port));
    m.insert("udp".into(), Value::Bool(true));
    let proto = node.protocol.trim().to_ascii_lowercase();
    let security = node.security.trim().to_ascii_lowercase();
    let is_reality = security == "reality" || !node.public_key.trim().is_empty() && security.contains("reality");
    let is_tls = security == "tls" || is_reality;
    match proto.as_str() {
        "vless" => {
            m.insert("type".into(), Value::String("vless".into()));
            m.insert("uuid".into(), Value::String(node.secret.trim().to_string()));
            if !node.flow.trim().is_empty() {
                m.insert("flow".into(), Value::String(node.flow.trim().to_string()));
            }
            if !node.encryption.trim().is_empty() && !node.encryption.eq_ignore_ascii_case("none") {
                m.insert("encryption".into(), Value::String(node.encryption.trim().to_string()));
            }
            clash_transport_fields(node, &mut m);
            if is_tls {
                clash_tls_fields(node, is_reality, &mut m);
            }
        }
        "vmess" => {
            m.insert("type".into(), Value::String("vmess".into()));
            m.insert("uuid".into(), Value::String(node.secret.trim().to_string()));
            m.insert("alterId".into(), json!(node.alter_id));
            let cipher = if node.vmess_security.trim().is_empty() { "auto" } else { node.vmess_security.trim() };
            m.insert("cipher".into(), Value::String(cipher.to_string()));
            clash_transport_fields(node, &mut m);
            if is_tls {
                clash_tls_fields(node, false, &mut m);
            }
        }
        "trojan" => {
            m.insert("type".into(), Value::String("trojan".into()));
            m.insert("password".into(), Value::String(node.secret.trim().to_string()));
            let sni = if node.sni.trim().is_empty() { node.address.trim() } else { node.sni.trim() };
            if !sni.is_empty() {
                m.insert("sni".into(), Value::String(sni.to_string()));
            }
            if node.allow_insecure {
                m.insert("skip-cert-verify".into(), Value::Bool(true));
            }
            let raw_net = node.network.trim().to_ascii_lowercase();
            if raw_net != "http" && raw_net != "h2" {
                clash_transport_fields(node, &mut m);
            }
            let alpn: Vec<String> = node.alpn.split(',').map(|s| s.trim().to_string()).filter(|s| !s.is_empty()).collect();
            if !alpn.is_empty() {
                m.insert("alpn".into(), json!(alpn));
            }
        }
        "shadowsocks" | "ss" => {
            m.insert("type".into(), Value::String("ss".into()));
            let cipher = if node.ss_method.trim().is_empty() { "aes-128-gcm" } else { node.ss_method.trim() };
            m.insert("cipher".into(), Value::String(cipher.to_string()));
            m.insert("password".into(), Value::String(node.secret.trim().to_string()));
        }
        "hysteria2" | "hy2" => {
            m.insert("type".into(), Value::String("hysteria2".into()));
            m.insert("password".into(), Value::String(node.secret.trim().to_string()));
            let sni = if node.sni.trim().is_empty() { node.address.trim() } else { node.sni.trim() };
            if !sni.is_empty() {
                m.insert("sni".into(), Value::String(sni.to_string()));
            }
            if node.allow_insecure {
                m.insert("skip-cert-verify".into(), Value::Bool(true));
            }
            let alpn: Vec<String> = node.alpn.split(',').map(|s| s.trim().to_string()).filter(|s| !s.is_empty()).collect();
            if !alpn.is_empty() {
                m.insert("alpn".into(), json!(alpn));
            }
            let obfs = node.obfs_type.trim().to_lowercase();
            if !obfs.is_empty() && obfs != "none" {
                if node.obfs_password.trim().is_empty() {
                    return Err(format!("Hysteria2 节点 {} 缺少混淆密码", node.remarks));
                }
                m.insert("obfs".into(), Value::String(obfs));
                m.insert("obfs-password".into(), Value::String(node.obfs_password.trim().to_string()));
            }
        }
        "tuic" => {
            if node.tuic_password.trim().is_empty() {
                return Err(format!("TUIC 节点 {} 缺少密码", node.remarks));
            }
            m.insert("type".into(), Value::String("tuic".into()));
            m.insert("uuid".into(), Value::String(node.secret.trim().to_string()));
            m.insert("password".into(), Value::String(node.tuic_password.trim().to_string()));
            let sni = if node.sni.trim().is_empty() { node.address.trim() } else { node.sni.trim() };
            if !sni.is_empty() {
                m.insert("sni".into(), Value::String(sni.to_string()));
            }
            if node.allow_insecure {
                m.insert("skip-cert-verify".into(), Value::Bool(true));
            }
            let alpn: Vec<String> = node.alpn.split(',').map(|s| s.trim().to_string()).filter(|s| !s.is_empty()).collect();
            if !alpn.is_empty() {
                m.insert("alpn".into(), json!(alpn));
            }
            m.insert("congestion-controller".into(), Value::String("bbr".into()));
            m.insert("udp-relay-mode".into(), Value::String("native".into()));
        }
        "anytls" => {
            m.insert("type".into(), Value::String("anytls".into()));
            m.insert("password".into(), Value::String(node.secret.trim().to_string()));
            let sni = if node.sni.trim().is_empty() { node.address.trim() } else { node.sni.trim() };
            if !sni.is_empty() {
                m.insert("sni".into(), Value::String(sni.to_string()));
            }
            if node.allow_insecure {
                m.insert("skip-cert-verify".into(), Value::Bool(true));
            }
            let fp = if node.fingerprint.trim().is_empty() { "chrome" } else { node.fingerprint.trim() };
            m.insert("client-fingerprint".into(), Value::String(fp.to_string()));
            let alpn: Vec<String> = node.alpn.split(',').map(|s| s.trim().to_string()).filter(|s| !s.is_empty()).collect();
            if !alpn.is_empty() {
                m.insert("alpn".into(), json!(alpn));
            }
        }
        other => return Err(format!("Mihomo 适配暂不支持协议 {other}（节点 {}）", node.remarks)),
    }
    Ok(Value::Object(m))
}

pub(super) fn build_mihomo_proxy_groups(
    groups: &[StandaloneProxyGroup],
    node_names: &HashMap<String, String>,
    group_names: &HashMap<String, String>,
    warnings: &mut Vec<String>,
) -> (Vec<Value>, String) {
    let mut out = Vec::new();
    for g in groups {
        let gname = group_names.get(&g.id).cloned().unwrap_or_else(|| g.name.clone());
        let kind = match g.kind.trim().to_ascii_lowercase().as_str() {
            "url-test" | "fallback" | "load-balance" => g.kind.trim().to_ascii_lowercase(),
            _ => "select".to_string(),
        };
        let mut proxies: Vec<String> = Vec::new();
        for token in &g.members {
            let token = token.trim();
            let resolved = if token == "DIRECT" || token == "REJECT" {
                Some(token.to_string())
            } else if let Some(id) = token.strip_prefix("node:") {
                node_names.get(id).cloned().or_else(|| {
                    warnings_push_once(warnings, format!("策略组 {} 引用了不存在的节点，已忽略", g.name));
                    None
                })
            } else if let Some(id) = token.strip_prefix("group:") {
                if id == g.id {
                    warnings_push_once(warnings, format!("策略组 {} 不能引用自身，已忽略", g.name));
                    None
                } else {
                    group_names.get(id).cloned().or_else(|| {
                        warnings_push_once(warnings, format!("策略组 {} 引用了不存在的子策略组，已忽略", g.name));
                        None
                    })
                }
            } else if token.is_empty() {
                None
            } else {
                warnings_push_once(warnings, format!("策略组 {} 包含无法识别的成员 {}，已忽略", g.name, token));
                None
            };
            if let Some(r) = resolved {
                if !proxies.contains(&r) {
                    proxies.push(r);
                }
            }
        }
        if proxies.is_empty() {
            proxies.push("DIRECT".to_string());
        }
        let mut obj = Map::new();
        obj.insert("name".into(), Value::String(gname));
        obj.insert("type".into(), Value::String(kind.clone()));
        obj.insert("proxies".into(), json!(proxies));
        if kind != "select" {
            let url = if g.url.trim().is_empty() { "https://www.gstatic.com/generate_204" } else { g.url.trim() };
            obj.insert("url".into(), Value::String(url.to_string()));
            obj.insert("interval".into(), json!(g.interval.max(1)));
            obj.insert("lazy".into(), Value::Bool(g.lazy));
            if kind == "url-test" {
                obj.insert("tolerance".into(), json!(g.tolerance));
            }
            if kind == "load-balance" {
                let strategy = if g.strategy.trim().is_empty() { "consistent-hashing" } else { g.strategy.trim() };
                obj.insert("strategy".into(), Value::String(strategy.to_string()));
            }
        }
        out.push(Value::Object(obj));
    }
    let primary = out
        .iter()
        .find(|v| v.get("name").and_then(Value::as_str) == Some("PROXY"))
        .or_else(|| out.first())
        .and_then(|v| v.get("name").and_then(Value::as_str))
        .unwrap_or("DIRECT")
        .to_string();
    (out, primary)
}

pub(super) fn provider_cache_path(root: &Path, name: &str, format: &str) -> PathBuf {
    let ext = match format.trim().to_ascii_lowercase().as_str() {
        "mrs" => "mrs",
        "text" => "txt",
        _ => "yaml",
    };
    let stem: String = name
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() || matches!(c, '_' | '-' | '.') { c } else { '_' })
        .collect();
    let stem = stem.trim_matches('.').to_string();
    let stem = if stem.is_empty() { "provider".to_string() } else { stem };
    root.join("providers").join(format!("{stem}.{ext}"))
}

pub(super) fn build_clash_rule_providers(root: &Path, store: &StandaloneStore, warnings: &mut Vec<String>) -> (Map<String, Value>, HashSet<String>) {
    let mut map = Map::new();
    let mut names = HashSet::new();
    for p in &store.rule_providers {
        if !p.enabled {
            continue;
        }
        let name = p.name.trim();
        if name.is_empty() {
            continue;
        }
        if names.contains(name) {
            warnings_push_once(warnings, format!("规则提供者名称重复：{name}，已忽略后者"));
            continue;
        }
        let kind = if p.kind.eq_ignore_ascii_case("file") { "file" } else { "http" };
        let path_str = if kind == "http" && p.path.trim().is_empty() {
            provider_cache_path(root, name, &p.format).to_string_lossy().to_string()
        } else {
            p.path.trim().to_string()
        };
        let path = PathBuf::from(&path_str);
        let path = if path.is_absolute() { path } else { root.join(path) };
        if !path.is_file() {
            warnings_push_once(warnings, format!("规则提供者 {name} 本地文件不存在，Mihomo 配置已跳过（请先更新）"));
            continue;
        }
        let mut obj = Map::new();
        obj.insert("type".into(), Value::String(kind.into()));
        let behavior = match p.behavior.trim().to_ascii_lowercase().as_str() {
            "ipcidr" | "classical" => p.behavior.trim().to_ascii_lowercase(),
            _ => "domain".to_string(),
        };
        obj.insert("behavior".into(), Value::String(behavior));
        let format = match p.format.trim().to_ascii_lowercase().as_str() {
            "mrs" | "text" => p.format.trim().to_ascii_lowercase(),
            _ => "yaml".to_string(),
        };
        obj.insert("format".into(), Value::String(format));
        if kind == "http" {
            if p.url.trim().is_empty() {
                warnings_push_once(warnings, format!("规则提供者 {name} 缺少 URL，已跳过"));
                continue;
            }
            obj.insert("url".into(), Value::String(p.url.trim().to_string()));
            obj.insert("interval".into(), json!(p.interval.max(1)));
            let proxy = if p.proxy.trim().is_empty() { "DIRECT" } else { p.proxy.trim() };
            obj.insert("proxy".into(), Value::String(proxy.to_string()));
        }
        obj.insert("path".into(), Value::String(path.to_string_lossy().to_string()));
        map.insert(name.to_string(), Value::Object(obj));
        names.insert(name.to_string());
    }
    (map, names)
}

pub(super) fn clash_domain_matchers(domains: &[String], providers: &HashSet<String>, warnings: &mut Vec<String>) -> Vec<String> {
    let mut out = Vec::new();
    for raw in domains {
        let d = raw.trim();
        if d.is_empty() {
            continue;
        }
        let lower = d.to_ascii_lowercase();
        if let Some(name) = lower.strip_prefix("rule-provider:") {
            let name = name.trim();
            if providers.contains(name) {
                out.push(format!("RULE-SET,{name}"));
            } else {
                warnings_push_once(warnings, format!("规则引用了缺失的规则提供者 {name}，Mihomo 已跳过该条件"));
            }
        } else if let Some(tag) = lower.strip_prefix("geosite:") {
            let cand = format!("geosite-{}", tag.trim());
            if providers.contains(&cand) {
                out.push(format!("RULE-SET,{cand}"));
            } else {
                warnings_push_once(warnings, format!("Mihomo 需要为 geosite:{tag} 配置同名规则提供者，已跳过该条件"));
            }
        } else if lower.starts_with("geosite-") {
            if providers.contains(&lower) {
                out.push(format!("RULE-SET,{lower}"));
            } else {
                warnings_push_once(warnings, format!("规则引用了缺失的规则提供者 {lower}，Mihomo 已跳过该条件"));
            }
        } else if let Some(v) = d.strip_prefix("full:") {
            out.push(format!("DOMAIN,{}", v.trim()));
        } else if let Some(v) = d.strip_prefix("domain:") {
            out.push(format!("DOMAIN-SUFFIX,{}", v.trim()));
        } else if let Some(v) = d.strip_prefix("keyword:") {
            out.push(format!("DOMAIN-KEYWORD,{}", v.trim()));
        } else if let Some(v) = d.strip_prefix("regexp:") {
            out.push(format!("DOMAIN-REGEX,{}", v.trim()));
        } else {
            out.push(format!("DOMAIN-SUFFIX,{}", d.trim_start_matches('.')));
        }
    }
    out
}

pub(super) fn clash_ip_matchers(ips: &[String], providers: &HashSet<String>, warnings: &mut Vec<String>) -> Vec<String> {
    let mut out = Vec::new();
    const PRIVATE_V4: [&str; 6] = ["10.0.0.0/8", "100.64.0.0/10", "127.0.0.0/8", "169.254.0.0/16", "172.16.0.0/12", "192.168.0.0/16"];
    for raw in ips {
        let p = raw.trim();
        if p.is_empty() {
            continue;
        }
        let lower = p.to_ascii_lowercase();
        if let Some(name) = lower.strip_prefix("rule-provider:") {
            let name = name.trim();
            if providers.contains(name) {
                out.push(format!("RULE-SET,{name}"));
            } else {
                warnings_push_once(warnings, format!("规则引用了缺失的规则提供者 {name}，Mihomo 已跳过该条件"));
            }
        } else if let Some(cc) = lower.strip_prefix("geoip:") {
            let cc = cc.trim();
            if cc == "private" {
                for c in PRIVATE_V4 {
                    out.push(format!("IP-CIDR,{c}"));
                }
                out.push("IP-CIDR6,::1/128".into());
                out.push("IP-CIDR6,fc00::/7".into());
                out.push("IP-CIDR6,fe80::/10".into());
            } else if !cc.is_empty() {
                out.push(format!("GEOIP,{}", cc.to_ascii_uppercase()));
            }
        } else if lower.starts_with("geoip-") {
            if providers.contains(&lower) {
                out.push(format!("RULE-SET,{lower}"));
            } else {
                warnings_push_once(warnings, format!("规则引用了缺失的规则提供者 {lower}，Mihomo 已跳过该条件"));
            }
        } else if let Ok(ip) = p.parse::<IpAddr>() {
            match ip {
                IpAddr::V4(_) => out.push(format!("IP-CIDR,{p}/32")),
                IpAddr::V6(_) => out.push(format!("IP-CIDR6,{p}/128")),
            }
        } else if p.contains('/') {
            if p.contains(':') {
                out.push(format!("IP-CIDR6,{p}"));
            } else {
                out.push(format!("IP-CIDR,{p}"));
            }
        } else {
            warnings_push_once(warnings, format!("无法识别的 IP 条件 {p}，Mihomo 已跳过"));
        }
    }
    out
}

pub(super) fn build_clash_rules(store: &StandaloneStore, providers: &HashSet<String>, primary_group: &str, group_names: &HashMap<String, String>, warnings: &mut Vec<String>) -> Vec<String> {
    let mut rules = Vec::new();
    let proxy_target = if primary_group.trim().is_empty() { "DIRECT" } else { primary_group };
    for rule in &store.rules {
        if !rule.enabled {
            continue;
        }
        let target = match rule.outbound.trim() {
            "direct" => "DIRECT".to_string(),
            "block" => "REJECT".to_string(),
            _ => {
                let chosen = rule.group_id.trim();
                if !chosen.is_empty() && group_names.contains_key(chosen) {
                    group_names.get(chosen).cloned().unwrap_or_else(|| proxy_target.to_string())
                } else {
                    proxy_target.to_string()
                }
            }
        };
        let mut groups: Vec<Vec<String>> = Vec::new();
        let domains = clash_domain_matchers(&rule.domains, providers, warnings);
        if !domains.is_empty() {
            groups.push(domains);
        }
        let ips = clash_ip_matchers(&rule.ips, providers, warnings);
        if !ips.is_empty() {
            groups.push(ips);
        }
        let port_tokens: Vec<String> = rule
            .ports
            .split(|c: char| c == ',' || c == ' ' || c == '\t' || c == '\n')
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .collect();
        if !port_tokens.is_empty() {
            let mut ok_ports = Vec::new();
            for token in port_tokens {
                let valid = if let Some((a, b)) = token.split_once('-') {
                    a.parse::<u16>().is_ok() && b.parse::<u16>().is_ok()
                } else {
                    token.parse::<u16>().is_ok()
                };
                if valid {
                    ok_ports.push(format!("DST-PORT,{token}"));
                } else {
                    warnings_push_once(warnings, format!("规则“{}”包含无效端口 {token}，Mihomo 已跳过", rule.remarks));
                }
            }
            if !ok_ports.is_empty() {
                groups.push(ok_ports);
            }
        }
        let nets: Vec<String> = rule
            .networks
            .iter()
            .map(|n| n.trim().to_ascii_uppercase())
            .filter(|n| n == "TCP" || n == "UDP")
            .map(|n| format!("NETWORK,{n}"))
            .collect();
        if !nets.is_empty() {
            groups.push(nets);
        }
        let procs: Vec<String> = rule
            .processes
            .iter()
            .map(|p| p.trim().to_string())
            .filter(|p| !p.is_empty())
            .map(|p| {
                if p.contains('\\') || p.contains('/') {
                    format!("PROCESS-PATH,{p}")
                } else {
                    format!("PROCESS-NAME,{p}")
                }
            })
            .collect();
        if !procs.is_empty() {
            groups.push(procs);
        }
        if groups.is_empty() {
            continue;
        }
        // Clash 单条规则只支持一个匹配器；多条件用 AND 逻辑规则，多取值用多条等价规则展开。
        let mut combos: Vec<Vec<String>> = vec![Vec::new()];
        let mut overflow = false;
        for options in &groups {
            let mut next: Vec<Vec<String>> = Vec::new();
            for base in &combos {
                for opt in options {
                    let mut c = base.clone();
                    c.push(opt.clone());
                    next.push(c);
                    if next.len() > 96 {
                        overflow = true;
                        break;
                    }
                }
                if overflow {
                    break;
                }
            }
            combos = next;
            if overflow {
                break;
            }
        }
        if overflow {
            warnings_push_once(warnings, format!("规则“{}”条件组合过多，Mihomo 仅展开前 96 条", rule.remarks));
        }
        for combo in combos {
            if combo.is_empty() {
                continue;
            }
            if combo.len() == 1 {
                rules.push(format!("{},{}", combo[0], target));
            } else {
                let inner = combo.iter().map(|m| format!("({m})")).collect::<Vec<_>>().join(",");
                rules.push(format!("AND,({inner}),{target}"));
            }
        }
    }
    let final_target = match store.final_outbound.trim() {
        "direct" => "DIRECT",
        _ => proxy_target,
    };
    rules.push(format!("MATCH,{final_target}"));
    rules
}

pub(super) fn mihomo_dns_server(raw: &str) -> String {
    let s = raw.trim();
    if s.is_empty() || s.eq_ignore_ascii_case("local") || s.eq_ignore_ascii_case("system") {
        "system".to_string()
    } else {
        s.to_string()
    }
}

pub(super) fn mihomo_bootstrap_servers(raw: &str) -> Vec<String> {
    let s = raw.trim();
    if s.is_empty() || s.eq_ignore_ascii_case("local") || s.eq_ignore_ascii_case("system") {
        return Vec::new();
    }
    let stripped = s
        .strip_prefix("udp://")
        .or_else(|| s.strip_prefix("tcp://"))
        .or_else(|| s.strip_prefix("tls://"))
        .or_else(|| s.strip_prefix("https://"))
        .or_else(|| s.strip_prefix("http://"))
        .or_else(|| s.strip_prefix("quic://"))
        .unwrap_or(s);
    let hostport = stripped.split('/').next().unwrap_or(stripped);
    let (host, port) = split_host_port(hostport, 53);
    if host.parse::<IpAddr>().is_ok() {
        vec![format!("{host}:{port}")]
    } else {
        Vec::new()
    }
}

pub(super) fn build_mihomo_dns(store: &StandaloneStore) -> Value {
    let direct = mihomo_dns_server(&store.dns.direct_dns);
    let remote = mihomo_dns_server(&store.dns.remote_dns);
    let mut dns = Map::new();
    dns.insert("enable".into(), Value::Bool(true));
    dns.insert("ipv6".into(), Value::Bool(store.tun.ipv6));
    dns.insert("listen".into(), Value::String("127.0.0.1:0".into()));
    dns.insert(
        "enhanced-mode".into(),
        Value::String(if store.dns.fake_ip { "fake-ip" } else { "redir-host" }.into()),
    );
    if store.dns.fake_ip {
        dns.insert("fake-ip-range".into(), Value::String("198.18.0.1/16".into()));
        dns.insert(
            "fake-ip-filter".into(),
            json!([
                "*.lan",
                "*.local",
                "localhost.ptlogin2.qq.com",
                "+.msftconnecttest.com",
                "+.msftncsi.com",
                "time.*.com",
                "ntp.*.com",
                "+.stun.*.*",
                "+.stun.*.*.*"
            ]),
        );
    }
    dns.insert("nameserver".into(), json!([direct.clone()]));
    let bootstrap = mihomo_bootstrap_servers(&store.dns.bootstrap_dns);
    if !bootstrap.is_empty() {
        dns.insert("default-nameserver".into(), json!(bootstrap));
    }
    let mut policy = Map::new();
    for rule in &store.rules {
        if !rule.enabled {
            continue;
        }
        let server = match rule.outbound.trim() {
            "direct" => direct.clone(),
            "block" => continue,
            _ => remote.clone(),
        };
        for raw in &rule.domains {
            let d = raw.trim();
            let key = if let Some(v) = d.strip_prefix("domain:") {
                format!("+.{}", v.trim())
            } else if let Some(v) = d.strip_prefix("full:") {
                v.trim().to_string()
            } else if d.starts_with("keyword:") || d.starts_with("regexp:") || d.starts_with("geosite") || d.starts_with("rule-provider:") {
                continue;
            } else if !d.is_empty() {
                format!("+.{}", d.trim_start_matches('.'))
            } else {
                continue;
            };
            if !key.is_empty() {
                policy.insert(key, json!([server.clone()]));
            }
        }
    }
    if !policy.is_empty() {
        dns.insert("nameserver-policy".into(), Value::Object(policy));
    }
    Value::Object(dns)
}

pub(super) fn build_mihomo_config(store: &StandaloneStore, data_root: &Path) -> Result<(Value, Vec<String>), String> {
    if store.nodes.is_empty() {
        return Err("没有可用节点，无法生成 Mihomo 配置".to_string());
    }
    let mut warnings = Vec::new();
    let groups_cfg = effective_proxy_groups(store);
    let (node_names, group_names) = clash_proxy_names(store, &groups_cfg);
    let mut proxies = Vec::new();
    for node in &store.nodes {
        let name = node_names.get(&node.id).cloned().unwrap_or_else(|| node.remarks.clone());
        match clash_proxy_value(node, &name) {
            Ok(v) => proxies.push(v),
            Err(e) => {
                warnings_push_once(&mut warnings, format!("{e}，已跳过"));
            }
        }
    }
    if proxies.is_empty() {
        return Err("没有 Mihomo 可用的节点（仅支持 VLESS / VMess / Trojan / Shadowsocks）".to_string());
    }
    let (proxy_groups, primary_group) = build_mihomo_proxy_groups(&groups_cfg, &node_names, &group_names, &mut warnings);
    let (providers_map, provider_names) = build_clash_rule_providers(data_root, store, &mut warnings);
    let rules = build_clash_rules(store, &provider_names, &primary_group, &group_names, &mut warnings);
    let proxy_port = if store.inbound.proxy_port == 0 { SAFE_PROXY_PORT } else { store.inbound.proxy_port };
    let clash_port = store.inbound.clash_port;

    let mut root = Map::new();
    root.insert("mixed-port".into(), json!(proxy_port));
    root.insert("allow-lan".into(), Value::Bool(store.inbound.allow_lan));
    root.insert(
        "bind-address".into(),
        Value::String(if store.inbound.allow_lan { "0.0.0.0" } else { "127.0.0.1" }.into()),
    );
    let clash_mode = match store.mode.trim().to_ascii_lowercase().as_str() {
        "global" => "global",
        "direct" => "direct",
        _ => "rule",
    };
    root.insert("mode".into(), Value::String(clash_mode.into()));
    root.insert("log-level".into(), Value::String("info".into()));
    root.insert("ipv6".into(), Value::Bool(store.tun.ipv6));
    if clash_port > 0 {
        root.insert("external-controller".into(), Value::String(format!("127.0.0.1:{clash_port}")));
    }
    root.insert(
        "profile".into(),
        json!({
            "store-selected": true,
            "store-fake-ip": store.dns.fake_ip
        }),
    );
    root.insert(
        "sniffer".into(),
        json!({
            "enable": true,
            "sniff": {
                "HTTP": {"ports": [80, "8080-8880"], "override-destination": true},
                "TLS": {"ports": [443, 8443]},
                "QUIC": {"ports": [443, 8443]}
            }
        }),
    );
    root.insert("proxies".into(), Value::Array(proxies));
    root.insert("proxy-groups".into(), Value::Array(proxy_groups));
    if !providers_map.is_empty() {
        root.insert("rule-providers".into(), Value::Object(providers_map));
    }
    root.insert("rules".into(), json!(rules));
    root.insert("dns".into(), build_mihomo_dns(store));
    if store.tun.enabled {
        let mut tun = Map::new();
        tun.insert("enable".into(), Value::Bool(true));
        let stack = match store.tun.stack.trim().to_ascii_lowercase().as_str() {
            "system" => "system",
            "mixed" => "mixed",
            _ => "gvisor",
        };
        tun.insert("stack".into(), Value::String(stack.into()));
        tun.insert("auto-route".into(), Value::Bool(store.tun.auto_route));
        tun.insert("strict-route".into(), Value::Bool(store.tun.strict_route));
        tun.insert("route-exclude-address".into(), serde_json::json!(TUN_ROUTE_EXCLUDE));
        tun.insert("auto-detect-interface".into(), Value::Bool(true));
        tun.insert("dns-hijack".into(), json!(["any:53"]));
        tun.insert("mtu".into(), json!(store.tun.mtu.clamp(1280, 9000)));
        root.insert("tun".into(), Value::Object(tun));
    }
    Ok((Value::Object(root), warnings))
}

pub(super) fn generate_config(store: &StandaloneStore, data_root: &Path) -> Result<(String, String, Vec<String>), String> {
    let core = normalize_core(&store.core);
    if store.config_source == "native" {
        let profile = super::native::effective_native_profile(data_root, store)
            .ok_or_else(|| "当前原生配置不存在，请重新导入或切换到托管配置".to_string())?;
        let prepared = super::native::prepare_active_native(data_root, store)?;
        return Ok((normalize_core(&profile.core).to_string(), prepared.text, prepared.warnings));
    }
    let (value, warnings) = match core {
        "xray" => build_xray_config(store, data_root)?,
        "mihomo" => build_mihomo_config(store, data_root)?,
        _ => build_singbox_config(store, data_root)?,
    };
    let text = if core == "mihomo" {
        serde_yaml::to_string(&value).map_err(|e| format!("序列化 Mihomo YAML 失败：{e}"))?
    } else {
        serde_json::to_string_pretty(&value).map_err(|e| e.to_string())?
    };
    Ok((core.to_string(), text, warnings))
}

pub(super) fn last_check_slot() -> &'static Mutex<Option<ConfigCheckCache>> {
    static SLOT: OnceLock<Mutex<Option<ConfigCheckCache>>> = OnceLock::new();
    SLOT.get_or_init(|| Mutex::new(None))
}

#[derive(Debug, Clone)]
pub(super) struct ConfigCheckCache {
    pub(super) core: String,
    pub(super) ok: bool,
    pub(super) message: String,
    pub(super) checked_at: u64,
}

pub(super) fn run_config_check(root: &Path, core: &str) -> Result<String, String> {
    let core = normalize_core(core);
    let exe = core_exe(root, core);
    if !exe.is_file() {
        return Err(format!("未找到 {} 内核：{}", core, exe.display()));
    }
    let cfg = config_path(root, core);
    if !cfg.is_file() {
        return Err("尚未生成内核配置".to_string());
    }
    let mut cmd = Command::new(&exe);
    hide_window(&mut cmd);
    match core {
        "xray" => { cmd.args(["run", "-test", "-c"]).arg(&cfg); }
        "mihomo" => { cmd.arg("-t").arg("-d").arg(core_home_dir(root, core)).arg("-f").arg(&cfg); }
        _ => { cmd.args(["check", "-c"]).arg(&cfg); }
    }
    cmd.current_dir(exe.parent().unwrap_or(root))
        .stdin(Stdio::null());
    let out = cmd.output().map_err(|e| format!("运行配置校验失败：{e}"))?;
    let stdout = String::from_utf8_lossy(&out.stdout).trim().to_string();
    let stderr = String::from_utf8_lossy(&out.stderr).trim().to_string();
    if out.status.success() {
        Ok(if stdout.is_empty() { "配置校验通过".to_string() } else { stdout.lines().last().unwrap_or("配置校验通过").to_string() })
    } else {
        let detail = if !stderr.is_empty() { stderr } else { stdout };
        Err(truncate_text(&detail, 1600))
    }
}

pub(super) fn truncate_text(s: &str, max: usize) -> String {
    if s.chars().count() <= max { s.to_string() } else { let t: String = s.chars().take(max.saturating_sub(1)).collect(); format!("{t}…") }
}

pub(super) fn write_generated_config(app: &tauri::AppHandle, root: &Path, store: &StandaloneStore) -> Result<(String, String, Vec<String>), String> {
    let _ = app;
    fs::create_dir_all(runtime_dir(root)).map_err(|e| format!("创建运行时目录失败：{e}"))?;
    let (core_name, text, warnings) = generate_config(store, root)?;
    let file = config_path(root, &core_name);
    fs::write(&file, text).map_err(|e| format!("写入内核配置失败：{e}"))?;
    Ok((core_name, file.to_string_lossy().to_string(), warnings))
}

pub(super) fn cache_check(core: &str, result: &Result<String, String>) {
    if let Ok(mut guard) = last_check_slot().lock() {
        *guard = Some(ConfigCheckCache {
            core: core.to_string(),
            ok: result.is_ok(),
            message: match result { Ok(m) => m.clone(), Err(e) => e.clone() },
            checked_at: now_unix(),
        });
    }
}

pub(super) fn check_config_for_store(root: &Path, store: &StandaloneStore) -> Result<(String, String, Vec<String>, String), String> {
    fs::create_dir_all(runtime_dir(root)).map_err(|e| format!("创建运行时目录失败：{e}"))?;
    let (core, text, warnings) = generate_config(store, root)?;
    let file = config_path(root, &core);
    fs::write(&file, text).map_err(|e| format!("写入内核配置失败：{e}"))?;
    let res = run_config_check(root, &core);
    cache_check(&core, &res);
    match res {
        Ok(msg) => Ok((core.clone(), file.to_string_lossy().to_string(), warnings, msg)),
        Err(e) => {
            let mut err = e;
            if !warnings.is_empty() { err.push_str("\n提示："); err.push_str(&warnings.join("；")); }
            Err(err)
        }
    }
}
