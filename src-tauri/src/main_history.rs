use super::*;
use std::collections::{BTreeMap, HashMap};
use tauri::Manager;

const TRAFFIC_BUCKET_SECS: u64 = 30;
const DAY_SECS: u64 = 86_400;
const MAX_RETENTION_DAYS: u32 = 90;

#[derive(Debug, Serialize, Deserialize, Clone)]
#[serde(rename_all = "camelCase", default)]
pub struct HistorySettings {
    pub enabled: bool,
    pub retention_days: u32,
}

impl Default for HistorySettings {
    fn default() -> Self {
        Self {
            enabled: false,
            retention_days: 7,
        }
    }
}

#[derive(Debug, Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct HistorySettingsView {
    pub enabled: bool,
    pub retention_days: u32,
    pub db_path: String,
    pub db_size_bytes: u64,
    pub total_latency_samples: u64,
    pub total_traffic_samples: u64,
    pub oldest_ts: u64,
    pub newest_ts: u64,
    pub sample_interval_secs: u64,
}

#[derive(Debug, Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct HistoryLatencyNode {
    pub node_id: String,
    pub node_name: String,
    pub samples: u64,
    pub ok: u64,
    pub available_pct: f64,
    pub avg_ms: u64,
    pub last_at: u64,
}

#[derive(Debug, Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct HistoryTrafficBucket {
    pub ts: u64,
    pub up_bps: u64,
    pub down_bps: u64,
    pub samples: u64,
    pub available: u64,
}

#[derive(Debug, Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct HistoryLatencyBucket {
    pub ts: u64,
    pub avg_ms: u64,
    pub min_ms: u64,
    pub max_ms: u64,
    pub samples: u64,
    pub ok: u64,
    pub fail: u64,
}

#[derive(Debug, Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct HistoryStats {
    pub enabled: bool,
    pub retention_days: u32,
    pub window: String,
    pub window_secs: u64,
    pub bucket_secs: u64,
    pub generated_at: u64,
    pub traffic_samples: u64,
    pub traffic_available: u64,
    pub traffic_availability_pct: f64,
    pub up_bytes: u64,
    pub down_bytes: u64,
    pub latest_up_bps: u64,
    pub latest_down_bps: u64,
    pub latest_sample_at: u64,
    pub latency_samples: u64,
    pub latency_ok: u64,
    pub latency_fail: u64,
    pub latency_availability_pct: f64,
    pub latency_avg_ms: u64,
    pub latency_min_ms: u64,
    pub latency_max_ms: u64,
    pub traffic_series: Vec<HistoryTrafficBucket>,
    pub latency_series: Vec<HistoryLatencyBucket>,
    pub nodes: Vec<HistoryLatencyNode>,
}

fn settings_path(dir: &Path) -> PathBuf {
    dir.join("history-settings.json")
}

fn history_db_path(dir: &Path) -> PathBuf {
    dir.join("history.db")
}

fn history_file_size(path: &Path) -> u64 {
    fs::metadata(path).map(|meta| meta.len()).unwrap_or(0)
}

fn load_settings(dir: &Path) -> HistorySettings {
    let mut settings = fs::read_to_string(settings_path(dir))
        .ok()
        .and_then(|text| {
            serde_json::from_str::<HistorySettings>(text.trim_start_matches('\u{feff}')).ok()
        })
        .unwrap_or_default();
    if settings.retention_days == 0 {
        settings.retention_days = 7;
    }
    settings.retention_days = settings.retention_days.min(MAX_RETENTION_DAYS);
    settings
}

pub(super) fn save_settings(dir: &Path, settings: &HistorySettings) -> Result<(), String> {
    fs::create_dir_all(dir).map_err(|e| format!("创建应用数据目录失败：{e}"))?;
    let text = serde_json::to_string_pretty(settings).map_err(|e| format!("保存历史设置失败：{e}"))?;
    fs::write(settings_path(dir), text).map_err(|e| format!("写入历史设置失败：{e}"))
}

fn open_history_connection(path: &Path) -> Result<Connection, String> {
    let conn = Connection::open(path).map_err(|e| format!("打开历史数据库失败：{e}"))?;
    let _ = conn.busy_timeout(Duration::from_millis(1500));
    let _ = conn.execute_batch("PRAGMA journal_mode = WAL; PRAGMA synchronous = NORMAL;");
    init_history_schema(&conn)?;
    Ok(conn)
}

fn init_history_schema(conn: &Connection) -> Result<(), String> {
    conn.execute_batch(
        "CREATE TABLE IF NOT EXISTS traffic_samples (
            ts INTEGER PRIMARY KEY,
            up_bps INTEGER NOT NULL,
            down_bps INTEGER NOT NULL,
            connections INTEGER NOT NULL,
            available INTEGER NOT NULL
        );
        CREATE TABLE IF NOT EXISTS latency_samples (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            ts INTEGER NOT NULL,
            node_id TEXT NOT NULL,
            node_name TEXT NOT NULL,
            delay_ms INTEGER NOT NULL,
            ok INTEGER NOT NULL
        );
        CREATE INDEX IF NOT EXISTS idx_latency_ts ON latency_samples(ts);
        CREATE INDEX IF NOT EXISTS idx_latency_node_ts ON latency_samples(node_id, ts);",
    )
    .map_err(|e| format!("初始化历史数据库失败：{e}"))
}

fn prune_old_rows(conn: &Connection, retention_days: u32, now: u64) -> Result<(), String> {
    let cutoff = now.saturating_sub(retention_days.max(1) as u64 * DAY_SECS) as i64;
    conn.execute("DELETE FROM traffic_samples WHERE ts < ?1", [cutoff])
        .map_err(|e| format!("清理旧流量样本失败：{e}"))?;
    conn.execute("DELETE FROM latency_samples WHERE ts < ?1", [cutoff])
        .map_err(|e| format!("清理旧延迟样本失败：{e}"))?;
    Ok(())
}

pub(super) fn record_traffic_sample(
    dir: &Path,
    sampled_at: u64,
    up_bps: u64,
    down_bps: u64,
    connections: usize,
    available: bool,
) -> Result<bool, String> {
    let settings = load_settings(dir);
    if !settings.enabled {
        return Ok(false);
    }
    fs::create_dir_all(dir).map_err(|e| format!("创建应用数据目录失败：{e}"))?;
    let conn = open_history_connection(&history_db_path(dir))?;
    let now = now_unix();
    prune_old_rows(&conn, settings.retention_days, now)?;
    let bucket_ts = (sampled_at - sampled_at % TRAFFIC_BUCKET_SECS) as i64;
    conn.execute(
        "INSERT INTO traffic_samples (ts, up_bps, down_bps, connections, available)
         VALUES (?1, ?2, ?3, ?4, ?5)
         ON CONFLICT(ts) DO UPDATE SET
            up_bps = excluded.up_bps,
            down_bps = excluded.down_bps,
            connections = excluded.connections,
            available = excluded.available",
        rusqlite::params![
            bucket_ts,
            up_bps as i64,
            down_bps as i64,
            connections as i64,
            if available { 1 } else { 0 }
        ],
    )
    .map_err(|e| format!("写入流量样本失败：{e}"))?;
    Ok(true)
}

pub(super) fn record_latency_result(
    dir: &Path,
    result: &DelayResult,
    node_name: &str,
) -> Result<bool, String> {
    let settings = load_settings(dir);
    if !settings.enabled {
        return Ok(false);
    }
    fs::create_dir_all(dir).map_err(|e| format!("创建应用数据目录失败：{e}"))?;
    let conn = open_history_connection(&history_db_path(dir))?;
    let now = now_unix();
    prune_old_rows(&conn, settings.retention_days, now)?;
    let ok = result.ok && result.delay > 0;
    let delay_ms: i64 = if ok { result.delay as i64 } else { -1 };
    let clean_name: String = {
        let trimmed = node_name.trim();
        let value = if trimmed.is_empty() { result.node_id.as_str() } else { trimmed };
        value.chars().take(160).collect()
    };
    let ts = if result.tested_at > 0 { result.tested_at } else { now };
    conn.execute(
        "INSERT INTO latency_samples (ts, node_id, node_name, delay_ms, ok) VALUES (?1, ?2, ?3, ?4, ?5)",
        rusqlite::params![ts as i64, result.node_id, clean_name, delay_ms, if ok { 1 } else { 0 }],
    )
    .map_err(|e| format!("写入延迟样本失败：{e}"))?;
    Ok(true)
}

pub(super) fn clear_history_rows(dir: &Path) -> Result<(), String> {
    let path = history_db_path(dir);
    if !path.is_file() {
        return Ok(());
    }
    let conn = open_history_connection(&path)?;
    conn.execute_batch(
        "DELETE FROM traffic_samples;
         DELETE FROM latency_samples;",
    )
    .map_err(|e| format!("清空历史记录失败：{e}"))?;
    let _ = conn.execute_batch("VACUUM;");
    Ok(())
}

fn db_summary(path: &Path) -> (u64, u64, u64, u64) {
    if !path.is_file() {
        return (0, 0, 0, 0);
    }
    let Ok(conn) = Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_ONLY) else {
        return (0, 0, 0, 0);
    };
    let _ = conn.busy_timeout(Duration::from_millis(1000));
    let traffic: u64 = conn
        .query_row("SELECT COUNT(*) FROM traffic_samples", [], |row| row.get::<_, i64>(0))
        .unwrap_or(0)
        .max(0) as u64;
    let latency: u64 = conn
        .query_row("SELECT COUNT(*) FROM latency_samples", [], |row| row.get::<_, i64>(0))
        .unwrap_or(0)
        .max(0) as u64;
    let oldest: u64 = conn
        .query_row(
            "SELECT MIN(ts) FROM (
                SELECT MIN(ts) AS ts FROM traffic_samples
                UNION ALL
                SELECT MIN(ts) AS ts FROM latency_samples
            )",
            [],
            |row| row.get::<_, Option<i64>>(0),
        )
        .ok()
        .flatten()
        .unwrap_or(0)
        .max(0) as u64;
    let newest: u64 = conn
        .query_row(
            "SELECT MAX(ts) FROM (
                SELECT MAX(ts) AS ts FROM traffic_samples
                UNION ALL
                SELECT MAX(ts) AS ts FROM latency_samples
            )",
            [],
            |row| row.get::<_, Option<i64>>(0),
        )
        .ok()
        .flatten()
        .unwrap_or(0)
        .max(0) as u64;
    (traffic, latency, oldest, newest)
}

pub(super) fn build_history_settings_view(dir: &Path) -> HistorySettingsView {
    let settings = load_settings(dir);
    let path = history_db_path(dir);
    let (traffic, latency, oldest_ts, newest_ts) = db_summary(&path);
    HistorySettingsView {
        enabled: settings.enabled,
        retention_days: settings.retention_days,
        db_path: path.to_string_lossy().to_string(),
        db_size_bytes: history_file_size(&path),
        total_latency_samples: latency,
        total_traffic_samples: traffic,
        oldest_ts,
        newest_ts,
        sample_interval_secs: TRAFFIC_BUCKET_SECS,
    }
}

fn pct(part: u64, total: u64) -> f64 {
    if total == 0 {
        0.0
    } else {
        ((part as f64) * 1000.0 / (total as f64)).round() / 10.0
    }
}

#[derive(Default, Clone)]
struct TrafficAcc {
    sum_up: u64,
    sum_down: u64,
    samples: u64,
    available: u64,
}

#[derive(Default, Clone)]
struct LatencyAcc {
    samples: u64,
    ok: u64,
    fail: u64,
    sum_ok_delay: u64,
    min_ok: Option<u64>,
    max_ok: u64,
}

fn empty_stats(settings: &HistorySettings, window: &str, window_secs: u64, bucket_secs: u64, now: u64, bucket_keys: &[u64]) -> HistoryStats {
    HistoryStats {
        enabled: settings.enabled,
        retention_days: settings.retention_days,
        window: window.to_string(),
        window_secs,
        bucket_secs,
        generated_at: now,
        traffic_samples: 0,
        traffic_available: 0,
        traffic_availability_pct: 0.0,
        up_bytes: 0,
        down_bytes: 0,
        latest_up_bps: 0,
        latest_down_bps: 0,
        latest_sample_at: 0,
        latency_samples: 0,
        latency_ok: 0,
        latency_fail: 0,
        latency_availability_pct: 0.0,
        latency_avg_ms: 0,
        latency_min_ms: 0,
        latency_max_ms: 0,
        traffic_series: bucket_keys
            .iter()
            .map(|ts| HistoryTrafficBucket {
                ts: *ts,
                up_bps: 0,
                down_bps: 0,
                samples: 0,
                available: 0,
            })
            .collect(),
        latency_series: bucket_keys
            .iter()
            .map(|ts| HistoryLatencyBucket {
                ts: *ts,
                avg_ms: 0,
                min_ms: 0,
                max_ms: 0,
                samples: 0,
                ok: 0,
                fail: 0,
            })
            .collect(),
        nodes: Vec::new(),
    }
}

pub(super) fn build_history_stats_with_now(
    dir: &Path,
    window: &str,
    node_filter: Option<&str>,
    now: u64,
) -> Result<HistoryStats, String> {
    let settings = load_settings(dir);
    let (window_name, window_secs, bucket_secs) = if window == "7d" {
        ("7d".to_string(), 7 * DAY_SECS, 21_600u64)
    } else {
        ("24h".to_string(), DAY_SECS, 3_600u64)
    };
    let last_bucket = now - now % bucket_secs;
    let bucket_count = (window_secs / bucket_secs).max(1);
    let first_bucket = last_bucket.saturating_sub((bucket_count - 1) * bucket_secs);
    let bucket_keys: Vec<u64> = (0..bucket_count)
        .map(|index| first_bucket + index * bucket_secs)
        .collect();
    let path = history_db_path(dir);
    if !path.is_file() {
        return Ok(empty_stats(&settings, &window_name, window_secs, bucket_secs, now, &bucket_keys));
    }
    let conn = Connection::open_with_flags(
        &path,
        OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX,
    )
    .map_err(|e| format!("打开历史数据库失败：{e}"))?;
    let _ = conn.busy_timeout(Duration::from_millis(1200));
    let since = first_bucket as i64;
    let until = now as i64;

    let mut traffic_buckets: BTreeMap<u64, TrafficAcc> =
        bucket_keys.iter().map(|ts| (*ts, TrafficAcc::default())).collect();
    let mut traffic_samples = 0u64;
    let mut traffic_available = 0u64;
    let mut sum_up_bps = 0u64;
    let mut sum_down_bps = 0u64;
    let mut latest_up_bps = 0u64;
    let mut latest_down_bps = 0u64;
    let mut latest_sample_at = 0u64;
    let mut latest_seen = 0i64;
    if let Ok(mut stmt) = conn.prepare(
        "SELECT ts, up_bps, down_bps, available FROM traffic_samples WHERE ts >= ?1 AND ts <= ?2 ORDER BY ts ASC",
    ) {
        if let Ok(rows) = stmt.query_map([since, until], |row| {
            Ok((
                row.get::<_, i64>(0)?,
                row.get::<_, i64>(1)?,
                row.get::<_, i64>(2)?,
                row.get::<_, i64>(3)?,
            ))
        }) {
            for row in rows.flatten() {
                let (raw_ts, raw_up, raw_down, raw_available) = row;
                if raw_ts <= 0 {
                    continue;
                }
                let ts = raw_ts as u64;
                let up = raw_up.max(0) as u64;
                let down = raw_down.max(0) as u64;
                let available = raw_available != 0;
                traffic_samples += 1;
                if available {
                    traffic_available += 1;
                }
                sum_up_bps = sum_up_bps.saturating_add(up);
                sum_down_bps = sum_down_bps.saturating_add(down);
                if raw_ts >= latest_seen {
                    latest_seen = raw_ts;
                    latest_up_bps = up;
                    latest_down_bps = down;
                    latest_sample_at = ts;
                }
                let bucket_ts = (ts - ts % bucket_secs) as u64;
                if let Some(acc) = traffic_buckets.get_mut(&bucket_ts) {
                    acc.sum_up = acc.sum_up.saturating_add(up);
                    acc.sum_down = acc.sum_down.saturating_add(down);
                    acc.samples += 1;
                    if available {
                        acc.available += 1;
                    }
                }
            }
        }
    }
    let traffic_series: Vec<HistoryTrafficBucket> = traffic_buckets
        .into_iter()
        .map(|(ts, acc)| HistoryTrafficBucket {
            ts,
            up_bps: if acc.samples > 0 { acc.sum_up / acc.samples } else { 0 },
            down_bps: if acc.samples > 0 { acc.sum_down / acc.samples } else { 0 },
            samples: acc.samples,
            available: acc.available,
        })
        .collect();

    let mut all_nodes: HashMap<String, (String, u64, u64, u64, u64, u64)> = HashMap::new();
    let filter = node_filter
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(|value| value.to_string());
    let mut latency_buckets: BTreeMap<u64, LatencyAcc> =
        bucket_keys.iter().map(|ts| (*ts, LatencyAcc::default())).collect();
    let mut latency_samples = 0u64;
    let mut latency_ok = 0u64;
    let mut latency_sum_delay = 0u64;
    let mut latency_min = u64::MAX;
    let mut latency_max = 0u64;
    if let Ok(mut stmt) = conn.prepare(
        "SELECT ts, node_id, node_name, delay_ms, ok FROM latency_samples WHERE ts >= ?1 AND ts <= ?2 ORDER BY ts ASC",
    ) {
        if let Ok(rows) = stmt.query_map([since, until], |row| {
            Ok((
                row.get::<_, i64>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, String>(2)?,
                row.get::<_, i64>(3)?,
                row.get::<_, i64>(4)?,
            ))
        }) {
            for row in rows.flatten() {
                let (raw_ts, node_id, node_name, raw_delay, raw_ok) = row;
                if raw_ts <= 0 {
                    continue;
                }
                let ts = raw_ts as u64;
                let ok = raw_ok != 0 && raw_delay > 0;
                let delay = raw_delay.max(0) as u64;
                let clean_name = if node_name.trim().is_empty() {
                    node_id.clone()
                } else {
                    node_name
                };
                let entry = all_nodes.entry(node_id.clone()).or_insert_with(|| {
                    (clean_name.clone(), 0, 0, 0, 0, ts)
                });
                entry.0 = clean_name;
                entry.1 += 1;
                if ok {
                    entry.2 += 1;
                    entry.3 = entry.3.saturating_add(delay);
                }
                if ts >= entry.4 {
                    entry.4 = ts;
                    entry.5 = ts;
                }
                if let Some(filter_id) = filter.as_deref() {
                    if node_id != filter_id {
                        continue;
                    }
                }
                latency_samples += 1;
                let bucket_ts = (ts - ts % bucket_secs) as u64;
                if let Some(acc) = latency_buckets.get_mut(&bucket_ts) {
                    acc.samples += 1;
                }
                if ok {
                    latency_ok += 1;
                    latency_sum_delay = latency_sum_delay.saturating_add(delay);
                    latency_min = latency_min.min(delay);
                    latency_max = latency_max.max(delay);
                    if let Some(acc) = latency_buckets.get_mut(&bucket_ts) {
                        acc.ok += 1;
                        acc.sum_ok_delay = acc.sum_ok_delay.saturating_add(delay);
                        acc.min_ok = Some(acc.min_ok.map(|current| current.min(delay)).unwrap_or(delay));
                        acc.max_ok = acc.max_ok.max(delay);
                    }
                } else if let Some(acc) = latency_buckets.get_mut(&bucket_ts) {
                    acc.fail += 1;
                }
            }
        }
    }
    let latency_fail = latency_samples.saturating_sub(latency_ok);
    let latency_avg_ms = if latency_ok > 0 { latency_sum_delay / latency_ok } else { 0 };
    let latency_series: Vec<HistoryLatencyBucket> = latency_buckets
        .into_iter()
        .map(|(ts, acc)| HistoryLatencyBucket {
            ts,
            avg_ms: if acc.ok > 0 { acc.sum_ok_delay / acc.ok } else { 0 },
            min_ms: acc.min_ok.unwrap_or(0),
            max_ms: acc.max_ok,
            samples: acc.samples,
            ok: acc.ok,
            fail: acc.fail,
        })
        .collect();
    let mut nodes: Vec<HistoryLatencyNode> = all_nodes
        .into_iter()
        .map(|(node_id, (node_name, samples, ok, sum_delay, last_at, _))| HistoryLatencyNode {
            node_id,
            node_name,
            samples,
            ok,
            available_pct: pct(ok, samples),
            avg_ms: if ok > 0 { sum_delay / ok } else { 0 },
            last_at,
        })
        .collect();
    nodes.sort_by(|a, b| {
        b.samples
            .cmp(&a.samples)
            .then_with(|| a.node_name.cmp(&b.node_name))
    });

    Ok(HistoryStats {
        enabled: settings.enabled,
        retention_days: settings.retention_days,
        window: window_name,
        window_secs,
        bucket_secs,
        generated_at: now,
        traffic_samples,
        traffic_available,
        traffic_availability_pct: pct(traffic_available, traffic_samples),
        up_bytes: sum_up_bps.saturating_mul(TRAFFIC_BUCKET_SECS),
        down_bytes: sum_down_bps.saturating_mul(TRAFFIC_BUCKET_SECS),
        latest_up_bps,
        latest_down_bps,
        latest_sample_at,
        latency_samples,
        latency_ok,
        latency_fail,
        latency_availability_pct: pct(latency_ok, latency_samples),
        latency_avg_ms,
        latency_min_ms: if latency_ok > 0 { latency_min } else { 0 },
        latency_max_ms: latency_max,
        traffic_series,
        latency_series,
        nodes,
    })
}

pub(super) fn spawn_history_recorder(app: tauri::AppHandle) {
    std::thread::spawn(move || {
        std::thread::sleep(Duration::from_secs(10));
        loop {
            if EXITING.load(Ordering::SeqCst) {
                break;
            }
            if let Ok(dir) = app.path().app_config_dir() {
                if load_settings(&dir).enabled {
                    if let Some(root) = current_watch_root() {
                        let snapshot = build_traffic_snapshot(&root, true);
                        let _ = record_traffic_sample(
                            &dir,
                            snapshot.sampled_at,
                            snapshot.up_bps,
                            snapshot.down_bps,
                            snapshot.total_connections,
                            snapshot.available,
                        );
                    }
                }
            }
            for _ in 0..2 {
                std::thread::sleep(Duration::from_secs(10));
                if EXITING.load(Ordering::SeqCst) {
                    return;
                }
            }
        }
    });
}

fn history_dir(app: &tauri::AppHandle) -> Result<PathBuf, String> {
    app.path()
        .app_config_dir()
        .map_err(|e| format!("无法定位应用配置目录：{e}"))
}

#[tauri::command]
pub async fn get_history_settings(app: tauri::AppHandle) -> Result<HistorySettingsView, String> {
    let dir = history_dir(&app)?;
    tauri::async_runtime::spawn_blocking(move || build_history_settings_view(&dir))
        .await
        .map_err(|e| format!("读取历史设置失败：{e}"))
}

#[tauri::command]
pub async fn update_history_settings(
    app: tauri::AppHandle,
    enabled: bool,
    retention_days: u32,
) -> Result<HistorySettingsView, String> {
    let dir = history_dir(&app)?;
    let retention = retention_days.clamp(1, MAX_RETENTION_DAYS);
    tauri::async_runtime::spawn_blocking(move || {
        fs::create_dir_all(&dir).map_err(|e| format!("创建应用数据目录失败：{e}"))?;
        let settings = HistorySettings {
            enabled,
            retention_days: retention,
        };
        save_settings(&dir, &settings)?;
        if enabled {
            let conn = open_history_connection(&history_db_path(&dir))?;
            prune_old_rows(&conn, retention, now_unix())?;
        }
        Ok(build_history_settings_view(&dir))
    })
    .await
    .map_err(|e| format!("保存历史设置失败：{e}"))?
}

#[tauri::command]
pub async fn clear_history(app: tauri::AppHandle) -> Result<HistorySettingsView, String> {
    let dir = history_dir(&app)?;
    tauri::async_runtime::spawn_blocking(move || {
        clear_history_rows(&dir)?;
        Ok(build_history_settings_view(&dir))
    })
    .await
    .map_err(|e| format!("清空历史记录失败：{e}"))?
}

#[tauri::command]
pub async fn get_history_stats(
    app: tauri::AppHandle,
    window: String,
    node_id: Option<String>,
) -> Result<HistoryStats, String> {
    let dir = history_dir(&app)?;
    tauri::async_runtime::spawn_blocking(move || {
        build_history_stats_with_now(&dir, &window, node_id.as_deref(), now_unix())
    })
    .await
    .map_err(|e| format!("读取历史统计失败：{e}"))?
}