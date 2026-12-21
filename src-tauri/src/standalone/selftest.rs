use super::*;

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct SelfTestStep {
    name: String,
    status: String,
    detail: String,
}

fn self_test_record(steps: &mut Vec<SelfTestStep>, name: &str, result: Result<String, String>) {
    match result {
        Ok(detail) => steps.push(SelfTestStep { name: name.to_string(), status: "pass".to_string(), detail }),
        Err(detail) => steps.push(SelfTestStep { name: name.to_string(), status: "fail".to_string(), detail }),
    }
}

fn self_test_http_proxy_get(proxy_port: u16, target_url: &str) -> Result<String, String> {
    use std::io::Read;
    let addr: SocketAddr = format!("127.0.0.1:{proxy_port}").parse().map_err(|e| format!("代理地址无效：{e}"))?;
    let mut stream = TcpStream::connect_timeout(&addr, Duration::from_secs(4)).map_err(|e| format!("连接代理失败：{e}"))?;
    let _ = stream.set_read_timeout(Some(Duration::from_secs(6)));
    let _ = stream.set_write_timeout(Some(Duration::from_secs(4)));
    let host = target_url
        .split_once("://")
        .map(|(_, r)| r.split('/').next().unwrap_or(""))
        .unwrap_or("")
        .to_string();
    let req = format!("GET {target_url} HTTP/1.1\r\nHost: {host}\r\nConnection: close\r\n\r\n");
    stream.write_all(req.as_bytes()).map_err(|e| format!("写入代理请求失败：{e}"))?;
    let mut buf = Vec::new();
    let _ = stream.read_to_end(&mut buf);
    if buf.is_empty() {
        return Err("代理连接被关闭且无响应".to_string());
    }
    let text = String::from_utf8_lossy(&buf);
    let first = text.lines().next().unwrap_or("").to_string();
    if first.contains(" 200") || first.contains(" 204") {
        Ok(first)
    } else {
        Err(format!("HTTP 状态异常：{first}"))
    }
}

fn self_test_hidden_powershell(script: &str) -> Result<String, String> {
    let mut cmd = Command::new("powershell.exe");
    hide_window(&mut cmd);
    cmd.args(["-NoProfile", "-NonInteractive", "-Command", script]).stdin(Stdio::null());
    let out = cmd.output().map_err(|e| format!("调用 PowerShell 失败：{e}"))?;
    let stdout = String::from_utf8_lossy(&out.stdout).trim().to_string();
    let stderr = String::from_utf8_lossy(&out.stderr).trim().to_string();
    if out.status.success() {
        Ok(stdout)
    } else if !stderr.is_empty() {
        Err(truncate_text(&stderr, 500))
    } else {
        Err(format!("PowerShell 退出码 {}", out.status.code().unwrap_or(-1)))
    }
}

fn tun_smoke_wintun_adapters() -> Result<Vec<String>, String> {
    let script = r#"$a = Get-NetAdapter -IncludeHidden -ErrorAction SilentlyContinue | Where-Object { $_.InterfaceDescription -match 'Wintun|TAP-Windows|sing-tun' -or $_.Name -match 'v2ui_tun|singbox_tun|^Mihomo|^Meta' }; if ($a) { $a | ForEach-Object { [string]$_.Name + ' | ' + [string]$_.Status + ' | ' + [string]$_.InterfaceDescription } }"#;
    let out = self_test_hidden_powershell(script)?;
    Ok(out.lines().map(str::trim).filter(|l| !l.is_empty()).map(str::to_string).collect())
}

fn tun_smoke_route_alias(target: &str) -> Result<String, String> {
    let escaped = target.replace('\'', "''");
    let script = format!(
        "try {{ $r = Find-NetRoute -RemoteIPAddress '{escaped}' -ErrorAction Stop | Select-Object -First 1; if ($r) {{ [string]$r.InterfaceAlias }} else {{ 'NO_ROUTE' }} }} catch {{ 'ERR:' + $_.Exception.Message }}"
    );
    let out = self_test_hidden_powershell(&script)?;
    let line = out.lines().last().unwrap_or("").trim().to_string();
    if line.starts_with("ERR:") {
        Err(line)
    } else {
        Ok(line)
    }
}

fn tun_smoke_curl_direct_204() -> Result<String, String> {
    let args: Vec<String> = vec![
        "--silent".into(),
        "--show-error".into(),
        "--noproxy".into(),
        "*".into(),
        "--max-time".into(),
        "15".into(),
        "--output".into(),
        if cfg!(target_os = "windows") { "NUL".into() } else { "/dev/null".into() },
        "--write-out".into(),
        "%{http_code}".into(),
        "https://www.gstatic.com/generate_204".into(),
    ];
    let code = run_curl_text(&args)?;
    if code.trim() == "204" {
        Ok("204".into())
    } else {
        Err(format!("TUN 直连探测返回 HTTP {}", truncate_text(&code, 80)))
    }
}

fn run_single_tun_smoke(
    root: &Path,
    base: &StandaloneStore,
    core: &str,
    profile: &str,
    fixed_ports: Option<(u16, u16)>,
    peer: &str,
    peer_before: &Option<Result<String, String>>,
) -> Result<String, String> {
    let (proxy_port, clash_port) = if let Some((p, c)) = fixed_ports {
        (p, c)
    } else {
        let mut p1 = free_local_port();
        let mut p2 = free_local_port();
        let mut guard = 0;
        while p2 == p1 && guard < 20 {
            p2 = free_local_port();
            guard += 1;
        }
        (p1, p2)
    };
    if fixed_ports.is_some() {
        for port in [proxy_port, clash_port] {
            if is_port_listening(port) {
                return Err(format!("端口 {port} 已被占用，无法执行该 TUN 实测"));
            }
        }
    }
    let mut s = base.clone();
    s.core = core.to_string();
    s.profile = profile.to_string();
    s.mode = "rule".into();
    s.rules.clear();
    s.final_outbound = "direct".into();
    s.dns.fake_ip = false;
    s.inbound.allow_lan = false;
    s.inbound.proxy_port = proxy_port;
    s.inbound.clash_port = clash_port;
    s.tun.enabled = true;
    s.tun.auto_route = true;
    s.tun.strict_route = false;
    s.tun.stack = "gvisor".into();
    s.tun.address = DEFAULT_TUN_ADDR.into();
    s.tun.interface_name = DEFAULT_TUN_NAME.into();
    s.tun.mtu = 1500;
    let (_c, cfg_file, _warnings, _msg) = check_config_for_store(root, &s)?;
    let cfg = fs::read_to_string(&cfg_file).map_err(|e| format!("读取 TUN 测试配置失败：{e}"))?;
    let expect_key = if core == "mihomo" { "route-exclude-address" } else { "route_exclude_address" };
    if !cfg.contains(expect_key) || !cfg.contains("100.64.0.0/10") {
        return Err(format!("生成的 {core} TUN 配置缺少防断连排除网段（{expect_key} / 100.64.0.0/10）"));
    }
    let pre_adapters = tun_smoke_wintun_adapters().unwrap_or_default();
    let _ = stop_core_internal();
    start_core_internal(root, &s)?;
    let outcome = (|| -> Result<String, String> {
        let mut added: Vec<String> = Vec::new();
        let deadline = Instant::now() + Duration::from_secs(6);
        loop {
            let now = tun_smoke_wintun_adapters().unwrap_or_default();
            added = now.iter().filter(|x| !pre_adapters.contains(*x)).cloned().collect();
            if !added.is_empty() || now.iter().any(|x| x.to_lowercase().contains("v2ui_tun")) {
                break;
            }
            if Instant::now() >= deadline {
                return Err(format!(
                    "开启 TUN 后未检测到新增 Wintun 适配器（原始适配器：{}；日志尾部：{}）",
                    if pre_adapters.is_empty() { "无".to_string() } else { pre_adapters.join("; ") },
                    tail_log_tail(&log_path(root), 1000)
                ));
            }
            std::thread::sleep(Duration::from_millis(300));
        }
        if !is_port_listening(proxy_port) {
            return Err("TUN 模式下本地代理端口未监听".to_string());
        }
        let mut route_detail = "未指定防断连对端（GATEDOCK_TUN_SMOKE_PEER），跳过路由接口校验".to_string();
        if !peer.is_empty() {
            let before = match peer_before {
                Some(Ok(alias)) => alias.clone(),
                Some(Err(err)) => return Err(format!("启动前查询防断连对端 {peer} 路由失败：{err}")),
                None => return Err("防断连对端状态缺失".to_string()),
            };
            let after = tun_smoke_route_alias(peer)?;
            let lower = after.to_lowercase();
            if after != before || lower.contains("v2ui_tun") || lower.contains("mihomo") || lower.contains("wintun") {
                return Err(format!("防断连校验失败：{peer} 的路由接口由 {before} 变为 {after}"));
            }
            route_detail = format!("防断连对端 {peer} 路由接口保持 {after}");
        }
        let code = tun_smoke_curl_direct_204()?;
        Ok(format!(
            "TUN 适配器 [{}]；代理端口 {proxy_port} 监听；{route_detail}；TUN 直连探测 HTTP {code}；{}",
            added.join(" / "),
            core_version(&core_exe(root, core))
        ))
    })();
    let _ = stop_core_internal();
    let mut leftover: Vec<String> = Vec::new();
    let cleanup_deadline = Instant::now() + Duration::from_secs(6);
    loop {
        let now = tun_smoke_wintun_adapters().unwrap_or_default();
        leftover = now.iter().filter(|x| !pre_adapters.contains(*x)).cloned().collect();
        if leftover.is_empty() || Instant::now() >= cleanup_deadline {
            break;
        }
        std::thread::sleep(Duration::from_millis(300));
    }
    if !leftover.is_empty() {
        return Err(format!(
            "停止内核后 TUN 适配器未自动回收：{}；启动阶段结果：{}",
            leftover.join(" / "),
            outcome.as_ref().map(|s| s.as_str()).unwrap_or("失败")
        ));
    }
    if fixed_ports.is_some() {
        for port in [proxy_port, clash_port] {
            if is_port_listening(port) {
                return Err(format!("停止内核后端口 {port} 仍处于监听状态"));
            }
        }
    }
    if !peer.is_empty() {
        if let Some(Ok(before)) = peer_before {
            let after = tun_smoke_route_alias(peer)?;
            if &after != before {
                return Err(format!("停止内核后防断连对端 {peer} 路由接口由 {before} 变为 {after}"));
            }
        }
    }
    outcome
}

fn run_tun_smoke_steps(root: &Path, base: &StandaloneStore, steps: &mut Vec<SelfTestStep>) {
    let admin = is_user_admin();
    self_test_record(
        steps,
        "tun-admin-detect",
        if admin {
            Ok("当前进程为管理员令牌（whoami 含 S-1-16-12288/S-1-16-16384）".to_string())
        } else {
            Err("当前进程不是管理员令牌，无法执行 TUN 实测（请用管理员会话运行）".to_string())
        },
    );
    let deny_result = (|| -> Result<String, String> {
        let mut s = base.clone();
        s.core = "sing-box".into();
        s.tun.enabled = true;
        s.inbound.proxy_port = free_local_port();
        s.inbound.clash_port = free_local_port();
        match start_core_internal_with_admin(root, &s, Some(false)) {
            Err(err) if err.contains("管理员权限") => Ok(format!("受限（非管理员）令牌预检已拦截：{err}")),
            Err(err) => Err(format!("非管理员预检返回了非预期错误：{err}")),
            Ok(()) => {
                let _ = stop_core_internal();
                Err("非管理员令牌下 TUN 预检未拦截".to_string())
            }
        }
    })();
    self_test_record(steps, "tun-nonadmin-preflight", deny_result);

    let peer = std::env::var("GATEDOCK_TUN_SMOKE_PEER")
        .ok()
        .filter(|v| !v.trim().is_empty())
        .or_else(|| std::env::var("V2UI_TUN_SMOKE_PEER").ok())
        .unwrap_or_default()
        .trim()
        .to_string();
    let peer_before: Option<Result<String, String>> = if peer.is_empty() { None } else { Some(tun_smoke_route_alias(&peer)) };

    if admin {
        for core in ["sing-box", "mihomo"] {
            let result = run_single_tun_smoke(root, base, core, "tun-smoke", None, &peer, &peer_before);
            self_test_record(steps, &format!("tun-{core}"), result);
        }
        let takeover_result = run_single_tun_smoke(
            root,
            base,
            "sing-box",
            "takeover",
            Some((TAKEOVER_PROXY_PORT, TAKEOVER_CLASH_PORT)),
            &peer,
            &peer_before,
        )
        .map(|detail| format!("接管等价配置（{TAKEOVER_PROXY_PORT}/{TAKEOVER_CLASH_PORT} + TUN）通过：{detail}；未触发关闭 v2rayN 与系统代理切换"));
        self_test_record(steps, "tun-takeover-ports", takeover_result);
    } else {
        for name in ["tun-sing-box", "tun-mihomo", "tun-takeover-ports"] {
            self_test_record(steps, name, Err("非管理员会话，跳过真实 TUN 实测".to_string()));
        }
    }
    let _ = check_config_for_store(root, base);
}

pub fn run_self_test(work_dir: &str) -> i32 {
    let root = PathBuf::from(work_dir);
    let _ = fs::create_dir_all(root.join("runtime"));
    let _ = fs::create_dir_all(root.join("providers"));
    // Mihomo 以数据根目录为 home，测试包只需提供 cores/mihomo 下的 Geo 数据，这里补齐到根目录。
    for name in ["Country.mmdb", "geoip.metadb", "geosite.dat"] {
        let src = root.join("cores").join("mihomo").join(name);
        let dst = root.join(name);
        if src.is_file() && !dst.is_file() {
            let _ = fs::copy(src, dst);
        }
    }
    let mut steps: Vec<SelfTestStep> = Vec::new();
    let provider_dir = root.join("providers");
    let _ = fs::create_dir_all(&provider_dir);
    let _ = fs::write(
        provider_dir.join("local-domain.yaml"),
        "payload:\n  - '+.falixnodes.net'\n  - 'example.org'\n",
    );
    let profile_text = r#"
proxies:
  - name: "Test VLESS Reality"
    type: vless
    server: 127.0.0.1
    port: 443
    uuid: 11111111-1111-1111-1111-111111111111
    network: tcp
    tls: true
    servername: example.com
    flow: xtls-rprx-vision
    reality-opts:
      public-key: "abcdefghijklmnopqrstuvwxyz0123456789ABCDEFG"
      short-id: "0123abcd"
    client-fingerprint: chrome
  - name: "Test VLESS WS"
    type: vless
    server: 127.0.0.1
    port: 8443
    uuid: 22222222-2222-2222-2222-222222222222
    network: ws
    tls: true
    servername: ws.example.com
    ws-opts:
      path: /ws
      headers:
        Host: ws.example.com
  - name: "Test VMess"
    type: vmess
    server: 127.0.0.1
    port: 10086
    uuid: 33333333-3333-3333-3333-333333333333
    alterId: 0
    cipher: auto
    network: grpc
    tls: true
    servername: vm.example.com
    grpc-opts:
      grpc-service-name: test-grpc
    skip-cert-verify: true
  - name: "Test Trojan"
    type: trojan
    server: 127.0.0.1
    port: 443
    password: "test-password"
    sni: trojan.example.com
    network: ws
    ws-opts:
      path: /trojan
      headers:
        Host: trojan.example.com
  - name: "Test SS"
    type: ss
    server: 127.0.0.1
    port: 8388
    cipher: aes-128-gcm
    password: "ss-password"
  - name: "Test Hysteria2"
    type: hysteria2
    server: 127.0.0.1
    port: 9443
    password: "hy2-secret"
    sni: hy2.example.com
    obfs: salamander
    obfs-password: "obfs-secret"
    skip-cert-verify: true
  - name: "Test TUIC"
    type: tuic
    server: 127.0.0.1
    port: 9444
    uuid: 44444444-4444-4444-4444-444444444444
    password: "tuic-secret"
    sni: tuic.example.com
    alpn: ["h3"]
    skip-cert-verify: true
  - name: "Test AnyTLS"
    type: anytls
    server: 127.0.0.1
    port: 9445
    password: "anytls-secret"
    sni: anytls.example.com
    skip-cert-verify: true
  - name: "Unsupported WireGuard"
    type: wireguard
    server: 127.0.0.1
    port: 51820
    private-key: "abc"
    public-key: "def"
    ip: "10.0.0.2"
proxy-groups:
  - name: PROXY
    type: select
    proxies: ["Test VLESS Reality", "Test VLESS WS", "Test VMess", "Test Trojan", "Test SS", "Test Hysteria2", "Test TUIC", "Test AnyTLS", DIRECT, REJECT]
  - name: Auto
    type: url-test
    proxies: ["Test VLESS Reality", "Test VMess"]
    url: https://www.gstatic.com/generate_204
    interval: 300
    tolerance: 50
  - name: Fallback
    type: fallback
    proxies: ["Test Trojan", "Test SS"]
    url: https://www.gstatic.com/generate_204
    interval: 300
rule-providers:
  local-domain:
    type: file
    behavior: domain
    format: yaml
    path: providers/local-domain.yaml
rules:
  - DOMAIN-SUFFIX,falixnodes.net,DIRECT
  - DOMAIN,full.example.com,DIRECT
  - DOMAIN-KEYWORD,ads,REJECT
  - IP-CIDR,10.0.0.0/8,DIRECT,no-resolve
  - RULE-SET,local-domain,DIRECT
  - AND,((DOMAIN,example.com),(NETWORK,UDP)),REJECT
  - DST-PORT,443,Auto
  - PROCESS-NAME,curl.exe,DIRECT
  - MATCH,PROXY
"#;
    let profile_file = root.join("self-profile.yaml");
    let _ = fs::write(&profile_file, profile_text);

    let mut store = StandaloneStore::default();
    let mut parsed_parts: Option<ClashProfileParts> = None;
    let parse_result = (|| -> Result<String, String> {
        let parts = parse_clash_profile_text(profile_text, Some(&root))?;
        if parts.nodes.len() != 8 {
            return Err(format!("期望解析 8 个节点，实际 {}", parts.nodes.len()));
        }
        for proto in ["hysteria2", "tuic", "anytls"] {
            if !parts.nodes.iter().any(|n| n.protocol == proto) {
                return Err(format!("Clash 解析缺少协议 {proto}"));
            }
        }
        if parts.skipped_proxies != 1 {
            return Err(format!("期望跳过 1 个不支持节点，实际 {}", parts.skipped_proxies));
        }
        if parts.proxy_groups.len() != 3 {
            return Err(format!("期望解析 3 个策略组，实际 {}", parts.proxy_groups.len()));
        }
        if parts.rule_providers.len() != 1 {
            return Err(format!("期望解析 1 个规则提供者，实际 {}", parts.rule_providers.len()));
        }
        if parts.rules.len() < 8 {
            return Err(format!("期望解析至少 8 条规则，实际 {}", parts.rules.len()));
        }
        let proxy_group = parts.proxy_groups.iter().find(|g| g.name == "PROXY").ok_or_else(|| "缺少 PROXY 策略组".to_string())?;
        if !proxy_group.members.iter().any(|m| m == "DIRECT") {
            return Err("PROXY 策略组缺少 DIRECT 会员".to_string());
        }
        let detail = format!(
            "节点 {}（含 Hysteria2/TUIC/AnyTLS）、跳过 1、策略组 3、规则提供者 1、规则 {}、警告 {}",
            parts.nodes.len(),
            parts.rules.len(),
            parts.warnings.len()
        );
        parsed_parts = Some(parts);
        Ok(detail)
    })();
    self_test_record(&mut steps, "parse-clash-profile", parse_result);

    let sub_result = (|| -> Result<String, String> {
        let nodes = parse_subscription_body(profile_text)?;
        if nodes.len() != 8 {
            return Err(format!("Clash YAML 订阅期望 8 个节点，实际 {}", nodes.len()));
        }
        let share_links = [
            "hysteria2://hy2-pass@example.com:8443?obfs=salamander&obfs-password=obfs&sni=hy2.example.com&insecure=1#HY2",
            "tuic://11111111-1111-1111-1111-111111111111:tuic-pass@example.com:8443?sni=tuic.example.com&alpn=h3#TUIC",
            "anytls://any-pass@example.com:8443?sni=any.example.com&fp=chrome#AnyTLS",
        ];
        for link in share_links {
            let node = parse_share_link(link).ok_or_else(|| format!("分享链接解析失败：{link}"))?;
            if node.secret.is_empty() { return Err(format!("分享链接缺少凭证：{link}")); }
        }
        Ok(format!("Clash YAML 订阅解析 {} 个节点；3 类新协议分享链接解析通过", nodes.len()))
    })();
    self_test_record(&mut steps, "parse-clash-subscription", sub_result);

    if let Some(parts) = parsed_parts {
        store.imported_from = "self-test".into();
        store.imported_at = now_unix();
        store.updated_at = store.imported_at;
        store.core = "mihomo".into();
        store.nodes = parts.nodes;
        store.proxy_groups = parts.proxy_groups;
        store.rule_providers = parts.rule_providers;
        store.rules = parts.rules;
        store.final_outbound = parts.final_outbound.unwrap_or_else(|| "proxy".to_string());
        store.active_node_id = store.nodes.first().map(|n| n.id.clone()).unwrap_or_default();
        let mut p1 = free_local_port();
        let mut p2 = free_local_port();
        let mut guard = 0;
        while p2 == p1 && guard < 20 {
            p2 = free_local_port();
            guard += 1;
        }
        store.inbound.proxy_port = p1;
        store.inbound.clash_port = p2;
        store.inbound.allow_lan = false;
        store.tun.enabled = false;
        store.dns.direct_dns = "local".into();
        store.dns.bootstrap_dns = "local".into();
        store.dns.remote_dns = "https://cloudflare-dns.com/dns-query".into();
        store.dns.fake_ip = false;
        let _ = save_store_to(&root, &store);
        p1 = store.inbound.proxy_port;
        let _ = p1;

        let mihomo_check = (|| -> Result<String, String> {
            let (core, file, warnings, message) = check_config_for_store(&root, &store)?;
            if core != "mihomo" {
                return Err(format!("期望内核为 mihomo，实际 {core}"));
            }
            let cfg = fs::read_to_string(&root.join("runtime").join("config-mihomo.yaml")).map_err(|e| e.to_string())?;
            for needle in ["proxies:", "proxy-groups:", "rule-providers:", "MATCH,PROXY", "AND,((DOMAIN,example.com),(NETWORK,UDP)),REJECT", "type: hysteria2", "type: tuic", "type: anytls", "mode: rule"] {
                if !cfg.contains(needle) {
                    return Err(format!("生成的 Mihomo 配置缺少 {needle}"));
                }
            }
            Ok(format!(
                "{}；配置 {}；提示 {} 条；{}",
                core_version(&core_exe(&root, "mihomo")),
                file,
                warnings.len(),
                truncate_text(&message, 200)
            ))
        })();
        self_test_record(&mut steps, "mihomo-config-check", mihomo_check);

        let singbox_check = (|| -> Result<String, String> {
            let mut temp = store.clone();
            temp.core = "sing-box".into();
            temp.mode = "global".into();
            let (_core, file, _warnings, message) = check_config_for_store(&root, &temp)?;
            let cfg = fs::read_to_string(&file).map_err(|e| e.to_string())?;
            for needle in ["\"selector\"", "\"urltest\"", "\"hysteria2\"", "\"tuic\"", "\"anytls\""] {
                if !cfg.contains(needle) {
                    return Err(format!("生成的 sing-box 配置缺少 {needle}"));
                }
            }
            if cfg.contains("Fallback") {
                return Err("sing-box 配置不应把 fallback 策略组当作可用组输出".to_string());
            }
            Ok(format!("{}；含 select/url-test 策略组与 3 类新协议；{}", core_version(&core_exe(&root, "sing-box")), truncate_text(&message, 200)))
        })();
        self_test_record(&mut steps, "singbox-config-check", singbox_check);

        let xray_check = (|| -> Result<String, String> {
            let mut temp = store.clone();
            temp.core = "xray".into();
            let (_core, _file, _warnings, message) = check_config_for_store(&root, &temp)?;
            Ok(format!("{}；{}", core_version(&core_exe(&root, "xray")), truncate_text(&message, 200)))
        })();
        self_test_record(&mut steps, "xray-config-check", xray_check);

        let runtime_result = (|| -> Result<String, String> {
            store.core = "mihomo".into();
            let _ = stop_core_internal();
            start_core_internal(&root, &store)?;
            let outcome = (|| -> Result<String, String> {
                let status = clash_status_internal(&store);
                if !status.available {
                    return Err(format!("Clash API 不可用：{}", status.message));
                }
                if !status.groups.iter().any(|g| g.name == "PROXY") {
                    return Err(format!("Clash API 未返回 PROXY 策略组（返回 {} 个组）", status.groups.len()));
                }
                let selected = clash_select_internal(&store, "PROXY", "DIRECT")?;
                let now = selected.groups.iter().find(|g| g.name == "PROXY").map(|g| g.now.clone()).unwrap_or_default();
                if now != "DIRECT" {
                    return Err(format!("PROXY 切换后当前节点应为 DIRECT，实际 {now}"));
                }
                // 本地 HTTP 204 服务器，验证真实代理链路与策略组切换。
                let listener = TcpListener::bind("127.0.0.1:0").map_err(|e| format!("启动本地测试 HTTP 失败：{e}"))?;
                let http_port = listener.local_addr().map_err(|e| e.to_string())?.port();
                std::thread::spawn(move || {
                    for _ in 0..8 {
                        let Ok((mut s, _)) = listener.accept() else { break; };
                        let _ = s.set_read_timeout(Some(Duration::from_secs(2)));
                        let mut buf = [0u8; 512];
                        let _ = s.read(&mut buf);
                        let _ = s.write_all(b"HTTP/1.1 204 No Content\r\nContent-Length: 0\r\nConnection: close\r\n\r\n");
                    }
                });
                let target = format!("http://127.0.0.1:{http_port}/generate_204");
                let direct_resp = self_test_http_proxy_get(store.inbound.proxy_port, &target);
                if let Err(err) = direct_resp {
                    return Err(format!("选择 DIRECT 后访问本地 HTTP 失败：{err:?}"));
                }
                // Mihomo 的延迟探测不接受回环地址作为目标，这里改用默认的外部 generate_204。
                clash_set_mode_internal(&store, "global")?;
                let mode_status = clash_status_internal(&store);
                if mode_status.mode != "global" {
                    return Err(format!("Mihomo 模式切换后应为 global，实际 {}", mode_status.mode));
                }
                clash_set_mode_internal(&store, "rule")?;
                let snap = runtime_snapshot_internal(&root, &store);
                if !snap.available {
                    return Err(format!("运行快照不可用：{}", snap.message));
                }
                let delay = clash_delay_internal(&store, "DIRECT", None)?;
                let _ = clash_select_internal(&store, "PROXY", "REJECT")?;
                let reject_resp = self_test_http_proxy_get(store.inbound.proxy_port, &target);
                if reject_resp.is_ok() {
                    return Err(format!("选择 REJECT 后请求仍成功：{:?}", reject_resp.ok()));
                }
                Ok(format!(
                    "Clash API {} 组；PROXY 切换 DIRECT 成功；模式 PATCH rule/global 成功；运行快照可用（日志尾部 {} 字符）；实际 HTTP 204；DIRECT 延迟 {}ms；切换 REJECT 后拦截；{}",
                    status.groups.len(),
                    snap.log_tail.chars().count(),
                    delay,
                    core_version(&core_exe(&root, "mihomo"))
                ))
            })();
            let _ = stop_core_internal();
            outcome
        })();
        self_test_record(&mut steps, "mihomo-live-groups", runtime_result);

        let provider_result = (|| -> Result<String, String> {
            let (names, _providers) = build_clash_rule_providers(&root, &store, &mut Vec::new());
            if !names.contains_key("local-domain") {
                return Err("规则提供者 local-domain 未进入 Mihomo 配置".to_string());
            }
            Ok("规则提供者 local-domain 已载入且文件存在".to_string())
        })();
        self_test_record(&mut steps, "rule-provider", provider_result);

        let full_sub_result = (|| -> Result<String, String> {
            let body = profile_text.as_bytes().to_vec();
            let listener = TcpListener::bind("127.0.0.1:0").map_err(|e| format!("启动本地订阅 HTTP 失败：{e}"))?;
            let port = listener.local_addr().map_err(|e| e.to_string())?.port();
            std::thread::spawn(move || {
                for _ in 0..4 {
                    let Ok((mut s, _)) = listener.accept() else { break; };
                    let _ = s.set_read_timeout(Some(Duration::from_secs(2)));
                    let mut buf = [0u8; 1024];
                    let _ = s.read(&mut buf);
                    let header = format!("HTTP/1.1 200 OK\r\nContent-Type: text/yaml\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", body.len());
                    let _ = s.write_all(header.as_bytes());
                    let _ = s.write_all(&body);
                    let _ = s.flush();
                }
            });
            let mut sub_store = StandaloneStore::default();
            sub_store.subscriptions.push(StandaloneSubscription {
                id: "sub-selftest".into(),
                remarks: "full".into(),
                url: format!("http://127.0.0.1:{port}/profile.yaml"),
                enabled: true,
                via_proxy: false,
                update_mode: "full".into(),
                ..Default::default()
            });
            let count = refresh_subscription(&root, &mut sub_store, "sub-selftest")?;
            if count != 8 {
                return Err(format!("完整订阅期望 8 个节点，实际 {count}"));
            }
            if sub_store.proxy_groups.len() != 3 || sub_store.rules.len() < 8 || sub_store.rule_providers.len() != 1 {
                return Err(format!("完整订阅未同步策略组/规则/提供者：组 {}、规则 {}、提供者 {}", sub_store.proxy_groups.len(), sub_store.rules.len(), sub_store.rule_providers.len()));
            }
            if sub_store.proxy_groups.iter().any(|g| g.source != "sub-selftest") || sub_store.rules.iter().any(|r| r.source != "sub-selftest") || sub_store.rule_providers.iter().any(|p| p.source != "sub-selftest") {
                return Err("完整订阅写入的对象缺少来源标记".to_string());
            }
            Ok(format!("完整订阅同步 {} 节点、{} 策略组、{} 规则、{} 提供者", count, sub_store.proxy_groups.len(), sub_store.rules.len(), sub_store.rule_providers.len()))
        })();
        self_test_record(&mut steps, "full-clash-subscription", full_sub_result);

        let backup_result = (|| -> Result<String, String> {
            let backups = list_store_backups_internal(&root);
            if backups.is_empty() {
                return Err("未发现 store 备份文件".to_string());
            }
            Ok(format!("发现 {} 个 store 备份（可恢复）", backups.len()))
        })();
        self_test_record(&mut steps, "backup-list", backup_result);

        let tun_smoke_enabled = std::env::var("GATEDOCK_TUN_SMOKE")
            .ok()
            .filter(|v| !v.is_empty())
            .or_else(|| std::env::var("V2UI_TUN_SMOKE").ok())
            .map(|v| v == "1")
            .unwrap_or(false);
        if tun_smoke_enabled {
            run_tun_smoke_steps(&root, &store, &mut steps);
        }
    } else {
        self_test_record(&mut steps, "mihomo-config-check", Err("Clash 配置解析失败，跳过后续测试".to_string()));
        self_test_record(&mut steps, "singbox-config-check", Err("Clash 配置解析失败，跳过后续测试".to_string()));
        self_test_record(&mut steps, "xray-config-check", Err("Clash 配置解析失败，跳过后续测试".to_string()));
        self_test_record(&mut steps, "mihomo-live-groups", Err("Clash 配置解析失败，跳过后续测试".to_string()));
        self_test_record(&mut steps, "rule-provider", Err("Clash 配置解析失败，跳过后续测试".to_string()));
        self_test_record(&mut steps, "full-clash-subscription", Err("Clash 配置解析失败，跳过后续测试".to_string()));
        self_test_record(&mut steps, "backup-list", Err("Clash 配置解析失败，跳过后续测试".to_string()));
    }

    let ok = steps.iter().all(|s| s.status == "pass");
    let report = serde_json::json!({
        "ok": ok,
        "generatedAt": now_unix(),
        "workDir": root.to_string_lossy(),
        "steps": steps,
    });
    let report_path = root.join("self-test-report.json");
    let text = serde_json::to_string_pretty(&report).unwrap_or_else(|_| "{}".to_string());
    let _ = fs::write(&report_path, text);
    if ok { 0 } else { 1 }
}
