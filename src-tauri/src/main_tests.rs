    use super::*;

    #[test]
    fn legacy_app_data_prefers_gatedock_rename_source_over_v2rayn() {
        let root = std::env::temp_dir().join(format!(
            "gatedock-migrate-select-{}-{}",
            std::process::id(),
            TEMP_COUNTER.fetch_add(1, Ordering::Relaxed)
        ));
        let _ = fs::remove_dir_all(&root);
        let new_dir = root.join("com.gatedock.app");
        let old_rename = root.join("com.exitproxy.app");
        let old_v2rayn = root.join("com.v2rayn.webui");
        fs::create_dir_all(&old_v2rayn).unwrap();
        assert_eq!(find_legacy_app_data_dir(&root, &new_dir), Some(old_v2rayn.clone()));
        fs::create_dir_all(&old_rename).unwrap();
        assert_eq!(find_legacy_app_data_dir(&root, &new_dir), Some(old_rename.clone()));
        assert_eq!(find_legacy_app_data_dir(&root, &old_rename), Some(old_v2rayn.clone()));
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn copy_dir_recursive_copies_nested_files() {
        let root = std::env::temp_dir().join(format!(
            "gatedock-migrate-test-{}-{}",
            std::process::id(),
            TEMP_COUNTER.fetch_add(1, Ordering::Relaxed)
        ));
        let _ = fs::remove_dir_all(&root);
        let src = root.join("legacy");
        let dst = root.join("current");
        fs::create_dir_all(src.join("nested")).unwrap();
        fs::write(src.join("settings.json"), b"{\"ok\":true}").unwrap();
        fs::write(src.join("nested").join("data.txt"), b"hello").unwrap();
        copy_dir_recursive(&src, &dst).unwrap();
        assert_eq!(fs::read(dst.join("settings.json")).unwrap(), b"{\"ok\":true}");
        assert_eq!(fs::read(dst.join("nested").join("data.txt")).unwrap(), b"hello");
        let _ = fs::remove_dir_all(&root);
    }

    fn real_v2rayn_root() -> PathBuf {
        std::env::var_os("GATEDOCK_TEST_V2RAYN_DIR")
            .map(PathBuf::from)
            .unwrap_or_default()
    }

    fn temp_root_with_db_copy() -> Option<PathBuf> {
        let src = real_v2rayn_root();
        let src_db = src.join("guiConfigs").join("guiNDB.db");
        let src_cfg = src.join("guiConfigs").join("guiNConfig.json");
        if !src_db.is_file() || !src_cfg.is_file() {
            return None;
        }
        let dir = std::env::temp_dir().join(format!(
            "gatedock_test_{}_{}",
            std::process::id(),
            TEMP_COUNTER.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir_all(dir.join("guiConfigs")).ok()?;
        fs::copy(&src_db, dir.join("guiConfigs").join("guiNDB.db")).ok()?;
        fs::copy(&src_cfg, dir.join("guiConfigs").join("guiNConfig.json")).ok()?;
        Some(dir)
    }

    #[test]
    fn classify_route_entries() {
        match classify_route_entry("https://client.falixnodes.net/create").unwrap() {
            RouteEntry::Domain(v) => assert_eq!(v, "domain:client.falixnodes.net"),
            _ => panic!("expected domain"),
        }
        match classify_route_entry("*.Example.COM").unwrap() {
            RouteEntry::Domain(v) => assert_eq!(v, "domain:example.com"),
            _ => panic!("expected domain"),
        }
        match classify_route_entry("full:api.example.com").unwrap() {
            RouteEntry::Domain(v) => assert_eq!(v, "full:api.example.com"),
            _ => panic!("expected full domain"),
        }
        match classify_route_entry("203.0.113.10").unwrap() {
            RouteEntry::Ip(v) => assert_eq!(v, "203.0.113.10"),
            _ => panic!("expected ip"),
        }
        match classify_route_entry("10.0.0.0/8").unwrap() {
            RouteEntry::Ip(v) => assert_eq!(v, "10.0.0.0/8"),
            _ => panic!("expected cidr"),
        }
        match classify_route_entry("https://example.com:8443/path?x=1").unwrap() {
            RouteEntry::Domain(v) => assert_eq!(v, "domain:example.com"),
            _ => panic!("expected domain with stripped port"),
        }
        match classify_route_entry("2001:db8::1/64").unwrap() {
            RouteEntry::Ip(v) => assert_eq!(v, "2001:db8::1/64"),
            _ => panic!("expected ipv6 cidr"),
        }
        assert!(classify_route_entry("localhost").is_err());
        assert!(classify_route_entry("10.0.0.1/33").is_err());
        assert!(classify_route_entry("bad domain").is_err());
    }

    #[test]
    fn routing_roundtrip_on_db_copy() {
        let Some(dir) = temp_root_with_db_copy() else {
            return;
        };
        let config_path = dir.to_string_lossy().to_string();
        let initial = build_routing_view(&dir).unwrap();
        let before = read_active_routing(&dir).unwrap().2;
        let updated = add_direct_rule_blocking(
            config_path.clone(),
            initial.routing_id.clone(),
            "https://test-direct.example.com/a\n192.0.2.0/24".to_string(),
            "单元测试规则".to_string(),
        )
        .unwrap();
        assert_eq!(updated.rule_num, initial.rule_num + 1);
        assert!(updated.rules[0].managed);
        assert!(updated.rules[0]
            .domains
            .contains(&"domain:test-direct.example.com".to_string()));
        assert!(updated.rules[0].ips.contains(&"192.0.2.0/24".to_string()));

        let backups = fs::read_dir(dir.join("guiConfigs"))
            .unwrap()
            .filter_map(|e| e.ok())
            .filter(|e| e.file_name().to_string_lossy().contains(".bak-webui-"))
            .count();
        assert_eq!(backups, 1);

        let duplicate = add_direct_rule_blocking(
            config_path.clone(),
            initial.routing_id.clone(),
            "test-direct.example.com".to_string(),
            String::new(),
        );
        assert!(duplicate.is_err());

        let new_id = updated.rules[0].id.clone();
        let after = delete_webui_rule_blocking(config_path, initial.routing_id, new_id).unwrap();
        assert_eq!(after.rule_num, initial.rule_num);
        assert_eq!(read_active_routing(&dir).unwrap().2, before);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn parses_clash_controller_ports() {
        assert_eq!(parse_port_from_controller("127.0.0.1:10814"), Some(10814));
        assert_eq!(parse_port_from_controller("http://127.0.0.1:9090/"), Some(9090));
        assert_eq!(parse_port_from_controller("9091"), Some(9091));
        assert_eq!(parse_port_from_controller("[::1]:9093"), Some(9093));
        assert_eq!(parse_port_from_controller(""), None);
        assert_eq!(parse_port_from_controller("127.0.0.1:abc"), None);
    }

    #[test]
    fn routing_edit_operations_on_db_copy() {
        let Some(dir) = temp_root_with_db_copy() else {
            return;
        };
        let config_path = dir.to_string_lossy().to_string();
        let (routing_id, _name, mut raw_rules) = read_active_routing(&dir).unwrap();
        assert!(raw_rules.len() >= 2);
        let original_ids: Vec<String> = raw_rules
            .iter()
            .map(|rule| value_string(rule.get("Id")))
            .collect();
        let index = raw_rules.len().saturating_sub(1).max(1);
        if let Some(obj) = raw_rules[index].as_object_mut() {
            obj.insert("X-WebUITest".to_string(), Value::String("keep-me".to_string()));
        }
        write_routing_rules(&dir, &routing_id, &raw_rules).unwrap();
        let initial = build_routing_view(&dir).unwrap();
        let target_id = initial.rules[index].id.clone();

        let toggled = set_routing_rule_enabled_blocking(
            config_path.clone(),
            routing_id.clone(),
            index,
            false,
        )
        .unwrap();
        assert!(!toggled.rules[index].enabled);

        let moved = move_routing_rule_blocking(
            config_path.clone(),
            routing_id.clone(),
            index,
            "up".to_string(),
        )
        .unwrap();
        assert_eq!(moved.rules[index - 1].id, target_id);
        assert!(move_routing_rule_blocking(
            config_path.clone(),
            routing_id.clone(),
            0,
            "up".to_string()
        )
        .is_err());

        let patch = RoutingRulePatch {
            remarks: "编辑测试".to_string(),
            outbound_tag: "proxy".to_string(),
            enabled: true,
            domains: vec!["example.org".to_string(), "https://sub.example.org/path".to_string()],
            ips: vec!["192.0.2.10".to_string()],
            ports: "443,80".to_string(),
            network: "TCP".to_string(),
            processes: vec!["chrome.exe".to_string()],
        };
        let updated = update_routing_rule_blocking(
            config_path,
            routing_id,
            index - 1,
            patch,
        )
        .unwrap();
        let edited = &updated.rules[index - 1];
        assert_eq!(edited.remarks, "编辑测试");
        assert_eq!(edited.outbound_tag, "proxy");
        assert!(edited.enabled);
        assert_eq!(edited.domains, vec!["domain:example.org", "domain:sub.example.org"]);
        assert_eq!(edited.ips, vec!["192.0.2.10"]);
        assert_eq!(edited.ports, "443,80");
        assert_eq!(edited.network, "tcp");
        assert_eq!(edited.processes, vec!["chrome.exe"]);
        let (_, _, rendered) = read_active_routing(&dir).unwrap();
        assert_eq!(rendered[index - 1].get("X-WebUITest").and_then(|v| v.as_str()), Some("keep-me"));
        let mut after_ids: Vec<String> = updated.rules.iter().map(|rule| rule.id.clone()).collect();
        after_ids.sort();
        let mut expected_ids = original_ids;
        expected_ids.sort();
        assert_eq!(after_ids, expected_ids);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn parses_connections_sample() {
        let raw = r#"{"downloadTotal":10,"uploadTotal":20,"connections":[{"id":"abc","upload":5,"download":6,"start":"2026-12-17T00:00:00Z","chains":["proxy"],"rule":"domain","rulePayload":"example.com","metadata":{"network":"tcp","type":"Tun","host":"example.com","destinationIP":"1.2.3.4","destinationPort":"443","process":"C:\\Program Files\\Google\\Chrome\\Application\\chrome.exe"}}]}"#;
        let (total, list) = parse_connections(raw);
        assert_eq!(total, 1);
        assert_eq!(list.len(), 1);
        assert_eq!(list[0].host, "example.com");
        assert_eq!(list[0].destination, "1.2.3.4");
        assert_eq!(list[0].port, 443);
        assert_eq!(list[0].process, r"C:\Program Files\Google\Chrome\Application\chrome.exe");
    }

    #[test]
    fn closes_single_connection_via_clash_delete_api() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let handle = std::thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            let _ = stream.set_read_timeout(Some(Duration::from_millis(1000)));
            let mut buf = [0u8; 1024];
            let mut request = Vec::new();
            loop {
                match stream.read(&mut buf) {
                    Ok(0) => break,
                    Ok(n) => {
                        request.extend_from_slice(&buf[..n]);
                        if request.windows(4).any(|window| window == b"\r\n\r\n") {
                            break;
                        }
                    }
                    Err(_) => break,
                }
            }
            let _ = stream.write_all(b"HTTP/1.1 204 No Content\r\nConnection: close\r\n\r\n");
            String::from_utf8_lossy(&request).to_string()
        });
        let result = close_connection_on_port(port, "abc/def");
        let request = handle.join().unwrap();
        assert!(result.is_ok(), "delete should succeed: {result:?}");
        assert!(request.starts_with("DELETE /connections/abc%2Fdef HTTP/1.1\r\n"), "unexpected request: {request}");
        assert!(close_connection_on_port(port, "   ").is_err());
        assert!(close_connection_on_port(port, "bad\nid").is_err());
    }

    #[test]
    fn live_readonly_backends_work() {
        let root = real_v2rayn_root();
        if !root.is_dir() {
            return;
        }
        let config_path = root.to_string_lossy().to_string();
        let report = run_diagnostics_blocking(config_path.clone()).unwrap();
        assert!(!report.checks.is_empty());
        assert_eq!(
            report.ok_count + report.info_count + report.warn_count + report.error_count,
            report.checks.len()
        );
        println!("diagnostics: ok={} warn={} error={} info={}", report.ok_count, report.warn_count, report.error_count, report.info_count);

        let logs = read_recent_logs_blocking(config_path.clone(), Some(50)).unwrap();
        println!("logs: file={} lines={}", logs.file_name, logs.lines.len());
        assert!(!logs.file_name.is_empty());

        let routing = build_routing_view(&root).unwrap();
        println!("routing: {} rules", routing.rule_num);
        assert!(routing.rule_num > 0);

        let traffic = build_traffic_snapshot(&root, true);
        println!(
            "traffic: available={} port={} up={} down={} conns={} err={:?}",
            traffic.available, traffic.api_port, traffic.up_bps, traffic.down_bps, traffic.total_connections, traffic.error
        );
        if traffic.available {
            assert!(traffic.api_port > 0);
        }
    }

    #[test]
    fn validates_probe_urls() {
        assert_eq!(normalize_probe_url(" https://example.com/a?b=1 ").unwrap(), "https://example.com/a?b=1");
        assert_eq!(normalize_probe_url("http://127.0.0.1:8080").unwrap(), "http://127.0.0.1:8080");
        assert!(normalize_probe_url("").is_err());
        assert!(normalize_probe_url("ftp://example.com").is_err());
        assert!(normalize_probe_url("https://").is_err());
        assert!(normalize_probe_url("https://exa mple.com").is_err());
        assert!(normalize_probe_url("javascript:alert(1)").is_err());
    }

    #[test]
    fn parses_curl_probe_output() {
        let parsed = parse_probe_write_out(
            "200|0.010000|0.030000|0.120000|0.250000|0.500000|2|203.0.113.10|1234|https://example.com/final",
        )
        .unwrap();
        assert_eq!(parsed.status, 200);
        assert_eq!(parsed.latency_ms, 500);
        assert_eq!(parsed.ttfb_ms, 250);
        assert_eq!(parsed.dns_ms, 10);
        assert_eq!(parsed.tcp_ms, 20);
        assert_eq!(parsed.tls_ms, 90);
        assert_eq!(parsed.wait_ms, 130);
        assert_eq!(parsed.redirects, 2);
        assert_eq!(parsed.remote_ip, "203.0.113.10");
        assert_eq!(parsed.size_bytes, 1234);
        assert_eq!(parsed.final_url, "https://example.com/final");

        let plain = parse_probe_write_out("204|0.002000|0.010000|0.000000|0.067890|0.123456|0|1.2.3.4|0|https://example.com/")
            .unwrap();
        assert_eq!(plain.status, 204);
        assert_eq!(plain.latency_ms, 123);
        assert_eq!(plain.ttfb_ms, 68);
        assert_eq!(plain.tls_ms, 0);
        assert_eq!(plain.wait_ms, 58);

        assert_eq!(parse_probe_write_out("404|0|0|0|1.4|1.5|0|1.1.1.1|10|https://example.com").unwrap().status, 404);
        assert!(parse_probe_write_out("000|0|0|0|0.0|0.0|0||0|").is_err());
        assert!(parse_probe_write_out("garbage").is_err());
        assert!(parse_probe_write_out("200|0|0|0|0.1|0.2|0||0").is_err());
        assert_eq!(
            friendly_curl_error(Some(28), "curl: (28) Operation timed out", 10),
            "请求超时（超过 10 秒）（curl: (28) Operation timed out）"
        );
        assert_eq!(friendly_curl_error(Some(28), "", 5), "请求超时（超过 5 秒）");
        assert_eq!(friendly_curl_error(Some(7), "", 10), "无法连接目标服务器");
    }

    fn probe_test_row(config_type: i64) -> ProfileRow {
        ProfileRow {
            id: "n1".into(),
            config_type,
            remarks: "test".into(),
            address: "edge.example.com".into(),
            port: 443,
            network: "tcp".into(),
            stream_security: "tls".into(),
            sni: "sni.example.com".into(),
            flow: String::new(),
            password: "secret".into(),
            username: "11111111-1111-1111-1111-111111111111".into(),
            fingerprint: String::new(),
            public_key: String::new(),
            short_id: String::new(),
            spider_x: String::new(),
            mldsa65_verify: String::new(),
            proto_extra: String::new(),
            transport_extra: String::new(),
            subid: String::new(),
            request_host: String::new(),
            path: String::new(),
            allow_insecure: "true".into(),
            alpn: "h3".into(),
            ech_config_list: String::new(),
            verify_peer_cert_by_name: String::new(),
            sort_order: 9999,
        }
    }

    #[test]
    fn builds_singbox_probe_outbounds() {
        let mut hy2 = probe_test_row(7);
        hy2.proto_extra = r#"{"SalamanderPass":"obfs-secret","UpMbps":"50","DownMbps":"200"}"#.into();
        let out = build_singbox_outbound(&hy2).unwrap();
        assert_eq!(out["type"], "hysteria2");
        assert_eq!(out["server"], "edge.example.com");
        assert_eq!(out["server_port"], 443);
        assert_eq!(out["password"], "secret");
        assert_eq!(out["obfs"]["type"], "salamander");
        assert_eq!(out["obfs"]["password"], "obfs-secret");
        assert_eq!(out["up_mbps"], 50);
        assert_eq!(out["down_mbps"], 200);
        assert_eq!(out["tls"]["enabled"], true);
        assert_eq!(out["tls"]["server_name"], "sni.example.com");
        assert_eq!(out["tls"]["insecure"], true);
        assert_eq!(out["tls"]["alpn"][0], "h3");
        assert!(out["tls"].get("utls").is_none());

        let mut tuic = probe_test_row(8);
        tuic.proto_extra = r#"{"CongestionControl":"bbr"}"#.into();
        let out = build_singbox_outbound(&tuic).unwrap();
        assert_eq!(out["type"], "tuic");
        assert_eq!(out["uuid"], "11111111-1111-1111-1111-111111111111");
        assert_eq!(out["password"], "secret");
        assert_eq!(out["congestion_control"], "bbr");
        assert_eq!(out["tls"]["enabled"], true);

        let mut tuic_bad = probe_test_row(8);
        tuic_bad.username = "  ".into();
        assert!(build_singbox_outbound(&tuic_bad).is_err());

        let mut anytls = probe_test_row(11);
        anytls.fingerprint = "chrome".into();
        let out = build_singbox_outbound(&anytls).unwrap();
        assert_eq!(out["type"], "anytls");
        assert_eq!(out["password"], "secret");
        assert_eq!(out["tls"]["utls"]["enabled"], true);
        assert_eq!(out["tls"]["utls"]["fingerprint"], "chrome");

        let mut anytls_bad = probe_test_row(11);
        anytls_bad.password = String::new();
        assert!(build_singbox_outbound(&anytls_bad).is_err());
    }

    #[test]
    fn diagnoses_route_matches_and_reports_skips() {
        let rules = vec![
            json!({"Id": "r1", "Remarks": "内网直连", "OutboundTag": "direct", "Enabled": true, "Ip": ["10.0.0.0/8"]}),
            json!({"Id": "r2", "Remarks": "Google 直连", "OutboundTag": "direct", "Enabled": true, "Domain": ["domain:google.com"]}),
            json!({"Id": "r3", "Remarks": "阻断 UDP 443", "OutboundTag": "block", "Enabled": true, "Network": "udp", "Port": "443"}),
            json!({"Id": "r4", "Remarks": "Chrome 代理", "OutboundTag": "proxy", "Enabled": true, "Process": ["C:\\Program Files\\Google\\Chrome\\Application\\chrome.exe"]}),
            json!({"Id": "r5", "Remarks": "国内域名", "OutboundTag": "direct", "Enabled": true, "Domain": ["geosite:cn"]}),
        ];

        let matched = diagnose_routing_rules(&rules, "https://api.google.com:8443/x", None, "tcp", "").unwrap();
        assert_eq!(matched.host, "api.google.com");
        assert_eq!(matched.kind, "domain");
        assert_eq!(matched.port, Some(8443));
        assert_eq!(matched.outbound_tag, "direct");
        assert_eq!(matched.matched_rule_index, Some(1));
        assert!(!matched.used_default);
        assert!(matched.matched_on.iter().any(|item| item == "domain:google.com"));

        let overridden = diagnose_routing_rules(&rules, "http://api.google.com/x", Some(8443), "tcp", "").unwrap();
        assert_eq!(overridden.port, Some(8443));
        assert_eq!(overridden.matched_rule_index, Some(1));

        let defaulted = diagnose_routing_rules(&rules, "example.org", None, "", "").unwrap();
        assert_eq!(defaulted.outbound_tag, "proxy");
        assert!(defaulted.used_default);
        assert_eq!(defaulted.matched_rule_index, None);
        assert_eq!(defaulted.evaluated_rules, 1);
        assert_eq!(defaulted.skipped_rules, 4);

        let blocked = diagnose_routing_rules(&rules, "example.org", Some(443), "udp", "").unwrap();
        assert_eq!(blocked.outbound_tag, "block");
        assert_eq!(blocked.matched_rule_index, Some(2));
        assert!(blocked.matched_on.iter().any(|item| item == "network:udp"));
        assert!(blocked.matched_on.iter().any(|item| item == "port:443"));

        let ip_matched = diagnose_routing_rules(&rules, "10.2.3.4", None, "tcp", "").unwrap();
        assert_eq!(ip_matched.kind, "ip");
        assert_eq!(ip_matched.matched_rule_index, Some(0));
        assert!(ip_matched.matched_on.iter().any(|item| item == "ip:10.0.0.0/8"));

        let process_matched = diagnose_routing_rules(&rules, "example.org", Some(80), "tcp", "chrome.exe").unwrap();
        assert_eq!(process_matched.matched_rule_index, Some(3));
        assert_eq!(process_matched.outbound_tag, "proxy");
        assert!(!process_matched.used_default);
        assert!(process_matched.matched_on.iter().any(|item| item.starts_with("process:")));

        let mut disabled = rules.clone();
        disabled[1]["Enabled"] = json!(false);
        let skipped_disabled = diagnose_routing_rules(&disabled, "https://api.google.com/", None, "tcp", "").unwrap();
        assert!(skipped_disabled.used_default);

        let geo_only = vec![json!({"OutboundTag": "direct", "Enabled": true, "Domain": ["geosite:cn"]})];
        let skipped_geo = diagnose_routing_rules(&geo_only, "www.baidu.com", None, "tcp", "").unwrap();
        assert!(skipped_geo.used_default);
        assert_eq!(skipped_geo.evaluated_rules, 0);
        assert_eq!(skipped_geo.skipped_rules, 1);

        let unknown_advanced = vec![json!({
            "OutboundTag": "block",
            "Enabled": true,
            "Protocol": ["bittorrent"]
        })];
        let skipped_advanced = diagnose_routing_rules(&unknown_advanced, "example.org", None, "tcp", "").unwrap();
        assert!(skipped_advanced.used_default);
        assert_eq!(skipped_advanced.skipped_rules, 1);

        assert!(diagnose_routing_rules(&rules, "bad target", None, "", "").is_err());
        assert!(diagnose_routing_rules(&rules, "https://example.com:99999", None, "", "").is_err());
        assert!(diagnose_routing_rules(&rules, "example.org", None, "quic", "").is_err());
        assert!(diagnose_routing_rules(&rules, "", None, "", "").is_err());
    }

    #[test]
    fn detects_route_rule_issues() {
        let rules = vec![
            json!({"Id": "a", "Remarks": "宽域直连", "OutboundTag": "direct", "Enabled": true, "Domain": ["domain:example.com"]}),
            json!({"Id": "b", "Remarks": "精确代理", "OutboundTag": "proxy", "Enabled": true, "Domain": ["full:api.example.com"]}),
            json!({"Id": "c", "Remarks": "重复直连", "OutboundTag": "direct", "Enabled": true, "Domain": ["domain:example.com"]}),
            json!({"Id": "d", "Remarks": "Geo 国内", "OutboundTag": "direct", "Enabled": true, "Domain": ["geosite:cn"]}),
        ];
        let issues = detect_routing_issues(&rules);
        assert_eq!(issues.len(), 2, "issues: {:?}", issues);
        assert_eq!(issues[0].kind, "conflict");
        assert_eq!(issues[0].severity, "warn");
        assert_eq!(issues[0].rule_index, 1);
        assert_eq!(issues[0].related_index, Some(0));
        assert!(issues[0].message.contains("完全覆盖"));
        assert_eq!(issues[1].kind, "duplicate");
        assert_eq!(issues[1].severity, "info");
        assert_eq!(issues[1].rule_index, 2);
        assert!(issues[1].message.contains("重复了第 1 条"));

        let ip_issues = detect_routing_issues(&[
            json!({"OutboundTag": "direct", "Enabled": true, "Ip": ["10.0.0.0/8"], "Remarks": "大网段"}),
            json!({"OutboundTag": "proxy", "Enabled": true, "Ip": ["10.1.0.0/16"], "Remarks": "子网代理"}),
        ]);
        assert_eq!(ip_issues.len(), 1);
        assert_eq!(ip_issues[0].kind, "conflict");
        assert_eq!(ip_issues[0].related_index, Some(0));
        assert!(ip_issues[0].message.contains("10.1.0.0/16"));
        assert!(ip_issues[0].message.contains("完全覆盖"));

        let disjoint = vec![
            json!({"OutboundTag": "direct", "Enabled": true, "Domain": ["domain:example.com"], "Port": "80", "Network": "tcp"}),
            json!({"OutboundTag": "proxy", "Enabled": true, "Domain": ["domain:example.com"], "Port": "443", "Network": "tcp"}),
            json!({"OutboundTag": "block", "Enabled": true, "Domain": ["domain:example.com"], "Network": "udp"}),
        ];
        assert!(detect_routing_issues(&disjoint).is_empty());

        let process_disjoint = vec![
            json!({"OutboundTag": "direct", "Enabled": true, "Domain": ["domain:example.com"], "Process": ["chrome.exe"]}),
            json!({"OutboundTag": "proxy", "Enabled": true, "Domain": ["domain:example.com"], "Process": ["C:\\Program Files\\Mozilla Firefox\\firefox.exe"]}),
        ];
        assert!(detect_routing_issues(&process_disjoint).is_empty());

        let catch_all = vec![
            json!({"Remarks": "兜底代理", "OutboundTag": "proxy", "Enabled": true}),
            json!({"Remarks": "某直连", "OutboundTag": "direct", "Enabled": true, "Domain": ["domain:example.com"]}),
        ];
        let catch_all_issues = detect_routing_issues(&catch_all);
        assert_eq!(catch_all_issues.len(), 1);
        assert_eq!(catch_all_issues[0].kind, "unreachable");
        assert_eq!(catch_all_issues[0].rule_index, 0);
        assert!(catch_all_issues[0].message.contains("后续 1 条"));

        let disabled = vec![
            json!({"OutboundTag": "direct", "Enabled": true, "Domain": ["domain:example.com"]}),
            json!({"OutboundTag": "proxy", "Enabled": false, "Domain": ["domain:example.com"]}),
        ];
        assert!(detect_routing_issues(&disabled).is_empty());
    }

    #[test]
    fn lists_diffs_and_restores_unified_backups() {
        let dir = std::env::temp_dir().join(format!(
            "v2rayn_webui_backup_test_{}_{}",
            std::process::id(),
            TEMP_COUNTER.fetch_add(1, Ordering::Relaxed)
        ));
        let main_dir = dir.join("guiConfigs");
        let standalone_dir = dir.join("standalone");
        fs::create_dir_all(&main_dir).unwrap();
        fs::create_dir_all(&standalone_dir).unwrap();

        let current_cfg = json!({"IndexId": "current-id", "LogLevel": "warning", "Nested": {"x": 1}});
        let backup_cfg = json!({"IndexId": "legacy-id", "LogLevel": "warning", "Nested": {"x": 2}, "NewKey": true});
        fs::write(
            main_dir.join("guiNConfig.json"),
            serde_json::to_string_pretty(&current_cfg).unwrap(),
        )
        .unwrap();
        fs::write(
            main_dir.join("guiNConfig.json.bak-webui-1700000000"),
            serde_json::to_string_pretty(&backup_cfg).unwrap(),
        )
        .unwrap();

        {
            let conn = Connection::open(main_dir.join("guiNDB.db")).unwrap();
            conn.execute_batch(
                "CREATE TABLE Routes (id INTEGER PRIMARY KEY, name TEXT);
                 INSERT INTO Routes(name) VALUES ('current');
                 CREATE TABLE OnlyCurrent (id INTEGER PRIMARY KEY, name TEXT);
                 INSERT INTO OnlyCurrent(name) VALUES ('cur');",
            )
            .unwrap();
        }
        {
            let conn = Connection::open(main_dir.join("guiNDB.db.bak-webui-1700000001")).unwrap();
            conn.execute_batch(
                "CREATE TABLE Routes (id INTEGER PRIMARY KEY, name TEXT);
                 INSERT INTO Routes(name) VALUES ('backup');
                 CREATE TABLE OnlyBackup (id INTEGER PRIMARY KEY, name TEXT);
                 INSERT INTO OnlyBackup(name) VALUES ('bak');",
            )
            .unwrap();
        }

        let current_store = json!({"profile": "isolated", "nodes": []});
        let backup_store = json!({"profile": "isolated", "nodes": [{"id": "n1", "remarks": "imported"}]});
        fs::write(
            standalone_dir.join("store.json"),
            serde_json::to_string_pretty(&current_store).unwrap(),
        )
        .unwrap();
        fs::write(
            standalone_dir.join("store.json.bak-webui-1700000002"),
            serde_json::to_string_pretty(&backup_store).unwrap(),
        )
        .unwrap();
        fs::write(
            standalone_dir.join("takeover-backup.json"),
            serde_json::to_string_pretty(&json!({
                "store": {"profile": "isolated", "nodes": [{"id": "n1"}], "subscriptions": [], "rules": [], "proxyGroups": []},
                "proxy": {"proxyEnable": "1", "proxyServer": "127.0.0.1:10808"},
                "v2raynWasRunning": true,
                "createdAt": 1700000003u64
            }))
            .unwrap(),
        )
        .unwrap();

        let view = build_backup_center_view(&dir, &standalone_dir);
        assert_eq!(view.entries.len(), 4, "entries: {:?}", view.entries);
        assert_eq!(view.standalone_profile, "isolated");
        let main_entries: Vec<&BackupEntry> = view.entries.iter().filter(|e| e.scope == "main").collect();
        assert_eq!(main_entries.len(), 2);
        let json_entry = view
            .entries
            .iter()
            .find(|e| e.id == "main:guiNConfig.json.bak-webui-1700000000")
            .unwrap();
        assert_eq!(json_entry.kind, "config");
        assert!(json_entry.restorable);
        assert!(json_entry.current_exists);
        let takeover_entry = view
            .entries
            .iter()
            .find(|e| e.id == "standalone:takeover-backup.json")
            .unwrap();
        assert!(!takeover_entry.restorable);
        assert!(takeover_entry.unavailable_reason.is_some());

        let json_diff = preview_backup_diff_internal(&dir, &standalone_dir, &json_entry.id).unwrap();
        assert_eq!(json_diff.mode, "json");
        assert!(!json_diff.identical);
        assert!(json_diff.lines.iter().any(|line| line.kind == "change" && line.text.contains("IndexId") && line.text.contains("→")));
        assert!(json_diff.lines.iter().any(|line| line.kind == "add" && line.text.contains("NewKey")));
        assert!(json_diff.summary.contains("3 个字段变化"), "summary: {}", json_diff.summary);

        let sqlite_entry = view
            .entries
            .iter()
            .find(|e| e.id == "main:guiNDB.db.bak-webui-1700000001")
            .unwrap();
        let sqlite_diff = preview_backup_diff_internal(&dir, &standalone_dir, &sqlite_entry.id).unwrap();
        assert_eq!(sqlite_diff.mode, "sqlite");
        assert!(!sqlite_diff.identical);
        let routes = sqlite_diff.tables.iter().find(|t| t.table == "Routes").unwrap();
        assert_eq!(routes.status, "changed");
        assert!(routes.content_changed);
        assert_eq!(routes.current_rows, 1);
        assert_eq!(routes.backup_rows, 1);
        assert_eq!(routes.delta, 0);
        assert!(sqlite_diff.tables.iter().any(|t| t.table == "OnlyBackup" && t.status == "added"));
        assert!(sqlite_diff.tables.iter().any(|t| t.table == "OnlyCurrent" && t.status == "removed"));
        assert!(sqlite_diff.summary.contains("Routes"), "summary: {}", sqlite_diff.summary);

        let store_entry = view
            .entries
            .iter()
            .find(|e| e.id == "standalone:store.json.bak-webui-1700000002")
            .unwrap();
        let store_diff = preview_backup_diff_internal(&dir, &standalone_dir, &store_entry.id).unwrap();
        assert_eq!(store_diff.mode, "json");
        assert!(!store_diff.identical);
        assert!(store_diff.lines.iter().any(|line| line.text.contains("nodes[0].id") && line.kind == "add"));

        let snapshot = preview_backup_diff_internal(&dir, &standalone_dir, &takeover_entry.id).unwrap();
        assert_eq!(snapshot.mode, "snapshot");
        assert!(snapshot.lines.iter().any(|line| line.text.contains("节点 1")));

        assert!(restore_backup_entry_internal(&dir, &standalone_dir, &takeover_entry.id, false).is_err());
        assert!(restore_backup_entry_internal(&dir, &standalone_dir, "main:../evil", false).is_err());
        assert!(restore_backup_entry_internal(&dir, &standalone_dir, "main:guiNConfig.json.bak-webui-999", false).is_err());

        let restored_json = restore_backup_entry_internal(&dir, &standalone_dir, &json_entry.id, false).unwrap();
        assert!(restored_json.safety_backup.is_some());
        let restored_cfg: Value =
            serde_json::from_str(&fs::read_to_string(main_dir.join("guiNConfig.json")).unwrap()).unwrap();
        assert_eq!(restored_cfg["IndexId"], "legacy-id");
        assert_eq!(restored_cfg["NewKey"], true);
        let safety_name = restored_json.safety_backup.unwrap();
        let safety_text = fs::read_to_string(main_dir.join(&safety_name)).unwrap();
        assert!(safety_text.contains("current-id"));
        assert_eq!(
            list_backup_entries(&dir, &standalone_dir)
                .iter()
                .filter(|e| e.scope == "main")
                .count(),
            3
        );

        let restored_db = restore_backup_entry_internal(&dir, &standalone_dir, &sqlite_entry.id, false).unwrap();
        assert!(restored_db.safety_backup.is_some());
        let conn = Connection::open(main_dir.join("guiNDB.db")).unwrap();
        let quick: String = conn
            .query_row("PRAGMA quick_check(1)", [], |row| row.get(0))
            .unwrap();
        assert_eq!(quick, "ok");
        let route_name: String = conn
            .query_row("SELECT name FROM Routes WHERE id = 1", [], |row| row.get(0))
            .unwrap();
        assert_eq!(route_name, "backup");
        let only_backup: i64 = conn
            .query_row("SELECT COUNT(*) FROM sqlite_master WHERE type = 'table' AND name = 'OnlyBackup'", [], |row| row.get(0))
            .unwrap();
        assert_eq!(only_backup, 1);
        drop(conn);

        let restored_store = restore_backup_entry_internal(&dir, &standalone_dir, &store_entry.id, false).unwrap();
        assert!(restored_store.safety_backup.is_none());
        let restored_store_value: Value =
            serde_json::from_str(&fs::read_to_string(standalone_dir.join("store.json")).unwrap()).unwrap();
        assert_eq!(restored_store_value["nodes"][0]["id"], "n1");
        let store_backups = list_backup_entries(&dir, &standalone_dir)
            .iter()
            .filter(|e| e.kind == "store")
            .count();
        assert!(store_backups >= 2, "expected new safety store backup, got {store_backups}");

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn history_records_and_aggregates_locally() {
        let dir = std::env::temp_dir().join(format!("gatedock-history-test-{}", now_unix()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();

        let initial = history::build_history_settings_view(&dir);
        assert!(!initial.enabled);
        assert_eq!(initial.retention_days, 7);
        assert_eq!(initial.total_latency_samples, 0);
        assert_eq!(initial.total_traffic_samples, 0);
        let disabled_fail = DelayResult {
            node_id: "node-a".to_string(),
            delay: 0,
            ok: false,
            error: Some("timeout".to_string()),
            tested_at: now_unix(),
        };
        assert!(!history::record_traffic_sample(&dir, now_unix(), 10, 20, 1, true).unwrap());
        assert!(!history::record_latency_result(&dir, &disabled_fail, "节点 A").unwrap());
        assert!(!dir.join("history.db").exists(), "disabled history must not create db");

        history::save_settings(
            &dir,
            &history::HistorySettings {
                enabled: true,
                retention_days: 7,
            },
        )
        .unwrap();

        let test_now = 1_800_000_000u64;
        let t1 = test_now - 180;
        let t2 = test_now - 150;
        let t3 = test_now - 120;
        assert!(history::record_traffic_sample(&dir, t1, 100, 1_000, 2, true).unwrap());
        assert!(history::record_traffic_sample(&dir, t2, 200, 2_000, 3, true).unwrap());
        assert!(history::record_traffic_sample(&dir, t3, 0, 0, 0, false).unwrap());
        let ok_result = |node_id: &str, delay: i32, ts: u64| DelayResult {
            node_id: node_id.to_string(),
            delay,
            ok: true,
            error: None,
            tested_at: ts,
        };
        let fail_result = DelayResult {
            node_id: "node-b".to_string(),
            delay: 0,
            ok: false,
            error: Some("timeout".to_string()),
            tested_at: t3,
        };
        assert!(history::record_latency_result(&dir, &ok_result("node-a", 100, t1), "节点 A").unwrap());
        assert!(history::record_latency_result(&dir, &ok_result("node-a", 200, t2), "节点 A").unwrap());
        assert!(history::record_latency_result(&dir, &fail_result, "节点 B").unwrap());
        assert!(history::record_latency_result(&dir, &ok_result("node-b", 50, t3), "节点 B").unwrap());

        let view = history::build_history_settings_view(&dir);
        assert!(view.enabled);
        assert_eq!(view.total_traffic_samples, 3);
        assert_eq!(view.total_latency_samples, 4);
        assert!(view.db_size_bytes > 0);
        assert!(view.oldest_ts <= t3 && view.newest_ts >= t2);

        let stats_24h = history::build_history_stats_with_now(&dir, "24h", None, test_now).unwrap();
        assert_eq!(stats_24h.window, "24h");
        assert_eq!(stats_24h.bucket_secs, 3_600);
        assert_eq!(stats_24h.traffic_series.len(), 24);
        assert_eq!(stats_24h.latency_series.len(), 24);
        assert_eq!(stats_24h.traffic_samples, 3);
        assert_eq!(stats_24h.traffic_available, 2);
        assert_eq!(stats_24h.traffic_availability_pct, 66.7);
        assert_eq!(stats_24h.up_bytes, 300 * 30);
        assert_eq!(stats_24h.down_bytes, 3_000 * 30);
        assert_eq!(stats_24h.latest_up_bps, 0);
        assert_eq!(stats_24h.latest_down_bps, 0);
        assert_eq!(stats_24h.latest_sample_at, t3);
        assert_eq!(stats_24h.traffic_series.iter().map(|b| b.samples).sum::<u64>(), 3);
        assert_eq!(stats_24h.latency_samples, 4);
        assert_eq!(stats_24h.latency_ok, 3);
        assert_eq!(stats_24h.latency_fail, 1);
        assert_eq!(stats_24h.latency_availability_pct, 75.0);
        assert_eq!(stats_24h.latency_avg_ms, 116);
        assert_eq!(stats_24h.latency_min_ms, 50);
        assert_eq!(stats_24h.latency_max_ms, 200);
        assert_eq!(stats_24h.nodes.len(), 2);
        assert_eq!(stats_24h.nodes[0].node_name, "节点 A");
        assert_eq!(stats_24h.nodes[0].samples, 2);
        assert_eq!(stats_24h.nodes[0].avg_ms, 150);

        let node_a = history::build_history_stats_with_now(&dir, "24h", Some("node-a"), test_now).unwrap();
        assert_eq!(node_a.latency_samples, 2);
        assert_eq!(node_a.latency_ok, 2);
        assert_eq!(node_a.latency_availability_pct, 100.0);
        assert_eq!(node_a.latency_avg_ms, 150);
        assert_eq!(node_a.latency_min_ms, 100);
        assert_eq!(node_a.latency_max_ms, 200);
        assert_eq!(node_a.nodes.len(), 2, "node list stays global for switching filters");
        assert_eq!(node_a.latency_series.iter().map(|b| b.samples).sum::<u64>(), 2);

        let stats_7d = history::build_history_stats_with_now(&dir, "7d", Some("node-b"), test_now).unwrap();
        assert_eq!(stats_7d.window, "7d");
        assert_eq!(stats_7d.window_secs, 7 * 86_400);
        assert_eq!(stats_7d.bucket_secs, 21_600);
        assert_eq!(stats_7d.traffic_series.len(), 28);
        assert_eq!(stats_7d.latency_series.len(), 28);
        assert_eq!(stats_7d.latency_samples, 2);
        assert_eq!(stats_7d.latency_ok, 1);
        assert_eq!(stats_7d.latency_availability_pct, 50.0);
        assert_eq!(stats_7d.latency_avg_ms, 50);

        let retention_dir = std::env::temp_dir().join(format!("gatedock-history-retention-{}", now_unix()));
        let _ = fs::remove_dir_all(&retention_dir);
        fs::create_dir_all(&retention_dir).unwrap();
        history::save_settings(
            &retention_dir,
            &history::HistorySettings {
                enabled: true,
                retention_days: 1,
            },
        )
        .unwrap();
        let real_now = now_unix();
        let two_days_ago = real_now.saturating_sub(2 * 86_400);
        assert!(history::record_traffic_sample(&retention_dir, two_days_ago, 1, 2, 1, true).unwrap());
        assert!(history::record_latency_result(
            &retention_dir,
            &ok_result("node-old", 80, two_days_ago),
            "旧节点"
        )
        .unwrap());
        assert!(history::record_traffic_sample(&retention_dir, real_now, 5, 6, 1, true).unwrap());
        assert!(history::record_latency_result(
            &retention_dir,
            &ok_result("node-new", 90, real_now),
            "新节点"
        )
        .unwrap());
        let pruned = history::build_history_settings_view(&retention_dir);
        assert_eq!(pruned.total_traffic_samples, 1);
        assert_eq!(pruned.total_latency_samples, 1);
        assert_eq!(pruned.retention_days, 1);

        history::clear_history_rows(&retention_dir).unwrap();
        let cleared = history::build_history_settings_view(&retention_dir);
        assert_eq!(cleared.total_traffic_samples, 0);
        assert_eq!(cleared.total_latency_samples, 0);
        assert!(cleared.enabled, "clearing history must keep the enabled preference");
        let cleared_stats = history::build_history_stats_with_now(&retention_dir, "24h", None, real_now).unwrap();
        assert_eq!(cleared_stats.traffic_samples, 0);
        assert_eq!(cleared_stats.latency_samples, 0);

        let _ = fs::remove_dir_all(&dir);
        let _ = fs::remove_dir_all(&retention_dir);
    }

    #[test]
    fn guard_settings_defaults_and_normalization() {
        let defaults = guard::GuardSettings::default();
        assert!(!defaults.enabled, "health guard must default to off");
        assert_eq!(defaults.interval_secs, 30);
        assert_eq!(defaults.failure_threshold, 2);
        assert_eq!(defaults.cooldown_secs, 300);
        assert_eq!(defaults.timeout_secs, 8);
        assert_eq!(defaults.probe_url, "https://www.gstatic.com/generate_204");

        let ids: Vec<String> = (0..12).map(|i| format!("node-{i}")).collect();
        let mut raw_ids = vec![
            "node-1".to_string(),
            " node-1 ".to_string(),
            "node-0".to_string(),
        ];
        raw_ids.extend(ids.iter().skip(2).cloned());
        raw_ids.push("   ".to_string());
        let normalized = guard::normalize_settings(guard::GuardSettings {
            enabled: true,
            interval_secs: 1,
            failure_threshold: 99,
            cooldown_secs: 0,
            probe_url: "  ".to_string(),
            timeout_secs: 999,
            backup_node_ids: raw_ids,
        })
        .unwrap();
        assert!(normalized.enabled);
        assert_eq!(normalized.interval_secs, 10);
        assert_eq!(normalized.failure_threshold, 10);
        assert_eq!(normalized.cooldown_secs, 30);
        assert_eq!(normalized.timeout_secs, 30);
        assert_eq!(normalized.probe_url, "https://www.gstatic.com/generate_204");
        assert_eq!(normalized.backup_node_ids.len(), 8);
        assert_eq!(normalized.backup_node_ids[0], "node-1");
        assert_eq!(normalized.backup_node_ids[1], "node-0");

        let invalid = guard::normalize_settings(guard::GuardSettings {
            probe_url: "ftp://example.com/probe".to_string(),
            ..guard::GuardSettings::default()
        });
        assert!(invalid.is_err(), "non-http probe URL must be rejected");
    }

    #[test]
    fn guard_phases_settings_and_event_state_roundtrip() {
        let settings = guard::GuardSettings {
            enabled: true,
            interval_secs: 30,
            failure_threshold: 2,
            cooldown_secs: 300,
            probe_url: "https://www.gstatic.com/generate_204".to_string(),
            timeout_secs: 8,
            backup_node_ids: vec!["backup-1".to_string()],
        };
        let mut runtime = guard::GuardRuntime {
            last_checked_at: 1_000,
            last_result: "healthy".to_string(),
            ..guard::GuardRuntime::default()
        };
        assert_eq!(guard::compute_phase(&guard::GuardSettings::default(), &runtime, true, 0), "disabled");
        assert_eq!(guard::compute_phase(&settings, &runtime, false, 0), "paused");
        assert_eq!(guard::compute_phase(&settings, &runtime, true, 0), "healthy");
        runtime.switching = true;
        assert_eq!(guard::compute_phase(&settings, &runtime, true, 0), "switching");
        runtime.switching = false;
        runtime.last_result = "failed".to_string();
        assert_eq!(guard::compute_phase(&settings, &runtime, true, 0), "degraded");
        assert_eq!(guard::compute_phase(&settings, &runtime, true, 120), "cooldown");
        runtime.last_result = "switched".to_string();
        assert_eq!(guard::compute_phase(&settings, &runtime, true, 0), "cooldown");
        runtime.last_checked_at = 0;
        runtime.last_result = String::new();
        assert_eq!(guard::compute_phase(&settings, &runtime, true, 0), "waiting");

        let dir = std::env::temp_dir().join(format!(
            "gatedock-guard-test-{}-{}",
            now_unix(),
            TEMP_COUNTER.fetch_add(1, Ordering::Relaxed)
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        assert!(!guard::load_settings(&dir).enabled);
        guard::save_settings(&dir, &settings).unwrap();
        let loaded = guard::load_settings(&dir);
        assert!(loaded.enabled);
        assert_eq!(loaded.backup_node_ids, vec!["backup-1".to_string()]);

        let mut state = guard::GuardState::default();
        for index in 0..100u64 {
            guard::push_event(
                &mut state,
                1_700_000_000 + index,
                if index % 2 == 0 { "fail" } else { "ok" },
                "node-a",
                "节点 A",
                "",
                "",
                index % 2 != 0,
                0,
                format!("事件 {index}"),
            );
        }
        assert_eq!(state.events.len(), 80);
        assert_eq!(state.events[0].message, "事件 99");
        guard::save_state(&dir, &state).unwrap();
        let loaded_state = guard::load_state(&dir);
        assert_eq!(loaded_state.events.len(), 80);
        assert_eq!(loaded_state.events[0].message, "事件 99");

        let view = guard::build_guard_view(&dir, None, 1_700_000_500);
        assert!(view.settings.enabled);
        assert_eq!(view.events.len(), 80);
        assert_eq!(view.phase, "paused", "without a v2rayN root the running state is treated as paused");
        assert!(view.warnings.iter().any(|text| text.contains("v2rayN 未运行")));
        let _ = fs::remove_dir_all(&dir);
    }
