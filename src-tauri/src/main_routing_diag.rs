use super::*;
use regex::Regex;

#[derive(Debug, Clone, PartialEq, Eq)]
enum RuleEval {
    Match(Vec<String>),
    NoMatch,
    Unknown,
}

#[derive(Debug, Clone)]
struct DiagContext {
    host: String,
    kind: String,
    port: Option<u16>,
    network: String,
    process: String,
}

fn outbound_display(tag: &str) -> String {
    match tag.trim().to_lowercase().as_str() {
        "direct" => "直连".to_string(),
        "proxy" => "代理".to_string(),
        "block" => "阻断".to_string(),
        other if other.is_empty() => "未知".to_string(),
        other => other.to_uppercase(),
    }
}

fn parse_valid_port(text: &str) -> Result<u16, String> {
    let trimmed = text.trim();
    let port = trimmed
        .parse::<u32>()
        .map_err(|_| format!("端口「{trimmed}」无效"))?;
    if port == 0 || port > 65535 {
        return Err("端口需在 1-65535 之间".to_string());
    }
    Ok(port as u16)
}

fn extract_host_port(authority: &str) -> Result<(String, Option<u16>), String> {
    let authority = authority.trim();
    if authority.is_empty() {
        return Err("目标缺少主机名".to_string());
    }
    if authority.starts_with('[') {
        let end = authority
            .find(']')
            .ok_or_else(|| "IPv6 地址缺少右方括号".to_string())?;
        let host = authority[1..end].to_string();
        let rest = &authority[end + 1..];
        if rest.is_empty() {
            return Ok((host, None));
        }
        let port_text = rest
            .strip_prefix(':')
            .ok_or_else(|| "IPv6 地址后存在无法识别的内容".to_string())?;
        return Ok((host, Some(parse_valid_port(port_text)?)));
    }
    if authority.parse::<IpAddr>().is_ok() {
        return Ok((authority.to_string(), None));
    }
    if let Some((host, port_text)) = authority.rsplit_once(':') {
        if host.is_empty() {
            return Err("目标缺少主机名".to_string());
        }
        if host.contains(':') {
            return Err("IPv6 地址包含端口时请使用 [地址]:端口 格式".to_string());
        }
        return Ok((host.to_string(), Some(parse_valid_port(port_text)?)));
    }
    Ok((authority.to_string(), None))
}

fn parse_route_target(raw: &str) -> Result<(String, String, String, Option<u16>), String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err("请输入要诊断的域名、网址或 IP".to_string());
    }
    if trimmed.chars().any(char::is_whitespace) {
        return Err("目标中不能包含空白字符".to_string());
    }
    let (rest, scheme_port) = match trimmed.split_once("://") {
        Some((scheme, rest)) => {
            let port = match scheme.to_ascii_lowercase().as_str() {
                "https" | "wss" => Some(443),
                "http" | "ws" => Some(80),
                _ => None,
            };
            (rest, port)
        }
        None => (trimmed, None),
    };
    let authority = rest.split(['/', '?', '#']).next().unwrap_or("");
    let authority = authority
        .rsplit_once('@')
        .map(|(_, right)| right)
        .unwrap_or(authority);
    let (host_raw, port) = extract_host_port(authority)?;
    let host = host_raw.trim().trim_end_matches('.').to_lowercase();
    if host.is_empty() {
        return Err("目标缺少主机名".to_string());
    }
    let kind = if host.parse::<IpAddr>().is_ok() {
        "ip"
    } else {
        if host.contains(':') || host.starts_with('.') || host.contains("..") {
            return Err("目标主机格式无效".to_string());
        }
        "domain"
    };
    Ok((
        trimmed.to_string(),
        host,
        kind.to_string(),
        port.or(scheme_port),
    ))
}

fn parse_port_spec(spec: &str) -> Option<Vec<(u16, u16)>> {
    let trimmed = spec.trim();
    if trimmed.is_empty() {
        return Some(Vec::new());
    }
    let mut ranges = Vec::new();
    for part in trimmed.split(',') {
        let part = part.trim();
        if part.is_empty() {
            return None;
        }
        if let Some((start, end)) = part.split_once('-') {
            let start: u16 = start.trim().parse().ok()?;
            let end: u16 = end.trim().parse().ok()?;
            if start > end {
                return None;
            }
            ranges.push((start, end));
        } else {
            let value: u16 = part.parse().ok()?;
            ranges.push((value, value));
        }
    }
    Some(ranges)
}

fn port_spec_matches(spec: &str, port: u16) -> Option<bool> {
    let ranges = parse_port_spec(spec)?;
    if ranges.is_empty() {
        return Some(true);
    }
    Some(ranges.iter().any(|(start, end)| port >= *start && port <= *end))
}

fn parse_network_spec(spec: &str) -> Option<Vec<String>> {
    let trimmed = spec.trim();
    if trimmed.is_empty() {
        return Some(Vec::new());
    }
    let mut networks = Vec::new();
    for part in trimmed.split(',') {
        let value = part.trim().to_ascii_lowercase();
        if value.is_empty() {
            return None;
        }
        if value != "tcp" && value != "udp" {
            return None;
        }
        if !networks.contains(&value) {
            networks.push(value);
        }
    }
    Some(networks)
}

fn routing_rule_has_unsupported_conditions(rule: &Value) -> bool {
    let Some(obj) = rule.as_object() else {
        return false;
    };
    const SUPPORTED: &[&str] = &[
        "Id",
        "Remarks",
        "OutboundTag",
        "Enabled",
        "Domain",
        "Ip",
        "Port",
        "Network",
        "Process",
        "DomainMatcher",
        "RuleTag",
    ];
    obj.iter().any(|(key, value)| {
        if SUPPORTED.contains(&key.as_str()) {
            return false;
        }
        match value {
            Value::Null => false,
            Value::Bool(flag) => *flag,
            Value::String(text) => !text.trim().is_empty(),
            Value::Array(items) => !items.is_empty(),
            Value::Object(map) => !map.is_empty(),
            Value::Number(_) => true,
        }
    })
}

fn eval_domain_list(entries: &[String], host: &str) -> RuleEval {
    let mut unknown = false;
    for raw in entries {
        let pattern = raw.trim().to_lowercase();
        if pattern.is_empty() {
            continue;
        }
        if pattern.starts_with("geosite:")
            || pattern.starts_with("ext:")
            || pattern.starts_with("rule_set:")
        {
            unknown = true;
            continue;
        }
        if let Some(value) = pattern.strip_prefix("full:") {
            let value = value.trim_end_matches('.');
            if host == value {
                return RuleEval::Match(vec![format!("full:{value}")]);
            }
            continue;
        }
        if let Some(value) = pattern.strip_prefix("domain:") {
            let value = value.trim_start_matches('.').trim_end_matches('.');
            if !value.is_empty()
                && (host == value || host.ends_with(&format!(".{value}")))
            {
                return RuleEval::Match(vec![format!("domain:{value}")]);
            }
            continue;
        }
        if let Some(value) = pattern.strip_prefix("keyword:") {
            if !value.is_empty() && host.contains(value) {
                return RuleEval::Match(vec![format!("keyword:{value}")]);
            }
            continue;
        }
        if let Some(value) = pattern.strip_prefix("regexp:") {
            match Regex::new(value) {
                Ok(regex) => {
                    if regex.is_match(host) {
                        return RuleEval::Match(vec![format!("regexp:{value}")]);
                    }
                }
                Err(_) => unknown = true,
            }
            continue;
        }
        let value = pattern.trim_start_matches('.').trim_end_matches('.');
        if !value.is_empty() {
            if host == value || host.ends_with(&format!(".{value}")) {
                return RuleEval::Match(vec![format!("domain:{value}")]);
            }
        }
    }
    if unknown {
        RuleEval::Unknown
    } else {
        RuleEval::NoMatch
    }
}

#[derive(Debug, Clone, Copy)]
struct CidrNet {
    addr: IpAddr,
    prefix: u8,
}

impl CidrNet {
    fn max_prefix(ip: IpAddr) -> u8 {
        match ip {
            IpAddr::V4(_) => 32,
            IpAddr::V6(_) => 128,
        }
    }

    fn mask_ip(ip: IpAddr, prefix: u8) -> IpAddr {
        match ip {
            IpAddr::V4(v4) => {
                let mask = if prefix == 0 {
                    0
                } else {
                    u32::MAX << (32 - prefix)
                };
                IpAddr::V4(Ipv4Addr::from(u32::from(v4) & mask))
            }
            IpAddr::V6(v6) => {
                let mask = if prefix == 0 {
                    0
                } else {
                    u128::MAX << (128 - prefix)
                };
                IpAddr::V6(Ipv6Addr::from(u128::from(v6) & mask))
            }
        }
    }

    fn parse(raw: &str) -> Option<Self> {
        let text = raw.trim();
        if let Ok(ip) = text.parse::<IpAddr>() {
            return Some(Self {
                addr: ip,
                prefix: Self::max_prefix(ip),
            });
        }
        let (addr, prefix) = text.split_once('/')?;
        let ip = addr.trim().parse::<IpAddr>().ok()?;
        let prefix = prefix.trim().parse::<u8>().ok()?;
        if prefix > Self::max_prefix(ip) {
            return None;
        }
        Some(Self {
            addr: Self::mask_ip(ip, prefix),
            prefix,
        })
    }

    fn contains(&self, ip: IpAddr) -> bool {
        match (self.addr, ip) {
            (IpAddr::V4(net), IpAddr::V4(ip)) => {
                let mask = if self.prefix == 0 {
                    0
                } else {
                    u32::MAX << (32 - self.prefix)
                };
                (u32::from(ip) & mask) == u32::from(net)
            }
            (IpAddr::V6(net), IpAddr::V6(ip)) => {
                let mask = if self.prefix == 0 {
                    0
                } else {
                    u128::MAX << (128 - self.prefix)
                };
                (u128::from(ip) & mask) == u128::from(net)
            }
            _ => false,
        }
    }

    fn display(&self) -> String {
        if self.prefix == Self::max_prefix(self.addr) {
            self.addr.to_string()
        } else {
            format!("{}/{}", self.addr, self.prefix)
        }
    }

    fn relation(a: &CidrNet, b: &CidrNet) -> Option<(bool, bool)> {
        match (a.addr, b.addr) {
            (IpAddr::V4(_), IpAddr::V4(_)) | (IpAddr::V6(_), IpAddr::V6(_)) => {}
            _ => return None,
        }
        if a.prefix <= b.prefix {
            if a.contains(b.addr) {
                let exact = a.prefix == b.prefix;
                Some((exact, true))
            } else {
                None
            }
        } else if b.contains(a.addr) {
            Some((false, false))
        } else {
            None
        }
    }
}

fn eval_ip_list(entries: &[String], host_ip: IpAddr) -> RuleEval {
    let mut unknown = false;
    for raw in entries {
        let lower = raw.trim().to_lowercase();
        if lower.is_empty() {
            continue;
        }
        if lower.starts_with("geoip:")
            || lower.starts_with("ext:")
            || lower.starts_with("rule_set:")
        {
            unknown = true;
            continue;
        }
        match CidrNet::parse(&lower) {
            Some(net) => {
                if net.contains(host_ip) {
                    return RuleEval::Match(vec![format!("ip:{}", net.display())]);
                }
            }
            None => unknown = true,
        }
    }
    if unknown {
        RuleEval::Unknown
    } else {
        RuleEval::NoMatch
    }
}

fn combine_or(results: Vec<RuleEval>) -> RuleEval {
    let mut unknown = false;
    for result in results {
        match result {
            RuleEval::Match(reasons) => return RuleEval::Match(reasons),
            RuleEval::Unknown => unknown = true,
            RuleEval::NoMatch => {}
        }
    }
    if unknown {
        RuleEval::Unknown
    } else {
        RuleEval::NoMatch
    }
}

fn eval_host_condition(rule: &Value, ctx: &DiagContext) -> RuleEval {
    let domains = value_string_list(rule.get("Domain"));
    let ips = value_string_list(rule.get("Ip"));
    let has_domains = domains.iter().any(|entry| !entry.trim().is_empty());
    let has_ips = ips.iter().any(|entry| !entry.trim().is_empty());
    if !has_domains && !has_ips {
        return RuleEval::Match(vec!["不限目标".to_string()]);
    }
    if ctx.kind == "domain" {
        let mut results = Vec::new();
        if has_domains {
            results.push(eval_domain_list(&domains, &ctx.host));
        }
        if has_ips {
            // The main mode core resolves domains before matching IP rules;
            // without DNS resolution we must treat IP conditions as uncertain.
            results.push(RuleEval::Unknown);
        }
        combine_or(results)
    } else {
        let mut results = Vec::new();
        if has_ips {
            if let Ok(host_ip) = ctx.host.parse::<IpAddr>() {
                results.push(eval_ip_list(&ips, host_ip));
            } else {
                results.push(RuleEval::Unknown);
            }
        } else if has_domains {
            // Domain patterns do not match an IP literal target.
            results.push(RuleEval::NoMatch);
        }
        if results.is_empty() {
            RuleEval::Match(vec!["不限目标".to_string()])
        } else {
            combine_or(results)
        }
    }
}

fn normalize_process(value: &str) -> String {
    value
        .trim()
        .trim_matches('"')
        .replace('\\', "/")
        .to_ascii_lowercase()
}

fn process_basename(normalized: &str) -> &str {
    normalized.rsplit('/').next().unwrap_or(normalized)
}

fn process_patterns_overlap(a: &str, b: &str) -> bool {
    let na = normalize_process(a);
    let nb = normalize_process(b);
    if na.is_empty() || nb.is_empty() {
        return true;
    }
    na == nb || process_basename(&na) == process_basename(&nb)
}

fn process_spec_matches(patterns: &[String], input: &str) -> Option<bool> {
    let normalized_input = normalize_process(input);
    if normalized_input.is_empty() {
        return None;
    }
    let input_base = process_basename(&normalized_input);
    Some(patterns.iter().any(|raw| {
        let pattern = normalize_process(raw);
        if pattern.is_empty() {
            return false;
        }
        let pattern_base = process_basename(&pattern);
        pattern == normalized_input
            || pattern == input_base
            || pattern_base == input_base
            || normalized_input.ends_with(&format!("/{pattern}"))
    }))
}

fn evaluate_rule(rule: &Value, ctx: &DiagContext) -> RuleEval {
    if routing_rule_has_unsupported_conditions(rule) {
        return RuleEval::Unknown;
    }
    let info = routing_rule_info(rule);
    let mut reasons = Vec::new();
    let mut has_no_match = false;
    let mut has_unknown = false;

    match eval_host_condition(rule, ctx) {
        RuleEval::NoMatch => return RuleEval::NoMatch,
        RuleEval::Unknown => has_unknown = true,
        RuleEval::Match(mut matched) => reasons.append(&mut matched),
    }

    let port_spec = info.ports.trim();
    if !port_spec.is_empty() {
        match ctx.port {
            None => has_unknown = true,
            Some(port) => match port_spec_matches(port_spec, port) {
                Some(true) => reasons.push(format!("port:{port}")),
                Some(false) => has_no_match = true,
                None => has_unknown = true,
            },
        }
    }

    let network_spec = info.network.trim();
    if !network_spec.is_empty() {
        match parse_network_spec(network_spec) {
            None => has_unknown = true,
            Some(networks) => {
                if ctx.network.is_empty() {
                    has_unknown = true;
                } else if networks.contains(&ctx.network) {
                    reasons.push(format!("network:{}", ctx.network));
                } else {
                    has_no_match = true;
                }
            }
        }
    }

    if !info.processes.is_empty() {
        if ctx.process.trim().is_empty() {
            has_unknown = true;
        } else {
            match process_spec_matches(&info.processes, &ctx.process) {
                Some(true) => reasons.push(format!("process:{}", ctx.process.trim())),
                Some(false) => has_no_match = true,
                None => has_unknown = true,
            }
        }
    }

    if has_no_match {
        RuleEval::NoMatch
    } else if has_unknown {
        RuleEval::Unknown
    } else {
        RuleEval::Match(reasons)
    }
}

fn rule_label(remarks: &str) -> String {
    let trimmed = remarks.trim();
    if trimmed.is_empty() {
        "未命名规则".to_string()
    } else {
        trimmed.to_string()
    }
}

pub(super) fn diagnose_routing_rules(
    rules: &[Value],
    target: &str,
    port_override: Option<u16>,
    network: &str,
    process: &str,
) -> Result<RouteMatchResult, String> {
    let (display_target, host, kind, parsed_port) = parse_route_target(target)?;
    if let Some(port) = port_override {
        if port == 0 {
            return Err("端口需在 1-65535 之间".to_string());
        }
    }
    let normalized_network = network.trim().to_ascii_lowercase();
    if !normalized_network.is_empty()
        && normalized_network != "tcp"
        && normalized_network != "udp"
    {
        return Err("网络类型只能是 TCP 或 UDP".to_string());
    }
    let normalized_process = process.trim().to_string();
    let ctx = DiagContext {
        host: host.clone(),
        kind: kind.clone(),
        port: port_override.or(parsed_port),
        network: normalized_network.clone(),
        process: normalized_process.clone(),
    };

    let mut evaluated_rules = 0usize;
    let mut skipped_rules = 0usize;
    for (index, rule) in rules.iter().enumerate() {
        let info = routing_rule_info(rule);
        if !info.enabled {
            continue;
        }
        match evaluate_rule(rule, &ctx) {
            RuleEval::Match(reasons) => {
                evaluated_rules += 1;
                let label = outbound_display(&info.outbound_tag);
                let remarks = rule_label(&info.remarks);
                return Ok(RouteMatchResult {
                    target: display_target.clone(),
                    host: host.clone(),
                    kind: kind.clone(),
                    port: ctx.port,
                    network: normalized_network.clone(),
                    process: normalized_process.clone(),
                    outbound_tag: info.outbound_tag.to_lowercase(),
                    default_outbound: "proxy".to_string(),
                    used_default: false,
                    matched_rule_index: Some(index),
                    matched_rule_id: info.id.clone(),
                    matched_remarks: info.remarks.clone(),
                    matched_on: reasons,
                    summary: format!(
                        "{} → {} · 第 {} 条「{}」",
                        display_target,
                        label,
                        index + 1,
                        remarks
                    ),
                    evaluated_rules,
                    skipped_rules,
                });
            }
            RuleEval::NoMatch => evaluated_rules += 1,
            RuleEval::Unknown => skipped_rules += 1,
        }
    }

    let default_outbound = "proxy".to_string();
    let label = outbound_display(&default_outbound);
    Ok(RouteMatchResult {
        target: display_target.clone(),
        host,
        kind,
        port: ctx.port,
        network: normalized_network,
        process: normalized_process,
        outbound_tag: default_outbound.clone(),
        default_outbound,
        used_default: true,
        matched_rule_index: None,
        matched_rule_id: String::new(),
        matched_remarks: String::new(),
        matched_on: vec!["未命中显式规则".to_string()],
        summary: format!(
            "{} → {}（未命中显式规则，使用默认出站）",
            display_target, label
        ),
        evaluated_rules,
        skipped_rules,
    })
}

#[tauri::command]
pub async fn diagnose_routing(
    config_path: String,
    routing_id: String,
    target: String,
    port: Option<u16>,
    network: String,
    process: String,
) -> Result<RouteMatchResult, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let root = normalize_v2rayn_dir(&config_path);
        let (active_id, _name, rules) = read_active_routing(&root)?;
        if !routing_id.is_empty() && active_id != routing_id {
            return Err("活动路由配置已变化，请重新读取路由规则后再诊断".to_string());
        }
        diagnose_routing_rules(&rules, &target, port, &network, &process)
    })
    .await
    .map_err(|e| format!("路由诊断失败：{e}"))?
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum DomainPatKind {
    Full,
    Domain,
    Keyword,
    Regexp,
}

#[derive(Debug, Clone)]
struct DomainPat {
    kind: DomainPatKind,
    value: String,
}

impl DomainPat {
    fn display(&self) -> String {
        let prefix = match self.kind {
            DomainPatKind::Full => "full",
            DomainPatKind::Domain => "domain",
            DomainPatKind::Keyword => "keyword",
            DomainPatKind::Regexp => "regexp",
        };
        format!("{prefix}:{}", self.value)
    }
}

#[derive(Debug, Clone)]
struct CompiledRule {
    index: usize,
    outbound: String,
    remarks: String,
    domains: Vec<DomainPat>,
    ips: Vec<CidrNet>,
    unknown_selector: bool,
    ports: Vec<(u16, u16)>,
    networks: Vec<String>,
    processes: Vec<String>,
}

fn compile_issue_rule(index: usize, rule: &Value) -> Option<CompiledRule> {
    if routing_rule_has_unsupported_conditions(rule) {
        return None;
    }
    let info = routing_rule_info(rule);
    if !info.enabled {
        return None;
    }
    let ports = parse_port_spec(&info.ports)?;
    let networks = parse_network_spec(&info.network)?;
    let processes = info
        .processes
        .iter()
        .map(|item| item.trim().to_string())
        .filter(|item| !item.is_empty())
        .collect::<Vec<_>>();
    let mut domains = Vec::new();
    let mut ips = Vec::new();
    let mut unknown_selector = false;

    for raw in &info.domains {
        let lower = raw.trim().to_lowercase();
        if lower.is_empty() {
            continue;
        }
        if lower.starts_with("geosite:")
            || lower.starts_with("ext:")
            || lower.starts_with("rule_set:")
        {
            unknown_selector = true;
            continue;
        }
        if let Some(value) = lower.strip_prefix("full:") {
            let value = value.trim_end_matches('.');
            if !value.is_empty() {
                domains.push(DomainPat {
                    kind: DomainPatKind::Full,
                    value: value.to_string(),
                });
            }
        } else if let Some(value) = lower.strip_prefix("domain:") {
            let value = value.trim_start_matches('.').trim_end_matches('.');
            if !value.is_empty() {
                domains.push(DomainPat {
                    kind: DomainPatKind::Domain,
                    value: value.to_string(),
                });
            }
        } else if let Some(value) = lower.strip_prefix("keyword:") {
            if !value.is_empty() {
                domains.push(DomainPat {
                    kind: DomainPatKind::Keyword,
                    value: value.to_string(),
                });
            }
        } else if let Some(value) = lower.strip_prefix("regexp:") {
            if Regex::new(value).is_ok() {
                domains.push(DomainPat {
                    kind: DomainPatKind::Regexp,
                    value: value.to_string(),
                });
            } else {
                unknown_selector = true;
            }
        } else {
            let value = lower.trim_start_matches('.').trim_end_matches('.');
            if !value.is_empty() {
                domains.push(DomainPat {
                    kind: DomainPatKind::Domain,
                    value: value.to_string(),
                });
            }
        }
    }

    for raw in &info.ips {
        let lower = raw.trim().to_lowercase();
        if lower.is_empty() {
            continue;
        }
        if lower.starts_with("geoip:")
            || lower.starts_with("ext:")
            || lower.starts_with("rule_set:")
        {
            unknown_selector = true;
            continue;
        }
        match CidrNet::parse(&lower) {
            Some(net) => ips.push(net),
            None => unknown_selector = true,
        }
    }

    Some(CompiledRule {
        index,
        outbound: info.outbound_tag.to_lowercase(),
        remarks: info.remarks,
        domains,
        ips,
        unknown_selector,
        ports,
        networks,
        processes,
    })
}

fn constraints_overlap(a: &CompiledRule, b: &CompiledRule) -> bool {
    let networks_overlap = if a.networks.is_empty() || b.networks.is_empty() {
        true
    } else {
        a.networks.iter().any(|left| b.networks.contains(left))
    };
    let ports_overlap = if a.ports.is_empty() || b.ports.is_empty() {
        true
    } else {
        a.ports.iter().any(|(a_start, a_end)| {
            b.ports
                .iter()
                .any(|(b_start, b_end)| a_start <= b_end && b_start <= a_end)
        })
    };
    let processes_overlap = if a.processes.is_empty() || b.processes.is_empty() {
        true
    } else {
        a.processes.iter().any(|left| {
            b.processes
                .iter()
                .any(|right| process_patterns_overlap(left, right))
        })
    };
    networks_overlap && ports_overlap && processes_overlap
}

fn domain_pattern_relation(a: &DomainPat, b: &DomainPat) -> Option<(bool, bool)> {
    use DomainPatKind::*;
    match (a.kind, b.kind) {
        (Full, Full) => (a.value == b.value).then_some((true, true)),
        (Domain, Domain) => {
            if a.value == b.value {
                Some((true, true))
            } else if b.value.ends_with(&format!(".{}", a.value)) {
                Some((false, true))
            } else if a.value.ends_with(&format!(".{}", b.value)) {
                Some((false, false))
            } else {
                None
            }
        }
        (Domain, Full) => {
            if a.value == b.value || b.value.ends_with(&format!(".{}", a.value)) {
                Some((false, true))
            } else {
                None
            }
        }
        (Full, Domain) => {
            if a.value == b.value || a.value.ends_with(&format!(".{}", b.value)) {
                Some((false, false))
            } else {
                None
            }
        }
        (Keyword, Full) | (Keyword, Domain) => b.value.contains(&a.value).then_some((false, true)),
        (Full, Keyword) => a.value.contains(&b.value).then_some((false, false)),
        (Domain, Keyword) => a.value.contains(&b.value).then_some((false, true)),
        (Keyword, Keyword) => {
            if a.value == b.value {
                Some((true, true))
            } else if b.value.contains(&a.value) {
                Some((false, true))
            } else if a.value.contains(&b.value) {
                Some((false, false))
            } else {
                None
            }
        }
        (Regexp, Regexp) => (a.value == b.value).then_some((true, true)),
        _ => None,
    }
}

fn overlap_issue_messages(
    earlier: &CompiledRule,
    later: &CompiledRule,
    entry: &str,
    earlier_selector: &str,
    exact: bool,
    earlier_covers_later: bool,
) -> RouteRuleIssue {
    let earlier_name = rule_label(&earlier.remarks);
    let later_name = rule_label(&later.remarks);
    let earlier_out = outbound_display(&earlier.outbound);
    let later_out = outbound_display(&later.outbound);
    let a = earlier.index + 1;
    let b = later.index + 1;
    let same_outbound = earlier.outbound == later.outbound;
    let (kind, severity, message) = if same_outbound {
        let message = if exact {
            format!(
                "第 {b} 条「{later_name}」重复了第 {a} 条「{earlier_name}」的 {entry}（同为{earlier_out}），该条目不增加覆盖"
            )
        } else if earlier_covers_later {
            format!(
                "第 {b} 条「{later_name}」的 {entry} 已被第 {a} 条「{earlier_name}」的 {earlier_selector} 覆盖（同为{earlier_out}），可合并精简"
            )
        } else {
            format!(
                "第 {b} 条「{later_name}」的 {entry} 与第 {a} 条「{earlier_name}」的 {earlier_selector} 重叠（同为{earlier_out}），可合并精简"
            )
        };
        ("duplicate", "info", message)
    } else {
        let message = if exact {
            format!(
                "第 {b} 条「{later_name}」与第 {a} 条「{earlier_name}」同时匹配 {entry}，但出站不同（{earlier_out} / {later_out}）；实际只会命中第 {a} 条"
            )
        } else if earlier_covers_later {
            format!(
                "第 {b} 条「{later_name}」的 {entry} 已被第 {a} 条「{earlier_name}」的 {earlier_selector} 完全覆盖，但出站不同（{earlier_out} / {later_out}）；实际只会命中第 {a} 条"
            )
        } else {
            format!(
                "第 {b} 条「{later_name}」的 {entry} 与第 {a} 条「{earlier_name}」的 {earlier_selector} 存在交集，但出站不同（{earlier_out} / {later_out}）；交集部分优先生效第 {a} 条"
            )
        };
        ("conflict", "warn", message)
    };
    RouteRuleIssue {
        kind: kind.to_string(),
        severity: severity.to_string(),
        rule_index: later.index,
        related_index: Some(earlier.index),
        message,
    }
}

pub(super) fn detect_routing_issues(rules: &[Value]) -> Vec<RouteRuleIssue> {
    let compiled = rules
        .iter()
        .enumerate()
        .filter_map(|(index, rule)| compile_issue_rule(index, rule))
        .collect::<Vec<_>>();
    let mut issues = Vec::new();
    // Report each later selector only once, against the highest-priority
    // earlier rule that overlaps it, to keep the health report concise.
    let mut reported: HashSet<(usize, String)> = HashSet::new();

    for left in 0..compiled.len() {
        for right in (left + 1)..compiled.len() {
            let earlier = &compiled[left];
            let later = &compiled[right];
            if !constraints_overlap(earlier, later) {
                continue;
            }
            for da in &earlier.domains {
                for db in &later.domains {
                    let Some((exact, earlier_covers_later)) = domain_pattern_relation(da, db)
                    else {
                        continue;
                    };
                    let entry = db.display();
                    if !reported.insert((later.index, format!("domain:{entry}"))) {
                        continue;
                    }
                    issues.push(overlap_issue_messages(
                        earlier,
                        later,
                        &entry,
                        &da.display(),
                        exact,
                        earlier_covers_later,
                    ));
                }
            }
            for ia in &earlier.ips {
                for ib in &later.ips {
                    let Some((exact, earlier_covers_later)) = CidrNet::relation(ia, ib) else {
                        continue;
                    };
                    let entry = ib.display();
                    if !reported.insert((later.index, format!("ip:{entry}"))) {
                        continue;
                    }
                    issues.push(overlap_issue_messages(
                        earlier,
                        later,
                        &entry,
                        &ia.display(),
                        exact,
                        earlier_covers_later,
                    ));
                }
            }
        }
    }

    for (pos, rule) in compiled.iter().enumerate() {
        let unconditional = !rule.unknown_selector
            && rule.domains.is_empty()
            && rule.ips.is_empty()
            && rule.ports.is_empty()
            && rule.networks.is_empty()
            && rule.processes.is_empty();
        if !unconditional {
            continue;
        }
        let later_count = compiled.len().saturating_sub(pos + 1);
        if later_count > 0 {
            issues.push(RouteRuleIssue {
                kind: "unreachable".to_string(),
                severity: "warn".to_string(),
                rule_index: rule.index,
                related_index: None,
                message: format!(
                    "第 {} 条「{}」是无条件全匹配规则，后续 {} 条启用规则永远不会命中；请确认是否有意兜底",
                    rule.index + 1,
                    rule_label(&rule.remarks),
                    later_count
                ),
            });
        }
        break;
    }

    issues.sort_by_key(|issue| {
        (
            issue.rule_index,
            if issue.severity == "warn" { 0u8 } else { 1u8 },
        )
    });
    issues.truncate(120);
    issues
}