use serde::{Deserialize, Serialize};
use serde_json::{json, Map, Value};
use sha2::{Digest, Sha256};
use std::fs;
use std::path::{Path, PathBuf};

use super::{normalize_core, now_unix, next_id, NativeProfile, SAFE_CLASH_PORT, SAFE_PROXY_PORT};

pub(super) const MAX_NATIVE_CONFIG_BYTES: u64 = 2 * 1024 * 1024;

#[derive(Debug, Clone)]
pub(super) struct PreparedNative {
    pub(super) text: String,
    pub(super) proxy_port: u16,
    pub(super) clash_port: u16,
    pub(super) tun: bool,
    pub(super) warnings: Vec<String>,
}

pub(super) fn native_profile_path(root: &Path, profile: &NativeProfile) -> PathBuf {
    root.join(&profile.file_name)
}

fn ext_for_core(core: &str) -> &'static str {
    if normalize_core(core) == "mihomo" { "yaml" } else { "json" }
}

fn port_number(value: Option<&Value>) -> Option<u16> {
    match value? {
        Value::Number(n) => n.as_u64().and_then(|v| u16::try_from(v).ok()).filter(|v| *v > 0),
        Value::String(s) => s.trim().parse::<u16>().ok().filter(|v| *v > 0),
        _ => None,
    }
}

fn port_from_hostport(text: &str) -> Option<u16> {
    let s = text.trim();
    let port = s.rsplit(':').next()?.trim();
    port.parse::<u16>().ok().filter(|v| *v > 0)
}

fn unique_tag(existing: &[Value], key: &str, base: &str) -> String {
    let used: Vec<String> = existing
        .iter()
        .filter_map(|v| v.get(key).and_then(Value::as_str).map(|s| s.to_string()))
        .collect();
    if !used.iter().any(|s| s == base) {
        return base.to_string();
    }
    for i in 2..1000 {
        let cand = format!("{base}-{i}");
        if !used.iter().any(|s| s == &cand) {
            return cand;
        }
    }
    base.to_string()
}

pub(super) fn detect_core(path: Option<&Path>, text: &str) -> Result<String, String> {
    let trimmed = text.trim_start_matches('\u{feff}').trim();
    if trimmed.is_empty() {
        return Err("配置文件为空".to_string());
    }
    let ext = path
        .and_then(|p| p.extension())
        .and_then(|s| s.to_str())
        .map(|s| s.to_ascii_lowercase())
        .unwrap_or_default();
    if ext == "yaml" || ext == "yml" {
        let doc: Value = serde_yaml::from_str(trimmed).map_err(|e| format!("解析 YAML 失败：{e}"))?;
        let obj = doc.as_object().ok_or_else(|| "YAML 根节点不是映射".to_string())?;
        if obj.contains_key("proxies") || obj.contains_key("proxy-groups") || obj.contains_key("mixed-port") {
            return Ok("mihomo".to_string());
        }
        return Err("无法识别为 Mihomo / Clash 配置：缺少 proxies 或 mixed-port".to_string());
    }
    let doc: Value = serde_json::from_str(trimmed).map_err(|e| format!("解析 JSON 失败：{e}"))?;
    let obj = doc.as_object().ok_or_else(|| "JSON 根节点不是对象".to_string())?;
    if obj.contains_key("proxies") && obj.contains_key("rules") && !obj.contains_key("outbounds") {
        return Ok("mihomo".to_string());
    }
    let outbounds = obj.get("outbounds").and_then(Value::as_array);
    if let Some(outbounds) = outbounds {
        if outbounds.iter().any(|v| v.get("protocol").is_some()) {
            return Ok("xray".to_string());
        }
        if outbounds.iter().any(|v| v.get("type").is_some()) {
            return Ok("sing-box".to_string());
        }
    }
    if let Some(inbounds) = obj.get("inbounds").and_then(Value::as_array) {
        if inbounds.iter().any(|v| v.get("protocol").is_some()) {
            return Ok("xray".to_string());
        }
        if inbounds.iter().any(|v| v.get("type").is_some()) {
            return Ok("sing-box".to_string());
        }
    }
    Err("无法识别内核类型：请使用 sing-box JSON、Xray JSON 或 Mihomo YAML".to_string())
}

fn prepare_mihomo(raw: &str, default_proxy_port: u16, default_clash_port: u16) -> Result<PreparedNative, String> {
    let doc: Value = serde_yaml::from_str(raw.trim_start_matches('\u{feff}')).map_err(|e| format!("解析 Mihomo YAML 失败：{e}"))?;
    let mut obj = match doc {
        Value::Object(map) => map,
        _ => return Err("Mihomo 配置根节点不是映射".to_string()),
    };
    let has_proxies = obj.get("proxies").and_then(Value::as_array).map(|a| !a.is_empty()).unwrap_or(false);
    let has_providers = obj.get("proxy-providers").and_then(Value::as_object).map(|m| !m.is_empty()).unwrap_or(false);
    if !has_proxies && !has_providers {
        return Err("Mihomo 配置缺少 proxies 或 proxy-providers".to_string());
    }

    let mut warnings: Vec<String> = Vec::new();
    let mut modified = false;
    let proxy_port = if let Some(p) = port_number(obj.get("mixed-port")) {
        p
    } else if let Some(p) = port_number(obj.get("port")) {
        p
    } else {
        obj.insert("mixed-port".into(), json!(default_proxy_port));
        modified = true;
        default_proxy_port
    };

    let secret_present = obj.get("secret").and_then(Value::as_str).map(|s| !s.trim().is_empty()).unwrap_or(false);
    let mut clash_port = 0u16;
    if secret_present {
        warnings.push("Mihomo 配置包含 secret，GateDock 暂不读取其控制 API".to_string());
    } else if let Some(controller) = obj.get("external-controller").and_then(Value::as_str) {
        clash_port = port_from_hostport(controller).unwrap_or(0);
        if clash_port == 0 {
            warnings.push("Mihomo external-controller 端口无法解析，已关闭 API 读取".to_string());
        }
    } else {
        obj.insert("external-controller".into(), json!(format!("127.0.0.1:{default_clash_port}")));
        modified = true;
        clash_port = default_clash_port;
    }

    let tun = obj
        .get("tun")
        .and_then(Value::as_object)
        .and_then(|m| m.get("enable"))
        .and_then(Value::as_bool)
        .unwrap_or(false);

    let text = if modified {
        serde_yaml::to_string(&Value::Object(obj)).map_err(|e| format!("序列化 Mihomo 配置失败：{e}"))?
    } else {
        raw.to_string()
    };
    Ok(PreparedNative { text, proxy_port, clash_port, tun, warnings })
}

fn prepare_singbox(raw: &str, default_proxy_port: u16, default_clash_port: u16) -> Result<PreparedNative, String> {
    let mut doc: Value = serde_json::from_str(raw.trim_start_matches('\u{feff}')).map_err(|e| format!("解析 sing-box JSON 失败：{e}"))?;
    let obj = doc.as_object_mut().ok_or_else(|| "sing-box 配置根节点不是对象".to_string())?;
    let outbounds_ok = obj.get("outbounds").and_then(Value::as_array).map(|a| !a.is_empty()).unwrap_or(false);
    if !outbounds_ok {
        return Err("sing-box 配置缺少 outbounds".to_string());
    }
    let mut warnings: Vec<String> = Vec::new();
    let mut modified = false;

    let mut inbounds = obj.remove("inbounds").and_then(|v| v.as_array().cloned()).unwrap_or_default();
    let existing_proxy = inbounds.iter().find_map(|inbound| {
        let kind = inbound.get("type").and_then(Value::as_str).unwrap_or("");
        if kind == "mixed" || kind == "http" {
            return port_number(inbound.get("listen_port"));
        }
        None
    });
    let proxy_port = if let Some(p) = existing_proxy {
        p
    } else {
        let tag = unique_tag(&inbounds, "tag", "gatedock-in");
        inbounds.push(json!({
            "type": "mixed",
            "tag": tag,
            "listen": "127.0.0.1",
            "listen_port": default_proxy_port
        }));
        modified = true;
        default_proxy_port
    };
    let tun = inbounds.iter().any(|inbound| inbound.get("type").and_then(Value::as_str) == Some("tun"));
    obj.insert("inbounds".into(), Value::Array(inbounds));

    let mut experimental = obj
        .remove("experimental")
        .and_then(|v| match v {
            Value::Object(map) => Some(map),
            _ => None,
        })
        .unwrap_or_default();
    let mut clash_api = experimental
        .get("clash_api")
        .and_then(Value::as_object)
        .cloned()
        .unwrap_or_default();
    let secret_present = clash_api.get("secret").and_then(Value::as_str).map(|s| !s.trim().is_empty()).unwrap_or(false);
    let mut clash_port = 0u16;
    if secret_present {
        warnings.push("sing-box Clash API 配置包含 secret，GateDock 暂不读取其控制 API".to_string());
    } else if let Some(controller) = clash_api.get("external_controller").and_then(Value::as_str) {
        clash_port = port_from_hostport(controller).unwrap_or(0);
        if clash_port == 0 {
            warnings.push("sing-box Clash API 端口无法解析，已关闭 API 读取".to_string());
        }
    } else {
        clash_api.insert("external_controller".into(), json!(format!("127.0.0.1:{default_clash_port}")));
        modified = true;
        clash_port = default_clash_port;
    }
    if !clash_api.is_empty() {
        experimental.insert("clash_api".into(), Value::Object(clash_api));
    }
    if !experimental.is_empty() {
        obj.insert("experimental".into(), Value::Object(experimental));
    }

    let text = if modified {
        serde_json::to_string_pretty(&doc).map_err(|e| format!("序列化 sing-box 配置失败：{e}"))?
    } else {
        raw.to_string()
    };
    Ok(PreparedNative { text, proxy_port, clash_port, tun, warnings })
}

fn prepare_xray(raw: &str, default_proxy_port: u16) -> Result<PreparedNative, String> {
    let mut doc: Value = serde_json::from_str(raw.trim_start_matches('\u{feff}')).map_err(|e| format!("解析 Xray JSON 失败：{e}"))?;
    let obj = doc.as_object_mut().ok_or_else(|| "Xray 配置根节点不是对象".to_string())?;
    let outbounds_ok = obj.get("outbounds").and_then(Value::as_array).map(|a| !a.is_empty()).unwrap_or(false);
    if !outbounds_ok {
        return Err("Xray 配置缺少 outbounds".to_string());
    }
    let mut warnings: Vec<String> = Vec::new();
    let mut modified = false;
    let mut inbounds = obj.remove("inbounds").and_then(|v| v.as_array().cloned()).unwrap_or_default();
    let existing_proxy = inbounds.iter().find_map(|inbound| {
        let protocol = inbound.get("protocol").and_then(Value::as_str).unwrap_or("");
        if protocol == "mixed" || protocol == "http" {
            return port_number(inbound.get("port"));
        }
        None
    });
    let proxy_port = if let Some(p) = existing_proxy {
        p
    } else {
        let tag = unique_tag(&inbounds, "tag", "gatedock-in");
        inbounds.push(json!({
            "tag": tag,
            "listen": "127.0.0.1",
            "port": default_proxy_port,
            "protocol": "mixed",
            "settings": {"auth": "noauth", "udp": true, "allowTransparent": false}
        }));
        warnings.push("Xray 原生配置未提供本地 HTTP/混合入站，已添加 127.0.0.1 本地入站".to_string());
        modified = true;
        default_proxy_port
    };
    obj.insert("inbounds".into(), Value::Array(inbounds));
    let text = if modified {
        serde_json::to_string_pretty(&doc).map_err(|e| format!("序列化 Xray 配置失败：{e}"))?
    } else {
        raw.to_string()
    };
    Ok(PreparedNative { text, proxy_port, clash_port: 0, tun: false, warnings })
}

pub(super) fn prepare_native_config(core: &str, raw: &str, default_proxy_port: u16, default_clash_port: u16) -> Result<PreparedNative, String> {
    match normalize_core(core) {
        "mihomo" => prepare_mihomo(raw, default_proxy_port, default_clash_port),
        "xray" => prepare_xray(raw, default_proxy_port),
        _ => prepare_singbox(raw, default_proxy_port, default_clash_port),
    }
}

fn sha256_hex(bytes: &[u8]) -> String {
    let mut hasher = Sha256::new();
    hasher.update(bytes);
    let digest = hasher.finalize();
    digest.iter().map(|b| format!("{b:02x}")).collect()
}

pub(super) fn describe_native_profile(path: &Path, text: &str, prepared: &PreparedNative, core: &str) -> Result<NativeProfile, String> {
    let core = normalize_core(core);
    let file_name = format!("native/{}.{}", next_id("native"), ext_for_core(core));
    let name = path
        .file_stem()
        .and_then(|s| s.to_str())
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "native-config".to_string());
    Ok(NativeProfile {
        id: next_id("profile"),
        name,
        core: core.to_string(),
        source_path: path.to_string_lossy().to_string(),
        file_name,
        format: ext_for_core(core).to_string(),
        imported_at: now_unix(),
        proxy_port: prepared.proxy_port,
        clash_port: prepared.clash_port,
        tun: prepared.tun,
        size_bytes: text.len() as u64,
        sha256: sha256_hex(text.as_bytes()),
    })
}

pub(super) fn read_native_profile(root: &Path, store: &super::StandaloneStore) -> Result<(NativeProfile, String), String> {
    let id = store.active_native_profile_id.trim();
    if id.is_empty() {
        return Err("当前未选择原生配置".to_string());
    }
    let profile = store
        .native_profiles
        .iter()
        .find(|p| p.id == id)
        .cloned()
        .ok_or_else(|| "找不到当前原生配置档案".to_string())?;
    let path = native_profile_path(root, &profile);
    let raw = fs::read_to_string(&path).map_err(|e| format!("读取原生配置失败：{e}"))?;
    Ok((profile, raw))
}

pub(super) fn prepare_active_native(root: &Path, store: &super::StandaloneStore) -> Result<PreparedNative, String> {
    let (profile, raw) = read_native_profile(root, store)?;
    prepare_native_config(&profile.core, &raw, SAFE_PROXY_PORT, SAFE_CLASH_PORT)
}

pub(super) fn effective_native_profile(_root: &Path, store: &super::StandaloneStore) -> Option<NativeProfile> {
    if store.config_source != "native" {
        return None;
    }
    store.native_profiles.iter().find(|p| p.id == store.active_native_profile_id).cloned()
}

pub(super) fn native_runtime_store(root: &Path, store: &super::StandaloneStore) -> super::StandaloneStore {
    let mut out = store.clone();
    if let Some(profile) = effective_native_profile(root, store) {
        out.core = profile.core.clone();
        out.inbound.proxy_port = profile.proxy_port;
        out.inbound.clash_port = profile.clash_port;
        out.tun.enabled = profile.tun;
    }
    out
}

