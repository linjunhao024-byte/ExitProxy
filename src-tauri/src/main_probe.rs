use super::*;

pub(super) fn json_map_insert(map: &mut Map<String, Value>, key: &str, value: String) {
    if !value.trim().is_empty() {
        map.insert(key.to_string(), Value::String(value));
    }
}

pub(super) fn build_stream_settings(row: &ProfileRow) -> Map<String, Value> {
    let network = if row.network.trim().is_empty() {
        "raw".to_string()
    } else {
        row.network.trim().to_string()
    };
    let security = row.stream_security.trim().to_string();

    let mut stream = Map::new();
    stream.insert("network".to_string(), Value::String(network.clone()));
    if !security.is_empty() {
        stream.insert("security".to_string(), Value::String(security.clone()));
    }

    let host = {
        let h = json_text_field(&row.transport_extra, "Host");
        if h.is_empty() {
            row.request_host.clone()
        } else {
            h
        }
    };
    let path = {
        let p = json_text_field(&row.transport_extra, "Path");
        if p.is_empty() {
            row.path.clone()
        } else {
            p
        }
    };

    if security == "reality" {
        let mut reality = Map::new();
        json_map_insert(&mut reality, "serverName", row.sni.clone());
        reality.insert(
            "fingerprint".to_string(),
            Value::String(if row.fingerprint.trim().is_empty() {
                "chrome".to_string()
            } else {
                row.fingerprint.trim().to_string()
            }),
        );
        reality.insert("show".to_string(), Value::Bool(false));
        json_map_insert(&mut reality, "publicKey", row.public_key.clone());
        json_map_insert(&mut reality, "shortId", row.short_id.clone());
        reality.insert(
            "spiderX".to_string(),
            Value::String(if row.spider_x.trim().is_empty() {
                "/".to_string()
            } else {
                row.spider_x.trim().to_string()
            }),
        );
        json_map_insert(&mut reality, "mldsa65Verify", row.mldsa65_verify.clone());
        stream.insert("realitySettings".to_string(), Value::Object(reality));
    } else if security == "tls" {
        let mut tls = Map::new();
        json_map_insert(&mut tls, "serverName", row.sni.clone());
        json_map_insert(&mut tls, "fingerprint", row.fingerprint.clone());
        json_map_insert(&mut tls, "echConfigList", row.ech_config_list.clone());
        json_map_insert(
            &mut tls,
            "verifyPeerCertByName",
            row.verify_peer_cert_by_name.clone(),
        );
        if matches!(
            row.allow_insecure.trim().to_lowercase().as_str(),
            "true" | "1" | "yes"
        ) {
            tls.insert("allowInsecure".to_string(), Value::Bool(true));
        }
        let alpn = row
            .alpn
            .split(',')
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .collect::<Vec<_>>();
        if !alpn.is_empty() {
            tls.insert(
                "alpn".to_string(),
                Value::Array(alpn.into_iter().map(Value::String).collect()),
            );
        }
        stream.insert("tlsSettings".to_string(), Value::Object(tls));
    }

    match network.to_lowercase().as_str() {
        "ws" | "websocket" => {
            let mut ws = Map::new();
            json_map_insert(&mut ws, "host", host);
            json_map_insert(&mut ws, "path", path);
            stream.insert("wsSettings".to_string(), Value::Object(ws));
        }
        "grpc" => {
            let mut grpc = Map::new();
            json_map_insert(&mut grpc, "authority", host);
            json_map_insert(&mut grpc, "serviceName", path);
            stream.insert("grpcSettings".to_string(), Value::Object(grpc));
        }
        "httpupgrade" => {
            let mut httpupgrade = Map::new();
            json_map_insert(&mut httpupgrade, "host", host);
            json_map_insert(&mut httpupgrade, "path", path);
            stream.insert("httpupgradeSettings".to_string(), Value::Object(httpupgrade));
        }
        "xhttp" | "splithttp" => {
            let mut xhttp = Map::new();
            json_map_insert(&mut xhttp, "host", host);
            json_map_insert(&mut xhttp, "path", path);
            let mode = json_text_field(&row.transport_extra, "XhttpMode");
            json_map_insert(&mut xhttp, "mode", mode);
            stream.insert("xhttpSettings".to_string(), Value::Object(xhttp));
        }
        _ => {}
    }

    stream
}

pub(super) fn build_outbound(row: &ProfileRow) -> Result<Value, String> {
    let protocol = protocol_name(row.config_type);
    let stream = build_stream_settings(row);

    match row.config_type {
        5 => {
            let flow = {
                let f = json_text_field(&row.proto_extra, "Flow");
                if f.is_empty() {
                    row.flow.clone()
                } else {
                    f
                }
            };
            let encryption = {
                let e = json_text_field(&row.proto_extra, "VlessEncryption");
                if e.is_empty() {
                    "none".to_string()
                } else {
                    e
                }
            };
            let mut settings = Map::new();
            settings.insert("address".to_string(), Value::String(row.address.clone()));
            settings.insert("port".to_string(), Value::Number(row.port.into()));
            settings.insert("email".to_string(), Value::String("t@t.tt".to_string()));
            settings.insert("id".to_string(), Value::String(row.password.clone()));
            settings.insert("encryption".to_string(), Value::String(encryption));
            if !flow.trim().is_empty() {
                settings.insert("flow".to_string(), Value::String(flow));
            }
            Ok(json!({
                "tag": "proxy",
                "protocol": "vless",
                "settings": Value::Object(settings),
                "streamSettings": Value::Object(stream),
                "mux": {"enabled": false, "concurrency": -1}
            }))
        }
        1 => {
            let alter_id = json_text_field(&row.proto_extra, "AlterId")
                .parse::<i64>()
                .unwrap_or(0);
            let vmess_security = {
                let s = json_text_field(&row.proto_extra, "VmessSecurity");
                if s.is_empty() {
                    "auto".to_string()
                } else {
                    s
                }
            };
            let settings = json!({
                "address": row.address,
                "port": row.port,
                "id": row.password,
                "alterId": alter_id,
                "security": vmess_security,
                "email": "t@t.tt"
            });
            Ok(json!({
                "tag": "proxy",
                "protocol": "vmess",
                "settings": settings,
                "streamSettings": Value::Object(stream),
                "mux": {"enabled": false, "concurrency": -1}
            }))
        }
        6 => {
            let settings = json!({
                "address": row.address,
                "port": row.port,
                "password": row.password
            });
            Ok(json!({
                "tag": "proxy",
                "protocol": "trojan",
                "settings": settings,
                "streamSettings": Value::Object(stream),
                "mux": {"enabled": false, "concurrency": -1}
            }))
        }
        3 => {
            let method = {
                let m = json_text_field(&row.proto_extra, "SsMethod");
                if m.is_empty() {
                    "aes-128-gcm".to_string()
                } else {
                    m
                }
            };
            let settings = json!({
                "address": row.address,
                "port": row.port,
                "method": method,
                "password": row.password
            });
            Ok(json!({
                "tag": "proxy",
                "protocol": "shadowsocks",
                "settings": settings,
                "streamSettings": Value::Object(stream)
            }))
        }
        _ => Err(format!(
            "暂不支持对 {} 协议执行实测延迟（支持 VLESS / VMess / Trojan / Shadowsocks）",
            protocol
        )),
    }
}

pub(super) struct ProbePlan {
    exe: PathBuf,
    dir: PathBuf,
    config: Value,
}

pub(super) fn build_probe_tls(row: &ProfileRow, with_utls: bool) -> Map<String, Value> {
    let mut tls = Map::new();
    tls.insert("enabled".to_string(), Value::Bool(true));
    let sni = if row.sni.trim().is_empty() {
        row.address.trim()
    } else {
        row.sni.trim()
    };
    if !sni.is_empty() {
        tls.insert("server_name".to_string(), Value::String(sni.to_string()));
    }
    if value_bool(Some(&Value::String(row.allow_insecure.clone()))) {
        tls.insert("insecure".to_string(), Value::Bool(true));
    }
    let alpn: Vec<Value> = row
        .alpn
        .split(',')
        .map(str::trim)
        .filter(|item| !item.is_empty())
        .map(|item| Value::String(item.to_string()))
        .collect();
    if !alpn.is_empty() {
        tls.insert("alpn".to_string(), Value::Array(alpn));
    }
    if with_utls {
        let fp = row.fingerprint.trim();
        if !fp.is_empty() && !fp.eq_ignore_ascii_case("none") {
            tls.insert(
                "utls".to_string(),
                json!({"enabled": true, "fingerprint": fp}),
            );
        }
    }
    tls
}

pub(super) fn build_singbox_outbound(row: &ProfileRow) -> Result<Value, String> {
    let server = row.address.trim();
    if server.is_empty() {
        return Err("节点缺少服务器地址，无法测速".to_string());
    }
    if row.port == 0 {
        return Err("节点缺少有效端口，无法测速".to_string());
    }
    let mut out = Map::new();
    out.insert("tag".to_string(), json!("proxy"));
    out.insert("server".to_string(), json!(server));
    out.insert("server_port".to_string(), json!(row.port));

    match row.config_type {
        7 => {
            let password = row.password.trim();
            if password.is_empty() {
                return Err("Hysteria2 节点缺少密码，无法测速".to_string());
            }
            out.insert("type".to_string(), json!("hysteria2"));
            out.insert("password".to_string(), json!(password));
            let obfs_password = json_text_field(&row.proto_extra, "SalamanderPass");
            if !obfs_password.trim().is_empty() {
                let min_packet = json_text_field(&row.proto_extra, "GeckoMinPacketSize");
                let max_packet = json_text_field(&row.proto_extra, "GeckoMaxPacketSize");
                let obfs_type = if !min_packet.trim().is_empty() || !max_packet.trim().is_empty() {
                    "gecko"
                } else {
                    "salamander"
                };
                out.insert(
                    "obfs".to_string(),
                    json!({"type": obfs_type, "password": obfs_password.trim()}),
                );
            }
            for (extra_key, field) in [("UpMbps", "up_mbps"), ("DownMbps", "down_mbps")] {
                if let Ok(value) = json_text_field(&row.proto_extra, extra_key).parse::<u64>() {
                    if value > 0 {
                        out.insert(field.to_string(), json!(value));
                    }
                }
            }
            out.insert(
                "tls".to_string(),
                Value::Object(build_probe_tls(row, false)),
            );
        }
        8 => {
            let uuid = row.username.trim();
            if uuid.is_empty() {
                return Err("TUIC 节点缺少 UUID（用户名），无法测速".to_string());
            }
            out.insert("type".to_string(), json!("tuic"));
            out.insert("uuid".to_string(), json!(uuid));
            out.insert("password".to_string(), json!(row.password.trim()));
            let congestion = json_text_field(&row.proto_extra, "CongestionControl");
            if !congestion.trim().is_empty() {
                out.insert(
                    "congestion_control".to_string(),
                    json!(congestion.trim()),
                );
            }
            out.insert(
                "tls".to_string(),
                Value::Object(build_probe_tls(row, false)),
            );
        }
        11 => {
            let password = row.password.trim();
            if password.is_empty() {
                return Err("AnyTLS 节点缺少密码，无法测速".to_string());
            }
            out.insert("type".to_string(), json!("anytls"));
            out.insert("password".to_string(), json!(password));
            out.insert(
                "tls".to_string(),
                Value::Object(build_probe_tls(row, true)),
            );
        }
        _ => {
            return Err(format!(
                "sing-box 测速不支持 {} 协议",
                protocol_name(row.config_type)
            ))
        }
    }
    Ok(Value::Object(out))
}

pub(super) fn build_probe_plan(root: &Path, row: &ProfileRow, port: u16) -> Result<ProbePlan, String> {
    match row.config_type {
        5 | 1 | 6 | 3 => {
            let exe = root.join("bin").join("xray").join("xray.exe");
            if !exe.is_file() {
                return Err(format!(
                    "未找到 xray 测速核心：{}\n请确认 v2rayN 已安装 xray 核心。",
                    exe.display()
                ));
            }
            let dir = exe
                .parent()
                .map(|p| p.to_path_buf())
                .unwrap_or_else(|| root.to_path_buf());
            let outbound = build_outbound(row)?;
            let config = json!({
                "log": {"loglevel": "warning"},
                "inbounds": [{
                    "listen": "127.0.0.1",
                    "port": port,
                    "protocol": "http",
                    "settings": {"timeout": 0}
                }],
                "outbounds": [
                    outbound,
                    {"protocol": "freedom", "tag": "direct"}
                ]
            });
            Ok(ProbePlan { exe, dir, config })
        }
        7 | 8 | 11 => {
            let exe = root
                .join("bin")
                .join("sing_box")
                .join("sing-box.exe");
            if !exe.is_file() {
                return Err(format!(
                    "未找到 sing-box 测速核心：{}\n请确认 v2rayN 已安装 sing-box 核心（Hysteria2 / TUIC / AnyTLS 测速需要）。",
                    exe.display()
                ));
            }
            let dir = exe
                .parent()
                .map(|p| p.to_path_buf())
                .unwrap_or_else(|| root.to_path_buf());
            let outbound = build_singbox_outbound(row)?;
            let config = json!({
                "log": {"level": "warn"},
                "inbounds": [{
                    "type": "http",
                    "tag": "probe-in",
                    "listen": "127.0.0.1",
                    "listen_port": port
                }],
                "outbounds": [outbound],
                "route": {"final": "proxy"}
            });
            Ok(ProbePlan { exe, dir, config })
        }
        _ => Err(format!(
            "暂不支持对 {} 协议执行实测延迟（支持 VLESS / VMess / Trojan / Shadowsocks / Hysteria2 / TUIC / AnyTLS）",
            protocol_name(row.config_type)
        )),
    }
}

pub(super) fn spawn_probe_core(plan: &ProbePlan, config_path: &Path) -> Result<Child, String> {
    let mut cmd = Command::new(&plan.exe);
    hide_window(&mut cmd);
    cmd.arg("run")
        .arg("-c")
        .arg(config_path)
        .current_dir(&plan.dir)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    cmd.spawn()
        .map_err(|e| format!("启动测速核心失败：{e}"))
}

pub(super) fn wait_probe_core_ready(child: &mut Child, port: u16, max_wait_ms: u64) -> bool {
    let deadline = Instant::now() + Duration::from_millis(max_wait_ms);
    while Instant::now() < deadline {
        if TcpStream::connect_timeout(
            &SocketAddr::from(([127, 0, 0, 1], port)),
            Duration::from_millis(120),
        )
        .is_ok()
        {
            return true;
        }
        if let Ok(Some(_)) = child.try_wait() {
            return false;
        }
        std::thread::sleep(Duration::from_millis(40));
    }
    false
}

pub(super) fn free_local_port() -> Result<u16, String> {
    let listener = TcpListener::bind(("127.0.0.1", 0))
        .map_err(|e| format!("分配本地测试端口失败：{e}"))?;
    let port = listener
        .local_addr()
        .map_err(|e| format!("读取本地测试端口失败：{e}"))?
        .port();
    Ok(port)
}

pub(super) fn run_delay_probe(plan: &ProbePlan, config_path: &Path, port: u16) -> Result<i32, String> {
    let mut child = spawn_probe_core(plan, config_path)?;

    let result = (|| -> Result<i32, String> {
        if !wait_probe_core_ready(&mut child, port, 4500) {
            return Err("测速核心启动超时".to_string());
        }

        let started = Instant::now();
        let mut stream = TcpStream::connect_timeout(
            &SocketAddr::from(([127, 0, 0, 1], port)),
            Duration::from_secs(2),
        )
        .map_err(|e| format!("连接测速端口失败：{e}"))?;
        let _ = stream.set_read_timeout(Some(Duration::from_secs(6)));
        let _ = stream.set_write_timeout(Some(Duration::from_secs(3)));
        let request = "GET http://www.gstatic.com/generate_204 HTTP/1.1\r\nHost: www.gstatic.com\r\nProxy-Connection: keep-alive\r\nConnection: close\r\n\r\n";
        stream
            .write_all(request.as_bytes())
            .map_err(|e| format!("发送测速请求失败：{e}"))?;
        let mut buf = [0u8; 256];
        let n = stream
            .read(&mut buf)
            .map_err(|e| format!("等待节点响应超时：{e}"))?;
        if n == 0 {
            return Err("节点未返回数据".to_string());
        }
        let head = String::from_utf8_lossy(&buf[..n]);
        let first_line = head.lines().next().unwrap_or("").trim().to_string();
        if first_line.contains(" 204") || first_line.contains(" 200") {
            Ok((started.elapsed().as_millis() as i32).max(1))
        } else {
            let short: String = first_line.chars().take(72).collect();
            Err(format!("节点返回异常：{short}"))
        }
    })();

    let _ = child.kill();
    let _ = child.wait();
    result
}

#[tauri::command]
pub async fn test_node_delay(
    app: tauri::AppHandle,
    config_path: String,
    node_id: String,
    node_name: Option<String>,
) -> Result<DelayResult, String> {
    let result = tauri::async_runtime::spawn_blocking(move || test_node_delay_blocking(config_path, node_id))
        .await
        .map_err(|e| format!("测速任务失败：{e}"))?;
    if let Ok(ref delay) = result {
        if let Some(dir) = crate::app_config_dir(&app) {
            let name = node_name.as_deref().unwrap_or("");
            let _ = crate::history::record_latency_result(&dir, delay, name);
        }
    }
    result
}

pub(super) fn test_node_delay_blocking(config_path: String, node_id: String) -> Result<DelayResult, String> {
    let root = normalize_v2rayn_dir(&config_path);
    let snapshot = read_db_snapshot(&root)?;
    let row = snapshot
        .rows
        .iter()
        .find(|r| r.id == node_id)
        .cloned()
        .ok_or_else(|| "未找到该节点".to_string())?;

    let port = free_local_port()?;
    let plan = build_probe_plan(&root, &row, port)?;

    let tmp_name = format!(
        "v2rayn_webui_test_{}_{}.json",
        std::process::id(),
        TEMP_COUNTER.fetch_add(1, Ordering::Relaxed)
    );
    let tmp_path = std::env::temp_dir().join(tmp_name);
    let serialized = serde_json::to_vec(&plan.config).map_err(|e| format!("生成测速配置失败：{e}"))?;
    if let Err(e) = fs::write(&tmp_path, serialized) {
        return Err(format!("写入临时测速配置失败：{e}"));
    }

    let probe = run_delay_probe(&plan, &tmp_path, port);
    let _ = fs::remove_file(&tmp_path);

    let tested_at = now_unix();
    match probe {
        Ok(delay) => Ok(DelayResult {
            node_id,
            delay,
            ok: true,
            error: None,
            tested_at,
        }),
        Err(error) => Ok(DelayResult {
            node_id,
            delay: -1,
            ok: false,
            error: Some(error),
            tested_at,
        }),
    }
}

pub(super) fn normalize_probe_url(input: &str) -> Result<String, String> {
    let trimmed = input.trim();
    if trimmed.is_empty() {
        return Err("请输入要测试的网址".to_string());
    }
    if trimmed.chars().count() > 2048 {
        return Err("网址过长（最多 2048 个字符）".to_string());
    }
    if trimmed.chars().any(|c| c.is_whitespace() || c.is_control()) {
        return Err("网址不能包含空白或控制字符".to_string());
    }
    let lower = trimmed.to_ascii_lowercase();
    let rest = if let Some(r) = lower.strip_prefix("https://") {
        r
    } else if let Some(r) = lower.strip_prefix("http://") {
        r
    } else {
        return Err("仅支持 http:// 或 https:// 开头的网址".to_string());
    };
    let host = rest
        .split(|c| c == '/' || c == '?' || c == '#')
        .next()
        .unwrap_or("");
    if host.is_empty() || host.starts_with(':') {
        return Err("网址缺少有效主机名".to_string());
    }
    Ok(trimmed.to_string())
}

pub(super) fn friendly_curl_error(code: Option<i32>, stderr: &str, timeout_sec: u64) -> String {
    let timeout_hint = format!("请求超时（超过 {timeout_sec} 秒）");
    let hint = match code {
        Some(28) => Some(timeout_hint.as_str()),
        Some(6) => Some("无法解析目标域名"),
        Some(7) => Some("无法连接目标服务器"),
        Some(35) | Some(60) => Some("TLS 握手或证书校验失败"),
        Some(47) => Some("重定向次数超过 3 次"),
        Some(52) => Some("节点未返回任何数据"),
        Some(56) => Some("接收响应时连接被中断"),
        Some(97) => Some("无法与本地代理完成握手"),
        _ => None,
    };
    let detail: String = stderr
        .lines()
        .map(|line| line.trim())
        .find(|line| !line.is_empty())
        .unwrap_or("")
        .chars()
        .take(160)
        .collect();
    match (hint, detail.is_empty()) {
        (Some(h), false) => format!("{h}（{detail}）"),
        (Some(h), true) => h.to_string(),
        (None, false) => detail,
        (None, true) => format!("curl 退出码 {}", code.unwrap_or(-1)),
    }
}

#[derive(Debug, Clone, PartialEq)]
pub(super) struct ProbeOutcome {
    pub(super) status: u16,
    pub(super) latency_ms: u32,
    pub(super) ttfb_ms: u32,
    pub(super) dns_ms: u32,
    pub(super) tcp_ms: u32,
    pub(super) tls_ms: u32,
    pub(super) wait_ms: u32,
    pub(super) redirects: u32,
    pub(super) remote_ip: String,
    pub(super) size_bytes: u64,
    pub(super) final_url: String,
}

pub(super) fn seconds_to_ms(raw: &str) -> u32 {
    let secs = raw.trim().parse::<f64>().unwrap_or(0.0);
    if !secs.is_finite() || secs <= 0.0 {
        return 0;
    }
    (secs * 1000.0).round().min(u32::MAX as f64) as u32
}

pub(super) fn parse_probe_write_out(stdout: &str) -> Result<ProbeOutcome, String> {
    let text = stdout.trim();
    let parts: Vec<&str> = text.splitn(10, '|').collect();
    if parts.len() < 10 {
        let short: String = text.chars().take(120).collect();
        return Err(format!("无法解析探测结果：{short}"));
    }
    let status_raw = parts[0].trim();
    let total_raw = parts[5].trim();
    let ttfb_raw = parts[4].trim();
    if status_raw.is_empty() || total_raw.is_empty() || ttfb_raw.is_empty() {
        let short: String = text.chars().take(120).collect();
        return Err(format!("无法解析探测结果：{short}"));
    }
    let status: u16 = status_raw
        .parse()
        .map_err(|_| format!("无法解析 HTTP 状态码：{status_raw}"))?;
    if status == 0 {
        return Err("未收到 HTTP 响应".to_string());
    }
    let latency_ms = seconds_to_ms(total_raw);
    let ttfb_ms = seconds_to_ms(ttfb_raw).min(latency_ms);
    let dns_ms = seconds_to_ms(parts[1]).min(latency_ms);
    let connect_total_ms = seconds_to_ms(parts[2]).min(latency_ms);
    let tcp_ms = connect_total_ms.saturating_sub(dns_ms).min(latency_ms);
    let appconnect_total_ms = seconds_to_ms(parts[3]).min(latency_ms);
    let tls_ms = if appconnect_total_ms > 0 {
        appconnect_total_ms
            .saturating_sub(connect_total_ms)
            .min(latency_ms)
    } else {
        0
    };
    let wait_base = if appconnect_total_ms > 0 {
        appconnect_total_ms
    } else {
        connect_total_ms
    };
    let wait_ms = ttfb_ms.saturating_sub(wait_base.min(ttfb_ms));
    let redirects = parts[6].trim().parse::<u32>().unwrap_or(0);
    let remote_ip = parts[7].trim().to_string();
    let size_bytes = parts[8]
        .trim()
        .parse::<f64>()
        .ok()
        .filter(|value| value.is_finite() && *value >= 0.0)
        .map(|value| value.round() as u64)
        .unwrap_or(0);
    let final_url = parts[9].trim().to_string();
    Ok(ProbeOutcome {
        status,
        latency_ms,
        ttfb_ms,
        dns_ms,
        tcp_ms,
        tls_ms,
        wait_ms,
        redirects,
        remote_ip,
        size_bytes,
        final_url,
    })
}

pub(super) fn run_url_probe(
    plan: &ProbePlan,
    config_path: &Path,
    port: u16,
    url: &str,
    timeout_sec: u64,
) -> Result<ProbeOutcome, String> {
    let mut child = spawn_probe_core(plan, config_path)?;
    let connect_timeout = timeout_sec.saturating_sub(2).max(1);

    let result = (|| -> Result<ProbeOutcome, String> {
        if !wait_probe_core_ready(&mut child, port, 4500) {
            return Err("测速核心启动超时".to_string());
        }

        let mut curl = Command::new(crate::platform::curl_program());
        hide_window(&mut curl);
        curl.arg("--silent")
            .arg("--show-error")
            .arg("--max-time")
            .arg(timeout_sec.to_string())
            .arg("--connect-timeout")
            .arg(connect_timeout.to_string())
            .arg("--location")
            .arg("--max-redirs")
            .arg("3")
            .arg("--proto")
            .arg("=http,https")
            .arg("--proto-redir")
            .arg("=http,https")
            .arg("--proxy")
            .arg(format!("http://127.0.0.1:{port}"))
            .arg("--output")
            .arg("NUL")
            .arg("--write-out")
            .arg("%{http_code}|%{time_dns}|%{time_connect}|%{time_appconnect}|%{time_starttransfer}|%{time_total}|%{num_redirects}|%{remote_ip}|%{size_download}|%{url_effective}")
            .arg("--user-agent")
            .arg("GateDock-URLProbe/0.13.4")
            .arg(url)
            .env("NO_PROXY", "")
            .env("no_proxy", "")
            .stdin(Stdio::null());
        let out = curl
            .output()
            .map_err(|e| format!("调用 curl.exe 失败：{e}"))?;
        let stdout = String::from_utf8_lossy(&out.stdout);
        let stderr = String::from_utf8_lossy(&out.stderr);
        if !out.status.success() {
            return Err(friendly_curl_error(out.status.code(), &stderr, timeout_sec));
        }
        parse_probe_write_out(&stdout)
    })();

    let _ = child.kill();
    let _ = child.wait();
    result
}

#[tauri::command]
pub async fn test_node_url(
    config_path: String,
    node_id: String,
    url: String,
    timeout_sec: Option<u64>,
) -> Result<UrlProbeResult, String> {
    tauri::async_runtime::spawn_blocking(move || {
        test_node_url_blocking(config_path, node_id, url, timeout_sec)
    })
    .await
    .map_err(|e| format!("网址测试任务失败：{e}"))?
}

pub(super) fn test_node_url_blocking(
    config_path: String,
    node_id: String,
    url: String,
    timeout_sec: Option<u64>,
) -> Result<UrlProbeResult, String> {
    let timeout_sec = timeout_sec.unwrap_or(10).clamp(3, 30);
    let target_url = normalize_probe_url(&url)?;
    let root = normalize_v2rayn_dir(&config_path);
    let snapshot = read_db_snapshot(&root)?;
    let row = snapshot
        .rows
        .iter()
        .find(|r| r.id == node_id)
        .cloned()
        .ok_or_else(|| "未找到该节点".to_string())?;

    let port = free_local_port()?;
    let plan = build_probe_plan(&root, &row, port)?;

    let tmp_name = format!(
        "v2rayn_webui_url_{}_{}.json",
        std::process::id(),
        TEMP_COUNTER.fetch_add(1, Ordering::Relaxed)
    );
    let tmp_path = std::env::temp_dir().join(tmp_name);
    let serialized = serde_json::to_vec(&plan.config).map_err(|e| format!("生成测速配置失败：{e}"))?;
    if let Err(e) = fs::write(&tmp_path, serialized) {
        return Err(format!("写入临时测速配置失败：{e}"));
    }

    let probe = run_url_probe(&plan, &tmp_path, port, &target_url, timeout_sec);
    let _ = fs::remove_file(&tmp_path);

    let tested_at = now_unix();
    match probe {
        Ok(outcome) => Ok(UrlProbeResult {
            node_id,
            url: target_url,
            ok: true,
            status: outcome.status,
            latency_ms: outcome.latency_ms,
            ttfb_ms: outcome.ttfb_ms,
            final_url: outcome.final_url,
            remote_ip: outcome.remote_ip,
            redirects: outcome.redirects,
            size_bytes: outcome.size_bytes,
            dns_ms: outcome.dns_ms,
            tcp_ms: outcome.tcp_ms,
            tls_ms: outcome.tls_ms,
            wait_ms: outcome.wait_ms,
            error: None,
            tested_at,
        }),
        Err(error) => Ok(UrlProbeResult {
            node_id,
            url: target_url,
            ok: false,
            status: 0,
            latency_ms: 0,
            ttfb_ms: 0,
            final_url: String::new(),
            remote_ip: String::new(),
            redirects: 0,
            size_bytes: 0,
            dns_ms: 0,
            tcp_ms: 0,
            tls_ms: 0,
            wait_ms: 0,
            error: Some(error),
            tested_at,
        }),
    }
}

