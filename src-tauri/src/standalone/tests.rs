    use super::*;

    fn real_root() -> PathBuf {
        std::env::var_os("GATEDOCK_TEST_V2RAYN_DIR")
            .map(PathBuf::from)
            .unwrap_or_default()
    }

    fn test_dir(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("v2ui_standalone_{}_{}_{}", tag, std::process::id(), ID_COUNTER.fetch_add(1, Ordering::Relaxed)));
        fs::create_dir_all(dir.join("rulesets")).unwrap();
        if let Ok(entries) = fs::read_dir(real_root().join("bin").join("srss")) {
            for e in entries.flatten() {
                if e.path().extension().map(|x| x.eq_ignore_ascii_case("srs")).unwrap_or(false) {
                    let _ = fs::copy(e.path(), dir.join("rulesets").join(e.file_name()));
                }
            }
        }
        dir
    }

    fn check_with_real_singbox(dir: &Path, config_text: &str) -> Result<String, String> {
        let cfg = dir.join("test.json");
        fs::write(&cfg, config_text).unwrap();
        let exe = real_root().join("bin").join("sing_box").join("sing-box.exe");
        let mut cmd = Command::new(&exe);
        hide_window(&mut cmd);
        let out = cmd.args(["check", "-c"]).arg(&cfg).current_dir(exe.parent().unwrap()).output().unwrap();
        let stdout = String::from_utf8_lossy(&out.stdout).trim().to_string();
        let stderr = String::from_utf8_lossy(&out.stderr).trim().to_string();
        if out.status.success() { Ok(stdout) } else { Err(format!("{}\n{}", stdout, stderr)) }
    }

    #[test]
    fn import_v2rayn_and_generate_valid_singbox_configs() {
        let root = real_root();
        if !root.join("guiConfigs").join("guiNDB.db").is_file() { return; }
        let dir = test_dir("import");
        let store = StandaloneStore::import_from_v2rayn(&root).expect("import");
        assert!(!store.nodes.is_empty(), "nodes imported");
        assert_eq!(store.inbound.proxy_port, SAFE_PROXY_PORT);
        assert!(!store.tun.enabled);
        assert!(store.rules.len() >= 10);
        assert!(store.rules.iter().any(|r| r.domains.iter().any(|d| d.contains("falixnodes"))));
        assert!(store.imported_from.contains("v2rayN"));
        assert_eq!(store.dns.direct_dns, "local");
        let (cfg, _warnings) = build_singbox_config(&store, &dir).expect("singbox config");
        let text = serde_json::to_string_pretty(&cfg).unwrap();
        assert!(text.contains("20808"));
        assert!(text.contains("\"type\": \"local\""));
        assert!(text.contains("\"action\": \"reject\""));
        assert!(text.contains("tailscaled.exe"));
        assert!(!text.contains("mldsa65_verify"));
        if real_root().join("bin").join("sing_box").join("sing-box.exe").is_file() {
            check_with_real_singbox(&dir, &text).expect("isolated sing-box config check");
        }
        let mut tun_store = store.clone();
        tun_store.tun.enabled = true;
        tun_store.tun.interface_name = "v2ui_test_tun".into();
        let (tun_cfg, _) = build_singbox_config(&tun_store, &dir).expect("tun config");
        let tun_text = serde_json::to_string_pretty(&tun_cfg).unwrap();
        assert!(tun_text.contains("v2ui_test_tun"));
        if real_root().join("bin").join("sing_box").join("sing-box.exe").is_file() {
            check_with_real_singbox(&dir, &tun_text).expect("tun sing-box config check");
        }
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn dns_server_supports_system_local() {
        let local = dns_server_value("local", "direct-dns", None, None);
        assert_eq!(local["type"], "local");
        assert_eq!(local["tag"], "direct-dns");
        let udp = dns_server_value("223.5.5.5", "direct-dns", None, None);
        assert_eq!(udp["type"], "udp");
        assert_eq!(udp["server"], "223.5.5.5");
    }

    #[test]
    fn parse_share_links_and_subscription_base64() {
        let link = "vless://11111111-2222-3333-4444-555555555555@example.com:443?encryption=none&security=reality&sni=www.sony.com&fp=chrome&pbk=abc&sid=12&type=raw&flow=xtls-rprx-vision#Test%20Node";
        let encoded = base64::engine::general_purpose::STANDARD.encode(link);
        assert!(decode_subscription_body(&encoded).contains("vless://"));
        let nodes = parse_subscription_body(&encoded).expect("parse");
        assert_eq!(nodes.len(), 1);
        let n = &nodes[0];
        assert_eq!(n.protocol, "vless");
        assert_eq!(n.address, "example.com");
        assert_eq!(n.port, 443);
        assert_eq!(n.security, "reality");
        assert_eq!(n.sni, "www.sony.com");
        assert_eq!(n.public_key, "abc");
        assert_eq!(n.short_id, "12");
        assert_eq!(n.network, "raw");
        assert_eq!(n.remarks, "Test Node");
        let trojan = parse_subscription_body("trojan://pass@example.net:8443?sni=example.net&type=ws&path=%2Fws#TrojanNode").unwrap();
        assert_eq!(trojan[0].protocol, "trojan");
        assert_eq!(trojan[0].port, 8443);
        assert_eq!(trojan[0].network, "ws");
    }

    #[test]
    fn route_diagnosis_matches_domain_and_ip() {
        let mut store = StandaloneStore::default();
        store.rules = vec![
            StandaloneRule { id: "r1".into(), remarks: "Falix 直连".into(), outbound: "direct".into(), domains: vec!["domain:falixnodes.net".into()], ..Default::default() },
            StandaloneRule { id: "r2".into(), remarks: "内网直连".into(), outbound: "direct".into(), ips: vec!["10.0.0.0/8".into()], ..Default::default() },
            StandaloneRule { id: "r3".into(), remarks: "规则集".into(), outbound: "proxy".into(), domains: vec!["geosite:google".into()], ..Default::default() },
        ];
        store.final_outbound = "proxy".into();
        let d = diagnose_route_inner(&store, "https://client.falixnodes.net/create").unwrap();
        assert_eq!(d.outbound, "direct");
        assert_eq!(d.matched_rule_id, "r1");
        assert!(d.matched_reason.contains("falixnodes.net"));
        let d2 = diagnose_route_inner(&store, "10.20.30.40").unwrap();
        assert_eq!(d2.outbound, "direct");
        let d3 = diagnose_route_inner(&store, "example.org").unwrap();
        assert_eq!(d3.outbound, "proxy");
        assert!(d3.matched_rule_id.is_empty());
        assert_eq!(d3.skipped_rules, 1);
    }

    #[test]
    fn xray_adapter_config_passes_real_xray_test() {
        let root = real_root();
        if !root.join("bin").join("xray").join("xray.exe").is_file() { return; }
        let dir = test_dir("xray");
        let core_dir = dir.join("cores").join("xray");
        fs::create_dir_all(&core_dir).unwrap();
        for (src, dst) in [
            (root.join("bin").join("xray").join("xray.exe"), core_dir.join("xray.exe")),
            (root.join("bin").join("xray").join("wintun.dll"), core_dir.join("wintun.dll")),
            (root.join("bin").join("geoip.dat"), core_dir.join("geoip.dat")),
            (root.join("bin").join("geosite.dat"), core_dir.join("geosite.dat")),
        ] {
            if src.is_file() { fs::copy(src, dst).unwrap(); }
        }
        let mut store = StandaloneStore::import_from_v2rayn(&root).expect("import");
        store.tun.enabled = false;
        store.inbound.proxy_port = SAFE_PROXY_PORT;
        let (cfg, _warnings) = build_xray_config(&store, &dir).expect("xray config");
        let text = serde_json::to_string_pretty(&cfg).unwrap();
        let cfg_path = config_path(&dir, "xray");
        fs::create_dir_all(cfg_path.parent().unwrap()).unwrap();
        fs::write(&cfg_path, text).unwrap();
        let check = run_config_check(&dir, "xray");
        assert!(check.is_ok(), "xray config check failed: {:?}", check.err());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn clash_rule_parser_handles_simple_extra_options_and_logical() {
        let mut groups = HashMap::new();
        groups.insert("Auto".to_string(), "group-auto".to_string());
        let mut warnings = Vec::new();

        let r = clash_rule_to_standalone("DOMAIN-SUFFIX,falixnodes.net,DIRECT", &groups, &mut warnings).unwrap();
        assert_eq!(r.len(), 1);
        assert_eq!(r[0].domains, vec!["domain:falixnodes.net".to_string()]);
        assert_eq!(r[0].outbound, "direct");

        let r = clash_rule_to_standalone("IP-CIDR,10.0.0.0/8,DIRECT,no-resolve", &groups, &mut warnings).unwrap();
        assert_eq!(r[0].ips, vec!["10.0.0.0/8".to_string()]);
        assert_eq!(r[0].outbound, "direct");

        let r = clash_rule_to_standalone("DST-PORT,443,Auto", &groups, &mut warnings).unwrap();
        assert_eq!(r[0].ports, "443");
        assert_eq!(r[0].outbound, "proxy");
        assert_eq!(r[0].group_id, "group-auto");

        let r = clash_rule_to_standalone("AND,((DOMAIN,example.com),(NETWORK,UDP)),REJECT", &groups, &mut warnings).unwrap();
        assert_eq!(r.len(), 1);
        assert_eq!(r[0].domains, vec!["full:example.com".to_string()]);
        assert_eq!(r[0].networks, vec!["udp".to_string()]);
        assert_eq!(r[0].outbound, "block");

        let r = clash_rule_to_standalone("PROCESS-NAME,curl.exe,DIRECT", &groups, &mut warnings).unwrap();
        assert_eq!(r[0].processes, vec!["curl.exe".to_string()]);
        assert!(warnings.is_empty(), "unexpected warnings: {:?}", warnings);
    }

    #[test]
    fn isolated_singbox_runtime_starts_and_stops() {
        let root = real_root();
        if !root.join("bin").join("sing_box").join("sing-box.exe").is_file() { return; }
        let dir = test_dir("runtime");
        let core_dir = dir.join("cores").join("sing-box");
        fs::create_dir_all(&core_dir).unwrap();
        for name in ["sing-box.exe", "libcronet.dll"] {
            let src = root.join("bin").join("sing_box").join(name);
            if src.is_file() { fs::copy(src, core_dir.join(name)).unwrap(); }
        }
        let mut store = StandaloneStore::import_from_v2rayn(&root).expect("import");
        let port = free_local_port();
        store.core = "sing-box".into();
        store.profile = "isolated".into();
        store.tun.enabled = false;
        store.inbound.proxy_port = port;
        store.inbound.clash_port = 0;
        let _ = stop_core_internal();
        check_config_for_store(&dir, &store).expect("config check");
        start_core_internal(&dir, &store).expect("start isolated sing-box");
        assert!(is_port_listening(port), "isolated proxy port listening");
        let probe = tcp_proxy_probe(port);
        println!("isolated runtime probe: {:?}", probe);
        assert!(stop_core_internal().unwrap());
        std::thread::sleep(Duration::from_millis(250));
        assert!(!is_port_listening(port), "proxy port released after stop");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn native_singbox_keeps_outbounds_and_reads_existing_ports() {
        let raw = r#"{
            "log": {"level": "info"},
            "inbounds": [
                {"type": "mixed", "tag": "my-mixed", "listen": "127.0.0.1", "listen_port": 23456}
            ],
            "outbounds": [
                {"type": "vless", "tag": "my-vless", "server": "example.com", "server_port": 443, "uuid": "11111111-2222-3333-4444-555555555555"},
                {"type": "direct", "tag": "direct"}
            ],
            "experimental": {"clash_api": {"external_controller": "127.0.0.1:23457"}}
        }"#;
        assert_eq!(detect_core(None, raw).unwrap(), "sing-box");
        let prepared = prepare_native_config("sing-box", raw, SAFE_PROXY_PORT, SAFE_CLASH_PORT).unwrap();
        assert_eq!(prepared.proxy_port, 23456);
        assert_eq!(prepared.clash_port, 23457);
        assert!(!prepared.tun);
        assert!(prepared.warnings.is_empty(), "warnings: {:?}", prepared.warnings);
        assert!(prepared.text.contains("my-vless"));
        assert!(prepared.text.contains("\"listen_port\": 23456"));
    }

    #[test]
    fn native_singbox_injects_loopback_ports_when_missing() {
        let raw = r#"{
            "outbounds": [
                {"type": "vless", "tag": "my-vless", "server": "example.com", "server_port": 443, "uuid": "11111111-2222-3333-4444-555555555555"},
                {"type": "direct", "tag": "direct"}
            ]
        }"#;
        let prepared = prepare_native_config("sing-box", raw, SAFE_PROXY_PORT, SAFE_CLASH_PORT).unwrap();
        assert_eq!(prepared.proxy_port, SAFE_PROXY_PORT);
        assert_eq!(prepared.clash_port, SAFE_CLASH_PORT);
        let doc: Value = serde_json::from_str(&prepared.text).unwrap();
        assert!(doc["inbounds"].as_array().unwrap().iter().any(|i| i["type"] == "mixed" && i["listen_port"] == SAFE_PROXY_PORT));
        assert_eq!(doc["experimental"]["clash_api"]["external_controller"], format!("127.0.0.1:{SAFE_CLASH_PORT}"));
        assert_eq!(doc["outbounds"][0]["tag"], "my-vless");
    }

    #[test]
    fn native_mihomo_preserves_yaml_and_injects_ports() {
        let raw = r#"
proxy-providers:
  demo:
    type: http
    url: https://example.com/sub.yaml
proxies:
  - name: demo-ss
    type: ss
    server: example.com
    port: 8388
    cipher: aes-128-gcm
    password: test
rules:
  - DOMAIN-SUFFIX,example.com,PROXY
"#;
        assert_eq!(detect_core(Some(Path::new("config.yaml")), raw).unwrap(), "mihomo");
        let prepared = prepare_native_config("mihomo", raw, SAFE_PROXY_PORT, SAFE_CLASH_PORT).unwrap();
        assert_eq!(prepared.proxy_port, SAFE_PROXY_PORT);
        assert_eq!(prepared.clash_port, SAFE_CLASH_PORT);
        let doc: Value = serde_yaml::from_str(&prepared.text).unwrap();
        assert_eq!(doc["mixed-port"], SAFE_PROXY_PORT);
        assert_eq!(doc["external-controller"], format!("127.0.0.1:{SAFE_CLASH_PORT}"));
        assert!(doc["proxies"][0]["name"] == "demo-ss");
        assert!(doc["proxy-providers"]["demo"]["url"] == "https://example.com/sub.yaml");
    }

    #[test]
    fn native_xray_keeps_existing_http_inbound() {
        let raw = r#"{
            "inbounds": [
                {"tag": "existing-http", "listen": "127.0.0.1", "port": 23458, "protocol": "http", "settings": {}}
            ],
            "outbounds": [
                {"tag": "proxy", "protocol": "vless", "settings": {"vnext": [{"address": "example.com", "port": 443}]}}
            ]
        }"#;
        assert_eq!(detect_core(None, raw).unwrap(), "xray");
        let prepared = prepare_native_config("xray", raw, SAFE_PROXY_PORT, SAFE_CLASH_PORT).unwrap();
        assert_eq!(prepared.proxy_port, 23458);
        assert_eq!(prepared.clash_port, 0);
        assert!(prepared.text.contains("existing-http"));
        assert!(prepared.text.contains("\"port\": 23458"));
    }

    #[test]
    fn native_config_bypasses_managed_generator() {
        let dir = test_dir("native");
        let raw = r#"{
            "outbounds": [
                {"type": "vless", "tag": "native-only-outbound", "server": "example.com", "server_port": 443, "uuid": "11111111-2222-3333-4444-555555555555"},
                {"type": "direct", "tag": "direct"}
            ]
        }"#;
        fs::create_dir_all(dir.join("native")).unwrap();
        fs::write(dir.join("native").join("profile-1.json"), raw).unwrap();
        let mut store = StandaloneStore::default();
        store.config_source = "native".into();
        store.active_native_profile_id = "profile-1".into();
        store.core = "xray".into();
        store.nodes.push(StandaloneNode { id: "managed-node".into(), remarks: "managed-only".into(), protocol: "vless".into(), address: "managed.example.com".into(), port: 443, ..Default::default() });
        store.native_profiles.push(NativeProfile {
            id: "profile-1".into(),
            name: "demo".into(),
            core: "sing-box".into(),
            source_path: "C:\\demo.json".into(),
            file_name: "native/profile-1.json".into(),
            format: "json".into(),
            imported_at: now_unix(),
            proxy_port: SAFE_PROXY_PORT,
            clash_port: SAFE_CLASH_PORT,
            tun: false,
            size_bytes: raw.len() as u64,
            sha256: String::new(),
        });
        let (core, text, _warnings) = generate_config(&store, &dir).unwrap();
        assert_eq!(core, "sing-box");
        assert!(text.contains("native-only-outbound"));
        assert!(!text.contains("managed-only"));
        let effective = native_runtime_store(&dir, &store);
        assert_eq!(effective.core, "sing-box");
        assert_eq!(effective.inbound.proxy_port, SAFE_PROXY_PORT);
        assert_eq!(effective.inbound.clash_port, SAFE_CLASH_PORT);
        assert_eq!(store.core, "xray", "managed core must not be mutated");
        let _ = fs::remove_dir_all(&dir);
    }
