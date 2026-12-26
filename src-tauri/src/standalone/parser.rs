use super::*;

pub(super) fn fetch_subscription_body(url: &str, via_proxy: bool, store: &StandaloneStore) -> Result<String, String> {
    let mut args = vec![
        "--silent".to_string(),
        "--show-error".to_string(),
        "--location".to_string(),
        "--fail".to_string(),
        "--max-time".to_string(),
        "25".to_string(),
    ];
    if via_proxy {
        let p = if is_port_listening(store.inbound.proxy_port) {
            Some(store.inbound.proxy_port)
        } else if is_port_listening(10808) {
            Some(10808)
        } else {
            None
        };
        if let Some(port) = p {
            args.push("--proxy".to_string());
            args.push(format!("http://127.0.0.1:{port}"));
        }
    } else {
        args.push("--noproxy".to_string());
        args.push("*".to_string());
    }
    args.push(url.to_string());
    run_curl_text(&args)
}

pub(super) fn base64_decode_flex(input: &str) -> Option<Vec<u8>> {
    let compact: String = input.chars().filter(|c| !c.is_whitespace()).collect();
    if compact.is_empty() { return None; }
    let padded = if compact.len() % 4 == 0 { compact.clone() } else { format!("{}{}", compact, "=".repeat(4 - compact.len() % 4)) };
    for engine in [
        base64::engine::general_purpose::STANDARD,
        base64::engine::general_purpose::STANDARD_NO_PAD,
        base64::engine::general_purpose::URL_SAFE,
        base64::engine::general_purpose::URL_SAFE_NO_PAD,
    ] {
        for candidate in [&compact, &padded] {
            if let Ok(bytes) = engine.decode(candidate) {
                return Some(bytes);
            }
        }
    }
    None
}

pub(super) fn percent_decode(input: &str) -> String {
    let bytes = input.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        match bytes[i] {
            b'%' if i + 2 < bytes.len() => {
                let hi = (bytes[i + 1] as char).to_digit(16);
                let lo = (bytes[i + 2] as char).to_digit(16);
                if let (Some(h), Some(l)) = (hi, lo) {
                    out.push(((h << 4) | l) as u8);
                    i += 3;
                    continue;
                }
                out.push(b'%');
                i += 1;
            }
            b'+' => { out.push(b' '); i += 1; }
            b => { out.push(b); i += 1; }
        }
    }
    String::from_utf8_lossy(&out).to_string()
}

pub(super) fn parse_query(query: &str) -> HashMap<String, String> {
    let mut map = HashMap::new();
    for pair in query.split('&') {
        if pair.is_empty() { continue; }
        let (k, v) = pair.split_once('=').unwrap_or((pair, ""));
        map.insert(percent_decode(k).to_lowercase(), percent_decode(v));
    }
    map
}

pub(super) fn parse_url_tail(link: &str, prefix: &str) -> Option<(String, String, HashMap<String, String>, String)> {
    let rest = link.strip_prefix(prefix)?;
    let (before_hash, fragment) = rest.split_once('#').unwrap_or((rest, ""));
    let remarks = percent_decode(fragment.trim());
    let (main, query) = before_hash.split_once('?').unwrap_or((before_hash, ""));
    let (userinfo, hostport) = main.rsplit_once('@')?;
    let (host, port) = split_host_port(hostport, 443);
    Some((percent_decode(userinfo), host, parse_query(query), remarks))
}

pub(super) fn parse_share_link(link: &str) -> Option<StandaloneNode> {
    let raw = link.trim();
    let mut node = StandaloneNode::default();
    node.id = next_id("node");
    if raw.starts_with("vless://") {
        let (uuid, host, q, remarks) = parse_url_tail(raw, "vless://")?;
        node.protocol = "vless".into();
        node.secret = uuid;
        node.address = host;
        node.port = parse_port_from_link(raw, "vless://").unwrap_or(443);
        apply_common_query(&mut node, &q);
        node.remarks = if remarks.is_empty() { format!("VLESS {}", node.address) } else { remarks };
        return Some(node);
    }
    if raw.starts_with("trojan://") {
        let (password, host, q, remarks) = parse_url_tail(raw, "trojan://")?;
        node.protocol = "trojan".into();
        node.secret = password;
        node.address = host;
        node.port = parse_port_from_link(raw, "trojan://").unwrap_or(443);
        node.security = "tls".into();
        apply_common_query(&mut node, &q);
        node.remarks = if remarks.is_empty() { format!("Trojan {}", node.address) } else { remarks };
        return Some(node);
    }
    if raw.starts_with("vmess://") {
        let body = raw.strip_prefix("vmess://")?;
        let decoded = base64_decode_flex(body).or_else(|| Some(body.as_bytes().to_vec()))?;
        let json_text = String::from_utf8_lossy(&decoded);
        let v: Value = serde_json::from_str(json_text.trim()).ok()?;
        node.protocol = "vmess".into();
        node.address = value_string(v.get("add"));
        node.port = value_i64(v.get("port")).max(1) as u16;
        node.secret = value_string(v.get("id"));
        node.alter_id = value_i64(v.get("aid")).max(0) as u32;
        node.vmess_security = { let s = value_string(v.get("scy")); if s.is_empty() { "auto".into() } else { s } };
        node.network = { let n = value_string(v.get("net")); if n.is_empty() { "raw".into() } else if n == "tcp" { "raw".into() } else { n } };
        node.transport_host = value_string(v.get("host"));
        node.transport_path = value_string(v.get("path"));
        node.header_type = value_string(v.get("type"));
        let tls = value_string(v.get("tls")).to_lowercase();
        node.security = if tls == "tls" || tls == "reality" { tls } else { "none".into() };
        node.sni = value_string(v.get("sni"));
        node.fingerprint = { let s = value_string(v.get("fp")); if s.is_empty() { "chrome".into() } else { s } };
        node.alpn = value_string(v.get("alpn"));
        node.remarks = { let s = value_string(v.get("ps")); if s.is_empty() { format!("VMess {}", node.address) } else { s } };
        if node.address.is_empty() || node.port == 0 || node.secret.is_empty() { return None; }
        return Some(node);
    }
    if raw.starts_with("ss://") {
        let rest = raw.strip_prefix("ss://")?;
        let (before_hash, fragment) = rest.split_once('#').unwrap_or((rest, ""));
        let remarks = percent_decode(fragment.trim());
        let body = before_hash.split('?').next().unwrap_or(before_hash);
        let decoded_body = if let Some((userinfo, hostport)) = body.rsplit_once('@') {
            let user = base64_decode_flex(userinfo).map(|b| String::from_utf8_lossy(&b).to_string()).unwrap_or_else(|| percent_decode(userinfo));
            format!("{}@{}", user, hostport)
        } else {
            let bytes = base64_decode_flex(body)?;
            String::from_utf8_lossy(&bytes).to_string()
        };
        let (creds, hostport) = decoded_body.rsplit_once('@')?;
        let (method, password) = creds.split_once(':')?;
        let (host, port) = split_host_port(hostport, 443);
        node.protocol = "shadowsocks".into();
        node.ss_method = method.to_string();
        node.secret = password.to_string();
        node.address = host;
        node.port = port;
        node.network = "raw".into();
        node.security = "none".into();
        node.remarks = if remarks.is_empty() { format!("SS {}", node.address) } else { remarks };
        return Some(node);
    }
    if raw.starts_with("hysteria2://") || raw.starts_with("hy2://") {
        let prefix = if raw.starts_with("hy2://") { "hy2://" } else { "hysteria2://" };
        let (password, host, q, remarks) = parse_url_tail(raw, prefix)?;
        let get = |k: &str| q.get(k).cloned().unwrap_or_default();
        node.protocol = "hysteria2".into();
        node.secret = password;
        if node.secret.trim().is_empty() || host.trim().is_empty() { return None; }
        node.address = host;
        node.port = parse_port_from_link(raw, prefix).unwrap_or(443);
        node.network = "raw".into();
        node.security = "tls".into();
        node.sni = get("sni");
        node.alpn = get("alpn");
        node.allow_insecure = matches!(get("insecure").to_lowercase().as_str(), "1" | "true") || matches!(get("allowinsecure").to_lowercase().as_str(), "1" | "true");
        node.obfs_type = get("obfs");
        node.obfs_password = get("obfs-password");
        node.remarks = if remarks.is_empty() { format!("Hysteria2 {}", node.address) } else { remarks };
        return Some(node);
    }
    if raw.starts_with("tuic://") {
        let (userinfo, host, q, remarks) = parse_url_tail(raw, "tuic://")?;
        let get = |k: &str| q.get(k).cloned().unwrap_or_default();
        let (uuid, password) = userinfo.split_once(':')?;
        node.protocol = "tuic".into();
        node.secret = uuid.to_string();
        node.tuic_password = password.to_string();
        if node.secret.trim().is_empty() || node.tuic_password.trim().is_empty() || host.trim().is_empty() { return None; }
        node.address = host;
        node.port = parse_port_from_link(raw, "tuic://").unwrap_or(443);
        node.network = "raw".into();
        node.security = "tls".into();
        node.sni = get("sni");
        node.alpn = get("alpn");
        node.allow_insecure = matches!(get("allow_insecure").to_lowercase().as_str(), "1" | "true") || matches!(get("allowinsecure").to_lowercase().as_str(), "1" | "true") || matches!(get("insecure").to_lowercase().as_str(), "1" | "true");
        node.remarks = if remarks.is_empty() { format!("TUIC {}", node.address) } else { remarks };
        return Some(node);
    }
    if raw.starts_with("anytls://") {
        let (password, host, q, remarks) = parse_url_tail(raw, "anytls://")?;
        let get = |k: &str| q.get(k).cloned().unwrap_or_default();
        node.protocol = "anytls".into();
        node.secret = password;
        if node.secret.trim().is_empty() || host.trim().is_empty() { return None; }
        node.address = host;
        node.port = parse_port_from_link(raw, "anytls://").unwrap_or(443);
        node.network = "raw".into();
        node.security = "tls".into();
        node.sni = get("sni");
        node.alpn = get("alpn");
        node.fingerprint = { let s = get("fp"); if s.is_empty() { "chrome".into() } else { s } };
        node.allow_insecure = matches!(get("insecure").to_lowercase().as_str(), "1" | "true") || matches!(get("allowinsecure").to_lowercase().as_str(), "1" | "true");
        node.remarks = if remarks.is_empty() { format!("AnyTLS {}", node.address) } else { remarks };
        return Some(node);
    }
    None
}

pub(super) fn parse_port_from_link(link: &str, prefix: &str) -> Option<u16> {
    let rest = link.strip_prefix(prefix)?;
    let main = rest.split(['?', '#']).next().unwrap_or(rest);
    let (_user, hostport) = main.rsplit_once('@')?;
    let (_host, port) = split_host_port(hostport, 443);
    Some(port)
}

pub(super) fn apply_common_query(node: &mut StandaloneNode, q: &HashMap<String, String>) {
    let get = |k: &str| q.get(k).cloned().unwrap_or_default();
    let net = get("type");
    if !net.is_empty() {
        node.network = if net == "tcp" { "raw".into() } else { net };
    } else {
        node.network = "raw".into();
    }
    let sec = get("security");
    node.security = if sec.is_empty() { "none".into() } else { sec };
    node.sni = get("sni");
    node.fingerprint = { let s = get("fp"); if s.is_empty() { "chrome".into() } else { s } };
    node.public_key = get("pbk");
    node.short_id = get("sid");
    node.spider_x = { let s = get("spx"); if s.is_empty() { "/".into() } else { s } };
    node.flow = get("flow");
    node.encryption = { let s = get("encryption"); if s.is_empty() { "none".into() } else { s } };
    node.header_type = get("headerType");
    node.transport_host = get("host");
    node.transport_path = { let s = get("path"); if s.is_empty() { get("serviceName") } else { s } };
    node.allow_insecure = matches!(get("allowinsecure").to_lowercase().as_str(), "1" | "true");
    node.alpn = get("alpn");
    node.ech_config_list = get("ech");
}

pub(super) fn decode_subscription_body(text: &str) -> String {
    let trimmed = text.trim().trim_start_matches('\u{feff}');
    if trimmed.contains("://") || trimmed.contains("proxies:") || trimmed.contains("proxy-groups:") {
        return trimmed.to_string();
    }
    if let Some(bytes) = base64_decode_flex(trimmed) {
        let decoded = String::from_utf8_lossy(&bytes).to_string();
        if decoded.contains("://") || decoded.contains("proxies:") || decoded.contains("proxy-groups:") {
            return decoded;
        }
    }
    trimmed.to_string()
}

pub(super) fn clash_string_list(v: Option<&Value>) -> Vec<String> {
    match v {
        Some(Value::Array(arr)) => arr.iter().map(|x| json_text_value(Some(x))).filter(|s| !s.is_empty()).collect(),
        Some(Value::String(s)) => s.split(',').map(|x| x.trim().to_string()).filter(|x| !x.is_empty()).collect(),
        _ => Vec::new(),
    }
}

pub(super) fn clash_u64(v: Option<&Value>) -> u64 {
    match v {
        Some(Value::Number(n)) => n.as_u64().or_else(|| n.as_f64().map(|f| f.max(0.0) as u64)).unwrap_or(0),
        Some(Value::String(s)) => s.trim().parse::<u64>().unwrap_or(0),
        _ => 0,
    }
}

pub(super) fn clash_first_string(v: Option<&Value>) -> String {
    match v {
        Some(Value::Array(arr)) => arr.first().map(|x| json_text_value(Some(x))).unwrap_or_default(),
        _ => json_text_value(v),
    }
}

pub(super) fn apply_clash_proxy_network(obj: &Value, node: &mut StandaloneNode) {
    let net = json_text_value(obj.get("network")).to_ascii_lowercase();
    match net.as_str() {
        "ws" => {
            let ws = obj.get("ws-opts");
            let upgrade = ws.map(|w| value_bool(w.get("v2ray-http-upgrade"))).unwrap_or(false);
            node.network = if upgrade { "httpupgrade".to_string() } else { "ws".to_string() };
            if let Some(ws) = ws {
                node.transport_path = json_text_value(ws.get("path"));
                if let Some(headers) = ws.get("headers").and_then(Value::as_object) {
                    for (k, v) in headers {
                        if k.eq_ignore_ascii_case("host") {
                            node.transport_host = clash_first_string(Some(v));
                            break;
                        }
                    }
                }
            }
        }
        "grpc" => {
            node.network = "grpc".to_string();
            if let Some(grpc) = obj.get("grpc-opts") {
                node.transport_path = json_text_value(grpc.get("grpc-service-name"));
            }
        }
        "http" | "h2" => {
            node.network = "http".to_string();
            if let Some(http) = obj.get("http-opts") {
                node.transport_path = clash_first_string(http.get("path"));
                if let Some(headers) = http.get("headers").and_then(Value::as_object) {
                    for (k, v) in headers {
                        if k.eq_ignore_ascii_case("host") {
                            node.transport_host = clash_first_string(Some(v));
                            break;
                        }
                    }
                }
            }
        }
        _ => {
            node.network = "raw".to_string();
        }
    }
}

pub(super) fn apply_clash_proxy_tls(obj: &Value, node: &mut StandaloneNode, force_tls: bool) {
    let tls = value_bool(obj.get("tls")) || force_tls;
    let reality = obj.get("reality-opts").filter(|v| v.is_object());
    if let Some(ro) = reality {
        node.security = "reality".to_string();
        node.public_key = json_text_value(ro.get("public-key"));
        node.short_id = json_text_value(ro.get("short-id"));
    } else if tls {
        node.security = "tls".to_string();
    } else {
        node.security = "none".to_string();
    }
    let sni = {
        let s = json_text_value(obj.get("servername"));
        if s.is_empty() { json_text_value(obj.get("sni")) } else { s }
    };
    node.sni = sni;
    node.allow_insecure = value_bool(obj.get("skip-cert-verify"));
    let fp = json_text_value(obj.get("client-fingerprint"));
    if !fp.is_empty() {
        node.fingerprint = fp;
    }
    let alpn = clash_string_list(obj.get("alpn"));
    if !alpn.is_empty() {
        node.alpn = alpn.join(",");
    }
}

pub(super) fn clash_proxy_to_node(obj: &Value, warnings: &mut Vec<String>) -> Option<StandaloneNode> {
    let ptype = json_text_value(obj.get("type")).to_ascii_lowercase();
    let name = json_text_value(obj.get("name"));
    let server = json_text_value(obj.get("server"));
    let port = clash_u64(obj.get("port"));
    if server.is_empty() || port == 0 || port > 65535 {
        warnings.push(format!("Clash 节点 {} 缺少 server/port，已跳过", if name.is_empty() { "(未命名)" } else { &name }));
        return None;
    }
    let mut node = StandaloneNode {
        id: next_id("node"),
        remarks: if name.is_empty() { format!("{server}:{port}") } else { name.clone() },
        address: server,
        port: port as u16,
        network: "raw".to_string(),
        security: "none".to_string(),
        flow: String::new(),
        encryption: "none".to_string(),
        fingerprint: "chrome".to_string(),
        ..Default::default()
    };
    match ptype.as_str() {
        "vless" => {
            node.protocol = "vless".to_string();
            node.secret = json_text_value(obj.get("uuid"));
            node.flow = json_text_value(obj.get("flow"));
            let enc = json_text_value(obj.get("encryption"));
            node.encryption = if enc.is_empty() { "none".to_string() } else { enc };
            apply_clash_proxy_network(obj, &mut node);
            apply_clash_proxy_tls(obj, &mut node, false);
        }
        "vmess" => {
            node.protocol = "vmess".to_string();
            node.secret = json_text_value(obj.get("uuid"));
            node.alter_id = clash_u64(obj.get("alterId")).min(u32::MAX as u64) as u32;
            let cipher = json_text_value(obj.get("cipher"));
            node.vmess_security = if cipher.is_empty() { "auto".to_string() } else { cipher };
            apply_clash_proxy_network(obj, &mut node);
            apply_clash_proxy_tls(obj, &mut node, false);
        }
        "trojan" => {
            node.protocol = "trojan".to_string();
            node.secret = json_text_value(obj.get("password"));
            apply_clash_proxy_network(obj, &mut node);
            apply_clash_proxy_tls(obj, &mut node, true);
        }
        "ss" | "shadowsocks" => {
            node.protocol = "shadowsocks".to_string();
            node.secret = json_text_value(obj.get("password"));
            let cipher = json_text_value(obj.get("cipher"));
            node.ss_method = if cipher.is_empty() { "aes-128-gcm".to_string() } else { cipher };
            node.network = "raw".to_string();
            node.security = "none".to_string();
        }
        "hysteria2" | "hy2" => {
            node.protocol = "hysteria2".to_string();
            node.secret = json_text_value(obj.get("password"));
            node.network = "raw".to_string();
            node.obfs_type = json_text_value(obj.get("obfs"));
            node.obfs_password = json_text_value(obj.get("obfs-password"));
            apply_clash_proxy_tls(obj, &mut node, true);
        }
        "tuic" => {
            node.protocol = "tuic".to_string();
            node.secret = json_text_value(obj.get("uuid"));
            node.tuic_password = json_text_value(obj.get("password"));
            node.network = "raw".to_string();
            apply_clash_proxy_tls(obj, &mut node, true);
        }
        "anytls" => {
            node.protocol = "anytls".to_string();
            node.secret = json_text_value(obj.get("password"));
            node.network = "raw".to_string();
            apply_clash_proxy_tls(obj, &mut node, true);
        }
        other => {
            warnings.push(format!("Clash 节点 {} 的协议 {} 暂不受支持，已跳过", node.remarks, other));
            return None;
        }
    }
    Some(node)
}

pub(super) fn split_top_level_csv(input: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut depth = 0i32;
    for ch in input.chars() {
        match ch {
            '(' => {
                depth += 1;
                cur.push(ch);
            }
            ')' => {
                depth -= 1;
                cur.push(ch);
            }
            ',' if depth == 0 => {
                out.push(cur.trim().to_string());
                cur.clear();
            }
            _ => cur.push(ch),
        }
    }
    out.push(cur.trim().to_string());
    out
}

pub(super) fn clash_logical_conditions(payload: &str) -> Vec<String> {
    let trimmed = payload.trim();
    let inner = if trimmed.starts_with('(') && trimmed.ends_with(')') && trimmed.len() >= 2 {
        &trimmed[1..trimmed.len() - 1]
    } else {
        trimmed
    };
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut depth = 0i32;
    let mut capturing = false;
    for ch in inner.chars() {
        if ch == '(' {
            if depth == 0 {
                cur.clear();
                capturing = true;
            } else if capturing {
                cur.push(ch);
            }
            depth += 1;
        } else if ch == ')' {
            depth -= 1;
            if depth <= 0 {
                if capturing {
                    out.push(cur.trim().to_string());
                    cur.clear();
                    capturing = false;
                }
                depth = 0;
            } else if capturing {
                cur.push(ch);
            }
        } else if capturing {
            cur.push(ch);
        }
    }
    if out.is_empty() {
        split_top_level_csv(payload)
    } else {
        out
    }
}

pub(super) fn apply_clash_simple_condition(cond: &str, rule: &mut StandaloneRule, warnings: &mut Vec<String>) -> bool {
    let parts = split_top_level_csv(cond);
    if parts.len() < 2 {
        warnings_push_once(warnings, format!("无法解析 Clash 条件：{cond}"));
        return false;
    }
    let kind = parts[0].trim().to_ascii_uppercase();
    let arg = parts[1].trim();
    if arg.is_empty() {
        warnings_push_once(warnings, format!("Clash 条件缺少参数：{cond}"));
        return false;
    }
    match kind.as_str() {
        "DOMAIN" => rule.domains.push(format!("full:{arg}")),
        "DOMAIN-SUFFIX" => rule.domains.push(format!("domain:{arg}")),
        "DOMAIN-KEYWORD" => rule.domains.push(format!("keyword:{arg}")),
        "DOMAIN-REGEX" => rule.domains.push(format!("regexp:{arg}")),
        "GEOSITE" => rule.domains.push(format!("geosite:{arg}")),
        "IP-CIDR" | "IP-CIDR6" | "SRC-IP-CIDR" => rule.ips.push(arg.to_string()),
        "GEOIP" => rule.ips.push(format!("geoip:{}", arg.to_ascii_lowercase())),
        "DST-PORT" => {
            if rule.ports.is_empty() {
                rule.ports = arg.to_string();
            } else {
                rule.ports = format!("{},{}", rule.ports, arg);
            }
        }
        "NETWORK" => {
            let net = arg.to_ascii_lowercase();
            if net == "tcp" || net == "udp" {
                rule.networks.push(net);
            } else {
                warnings_push_once(warnings, format!("不支持的 NETWORK 条件：{arg}"));
                return false;
            }
        }
        "PROCESS-NAME" | "PROCESS-PATH" => rule.processes.push(arg.to_string()),
        "RULE-SET" => rule.domains.push(format!("rule-provider:{arg}")),
        _ => {
            warnings_push_once(warnings, format!("暂不支持的 Clash 规则类型 {kind}，已跳过"));
            return false;
        }
    }
    true
}

pub(super) fn standalone_rule_has_condition(rule: &StandaloneRule) -> bool {
    !rule.domains.is_empty()
        || !rule.ips.is_empty()
        || !rule.ports.trim().is_empty()
        || !rule.networks.is_empty()
        || !rule.processes.is_empty()
}

pub(super) fn clash_rule_to_standalone(
    line: &str,
    group_name_to_id: &HashMap<String, String>,
    warnings: &mut Vec<String>,
) -> Option<Vec<StandaloneRule>> {
    let parts = split_top_level_csv(line);
    if parts.len() < 2 {
        return None;
    }
    let kind = parts[0].trim().to_ascii_uppercase();
    if kind == "MATCH" {
        return None;
    }
    // Clash 规则允许在目标之后追加 no-resolve / src 等选项：TYPE,PAYLOAD,TARGET[,no-resolve]。
    let mut end = parts.len();
    if end >= 4
        && parts
            .last()
            .map(|s| s.eq_ignore_ascii_case("no-resolve") || s.eq_ignore_ascii_case("src"))
            .unwrap_or(false)
    {
        end -= 1;
    }
    if end < 2 {
        return None;
    }
    let target_raw = parts[end - 1].trim().to_string();
    let (outbound, group_id) = match target_raw.as_str() {
        "DIRECT" => ("direct".to_string(), String::new()),
        "REJECT" | "REJECT-DROP" => ("block".to_string(), String::new()),
        other => ("proxy".to_string(), group_name_to_id.get(other).cloned().unwrap_or_default()),
    };
    let make_base = || StandaloneRule {
        id: next_id("rule"),
        remarks: truncate_text(line, 120),
        outbound: outbound.clone(),
        group_id: group_id.clone(),
        ..Default::default()
    };
    if kind == "AND" || kind == "OR" {
        if end < 3 {
            return None;
        }
        let payload = parts[1..end - 1].join(",");
        let conds = clash_logical_conditions(&payload);
        if conds.is_empty() {
            return None;
        }
        if kind == "AND" {
            let mut rule = make_base();
            for cond in &conds {
                if !apply_clash_simple_condition(cond, &mut rule, warnings) {
                    return None;
                }
            }
            if standalone_rule_has_condition(&rule) {
                return Some(vec![rule]);
            }
            return None;
        }
        let mut out = Vec::new();
        for cond in &conds {
            let mut rule = make_base();
            if apply_clash_simple_condition(cond, &mut rule, warnings) && standalone_rule_has_condition(&rule) {
                out.push(rule);
            }
        }
        return Some(out);
    }
    // 简单规则：把类型与全部条件参数拼回条件串，例如 DOMAIN-SUFFIX,example.com。
    let cond = parts[..end - 1].join(",");
    let mut rule = make_base();
    if apply_clash_simple_condition(&cond, &mut rule, warnings) && standalone_rule_has_condition(&rule) {
        Some(vec![rule])
    } else {
        None
    }
}

#[derive(Debug, Default)]
pub(super) struct ClashProfileParts {
    pub(super) nodes: Vec<StandaloneNode>,
    pub(super) proxy_groups: Vec<StandaloneProxyGroup>,
    pub(super) rules: Vec<StandaloneRule>,
    pub(super) rule_providers: Vec<StandaloneRuleProvider>,
    pub(super) final_outbound: Option<String>,
    pub(super) dns_fake_ip: Option<bool>,
    pub(super) warnings: Vec<String>,
    pub(super) skipped_proxies: usize,
}

pub(super) fn parse_clash_profile_text(text: &str, base_dir: Option<&Path>) -> Result<ClashProfileParts, String> {
    let doc: Value = serde_yaml::from_str(text.trim_start_matches('\u{feff}'))
        .map_err(|e| format!("解析 Clash YAML 失败：{e}"))?;
    let obj = doc.as_object().ok_or_else(|| "Clash 配置根节点不是映射".to_string())?;
    let mut parts = ClashProfileParts::default();
    let mut proxy_name_to_id: HashMap<String, String> = HashMap::new();
    if let Some(proxies) = obj.get("proxies").and_then(Value::as_array) {
        for proxy in proxies {
            if let Some(node) = clash_proxy_to_node(proxy, &mut parts.warnings) {
                let original = json_text_value(proxy.get("name"));
                if !original.is_empty() {
                    proxy_name_to_id.insert(original, node.id.clone());
                }
                parts.nodes.push(node);
            } else {
                parts.skipped_proxies += 1;
            }
        }
    }
    let mut group_name_to_id: HashMap<String, String> = HashMap::new();
    let mut raw_groups: Vec<(StandaloneProxyGroup, String, Vec<String>)> = Vec::new();
    if let Some(groups) = obj.get("proxy-groups").and_then(Value::as_array) {
        for g in groups {
            let name = json_text_value(g.get("name"));
            if name.is_empty() {
                continue;
            }
            if group_name_to_id.contains_key(&name) {
                parts.warnings.push(format!("策略组 {name} 重复，已忽略后者"));
                continue;
            }
            let raw_type = json_text_value(g.get("type")).to_ascii_lowercase();
            let kind = match raw_type.as_str() {
                "select" | "url-test" | "fallback" | "load-balance" => raw_type,
                other => {
                    parts.warnings.push(format!("策略组 {name} 的类型 {other} 暂不支持，按 select 导入"));
                    "select".to_string()
                }
            };
            let id = next_id("group");
            group_name_to_id.insert(name.clone(), id.clone());
            let raw_members = clash_string_list(g.get("proxies"));
            let url = json_text_value(g.get("url"));
            let group = StandaloneProxyGroup {
                id,
                name: name.clone(),
                kind,
                members: Vec::new(),
                url: if url.is_empty() { "https://www.gstatic.com/generate_204".to_string() } else { url },
                interval: clash_u64(g.get("interval")).max(1).min(86400) as u32,
                tolerance: clash_u64(g.get("tolerance")).min(u32::MAX as u64) as u32,
                strategy: {
                    let s = json_text_value(g.get("strategy"));
                    if s.is_empty() { "consistent-hashing".to_string() } else { s }
                },
                lazy: g.get("lazy").map(|v| value_bool(Some(v))).unwrap_or(true),
                source: String::new(),
            };
            raw_groups.push((group, name, raw_members));
        }
    }
    for (mut group, own_name, raw_members) in raw_groups {
        for member in raw_members {
            let token = if member == "DIRECT" || member == "REJECT" {
                Some(member.clone())
            } else if let Some(id) = proxy_name_to_id.get(&member) {
                Some(format!("node:{id}"))
            } else if member == own_name {
                None
            } else if let Some(id) = group_name_to_id.get(&member) {
                Some(format!("group:{id}"))
            } else {
                parts.warnings.push(format!("策略组 {} 的成员 {} 无法匹配，已忽略", group.name, member));
                None
            };
            if let Some(tok) = token {
                if !group.members.contains(&tok) {
                    group.members.push(tok);
                }
            }
        }
        if group.members.is_empty() {
            parts.warnings.push(format!("策略组 {} 没有可用成员，已跳过", group.name));
            group_name_to_id.remove(&group.name);
            continue;
        }
        parts.proxy_groups.push(group);
    }
    if let Some(providers) = obj.get("rule-providers").and_then(Value::as_object) {
        for (name, cfg) in providers {
            let name = name.trim();
            if name.is_empty() {
                continue;
            }
            let kind_raw = json_text_value(cfg.get("type")).to_ascii_lowercase();
            let kind = if kind_raw == "file" { "file" } else if kind_raw == "http" { "http" } else {
                parts.warnings.push(format!("规则提供者 {name} 的类型 {kind_raw} 暂不支持，已跳过"));
                continue;
            };
            let behavior = match json_text_value(cfg.get("behavior")).to_ascii_lowercase().as_str() {
                "ipcidr" | "classical" => json_text_value(cfg.get("behavior")).to_ascii_lowercase(),
                _ => "domain".to_string(),
            };
            let format = match json_text_value(cfg.get("format")).to_ascii_lowercase().as_str() {
                "mrs" | "text" => json_text_value(cfg.get("format")).to_ascii_lowercase(),
                _ => "yaml".to_string(),
            };
            let raw_path = json_text_value(cfg.get("path"));
            let mut path = raw_path.clone();
            if kind == "file" && !raw_path.is_empty() {
                let p = PathBuf::from(&raw_path);
                if p.is_relative() {
                    if let Some(base) = base_dir {
                        path = base.join(p).to_string_lossy().to_string();
                    }
                }
            }
            let provider = StandaloneRuleProvider {
                id: next_id("provider"),
                name: name.to_string(),
                kind: kind.to_string(),
                behavior,
                format,
                url: json_text_value(cfg.get("url")),
                path,
                interval: clash_u64(cfg.get("interval")).max(1).min(86400) as u32,
                proxy: {
                    let p = json_text_value(cfg.get("proxy"));
                    if p.is_empty() { "DIRECT".to_string() } else { p }
                },
                enabled: true,
                updated_at: 0,
                last_error: String::new(),
                source: String::new(),
            };
            parts.rule_providers.push(provider);
        }
    }
    if let Some(rules) = obj.get("rules").and_then(Value::as_array) {
        for line in rules {
            let line = json_text_value(Some(line));
            if line.trim().is_empty() {
                continue;
            }
            let parts_csv = split_top_level_csv(&line);
            if parts_csv.first().map(|s| s.trim().eq_ignore_ascii_case("MATCH")).unwrap_or(false) {
                let target = parts_csv.last().map(|s| s.trim()).unwrap_or("");
                match target {
                    "DIRECT" => parts.final_outbound = Some("direct".to_string()),
                    "REJECT" | "REJECT-DROP" => {
                        parts.warnings.push("Clash MATCH,REJECT 无法映射为最终出站，已跳过".to_string());
                    }
                    _ => parts.final_outbound = Some("proxy".to_string()),
                }
                continue;
            }
            if let Some(mut parsed) = clash_rule_to_standalone(&line, &group_name_to_id, &mut parts.warnings) {
                parts.rules.append(&mut parsed);
            }
        }
    }
    if let Some(dns) = obj.get("dns").and_then(Value::as_object) {
        let mode = json_text_value(dns.get("enhanced-mode")).to_ascii_lowercase();
        if mode == "fake-ip" {
            parts.dns_fake_ip = Some(true);
        } else if mode == "redir-host" {
            parts.dns_fake_ip = Some(false);
        }
    }
    Ok(parts)
}

pub(super) fn parse_subscription_body(body: &str) -> Result<Vec<StandaloneNode>, String> {
    let decoded = decode_subscription_body(body);
    let mut nodes = Vec::new();
    for line in decoded.lines().map(|l| l.trim()).filter(|l| !l.is_empty()) {
        if let Some(node) = parse_share_link(line) {
            nodes.push(node);
        }
    }
    if nodes.is_empty() && decoded.contains("proxies:") {
        if let Ok(parts) = parse_clash_profile_text(&decoded, None) {
            nodes = parts.nodes;
        }
    }
    if nodes.is_empty() {
        return Err("订阅内容为空，或没有可识别的 vless/vmess/trojan/ss 链接或 Clash YAML".to_string());
    }
    Ok(nodes)
}

pub(super) fn apply_full_subscription(root: &Path, store: &mut StandaloneStore, sub_id: &str, decoded: &str) -> Result<usize, String> {
    let parts = parse_clash_profile_text(decoded, None)?;
    if parts.nodes.is_empty() {
        return Err("完整订阅解析后没有可用节点".to_string());
    }
    let base_sort = store.nodes.iter().map(|n| n.sort_order).max().unwrap_or(0).max(100).saturating_add(1);
    let mut node_id_map: HashMap<String, String> = HashMap::new();
    let mut new_nodes: Vec<StandaloneNode> = Vec::new();
    for (i, mut n) in parts.nodes.into_iter().enumerate() {
        let old = n.id.clone();
        n.id = next_id("node");
        n.sub_id = sub_id.to_string();
        n.sort_order = base_sort + i as i64;
        node_id_map.insert(old, n.id.clone());
        new_nodes.push(n);
    }
    let mut group_id_map: HashMap<String, String> = HashMap::new();
    for g in &parts.proxy_groups {
        group_id_map.insert(g.id.clone(), next_id("group"));
    }
    let mut new_groups: Vec<StandaloneProxyGroup> = Vec::new();
    for mut g in parts.proxy_groups {
        let Some(new_gid) = group_id_map.get(&g.id).cloned() else { continue; };
        g.id = new_gid;
        g.source = sub_id.to_string();
        let mut mapped_members = Vec::new();
        for token in g.members {
            let mapped = if token == "DIRECT" || token == "REJECT" {
                Some(token.clone())
            } else if let Some(id) = token.strip_prefix("node:") {
                node_id_map.get(id).map(|new_id| format!("node:{new_id}"))
            } else if let Some(id) = token.strip_prefix("group:") {
                group_id_map.get(id).map(|new_id| format!("group:{new_id}"))
            } else {
                None
            };
            if let Some(m) = mapped {
                if !mapped_members.contains(&m) {
                    mapped_members.push(m);
                }
            }
        }
        if mapped_members.is_empty() {
            continue;
        }
        g.members = mapped_members;
        new_groups.push(g);
    }
    let mut new_rules: Vec<StandaloneRule> = Vec::new();
    for mut r in parts.rules {
        r.source = sub_id.to_string();
        if !r.group_id.trim().is_empty() {
            r.group_id = group_id_map.get(r.group_id.trim()).cloned().unwrap_or_default();
        }
        new_rules.push(r);
    }
    let mut new_providers: Vec<StandaloneRuleProvider> = parts.rule_providers;
    for p in new_providers.iter_mut() {
        p.source = sub_id.to_string();
        p.id = next_id("provider");
    }
    for p in new_providers.iter_mut() {
        if p.enabled && p.kind == "http" && !p.url.trim().is_empty() {
            if let Err(e) = download_rule_provider_internal(root, p) {
                p.last_error = truncate_text(&e, 600);
            } else {
                p.last_error.clear();
            }
        }
    }
    let old_active = store.active_node_id.clone();
    let active_removed = store.nodes.iter().any(|n| n.id == old_active && n.sub_id == sub_id);
    let first_new = new_nodes.first().map(|n| n.id.clone()).unwrap_or_default();
    store.nodes.retain(|n| n.sub_id != sub_id);
    store.nodes.extend(new_nodes);
    store.proxy_groups.retain(|g| g.source != sub_id);
    store.proxy_groups.extend(new_groups);
    store.rules.retain(|r| r.source != sub_id);
    store.rules.extend(new_rules);
    store.rule_providers.retain(|p| p.source != sub_id);
    store.rule_providers.extend(new_providers);
    if active_removed || store.active_node_id.is_empty() || !store.nodes.iter().any(|n| n.id == store.active_node_id) {
        store.active_node_id = first_new;
    }
    let count = store.nodes.iter().filter(|n| n.sub_id == sub_id).count();
    Ok(count)
}

pub(super) fn refresh_subscription(root: &Path, store: &mut StandaloneStore, sub_id: &str) -> Result<usize, String> {
    let idx = store.subscriptions.iter().position(|s| s.id == sub_id).ok_or_else(|| "未找到该订阅".to_string())?;
    let sub = store.subscriptions[idx].clone();
    if !sub.enabled {
        let err = "订阅已禁用".to_string();
        store.subscriptions[idx].last_error = err.clone();
        return Err(err);
    }
    if sub.url.trim().is_empty() {
        let err = "订阅地址为空".to_string();
        store.subscriptions[idx].last_error = err.clone();
        return Err(err);
    }
    let result = (|| -> Result<usize, String> {
        let body = fetch_subscription_body(sub.url.trim(), sub.via_proxy, store)?;
        let decoded = decode_subscription_body(&body);
        let full_mode = sub.update_mode.eq_ignore_ascii_case("full") && (decoded.contains("proxies:") || decoded.contains("proxy-groups:"));
        let count = if full_mode {
            apply_full_subscription(root, store, sub_id, &decoded)?
        } else {
            let mut nodes = parse_subscription_body(&body)?;
            let old_active = store.active_node_id.clone();
            let active_will_be_removed = store.nodes.iter().any(|n| n.id == old_active && n.sub_id == sub_id);
            let base_sort = store.nodes.iter().map(|n| n.sort_order).max().unwrap_or(0).max(100).saturating_add(1);
            for (i, n) in nodes.iter_mut().enumerate() {
                n.id = next_id("node");
                n.sub_id = sub_id.to_string();
                n.sort_order = base_sort + i as i64;
            }
            let first_new = nodes.first().map(|n| n.id.clone()).unwrap_or_default();
            let count = nodes.len();
            store.nodes.retain(|n| n.sub_id != sub_id);
            store.nodes.extend(nodes);
            if active_will_be_removed || store.active_node_id.is_empty() || !store.nodes.iter().any(|n| n.id == store.active_node_id) {
                store.active_node_id = first_new;
            }
            count
        };
        if let Some(s) = store.subscriptions.iter_mut().find(|s| s.id == sub_id) {
            s.node_count = count;
            s.last_error.clear();
            s.updated_at = now_unix();
        }
        store.updated_at = now_unix();
        Ok(count)
    })();
    if let Err(err) = &result {
        if let Some(s) = store.subscriptions.iter_mut().find(|s| s.id == sub_id) {
            s.last_error = truncate_text(err, 600);
        }
    }
    result
}

pub(super) fn normalize_rule(mut rule: StandaloneRule) -> Result<StandaloneRule, String> {
    rule.outbound = match rule.outbound.as_str() {
        "direct" | "block" | "proxy" => rule.outbound,
        _ => "proxy".to_string(),
    };
    rule.group_id = rule.group_id.trim().to_string();
    for list in [&mut rule.domains, &mut rule.ips, &mut rule.processes] {
        for item in list.iter_mut() { *item = item.trim().to_string(); }
        list.retain(|s| !s.is_empty());
    }
    rule.networks = rule.networks.into_iter().map(|s| s.trim().to_lowercase()).filter(|s| s == "tcp" || s == "udp").collect();
    rule.networks.sort();
    rule.networks.dedup();
    rule.ports = rule.ports.trim().to_string();
    if rule.id.is_empty() { rule.id = next_id("rule"); }
    if rule.remarks.trim().is_empty() {
        let first = rule.domains.first().or(rule.ips.first()).cloned().unwrap_or_else(|| "未命名规则".to_string());
        rule.remarks = format!("自定义：{first}");
    }
    let has_condition = !rule.domains.is_empty() || !rule.ips.is_empty() || !rule.ports.is_empty() || !rule.networks.is_empty() || !rule.processes.is_empty();
    if !has_condition {
        return Err("至少填写域名、IP、端口、网络或进程中的一项条件".to_string());
    }
    Ok(rule)
}

pub(super) fn test_node_delay_inner(root: &Path, store: &StandaloneStore, node: &StandaloneNode) -> StandaloneDelayResult {
    let tested_at = now_unix();
    let res = (|| -> Result<i32, String> {
        let core = normalize_core(&store.core);
        if !core_exe(root, core).is_file() {
            return Err(format!("未找到 {core} 内核"));
        }
        let mut temp = store.clone();
        temp.core = core.to_string();
        temp.profile = "delay-test".into();
        temp.tun.enabled = false;
        temp.inbound.proxy_port = free_local_port();
        temp.inbound.clash_port = 0;
        temp.inbound.allow_lan = false;
        temp.rules = Vec::new();
        temp.proxy_groups = Vec::new();
        temp.final_outbound = "proxy".into();
        temp.dns.fake_ip = false;
        temp.nodes = vec![node.clone()];
        temp.active_node_id = node.id.clone();
        let (_core_name, text, _w) = generate_config(&temp, root)?;
        let cfg_file = runtime_dir(root).join(format!("delay-{}.{}", next_id("cfg"), if core == "mihomo" { "yaml" } else { "json" }));
        fs::create_dir_all(runtime_dir(root)).map_err(|e| e.to_string())?;
        fs::write(&cfg_file, text).map_err(|e| format!("写临时配置失败：{e}"))?;
        let exe = core_exe(root, core);
        let log_file = runtime_dir(root).join("delay-test.log");
        let out = OpenOptions::new().create(true).write(true).truncate(true).open(&log_file).ok();
        let err = out.as_ref().and_then(|f| f.try_clone().ok());
        let mut cmd = Command::new(&exe);
        hide_window(&mut cmd);
        if core == "mihomo" {
            cmd.arg("-d").arg(core_home_dir(root, core)).arg("-f").arg(&cfg_file);
        } else {
            cmd.args(["run", "-c"]).arg(&cfg_file);
        }
        cmd.current_dir(exe.parent().unwrap_or(root)).stdin(Stdio::null());
        if let Some(o) = out { cmd.stdout(Stdio::from(o)); }
        if let Some(e) = err { cmd.stderr(Stdio::from(e)); } else { cmd.stderr(Stdio::null()); }
        let mut child = cmd.spawn().map_err(|e| format!("启动临时内核失败：{e}"))?;
        let port = temp.inbound.proxy_port;
        let deadline = Instant::now() + Duration::from_secs(6);
        let mut ready = false;
        while Instant::now() < deadline {
            if let Ok(Some(status)) = child.try_wait() {
                let tail = tail_log_tail(&log_file, 900);
                let _ = fs::remove_file(&cfg_file);
                return Err(format!("临时内核退出（{status}）{}{}", if tail.is_empty() { "" } else { "：" }, tail));
            }
            if is_port_listening(port) { ready = true; break; }
            std::thread::sleep(Duration::from_millis(100));
        }
        if !ready {
            let _ = child.kill();
            let _ = child.wait();
            let _ = fs::remove_file(&cfg_file);
            return Err("临时内核启动超时".to_string());
        }
        let probe = tcp_proxy_probe(port);
        let _ = child.kill();
        let _ = child.wait();
        let _ = fs::remove_file(&cfg_file);
        probe.map(|ms| ms as i32)
    })();
    match res {
        Ok(delay) => StandaloneDelayResult { node_id: node.id.clone(), delay, ok: true, error: None, tested_at },
        Err(error) => StandaloneDelayResult { node_id: node.id.clone(), delay: -1, ok: false, error: Some(error), tested_at },
    }
}

pub(super) fn parse_target(target: &str) -> Result<(String, String), String> {
    let raw = target.trim();
    if raw.is_empty() { return Err("请输入要诊断的域名、网址或 IP".to_string()); }
    let without_scheme = if let Some((_, rest)) = raw.split_once("://") { rest } else { raw };
    let authority = without_scheme.split(['/', '?', '#']).next().unwrap_or("");
    let hostport = authority.rsplit_once('@').map(|(_, r)| r).unwrap_or(authority);
    let (host, _port) = split_host_port(hostport, 443);
    let host = host.trim().trim_end_matches('.').to_lowercase();
    if host.is_empty() || host.contains(char::is_whitespace) {
        return Err("目标格式无效".to_string());
    }
    let kind = if host.parse::<IpAddr>().is_ok() { "ip" } else { "domain" };
    Ok((host, kind.to_string()))
}

pub(super) fn domain_match(pattern: &str, host: &str) -> Option<String> {
    let p = pattern.trim().to_lowercase();
    if p.is_empty() { return None; }
    if p.starts_with("geosite:") || p.starts_with("geosite-") || p.starts_with("rule-provider:") {
        return None;
    }
    if let Some(v) = p.strip_prefix("full:") {
        return (host == v).then(|| format!("full:{v}"));
    }
    if let Some(v) = p.strip_prefix("domain:") {
        return (host == v || host.ends_with(&format!(".{v}"))).then(|| format!("domain:{v}"));
    }
    if let Some(v) = p.strip_prefix("keyword:") {
        return host.contains(v).then(|| format!("keyword:{v}"));
    }
    if let Some(v) = p.strip_prefix("regexp:") {
        return Regex::new(v).ok().and_then(|re| re.is_match(host).then(|| format!("regexp:{v}")));
    }
    let v = p.trim_start_matches('.');
    (host == v || host.ends_with(&format!(".{v}"))).then(|| format!("domain:{v}"))
}

pub(super) fn ip_in_cidr(ip: IpAddr, cidr: &str) -> bool {
    let c = cidr.trim();
    if let Ok(exact) = c.parse::<IpAddr>() { return ip == exact; }
    let Some((addr_text, prefix_text)) = c.split_once('/') else { return false; };
    let Ok(prefix) = prefix_text.trim().parse::<u32>() else { return false; };
    match (ip, addr_text.trim().parse::<IpAddr>()) {
        (IpAddr::V4(a), Ok(IpAddr::V4(b))) if prefix <= 32 => {
            let mask = if prefix == 0 { 0 } else { u32::MAX << (32 - prefix) };
            (u32::from(a) & mask) == (u32::from(b) & mask)
        }
        (IpAddr::V6(a), Ok(IpAddr::V6(b))) if prefix <= 128 => {
            let mask = if prefix == 0 { 0 } else { u128::MAX << (128 - prefix) };
            (u128::from(a) & mask) == (u128::from(b) & mask)
        }
        _ => false,
    }
}

pub(super) fn ip_match(pattern: &str, host_ip: IpAddr) -> Option<String> {
    let p = pattern.trim();
    if p.starts_with("geoip:") || p.starts_with("geoip-") || p.starts_with("rule-provider:") { return None; }
    ip_in_cidr(host_ip, p).then(|| format!("ip:{p}"))
}

pub(super) fn diagnose_route_inner(store: &StandaloneStore, target: &str) -> Result<RouteDiagnosis, String> {
    let (host, kind) = parse_target(target)?;
    let host_ip = host.parse::<IpAddr>().ok();
    let mut skipped = 0usize;
    let mut evaluated = 0usize;
    for rule in &store.rules {
        if !rule.enabled { continue; }
        let matchable_domains = rule.domains.iter().filter(|d| {
            let d = d.trim().to_lowercase();
            !d.is_empty() && !d.starts_with("geosite:") && !d.starts_with("geosite-") && !d.starts_with("rule-provider:")
        }).collect::<Vec<_>>();
        let matchable_ips = rule.ips.iter().filter(|i| {
            let i = i.trim().to_lowercase();
            !i.is_empty() && !i.starts_with("geoip:") && !i.starts_with("geoip-")
        }).collect::<Vec<_>>();
        if matchable_domains.is_empty() && matchable_ips.is_empty() {
            skipped += 1;
            continue;
        }
        evaluated += 1;
        let mut reason: Option<String> = None;
        if kind == "domain" {
            for d in &matchable_domains {
                if let Some(r) = domain_match(d, &host) { reason = Some(r); break; }
            }
        } else if let Some(ip) = host_ip {
            for i in &matchable_ips {
                if let Some(r) = ip_match(i, ip) { reason = Some(r); break; }
            }
        }
        if let Some(reason) = reason {
            let label = match rule.outbound.as_str() { "direct" => "直连", "block" => "阻断", _ => "代理" };
            return Ok(RouteDiagnosis {
                target: target.trim().to_string(),
                kind,
                outbound: rule.outbound.clone(),
                matched_rule_id: rule.id.clone(),
                matched_remarks: rule.remarks.clone(),
                matched_reason: reason.clone(),
                summary: format!("{} → {}（规则「{}」：{}）", target.trim(), label, rule.remarks, reason),
                evaluated_rules: evaluated,
                skipped_rules: skipped,
            });
        }
    }
    let outbound = if store.final_outbound == "direct" { "direct" } else { "proxy" };
    let label = if outbound == "direct" { "直连" } else { "代理" };
    Ok(RouteDiagnosis {
        target: target.trim().to_string(),
        kind,
        outbound: outbound.to_string(),
        matched_rule_id: String::new(),
        matched_remarks: String::new(),
        matched_reason: "未命中显式规则".to_string(),
        summary: format!("{} → {}（未命中显式规则，按最终出站路由）", target.trim(), label),
        evaluated_rules: evaluated,
        skipped_rules: skipped,
    })
}

pub(super) fn run_exit_ip(port: u16) -> ExitIpResult {
    let started = Instant::now();
    let args = vec![
        "--silent".to_string(),
        "--show-error".to_string(),
        "--max-time".to_string(),
        "8".to_string(),
        "--proxy".to_string(),
        format!("http://127.0.0.1:{port}"),
        "https://api.ipify.org?format=json".to_string(),
    ];
    match run_curl_text(&args) {
        Ok(text) => {
            let ip = serde_json::from_str::<Value>(&text).ok().and_then(|v| v.get("ip").and_then(|x| x.as_str()).map(|s| s.to_string())).unwrap_or_else(|| text.trim().to_string());
            if ip.is_empty() {
                ExitIpResult { ok: false, ip: String::new(), latency_ms: started.elapsed().as_millis() as u64, proxy_port: port, error: Some("未返回出口 IP".into()), checked_at: now_unix() }
            } else {
                ExitIpResult { ok: true, ip, latency_ms: started.elapsed().as_millis() as u64, proxy_port: port, error: None, checked_at: now_unix() }
            }
        }
        Err(error) => ExitIpResult { ok: false, ip: String::new(), latency_ms: started.elapsed().as_millis() as u64, proxy_port: port, error: Some(error), checked_at: now_unix() },
    }
}

pub(super) fn run_connectivity(port: u16) -> ConnectivityResult {
    let args = vec![
        "--silent".to_string(),
        "--show-error".to_string(),
        "--max-time".to_string(),
        "8".to_string(),
        "--proxy".to_string(),
        format!("http://127.0.0.1:{port}"),
        "-o".to_string(),
        "NUL".to_string(),
        "-w".to_string(),
        "%{http_code} %{time_total}".to_string(),
        "https://www.gstatic.com/generate_204".to_string(),
    ];
    match run_curl_text(&args) {
        Ok(out) => {
            let mut parts = out.split_whitespace();
            let status = parts.next().and_then(|s| s.parse::<u16>().ok()).unwrap_or(0);
            let secs = parts.next().and_then(|s| s.parse::<f64>().ok()).unwrap_or(0.0);
            ConnectivityResult { ok: status == 204 || status == 200, status, latency_ms: (secs * 1000.0) as u64, detail: if status == 204 || status == 200 { "generate_204 正常".into() } else { format!("HTTP {status}") }, proxy_port: port }
        }
        Err(error) => ConnectivityResult { ok: false, status: 0, latency_ms: 0, detail: error, proxy_port: port },
    }
}

// ── Clash fusion helpers ────────────────────────────────────────────────────

pub(super) fn proxy_groups_have_cycle(groups: &[StandaloneProxyGroup]) -> bool {
    fn dfs(
        id: &str,
        map: &HashMap<&str, &StandaloneProxyGroup>,
        visiting: &mut HashSet<String>,
        done: &mut HashSet<String>,
    ) -> bool {
        if done.contains(id) {
            return false;
        }
        if !visiting.insert(id.to_string()) {
            return true;
        }
        if let Some(g) = map.get(id) {
            for token in &g.members {
                if let Some(child) = token.trim().strip_prefix("group:") {
                    if dfs(child, map, visiting, done) {
                        return true;
                    }
                }
            }
        }
        visiting.remove(id);
        done.insert(id.to_string());
        false
    }
    let map: HashMap<&str, &StandaloneProxyGroup> = groups.iter().map(|g| (g.id.as_str(), g)).collect();
    let mut done = HashSet::new();
    for g in groups {
        let mut visiting = HashSet::new();
        if dfs(&g.id, &map, &mut visiting, &mut done) {
            return true;
        }
    }
    false
}

pub(super) fn normalize_proxy_group(mut group: StandaloneProxyGroup, store: &StandaloneStore) -> Result<StandaloneProxyGroup, String> {
    group.name = group.name.trim().to_string();
    if group.name.is_empty() {
        return Err("策略组名称不能为空".to_string());
    }
    if group.name.contains(',') || group.name.contains('\n') || group.name.contains('\r') {
        return Err("策略组名称不能包含逗号或换行".to_string());
    }
    if ["DIRECT", "REJECT", "REJECT-DROP", "PASS", "GLOBAL"].iter().any(|r| r.eq_ignore_ascii_case(&group.name)) {
        return Err("策略组不能使用 Clash 保留名称".to_string());
    }
    if store.nodes.iter().any(|n| n.remarks.trim() == group.name) {
        return Err("策略组名称不能与节点名称相同".to_string());
    }
    if store.proxy_groups.iter().any(|g| g.id != group.id && g.name.eq_ignore_ascii_case(&group.name)) {
        return Err(format!("策略组 {} 已存在", group.name));
    }
    group.kind = match group.kind.trim().to_ascii_lowercase().as_str() {
        "url-test" | "fallback" | "load-balance" => group.kind.trim().to_ascii_lowercase(),
        _ => "select".to_string(),
    };
    if group.id.trim().is_empty() {
        group.id = next_id("group");
    }
    let mut cleaned = Vec::new();
    for raw in &group.members {
        let token = raw.trim();
        if token.is_empty() {
            continue;
        }
        let valid = if token == "DIRECT" || token == "REJECT" {
            true
        } else if let Some(id) = token.strip_prefix("node:") {
            store.nodes.iter().any(|n| n.id == id)
        } else if let Some(id) = token.strip_prefix("group:") {
            id != group.id && store.proxy_groups.iter().any(|g| g.id == id)
        } else {
            return Err(format!("策略组成员 {token} 无效（需为节点、策略组或 DIRECT/REJECT）"));
        };
        if !valid {
            return Err(format!("策略组成员 {token} 不存在"));
        }
        if !cleaned.contains(&token.to_string()) {
            cleaned.push(token.to_string());
        }
    }
    if cleaned.is_empty() {
        return Err("策略组至少需要一个成员".to_string());
    }
    group.members = cleaned;
    group.url = if group.url.trim().is_empty() {
        "https://www.gstatic.com/generate_204".to_string()
    } else {
        group.url.trim().to_string()
    };
    group.interval = group.interval.clamp(1, 86400);
    group.tolerance = group.tolerance.min(5000);
    group.strategy = match group.strategy.trim() {
        "round-robin" => "round-robin".to_string(),
        "sticky-sessions" => "sticky-sessions".to_string(),
        _ => "consistent-hashing".to_string(),
    };
    let mut candidate = store.proxy_groups.clone();
    if let Some(existing) = candidate.iter_mut().find(|g| g.id == group.id) {
        *existing = group.clone();
    } else {
        candidate.push(group.clone());
    }
    if proxy_groups_have_cycle(&candidate) {
        return Err("策略组不能形成循环引用".to_string());
    }
    Ok(group)
}

pub(super) fn normalize_rule_provider(mut provider: StandaloneRuleProvider, root: &Path, store: &StandaloneStore) -> Result<StandaloneRuleProvider, String> {
    provider.name = provider.name.trim().to_string();
    if provider.name.is_empty() {
        return Err("规则提供者名称不能为空".to_string());
    }
    if provider.name.len() > 64 || !provider.name.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '-' | '.')) {
        return Err("规则提供者名称只能包含字母、数字、下划线、连字符和点，且不超过 64 个字符".to_string());
    }
    if store.rule_providers.iter().any(|p| p.id != provider.id && p.name.eq_ignore_ascii_case(&provider.name)) {
        return Err(format!("规则提供者 {} 已存在", provider.name));
    }
    if provider.id.trim().is_empty() {
        provider.id = next_id("provider");
    }
    provider.kind = if provider.kind.trim().eq_ignore_ascii_case("file") { "file".to_string() } else { "http".to_string() };
    provider.behavior = match provider.behavior.trim().to_ascii_lowercase().as_str() {
        "ipcidr" => "ipcidr".to_string(),
        "classical" => "classical".to_string(),
        _ => "domain".to_string(),
    };
    provider.format = match provider.format.trim().to_ascii_lowercase().as_str() {
        "mrs" => "mrs".to_string(),
        "text" => "text".to_string(),
        _ => "yaml".to_string(),
    };
    provider.interval = provider.interval.clamp(10, 604800);
    provider.proxy = if provider.proxy.trim().is_empty() { "DIRECT".to_string() } else { provider.proxy.trim().to_string() };
    provider.url = provider.url.trim().to_string();
    if provider.kind == "http" {
        if provider.url.is_empty() || !(provider.url.starts_with("http://") || provider.url.starts_with("https://")) {
            return Err("HTTP 规则提供者需要以 http:// 或 https:// 开头的 URL".to_string());
        }
        provider.path = provider_cache_path(root, &provider.name, &provider.format).to_string_lossy().to_string();
    } else {
        let raw = provider.path.trim().to_string();
        if raw.is_empty() {
            return Err("本地规则提供者需要填写文件路径".to_string());
        }
        let path = PathBuf::from(&raw);
        let path = if path.is_absolute() { path } else { root.join(path) };
        if !path.is_file() {
            return Err(format!("规则提供者文件不存在：{}", path.display()));
        }
        provider.path = path.to_string_lossy().to_string();
    }
    Ok(provider)
}

pub(super) fn download_rule_provider_internal(root: &Path, provider: &mut StandaloneRuleProvider) -> Result<(), String> {
    if provider.kind != "http" {
        return Err("仅 HTTP 规则提供者支持在线更新".to_string());
    }
    if provider.url.trim().is_empty() {
        return Err("规则提供者缺少 URL".to_string());
    }
    if provider.path.trim().is_empty() {
        provider.path = provider_cache_path(root, &provider.name, &provider.format).to_string_lossy().to_string();
    }
    let path = PathBuf::from(&provider.path);
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("创建规则提供者目录失败：{e}"))?;
    }
    let tmp = path.with_file_name(format!("{}.part", path.file_name().unwrap_or_default().to_string_lossy()));
    let mut cmd = Command::new(crate::platform::curl_program());
    hide_window(&mut cmd);
    cmd.args(["--silent", "--show-error", "--location", "--fail", "--max-time", "25", "-o"])
        .arg(&tmp)
        .arg(provider.url.trim())
        .stdin(Stdio::null());
    let out = cmd.output().map_err(|e| format!("调用 curl.exe 下载规则提供者失败：{e}"))?;
    if !out.status.success() {
        let _ = fs::remove_file(&tmp);
        let stderr = String::from_utf8_lossy(&out.stderr).trim().to_string();
        return Err(if stderr.is_empty() { format!("下载失败（curl 退出码 {}）", out.status.code().unwrap_or(-1)) } else { truncate_text(&stderr, 600) });
    }
    if !tmp.is_file() {
        return Err("下载完成但未找到缓存文件".to_string());
    }
    let _ = fs::remove_file(&path);
    fs::rename(&tmp, &path).or_else(|_| fs::copy(&tmp, &path).map(|_| ()).and_then(|_| fs::remove_file(&tmp))).map_err(|e| format!("保存规则提供者文件失败：{e}"))?;
    provider.updated_at = now_unix();
    provider.last_error.clear();
    Ok(())
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StandaloneImportResult {
    pub view: StandaloneView,
    pub nodes_added: usize,
    pub groups_added: usize,
    pub rules_added: usize,
    pub providers_added: usize,
    pub skipped_proxies: usize,
    pub warnings: Vec<String>,
}

pub(super) fn node_unique_key(n: &StandaloneNode) -> String {
    format!("{}|{}|{}|{}", n.protocol.to_ascii_lowercase(), n.address.trim().to_ascii_lowercase(), n.port, n.secret.trim())
}

pub(super) fn import_clash_profile_internal(root: &Path, path: &str, replace: bool) -> Result<(StandaloneStore, usize, usize, usize, usize, usize, Vec<String>), String> {
    let file = PathBuf::from(path.trim());
    if !file.is_file() {
        return Err(format!("未找到 Clash 配置文件：{}", file.display()));
    }
    let text = fs::read_to_string(&file).map_err(|e| format!("读取 Clash 配置失败：{e}"))?;
    let base_dir = file.parent();
    let parts = parse_clash_profile_text(&text, base_dir)?;
    if parts.nodes.is_empty() && parts.proxy_groups.is_empty() && parts.rules.is_empty() && parts.rule_providers.is_empty() {
        return Err("Clash 配置中没有可导入的节点、策略组或规则".to_string());
    }
    let mut store = load_store_strict(root)?;
    if store.profile == "takeover" {
        return Err("正式接管模式下请先回滚到隔离模式再导入 Clash 配置".to_string());
    }
    let mut warnings = parts.warnings.clone();
    let skipped = parts.skipped_proxies;
    let mut providers: Vec<StandaloneRuleProvider> = Vec::new();
    for mut p in parts.rule_providers {
        if p.kind == "http" {
            p.path = provider_cache_path(root, &p.name, &p.format).to_string_lossy().to_string();
        } else {
            let pp = PathBuf::from(&p.path);
            if pp.is_relative() {
                if let Some(base) = base_dir {
                    p.path = base.join(pp).to_string_lossy().to_string();
                } else {
                    p.path = root.join(pp).to_string_lossy().to_string();
                }
            }
        }
        providers.push(p);
    }
    let mut nodes_added = 0usize;
    let mut groups_added = 0usize;
    let mut rules_added = 0usize;
    let mut providers_added = 0usize;
    if replace {
        store.nodes = parts.nodes;
        store.proxy_groups = parts.proxy_groups;
        store.rules = parts.rules;
        store.rule_providers = providers;
        nodes_added = store.nodes.len();
        groups_added = store.proxy_groups.len();
        rules_added = store.rules.len();
        providers_added = store.rule_providers.len();
        if let Some(fin) = parts.final_outbound {
            store.final_outbound = fin;
        }
        if let Some(fake) = parts.dns_fake_ip {
            store.dns.fake_ip = fake;
        }
        store.active_node_id = store.nodes.first().map(|n| n.id.clone()).unwrap_or_default();
        for s in store.subscriptions.iter_mut() {
            s.node_count = 0;
        }
    } else {
        let mut node_id_map: HashMap<String, String> = HashMap::new();
        let mut known_keys: HashSet<String> = store.nodes.iter().map(node_unique_key).collect();
        for node in parts.nodes {
            let key = node_unique_key(&node);
            if let Some(existing) = store.nodes.iter().find(|n| node_unique_key(n) == key) {
                node_id_map.insert(node.id.clone(), existing.id.clone());
                continue;
            }
            let mut node = node;
            let old_id = node.id.clone();
            node.id = next_id("node");
            node_id_map.insert(old_id, node.id.clone());
            known_keys.insert(key);
            store.nodes.push(node);
            nodes_added += 1;
        }
        let mut group_id_map: HashMap<String, String> = HashMap::new();
        let mut new_groups: Vec<StandaloneProxyGroup> = Vec::new();
        let raw_groups: HashMap<String, Vec<String>> = parts
            .proxy_groups
            .iter()
            .map(|g| (g.name.clone(), g.members.clone()))
            .collect();
        for group in parts.proxy_groups {
            if let Some(existing) = store.proxy_groups.iter().find(|g| g.name.eq_ignore_ascii_case(&group.name)) {
                group_id_map.insert(group.id.clone(), existing.id.clone());
                warnings.push(format!("策略组 {} 已存在，保留现有配置", group.name));
                continue;
            }
            let old_id = group.id.clone();
            let mut group = group;
            group.id = next_id("group");
            group_id_map.insert(old_id, group.id.clone());
            group.members.clear();
            new_groups.push(group);
        }
        // Remap member references after all imported group ids have been assigned.
        for group in new_groups.iter_mut() {
            let raw_members = raw_groups.get(&group.name).cloned().unwrap_or_default();
            let mut members = Vec::new();
            for token in raw_members {
                let mapped = if let Some(id) = token.strip_prefix("node:") {
                    node_id_map.get(id).map(|v| format!("node:{v}"))
                } else if let Some(id) = token.strip_prefix("group:") {
                    group_id_map.get(id).map(|v| format!("group:{v}"))
                } else {
                    Some(token.clone())
                };
                if let Some(t) = mapped {
                    if !members.contains(&t) {
                        members.push(t);
                    }
                }
            }
            group.members = members;
            if !group.members.is_empty() {
                store.proxy_groups.push(group.clone());
                groups_added += 1;
            }
        }
        let mut rule_signatures: HashSet<String> = store
            .rules
            .iter()
            .map(|r| format!("{}|{:?}|{:?}|{}|{:?}|{:?}|{}|{}", r.remarks, r.domains, r.ips, r.ports, r.networks, r.processes, r.outbound, r.group_id))
            .collect();
        for mut rule in parts.rules {
            if !rule.group_id.is_empty() {
                rule.group_id = group_id_map.get(&rule.group_id).cloned().unwrap_or_default();
            }
            let sig = format!("{}|{:?}|{:?}|{}|{:?}|{:?}|{}|{}", rule.remarks, rule.domains, rule.ips, rule.ports, rule.networks, rule.processes, rule.outbound, rule.group_id);
            if rule_signatures.insert(sig) {
                rule.id = next_id("rule");
                store.rules.push(rule);
                rules_added += 1;
            }
        }
        for p in providers {
            if store.rule_providers.iter().any(|x| x.name.eq_ignore_ascii_case(&p.name)) {
                warnings.push(format!("规则提供者 {} 已存在，保留现有配置", p.name));
                continue;
            }
            let mut p = p;
            p.id = next_id("provider");
            store.rule_providers.push(p);
            providers_added += 1;
        }
        if store.active_node_id.is_empty() || !store.nodes.iter().any(|n| n.id == store.active_node_id) {
            store.active_node_id = store.nodes.first().map(|n| n.id.clone()).unwrap_or_default();
        }
    }
    store.config_source = "managed".to_string();
    store.active_native_profile_id.clear();
    store.updated_at = now_unix();
    save_store_to(root, &store)?;
    Ok((store, nodes_added, groups_added, rules_added, providers_added, skipped, warnings))
}

pub(super) fn export_clash_profile_internal(root: &Path) -> Result<String, String> {
    let store = load_store_strict(root)?;
    let (value, _warnings) = build_mihomo_config(&store, root)?;
    let text = serde_yaml::to_string(&value).map_err(|e| format!("序列化 Clash 配置失败：{e}"))?;
    let out = root.join("profile-clash.yaml");
    fs::write(&out, text).map_err(|e| format!("写入 Clash 配置文件失败：{e}"))?;
    Ok(out.to_string_lossy().to_string())
}
