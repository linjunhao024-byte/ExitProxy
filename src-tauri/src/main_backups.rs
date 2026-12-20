use super::*;
use rusqlite::types::ValueRef;
use std::collections::hash_map::DefaultHasher;
use std::collections::{BTreeSet, HashMap};
use std::hash::{Hash, Hasher};
use tauri::Manager;

const MAX_JSON_LEAVES: usize = 4000;
const MAX_DIFF_LINES: usize = 220;

#[derive(Debug, Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct BackupEntry {
    pub id: String,
    pub scope: String,
    pub kind: String,
    pub file_name: String,
    pub target_name: String,
    pub path: String,
    pub current_path: String,
    pub size: u64,
    pub modified_at: u64,
    pub current_exists: bool,
    pub current_size: u64,
    pub current_modified_at: u64,
    pub restorable: bool,
    pub unavailable_reason: Option<String>,
}

#[derive(Debug, Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct BackupCenterView {
    pub entries: Vec<BackupEntry>,
    pub main_dir: String,
    pub standalone_dir: String,
    pub standalone_profile: String,
    pub generated_at: u64,
}

#[derive(Debug, Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct BackupDiffLine {
    pub kind: String,
    pub text: String,
}

#[derive(Debug, Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct BackupTableDiff {
    pub table: String,
    pub current_rows: i64,
    pub backup_rows: i64,
    pub delta: i64,
    pub content_changed: bool,
    pub status: String,
}

#[derive(Debug, Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct BackupDiff {
    pub entry_id: String,
    pub target_name: String,
    pub mode: String,
    pub identical: bool,
    pub summary: String,
    pub current_exists: bool,
    pub backup_size: u64,
    pub current_size: u64,
    pub backup_modified_at: u64,
    pub current_modified_at: u64,
    pub lines: Vec<BackupDiffLine>,
    pub tables: Vec<BackupTableDiff>,
    pub truncated: bool,
}

#[derive(Debug, Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct BackupRestoreResult {
    pub entry_id: String,
    pub scope: String,
    pub target_name: String,
    pub message: String,
    pub safety_backup: Option<String>,
    pub restarted_v2rayn: bool,
    pub restored_at: u64,
}

struct ResolvedBackup {
    entry_id: String,
    scope: String,
    kind: String,
    file_name: String,
    target_name: String,
    backup_path: PathBuf,
    current_path: Option<PathBuf>,
    restorable: bool,
    unavailable_reason: Option<String>,
}

fn modified_secs(path: &Path) -> u64 {
    fs::metadata(path)
        .ok()
        .and_then(|m| m.modified().ok())
        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

fn file_size(path: &Path) -> u64 {
    fs::metadata(path).map(|m| m.len()).unwrap_or(0)
}

fn standalone_profile(standalone_root: &Path) -> String {
    let store = standalone_root.join("store.json");
    fs::read_to_string(store)
        .ok()
        .and_then(|text| serde_json::from_str::<Value>(text.trim_start_matches('\u{feff}')).ok())
        .and_then(|value| value.get("profile").and_then(Value::as_str).map(|s| s.to_string()))
        .unwrap_or_default()
}

fn valid_backup_file_name(name: &str) -> bool {
    !name.is_empty() && !name.contains(['/', '\\']) && !name.contains("..")
}

fn main_backup_target(name: &str) -> Option<(&'static str, &'static str)> {
    let (target, suffix) = name.split_once(".bak-webui-")?;
    if suffix.is_empty() {
        return None;
    }
    match target {
        "guiNDB.db" => Some(("guiNDB.db", "database")),
        "guiNConfig.json" => Some(("guiNConfig.json", "config")),
        _ => None,
    }
}

fn build_backup_entry(
    root: &Path,
    standalone_root: &Path,
    scope: &str,
    kind: &str,
    file_name: &str,
    backup_path: &Path,
    target_name: &str,
    current_path: Option<&Path>,
    profile: &str,
) -> BackupEntry {
    let (current_exists, current_size, current_modified_at) = match current_path {
        Some(path) if path.is_file() => (true, file_size(path), modified_secs(path)),
        _ => (false, 0, 0),
    };
    let (restorable, unavailable_reason) = if scope == "main" {
        (true, None)
    } else if kind == "takeover" {
        (
            false,
            Some("接管快照包含系统代理与 v2rayN 状态，请在独立内核中执行「回滚接管」".to_string()),
        )
    } else if profile == "takeover" {
        (
            false,
            Some("正式接管模式中请先回滚，再恢复配置备份".to_string()),
        )
    } else {
        (true, None)
    };
    let _ = root;
    let _ = standalone_root;
    BackupEntry {
        id: format!("{scope}:{file_name}"),
        scope: scope.to_string(),
        kind: kind.to_string(),
        file_name: file_name.to_string(),
        target_name: target_name.to_string(),
        path: backup_path.to_string_lossy().to_string(),
        current_path: current_path
            .map(|p| p.to_string_lossy().to_string())
            .unwrap_or_default(),
        size: file_size(backup_path),
        modified_at: modified_secs(backup_path),
        current_exists,
        current_size,
        current_modified_at,
        restorable,
        unavailable_reason,
    }
}

pub(super) fn list_backup_entries(root: &Path, standalone_root: &Path) -> Vec<BackupEntry> {
    let mut entries = Vec::new();
    let profile = standalone_profile(standalone_root);

    let main_dir = root.join("guiConfigs");
    if let Ok(rd) = fs::read_dir(&main_dir) {
        for entry in rd.flatten() {
            let path = entry.path();
            if !path.is_file() {
                continue;
            }
            let file_name = entry.file_name().to_string_lossy().to_string();
            let Some((target_name, kind)) = main_backup_target(&file_name) else {
                continue;
            };
            let current = main_dir.join(target_name);
            entries.push(build_backup_entry(
                root,
                standalone_root,
                "main",
                kind,
                &file_name,
                &path,
                target_name,
                Some(&current),
                &profile,
            ));
        }
    }

    if let Ok(rd) = fs::read_dir(standalone_root) {
        for entry in rd.flatten() {
            let path = entry.path();
            if !path.is_file() {
                continue;
            }
            let file_name = entry.file_name().to_string_lossy().to_string();
            if !file_name.starts_with("store.json.bak-webui-")
                || file_name.len() <= "store.json.bak-webui-".len()
            {
                continue;
            }
            let current = standalone_root.join("store.json");
            entries.push(build_backup_entry(
                root,
                standalone_root,
                "standalone",
                "store",
                &file_name,
                &path,
                "store.json",
                Some(&current),
                &profile,
            ));
        }
    }

    let takeover = standalone_root.join("takeover-backup.json");
    if takeover.is_file() {
        entries.push(build_backup_entry(
            root,
            standalone_root,
            "standalone",
            "takeover",
            "takeover-backup.json",
            &takeover,
            "takeover-backup.json",
            None,
            &profile,
        ));
    }

    entries.sort_by(|a, b| {
        b.modified_at
            .cmp(&a.modified_at)
            .then_with(|| b.file_name.cmp(&a.file_name))
    });
    entries
}

pub(super) fn build_backup_center_view(root: &Path, standalone_root: &Path) -> BackupCenterView {
    let profile = standalone_profile(standalone_root);
    let entries = list_backup_entries(root, standalone_root);
    BackupCenterView {
        entries,
        main_dir: root.join("guiConfigs").to_string_lossy().to_string(),
        standalone_dir: standalone_root.to_string_lossy().to_string(),
        standalone_profile: profile,
        generated_at: now_unix(),
    }
}

fn resolve_backup(root: &Path, standalone_root: &Path, entry_id: &str) -> Result<ResolvedBackup, String> {
    let (scope, file_name) = entry_id
        .split_once(':')
        .ok_or_else(|| "备份标识无效".to_string())?;
    if !valid_backup_file_name(file_name) {
        return Err("备份文件名无效".to_string());
    }
    let profile = standalone_profile(standalone_root);
    match scope {
        "main" => {
            let (target_name, kind) = main_backup_target(file_name)
                .ok_or_else(|| "不是受支持的主模式备份文件".to_string())?;
            let dir = root.join("guiConfigs");
            let backup_path = dir.join(file_name);
            if !backup_path.is_file() {
                return Err("备份文件不存在".to_string());
            }
            let current_path = dir.join(target_name);
            Ok(ResolvedBackup {
                entry_id: entry_id.to_string(),
                scope: "main".to_string(),
                kind: kind.to_string(),
                file_name: file_name.to_string(),
                target_name: target_name.to_string(),
                backup_path,
                current_path: Some(current_path),
                restorable: true,
                unavailable_reason: None,
            })
        }
        "standalone" => {
            if file_name == "takeover-backup.json" {
                let backup_path = standalone_root.join(file_name);
                if !backup_path.is_file() {
                    return Err("接管快照不存在".to_string());
                }
                return Ok(ResolvedBackup {
                    entry_id: entry_id.to_string(),
                    scope: "standalone".to_string(),
                    kind: "takeover".to_string(),
                    file_name: file_name.to_string(),
                    target_name: "takeover-backup.json".to_string(),
                    backup_path,
                    current_path: None,
                    restorable: false,
                    unavailable_reason: Some(
                        "接管快照包含系统代理与 v2rayN 状态，请在独立内核中执行「回滚接管」".to_string(),
                    ),
                });
            }
            if !file_name.starts_with("store.json.bak-webui-")
                || file_name.len() <= "store.json.bak-webui-".len()
            {
                return Err("不是受支持的独立内核备份文件".to_string());
            }
            let backup_path = standalone_root.join(file_name);
            if !backup_path.is_file() {
                return Err("备份文件不存在".to_string());
            }
            let takeover_active = profile == "takeover";
            Ok(ResolvedBackup {
                entry_id: entry_id.to_string(),
                scope: "standalone".to_string(),
                kind: "store".to_string(),
                file_name: file_name.to_string(),
                target_name: "store.json".to_string(),
                backup_path,
                current_path: Some(standalone_root.join("store.json")),
                restorable: !takeover_active,
                unavailable_reason: if takeover_active {
                    Some("正式接管模式中请先回滚，再恢复配置备份".to_string())
                } else {
                    None
                },
            })
        }
        _ => Err("未知备份来源".to_string()),
    }
}

fn empty_diff(resolved: &ResolvedBackup, mode: &str, identical: bool, summary: String) -> BackupDiff {
    let (current_exists, current_size, current_modified_at) = match &resolved.current_path {
        Some(path) if path.is_file() => (true, file_size(path), modified_secs(path)),
        _ => (false, 0, 0),
    };
    BackupDiff {
        entry_id: resolved.entry_id.clone(),
        target_name: resolved.target_name.clone(),
        mode: mode.to_string(),
        identical,
        summary,
        current_exists,
        backup_size: file_size(&resolved.backup_path),
        current_size,
        backup_modified_at: modified_secs(&resolved.backup_path),
        current_modified_at,
        lines: Vec::new(),
        tables: Vec::new(),
        truncated: false,
    }
}

fn compact_json_text(value: &Value) -> String {
    let mut text = serde_json::to_string(value).unwrap_or_else(|_| "null".to_string());
    if text.chars().count() > 140 {
        text = text.chars().take(137).collect::<String>() + "...";
    }
    text
}

fn flatten_json(value: &Value, path: &str, out: &mut Vec<(String, String)>, limit: usize) -> bool {
    if out.len() >= limit {
        return true;
    }
    match value {
        Value::Object(map) => {
            if map.is_empty() {
                out.push((path.to_string(), "{}".to_string()));
                return false;
            }
            let mut keys: Vec<&String> = map.keys().collect();
            keys.sort();
            let mut truncated = false;
            for key in keys {
                if out.len() >= limit {
                    truncated = true;
                    break;
                }
                let child = if path.is_empty() {
                    key.to_string()
                } else {
                    format!("{path}.{key}")
                };
                truncated |= flatten_json(&map[key], &child, out, limit);
            }
            truncated
        }
        Value::Array(items) => {
            if items.is_empty() {
                out.push((path.to_string(), "[]".to_string()));
                return false;
            }
            let mut truncated = false;
            for (index, item) in items.iter().enumerate() {
                if out.len() >= limit {
                    truncated = true;
                    break;
                }
                let child = format!("{path}[{index}]");
                truncated |= flatten_json(item, &child, out, limit);
            }
            truncated
        }
        other => {
            let key = if path.is_empty() { "value".to_string() } else { path.to_string() };
            out.push((key, compact_json_text(other)));
            false
        }
    }
}

fn flatten_to_map(root: &Value) -> (HashMap<String, String>, bool) {
    let mut list = Vec::new();
    let truncated = flatten_json(root, "", &mut list, MAX_JSON_LEAVES);
    (list.into_iter().collect(), truncated)
}

fn preview_json_diff(resolved: &ResolvedBackup, snapshot: bool) -> Result<BackupDiff, String> {
    let backup_text = fs::read_to_string(&resolved.backup_path)
        .map_err(|e| format!("读取备份文件失败：{e}"))?;
    let backup_value: Value = serde_json::from_str(backup_text.trim_start_matches('\u{feff}'))
        .map_err(|e| format!("备份内容不是有效 JSON：{e}"))?;

    if snapshot {
        let mut diff = empty_diff(
            resolved,
            "snapshot",
            false,
            "接管快照只读预览：恢复系统代理与接管前配置请在独立内核中执行「回滚接管」".to_string(),
        );
        let mut lines = Vec::new();
        let created = backup_value.get("createdAt").and_then(Value::as_u64).unwrap_or(0);
        lines.push(BackupDiffLine {
            kind: "info".to_string(),
            text: format!("快照创建时间：{}", if created > 0 { created.to_string() } else { "未知".to_string() }),
        });
        let was_running = backup_value
            .get("v2raynWasRunning")
            .map(|v| value_bool(Some(v)))
            .unwrap_or(false);
        lines.push(BackupDiffLine {
            kind: "info".to_string(),
            text: format!("接管前 v2rayN 正在运行：{}", if was_running { "是" } else { "否" }),
        });
        if let Some(store) = backup_value.get("store") {
            let count = |key: &str| {
                store
                    .get(key)
                    .and_then(Value::as_array)
                    .map(|items| items.len())
                    .unwrap_or(0)
            };
            lines.push(BackupDiffLine {
                kind: "info".to_string(),
                text: format!(
                    "接管前独立配置：节点 {} · 订阅 {} · 路由 {} · 策略组 {}",
                    count("nodes"),
                    count("subscriptions"),
                    count("rules"),
                    count("proxyGroups")
                ),
            });
            let profile = store.get("profile").and_then(Value::as_str).unwrap_or("unknown");
            lines.push(BackupDiffLine {
                kind: "info".to_string(),
                text: format!("接管前独立配置档位：{}", profile),
            });
        }
        if let Some(proxy) = backup_value.get("proxy") {
            let enable = proxy.get("proxyEnable").and_then(Value::as_str).unwrap_or("—");
            let server = proxy.get("proxyServer").and_then(Value::as_str).unwrap_or("—");
            lines.push(BackupDiffLine {
                kind: "info".to_string(),
                text: format!("接管前系统代理：ProxyEnable={} · ProxyServer={}", enable, server),
            });
        }
        diff.lines = lines;
        return Ok(diff);
    }

    let current_path = resolved
        .current_path
        .as_ref()
        .ok_or_else(|| "无法确定当前文件路径".to_string())?;
    let current_exists = current_path.is_file();
    let mut lines = Vec::new();
    let total_changes;
    if !current_exists {
        let (backup_map, backup_truncated) = flatten_to_map(&backup_value);
        let mut keys: Vec<String> = backup_map.keys().cloned().collect();
        keys.sort();
        total_changes = keys.len();
        for key in keys.into_iter().take(MAX_DIFF_LINES) {
            lines.push(BackupDiffLine {
                kind: "add".to_string(),
                text: format!("{}: 备份新增 {}", key, backup_map.get(&key).cloned().unwrap_or_default()),
            });
        }
        let truncated = backup_truncated || total_changes > MAX_DIFF_LINES;
        return Ok(BackupDiff {
            entry_id: resolved.entry_id.clone(),
            target_name: resolved.target_name.clone(),
            mode: "json".to_string(),
            identical: false,
            summary: format!("当前 {} 不存在；恢复将用备份创建该文件（{} 个字段）", resolved.target_name, total_changes),
            current_exists,
            backup_size: file_size(&resolved.backup_path),
            current_size: 0,
            backup_modified_at: modified_secs(&resolved.backup_path),
            current_modified_at: 0,
            lines,
            tables: Vec::new(),
            truncated,
        });
    }
    let current_text = fs::read_to_string(current_path)
        .map_err(|e| format!("读取当前文件失败：{e}"))?;
    let Ok(current_value) = serde_json::from_str::<Value>(current_text.trim_start_matches('\u{feff}')) else {
        let mut diff = empty_diff(
            resolved,
            "json",
            false,
            "当前文件无法解析为 JSON，无法展示字段级差异；仍可恢复备份".to_string(),
        );
        diff.lines.push(BackupDiffLine {
            kind: "info".to_string(),
            text: "当前文件不是有效 JSON，恢复前请确认它仍可被对应程序读取。".to_string(),
        });
        return Ok(diff);
    };
    let (backup_map, backup_truncated) = flatten_to_map(&backup_value);
    let (current_map, current_truncated) = flatten_to_map(&current_value);
    let mut keys = BTreeSet::new();
    keys.extend(backup_map.keys().cloned());
    keys.extend(current_map.keys().cloned());
    let mut changes = Vec::new();
    for key in keys {
        match (current_map.get(&key), backup_map.get(&key)) {
            (Some(cur), Some(bak)) if cur == bak => {}
            (Some(cur), Some(bak)) => changes.push(BackupDiffLine {
                kind: "change".to_string(),
                text: format!("{}: 当前 {} → 备份 {}", key, cur, bak),
            }),
            (Some(cur), None) => changes.push(BackupDiffLine {
                kind: "remove".to_string(),
                text: format!("{}: 当前 {}；备份中无此项（恢复后移除）", key, cur),
            }),
            (None, Some(bak)) => changes.push(BackupDiffLine {
                kind: "add".to_string(),
                text: format!("{}: 备份新增 {}", key, bak),
            }),
            (None, None) => {}
        }
    }
    total_changes = changes.len();
    let truncated = backup_truncated || current_truncated || total_changes > MAX_DIFF_LINES;
    lines.extend(changes.into_iter().take(MAX_DIFF_LINES));
    let summary = if total_changes == 0 {
        "字段内容与当前文件一致，无需恢复".to_string()
    } else {
        format!(
            "恢复后将有 {} 个字段变化{}",
            total_changes,
            if truncated { "（仅展示前 220 项）" } else { "" }
        )
    };
    Ok(BackupDiff {
        entry_id: resolved.entry_id.clone(),
        target_name: resolved.target_name.clone(),
        mode: "json".to_string(),
        identical: total_changes == 0,
        summary,
        current_exists,
        backup_size: file_size(&resolved.backup_path),
        current_size: file_size(current_path),
        backup_modified_at: modified_secs(&resolved.backup_path),
        current_modified_at: modified_secs(current_path),
        lines,
        tables: Vec::new(),
        truncated,
    })
}

fn open_sqlite_readonly(path: &Path) -> Result<Connection, String> {
    let conn = Connection::open_with_flags(
        path,
        OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX,
    )
    .map_err(|e| format!("打开数据库失败：{e}"))?;
    let _ = conn.busy_timeout(Duration::from_millis(1200));
    Ok(conn)
}

fn validate_sqlite_file(path: &Path) -> Result<(), String> {
    let conn = open_sqlite_readonly(path)?;
    let status: String = conn
        .query_row("PRAGMA quick_check(1)", [], |row| row.get(0))
        .map_err(|e| format!("数据库校验失败：{e}"))?;
    if status.eq_ignore_ascii_case("ok") {
        Ok(())
    } else {
        Err(format!("数据库校验失败：{status}"))
    }
}

fn list_sqlite_tables(conn: &Connection) -> Result<Vec<String>, String> {
    let mut stmt = conn
        .prepare("SELECT name FROM sqlite_master WHERE type = 'table' AND name NOT LIKE 'sqlite_%' ORDER BY name")
        .map_err(|e| format!("读取数据库表清单失败：{e}"))?;
    let rows = stmt
        .query_map([], |row| row.get::<_, String>(0))
        .map_err(|e| format!("读取数据库表清单失败：{e}"))?;
    let mut tables = Vec::new();
    for row in rows {
        tables.push(row.map_err(|e| format!("读取数据库表名失败：{e}"))?);
    }
    Ok(tables)
}

fn quote_ident(name: &str) -> String {
    format!("\"{}\"", name.replace('"', "\"\""))
}

fn sqlite_table_fingerprint(conn: &Connection, table: &str) -> Result<(i64, u64), String> {
    let quoted = quote_ident(table);
    let run = |sql: &str| -> Result<(i64, u64), String> {
        let mut stmt = conn.prepare(sql).map_err(|e| e.to_string())?;
        let col_count = stmt.column_count();
        let mut rows = stmt.query([]).map_err(|e| e.to_string())?;
        let mut hasher = DefaultHasher::new();
        let mut count = 0i64;
        while let Some(row) = rows.next().map_err(|e| e.to_string())? {
            count += 1;
            for index in 0..col_count {
                let value = row.get_ref(index).map_err(|e| e.to_string())?;
                match value {
                    ValueRef::Null => 0u8.hash(&mut hasher),
                    ValueRef::Integer(number) => {
                        1u8.hash(&mut hasher);
                        number.hash(&mut hasher);
                    }
                    ValueRef::Real(number) => {
                        2u8.hash(&mut hasher);
                        number.to_bits().hash(&mut hasher);
                    }
                    ValueRef::Text(bytes) => {
                        3u8.hash(&mut hasher);
                        bytes.hash(&mut hasher);
                    }
                    ValueRef::Blob(bytes) => {
                        4u8.hash(&mut hasher);
                        bytes.hash(&mut hasher);
                    }
                }
            }
            255u8.hash(&mut hasher);
        }
        Ok((count, hasher.finish()))
    };
    run(&format!("SELECT * FROM {quoted} ORDER BY rowid"))
        .or_else(|_| run(&format!("SELECT * FROM {quoted}")))
}

fn preview_sqlite_diff(resolved: &ResolvedBackup) -> Result<BackupDiff, String> {
    validate_sqlite_file(&resolved.backup_path)
        .map_err(|e| format!("备份数据库无效，无法预览：{e}"))?;
    let backup_conn = open_sqlite_readonly(&resolved.backup_path)?;
    let backup_tables = list_sqlite_tables(&backup_conn)?;
    let mut backup_prints: HashMap<String, (i64, u64)> = HashMap::new();
    for table in &backup_tables {
        let fingerprint = sqlite_table_fingerprint(&backup_conn, table)
            .map_err(|e| format!("读取备份表 {table} 失败：{e}"))?;
        backup_prints.insert(table.clone(), fingerprint);
    }

    let current_path = resolved
        .current_path
        .as_ref()
        .ok_or_else(|| "无法确定当前数据库路径".to_string())?;
    let current_exists = current_path.is_file();
    let mut current_tables = Vec::new();
    let mut current_prints: HashMap<String, (i64, u64)> = HashMap::new();
    if current_exists {
        let current_conn = open_sqlite_readonly(current_path)
            .map_err(|e| format!("当前数据库无法打开，无法比较：{e}"))?;
        current_tables = list_sqlite_tables(&current_conn)
            .map_err(|e| format!("当前数据库无法读取表清单：{e}"))?;
        for table in &current_tables {
            let fingerprint = sqlite_table_fingerprint(&current_conn, table)
                .map_err(|e| format!("读取当前表 {table} 失败：{e}"))?;
            current_prints.insert(table.clone(), fingerprint);
        }
    }

    let mut names = BTreeSet::new();
    names.extend(backup_tables.iter().cloned());
    names.extend(current_tables.iter().cloned());
    let mut tables = Vec::new();
    let (mut added, mut removed, mut changed) = (0usize, 0usize, 0usize);
    for table in names {
        let backup = backup_prints.get(&table).copied();
        let current = current_prints.get(&table).copied();
        let (current_rows, backup_rows) = (
            current.map(|(count, _)| count).unwrap_or(0),
            backup.map(|(count, _)| count).unwrap_or(0),
        );
        let (status, content_changed) = match (current, backup) {
            (None, Some(_)) => {
                added += 1;
                ("added", false)
            }
            (Some(_), None) => {
                removed += 1;
                ("removed", false)
            }
            (Some((cur_count, cur_hash)), Some((bak_count, bak_hash))) => {
                if cur_count != bak_count || cur_hash != bak_hash {
                    changed += 1;
                    ("changed", cur_count == bak_count && cur_hash != bak_hash)
                } else {
                    ("same", false)
                }
            }
            (None, None) => ("same", false),
        };
        tables.push(BackupTableDiff {
            table,
            current_rows,
            backup_rows,
            delta: backup_rows - current_rows,
            content_changed,
            status: status.to_string(),
        });
    }
    let rank = |status: &str| match status {
        "added" => 0,
        "changed" => 1,
        "removed" => 2,
        _ => 3,
    };
    tables.sort_by(|a, b| rank(&a.status).cmp(&rank(&b.status)).then_with(|| a.table.cmp(&b.table)));

    let diff_count = added + removed + changed;
    let summary = if !current_exists {
        let rows: i64 = backup_prints.values().map(|(count, _)| *count).sum();
        format!(
            "当前数据库不存在；恢复将用备份创建（{} 张表、{} 行）",
            backup_tables.len(),
            rows
        )
    } else if diff_count == 0 {
        format!("数据库内容与当前一致（共 {} 张表）", tables.len())
    } else {
        let mut examples = Vec::new();
        for table in tables.iter().filter(|t| t.status != "same").take(3) {
            examples.push(match table.status.as_str() {
                "added" => format!("{} 在备份中新增 {} 行", table.table, table.backup_rows),
                "removed" => format!("{} 在当前多出 {} 行", table.table, table.current_rows),
                _ if table.content_changed => format!("{} 行数不变但内容不同", table.table),
                _ => format!("{} {} → {} 行", table.table, table.current_rows, table.backup_rows),
            });
        }
        format!(
            "{} 张表有差异：{}{}",
            diff_count,
            examples.join("；"),
            if diff_count > 3 { " 等" } else { "" }
        )
    };
    Ok(BackupDiff {
        entry_id: resolved.entry_id.clone(),
        target_name: resolved.target_name.clone(),
        mode: "sqlite".to_string(),
        identical: current_exists && diff_count == 0,
        summary,
        current_exists,
        backup_size: file_size(&resolved.backup_path),
        current_size: if current_exists { file_size(current_path) } else { 0 },
        backup_modified_at: modified_secs(&resolved.backup_path),
        current_modified_at: if current_exists { modified_secs(current_path) } else { 0 },
        lines: Vec::new(),
        tables,
        truncated: false,
    })
}

fn preview_binary_diff(resolved: &ResolvedBackup) -> Result<BackupDiff, String> {
    let backup = fs::read(&resolved.backup_path).map_err(|e| format!("读取备份文件失败：{e}"))?;
    let current_path = resolved
        .current_path
        .as_ref()
        .ok_or_else(|| "无法确定当前文件路径".to_string())?;
    if !current_path.is_file() {
        return Ok(empty_diff(
            resolved,
            "binary",
            false,
            "当前目标文件不存在；恢复将用备份创建该文件".to_string(),
        ));
    }
    let current = fs::read(current_path).map_err(|e| format!("读取当前文件失败：{e}"))?;
    let identical = backup == current;
    let summary = if identical {
        "文件内容与当前一致，无需恢复".to_string()
    } else {
        format!(
            "文件内容不同（备份 {}，当前 {}）",
            format_bytes_text(backup.len() as u64),
            format_bytes_text(current.len() as u64)
        )
    };
    Ok(empty_diff(resolved, "binary", identical, summary))
}

fn format_bytes_text(bytes: u64) -> String {
    if bytes < 1024 {
        format!("{bytes} B")
    } else if bytes < 1024 * 1024 {
        format!("{:.1} KB", bytes as f64 / 1024.0)
    } else {
        format!("{:.2} MB", bytes as f64 / 1024.0 / 1024.0)
    }
}

pub(super) fn preview_backup_diff_internal(
    root: &Path,
    standalone_root: &Path,
    entry_id: &str,
) -> Result<BackupDiff, String> {
    let resolved = resolve_backup(root, standalone_root, entry_id)?;
    if resolved.kind == "takeover" {
        return preview_json_diff(&resolved, true);
    }
    if resolved.kind == "database" {
        return preview_sqlite_diff(&resolved);
    }
    if resolved.kind == "config" || resolved.kind == "store" {
        return preview_json_diff(&resolved, false);
    }
    preview_binary_diff(&resolved)
}

fn validate_backup_for_restore(resolved: &ResolvedBackup) -> Result<(), String> {
    if resolved.kind == "database" {
        validate_sqlite_file(&resolved.backup_path)
    } else if resolved.kind == "config" || resolved.kind == "store" {
        let text = fs::read_to_string(&resolved.backup_path)
            .map_err(|e| format!("读取备份文件失败：{e}"))?;
        serde_json::from_str::<Value>(text.trim_start_matches('\u{feff}'))
            .map(|_| ())
            .map_err(|e| format!("备份内容损坏：{e}"))
    } else if resolved.kind == "takeover" {
        Err("接管快照不能直接恢复".to_string())
    } else {
        Ok(())
    }
}

fn rollback_target(safety: &Option<PathBuf>, target: &Path) {
    if let Some(path) = safety {
        let _ = fs::copy(path, target);
    } else {
        let _ = fs::remove_file(target);
    }
}

pub(super) fn restore_backup_entry_internal(
    root: &Path,
    standalone_root: &Path,
    entry_id: &str,
    v2rayn_running: bool,
) -> Result<BackupRestoreResult, String> {
    let resolved = resolve_backup(root, standalone_root, entry_id)?;
    if !resolved.restorable {
        return Err(resolved
            .unavailable_reason
            .unwrap_or_else(|| "该备份当前不可恢复".to_string()));
    }
    if resolved.scope == "standalone" {
        crate::standalone::restore_store_backup_for_unified(standalone_root, &resolved.file_name)?;
        return Ok(BackupRestoreResult {
            entry_id: resolved.entry_id.clone(),
            scope: resolved.scope.clone(),
            target_name: resolved.target_name.clone(),
            message: "已恢复独立内核配置备份（当前配置已自动另存为备份）".to_string(),
            safety_backup: None,
            restarted_v2rayn: false,
            restored_at: now_unix(),
        });
    }

    validate_backup_for_restore(&resolved)?;
    let target = resolved
        .current_path
        .clone()
        .ok_or_else(|| "无法确定当前目标文件路径".to_string())?;
    if v2rayn_running {
        close_v2rayn_gracefully()?;
        std::thread::sleep(Duration::from_millis(450));
    }
    let safety = if target.is_file() {
        match backup_file(&target) {
            Ok(path) => Some(path),
            Err(err) => {
                if v2rayn_running {
                    let _ = spawn_v2rayn(root);
                }
                return Err(err);
            }
        }
    } else {
        None
    };
    if let Err(err) = fs::copy(&resolved.backup_path, &target) {
        rollback_target(&safety, &target);
        if v2rayn_running {
            let _ = spawn_v2rayn(root);
        }
        return Err(format!("恢复备份失败：{err}；已回滚原文件"));
    }
    if v2rayn_running {
        if let Err(err) = spawn_v2rayn(root) {
            rollback_target(&safety, &target);
            let _ = spawn_v2rayn(root);
            return Err(format!("恢复成功但重启 v2rayN 失败：{err}；已回滚原文件"));
        }
    }
    let safety_name = safety
        .as_ref()
        .and_then(|path| path.file_name())
        .map(|name| name.to_string_lossy().to_string());
    let message = if v2rayn_running {
        format!(
            "已恢复 {} 备份，并自动重启 v2rayN；当前文件已另存为安全备份",
            resolved.target_name
        )
    } else {
        format!(
            "已恢复 {} 备份；v2rayN 下次启动时生效，当前文件已另存为安全备份",
            resolved.target_name
        )
    };
    Ok(BackupRestoreResult {
        entry_id: resolved.entry_id.clone(),
        scope: resolved.scope.clone(),
        target_name: resolved.target_name.clone(),
        message,
        safety_backup: safety_name,
        restarted_v2rayn: v2rayn_running,
        restored_at: now_unix(),
    })
}

fn standalone_data_root(app: &tauri::AppHandle) -> Result<PathBuf, String> {
    app.path()
        .app_config_dir()
        .map(|dir| dir.join("standalone"))
        .map_err(|e| format!("无法定位应用配置目录：{e}"))
}

#[tauri::command]
pub async fn get_backup_center(
    app: tauri::AppHandle,
    config_path: String,
) -> Result<BackupCenterView, String> {
    let root = normalize_v2rayn_dir(&config_path);
    let standalone_root = standalone_data_root(&app)?;
    let view = tauri::async_runtime::spawn_blocking(move || {
        build_backup_center_view(&root, &standalone_root)
    })
    .await
    .map_err(|e| format!("读取备份中心失败：{e}"))?;
    Ok(view)
}

#[tauri::command]
pub async fn preview_backup_diff(
    app: tauri::AppHandle,
    config_path: String,
    entry_id: String,
) -> Result<BackupDiff, String> {
    let root = normalize_v2rayn_dir(&config_path);
    let standalone_root = standalone_data_root(&app)?;
    tauri::async_runtime::spawn_blocking(move || {
        preview_backup_diff_internal(&root, &standalone_root, &entry_id)
    })
    .await
    .map_err(|e| format!("生成备份差异失败：{e}"))?
}

#[tauri::command]
pub async fn restore_backup_entry(
    app: tauri::AppHandle,
    config_path: String,
    entry_id: String,
) -> Result<BackupRestoreResult, String> {
    let root = normalize_v2rayn_dir(&config_path);
    let standalone_root = standalone_data_root(&app)?;
    tauri::async_runtime::spawn_blocking(move || {
        let running = is_process_running("v2rayN.exe");
        restore_backup_entry_internal(&root, &standalone_root, &entry_id, running)
    })
    .await
    .map_err(|e| format!("恢复备份失败：{e}"))?
}