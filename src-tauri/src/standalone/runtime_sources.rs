use super::*;
use sha2::{Digest, Sha256};

const MANIFEST_JSON: &str = include_str!("../../runtime-sources.json");
const STATE_FILE: &str = "installed-sources.json";
const MAX_BACKUPS_PER_CORE: usize = 3;
const AUX_FILES: &[&str] = &[
    "wintun.dll",
    "libcronet.dll",
    "geoip.dat",
    "geosite.dat",
    "Country.mmdb",
    "geoip.metadb",
];

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RuntimeSourceDef {
    pub id: String,
    pub name: String,
    pub version: String,
    pub core: String,
    pub asset: String,
    pub url: String,
    pub sha256: String,
    pub exe: String,
    pub license: String,
    pub project: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RuntimeSourceManifest {
    pub schema_version: u32,
    #[serde(default)]
    pub updated_at: String,
    pub sources: Vec<RuntimeSourceDef>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct InstalledRuntimeRecord {
    pub id: String,
    pub version: String,
    pub asset: String,
    pub sha256: String,
    pub url: String,
    pub installed_at: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct BackupRuntimeRecord {
    path: String,
    version: String,
    sha256: String,
    created_at: u64,
    previous_record: Option<InstalledRuntimeRecord>,
}

#[derive(Debug, Default, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
struct InstalledSourcesState {
    schema_version: u32,
    installed: HashMap<String, InstalledRuntimeRecord>,
    backups: HashMap<String, Vec<BackupRuntimeRecord>>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RuntimeSourceView {
    pub id: String,
    pub name: String,
    pub version: String,
    pub core: String,
    pub asset: String,
    pub url: String,
    pub sha256: String,
    pub exe: String,
    pub license: String,
    pub project: String,
    pub installed: bool,
    pub executable_path: String,
    pub installed_version: String,
    pub installed_sha256: String,
    pub installed_record: Option<InstalledRuntimeRecord>,
    pub matches_manifest_version: bool,
    pub backup_available: bool,
    pub backup_version: String,
    pub backup_path: String,
    pub backup_count: usize,
}

pub(super) fn manifest() -> Result<RuntimeSourceManifest, String> {
    serde_json::from_str(MANIFEST_JSON).map_err(|e| format!("解析 runtime-sources.json 失败：{e}"))
}

fn state_path(data_root: &Path) -> PathBuf {
    runtime_dir(data_root).join(STATE_FILE)
}

fn load_state(data_root: &Path) -> InstalledSourcesState {
    let mut state: InstalledSourcesState = fs::read_to_string(state_path(data_root))
        .ok()
        .and_then(|text| serde_json::from_str(text.trim_start_matches('\u{feff}')).ok())
        .unwrap_or_default();
    state.schema_version = 1;
    state
}

fn save_state(data_root: &Path, state: &InstalledSourcesState) -> Result<(), String> {
    let dir = runtime_dir(data_root);
    fs::create_dir_all(&dir).map_err(|e| format!("创建运行时目录失败：{e}"))?;
    let text = serde_json::to_string_pretty(state).map_err(|e| format!("序列化运行时清单状态失败：{e}"))?;
    let target = state_path(data_root);
    let temp = dir.join(format!("{STATE_FILE}.tmp-{}", next_id("st")));
    fs::write(&temp, text).map_err(|e| format!("写入运行时清单状态失败：{e}"))?;
    if target.is_file() {
        let _ = fs::remove_file(&target);
    }
    fs::rename(&temp, &target).map_err(|e| format!("提交运行时清单状态失败：{e}"))
}

fn sanitize_component(input: &str) -> String {
    let cleaned: String = input
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-') { c } else { '_' })
        .collect();
    let cleaned = cleaned.trim_matches('.').to_string();
    if cleaned.is_empty() { "local".to_string() } else { cleaned }
}

fn sha256_file(path: &Path) -> Result<String, String> {
    let mut file = fs::File::open(path).map_err(|e| format!("打开下载文件失败：{e}"))?;
    let mut hasher = Sha256::new();
    let mut buf = [0u8; 64 * 1024];
    loop {
        let n = file.read(&mut buf).map_err(|e| format!("读取下载文件失败：{e}"))?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }
    let digest = hasher.finalize();
    let mut out = String::with_capacity(digest.len() * 2);
    for byte in digest {
        out.push_str(&format!("{byte:02x}"));
    }
    Ok(out)
}

fn find_file_recursive(dir: &Path, file_name: &str) -> Option<PathBuf> {
    let mut stack = vec![dir.to_path_buf()];
    while let Some(current) = stack.pop() {
        let Ok(entries) = fs::read_dir(&current) else { continue; };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                stack.push(path);
            } else if path
                .file_name()
                .map(|n| n.to_string_lossy().eq_ignore_ascii_case(file_name))
                .unwrap_or(false)
            {
                return Some(path);
            }
        }
    }
    None
}

fn extract_zip(zip: &Path, target_dir: &Path) -> Result<(), String> {
    fs::create_dir_all(target_dir).map_err(|e| format!("创建解压目录失败：{e}"))?;
    #[cfg(target_os = "windows")]
    let program = "tar.exe";
    #[cfg(not(target_os = "windows"))]
    let program = "tar";
    let mut cmd = Command::new(program);
    hide_window(&mut cmd);
    cmd.args(["-xf"]).arg(zip).arg("-C").arg(target_dir).stdin(Stdio::null());
    let out = cmd.output().map_err(|e| format!("调用解压工具 {program} 失败：{e}"))?;
    if !out.status.success() {
        let stderr = String::from_utf8_lossy(&out.stderr);
        return Err(format!("解压内核压缩包失败：{}", truncate_text(stderr.trim(), 400)));
    }
    Ok(())
}

fn normalize_extracted_root(cores_dir: &Path, core_id: &str, staging: &Path, exe_name: &str) -> Result<(), String> {
    if staging.join(exe_name).is_file() {
        return Ok(());
    }
    let exe = find_file_recursive(staging, exe_name)
        .ok_or_else(|| format!("压缩包内未找到 {exe_name}"))?;
    let Some(parent) = exe.parent() else {
        return Err(format!("无法定位 {exe_name} 的所在目录"));
    };
    if parent == staging || parent.file_name().map(|n| n == exe_name).unwrap_or(false) {
        return Ok(());
    }
    let flat = cores_dir.join(format!(".flat-{core_id}-{}", next_id("rt")));
    let _ = fs::remove_dir_all(&flat);
    fs::rename(parent, &flat).map_err(|e| format!("整理解压目录失败：{e}"))?;
    let _ = fs::remove_dir_all(staging);
    fs::rename(&flat, staging).map_err(|e| format!("整理解压目录失败：{e}"))?;
    if !staging.join(exe_name).is_file() {
        return Err(format!("整理后的内核目录缺少 {exe_name}"));
    }
    Ok(())
}

fn prune_backups(state: &mut InstalledSourcesState, cores_dir: &Path, core_id: &str) {
    let Some(list) = state.backups.get_mut(core_id) else { return; };
    while list.len() > MAX_BACKUPS_PER_CORE {
        let old = list.remove(0);
        let path = PathBuf::from(&old.path);
        if path.starts_with(cores_dir) {
            let _ = fs::remove_dir_all(path);
        }
    }
}

/// 把已经解压并校验完成的目录原子替换到 `cores/<core>`，旧目录保留为可回滚备份。
fn install_prepared_dir(data_root: &Path, def: &RuntimeSourceDef, staging: &Path) -> Result<RuntimeSourceView, String> {
    let cores_dir = data_root.join("cores");
    fs::create_dir_all(&cores_dir).map_err(|e| format!("创建内核目录失败：{e}"))?;
    if !staging.join(&def.exe).is_file() {
        return Err(format!("暂存目录缺少 {}", def.exe));
    }
    let target = cores_dir.join(&def.core);
    let mut state = load_state(data_root);
    let previous_record = state.installed.get(&def.core).cloned();
    let backup_version = previous_record
        .as_ref()
        .map(|r| r.version.clone())
        .filter(|v| !v.trim().is_empty())
        .unwrap_or_else(|| core_version(&target.join(&def.exe)));
    let mut backup: Option<BackupRuntimeRecord> = None;
    if target.exists() {
        let backup_path = cores_dir.join(format!(
            ".backup-{}-{}-{}",
            def.core,
            sanitize_component(if backup_version.is_empty() { "local" } else { &backup_version }),
            next_id("bk")
        ));
        fs::rename(&target, &backup_path).map_err(|e| format!("备份旧内核失败：{e}"))?;
        backup = Some(BackupRuntimeRecord {
            path: backup_path.to_string_lossy().to_string(),
            version: backup_version,
            sha256: previous_record.as_ref().map(|r| r.sha256.clone()).unwrap_or_default(),
            created_at: now_unix(),
            previous_record,
        });
    }
    if let Err(e) = fs::rename(staging, &target) {
        if let Some(backup) = backup.as_ref() {
            let _ = fs::rename(&backup.path, &target);
        }
        return Err(format!("替换内核目录失败：{e}"));
    }
    let record = InstalledRuntimeRecord {
        id: def.id.clone(),
        version: def.version.clone(),
        asset: def.asset.clone(),
        sha256: def.sha256.clone(),
        url: def.url.clone(),
        installed_at: now_unix(),
    };
    state.installed.insert(def.core.clone(), record);
    if let Some(backup) = backup {
        state.backups.entry(def.core.clone()).or_default().push(backup);
        prune_backups(&mut state, &cores_dir, &def.core);
    }
    save_state(data_root, &state)?;
    Ok(build_source_view(data_root, def, &state))
}

fn install_archive_file(data_root: &Path, def: &RuntimeSourceDef, zip: &Path) -> Result<RuntimeSourceView, String> {
    let actual = sha256_file(zip)?;
    if !actual.eq_ignore_ascii_case(def.sha256.trim()) {
        let _ = fs::remove_file(zip);
        return Err(format!(
            "{} 校验失败：期望 SHA-256 {}，实际 {}，已丢弃下载文件",
            def.asset, def.sha256, actual
        ));
    }
    let cores_dir = data_root.join("cores");
    fs::create_dir_all(&cores_dir).map_err(|e| format!("创建内核目录失败：{e}"))?;
    let staging = cores_dir.join(format!(".staging-{}-{}", def.core, next_id("rt")));
    let _ = fs::remove_dir_all(&staging);
    let result = (|| -> Result<RuntimeSourceView, String> {
        extract_zip(zip, &staging)?;
        normalize_extracted_root(&cores_dir, &def.core, &staging, &def.exe)?;
        let target = cores_dir.join(&def.core);
        if target.is_dir() {
            for name in AUX_FILES {
                let old = target.join(name);
                let new = staging.join(name);
                if old.is_file() && !new.is_file() {
                    let _ = fs::copy(&old, &new);
                }
            }
        }
        install_prepared_dir(data_root, def, &staging)
    })();
    let _ = fs::remove_dir_all(&staging);
    let _ = fs::remove_file(zip);
    result
}

fn resolve_download_url(official: &str, mirror_base_url: Option<&str>) -> Result<String, String> {
    let Some(raw) = mirror_base_url.map(str::trim).filter(|s| !s.is_empty()) else {
        return Ok(official.to_string());
    };
    if !(raw.starts_with("https://") || raw.starts_with("http://")) {
        return Err("自定义镜像地址必须以 https:// 或 http:// 开头".to_string());
    }
    if raw.contains(['\r', '\n']) {
        return Err("自定义镜像地址不能包含换行符".to_string());
    }
    if raw.contains("{url}") {
        Ok(raw.replace("{url}", official))
    } else {
        Ok(format!("{}/{}", raw.trim_end_matches('/'), official))
    }
}

fn download_archive(def: &RuntimeSourceDef, download_url: &str, zip: &Path) -> Result<(), String> {
    if let Some(parent) = zip.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("创建下载目录失败：{e}"))?;
    }
    #[cfg(target_os = "windows")]
    let program = "curl.exe";
    #[cfg(not(target_os = "windows"))]
    let program = "curl";
    let mut cmd = Command::new(program);
    hide_window(&mut cmd);
    cmd.args(["-fL", "--retry", "2", "--connect-timeout", "20", "--max-time", "600"])
        .arg("-o")
        .arg(zip)
        .arg(download_url)
        .stdin(Stdio::null());
    let out = cmd.output().map_err(|e| format!("调用下载工具 {program} 失败：{e}"))?;
    if !out.status.success() {
        let stderr = String::from_utf8_lossy(&out.stderr);
        return Err(format!("下载 {} 失败：{}", def.asset, truncate_text(stderr.trim(), 400)));
    }
    if !zip.is_file() {
        return Err(format!("下载 {} 未生成文件", def.asset));
    }
    Ok(())
}

pub(super) fn install_runtime_source(
    data_root: &Path,
    source_id: &str,
    mirror_base_url: Option<&str>,
) -> Result<RuntimeSourceView, String> {
    let manifest = manifest()?;
    let def = manifest
        .sources
        .iter()
        .find(|s| s.id == source_id || s.core == source_id)
        .ok_or_else(|| format!("未在 runtime-sources.json 中找到内核来源：{source_id}"))?;
    let url = resolve_download_url(&def.url, mirror_base_url)?;
    let zip = runtime_dir(data_root)
        .join("downloads")
        .join(format!("{}-{}.zip", def.id, next_id("dl")));
    download_archive(def, &url, &zip)?;
    install_archive_file(data_root, def, &zip)
}

pub(super) fn import_runtime_archive(
    data_root: &Path,
    source_id: &str,
    archive_path: &str,
) -> Result<RuntimeSourceView, String> {
    let manifest = manifest()?;
    let def = manifest
        .sources
        .iter()
        .find(|s| s.id == source_id || s.core == source_id)
        .ok_or_else(|| format!("未在 runtime-sources.json 中找到内核来源：{source_id}"))?;
    let source = PathBuf::from(archive_path.trim().trim_matches('"'));
    if !source.is_file() {
        return Err(format!("离线内核压缩包不存在：{}", source.display()));
    }
    if !source
        .extension()
        .map(|ext| ext.to_string_lossy().eq_ignore_ascii_case("zip"))
        .unwrap_or(false)
    {
        return Err("离线导入仅支持官方 .zip 内核压缩包".to_string());
    }
    let downloads = runtime_dir(data_root).join("downloads");
    fs::create_dir_all(&downloads).map_err(|e| format!("创建导入目录失败：{e}"))?;
    let temp = downloads.join(format!("import-{}-{}.zip", def.id, next_id("dl")));
    if let Err(e) = fs::copy(&source, &temp) {
        let _ = fs::remove_file(&temp);
        return Err(format!("复制离线内核压缩包失败：{e}"));
    }
    install_archive_file(data_root, def, &temp)
}

pub(super) fn rollback_runtime_source(data_root: &Path, source_id: &str) -> Result<RuntimeSourceView, String> {
    let manifest = manifest()?;
    let def = manifest
        .sources
        .iter()
        .find(|s| s.id == source_id || s.core == source_id)
        .ok_or_else(|| format!("未在 runtime-sources.json 中找到内核来源：{source_id}"))?;
    let cores_dir = data_root.join("cores");
    let target = cores_dir.join(&def.core);
    let mut state = load_state(data_root);
    let backup = state
        .backups
        .get_mut(&def.core)
        .and_then(|list| list.pop())
        .ok_or_else(|| format!("{} 没有可回滚的历史内核备份", def.name))?;
    let backup_path = PathBuf::from(&backup.path);
    if !backup_path.is_dir() {
        save_state(data_root, &state)?;
        return Err(format!("历史内核备份已不存在：{}", backup.path));
    }
    let displaced = cores_dir.join(format!(".rollback-{}-{}", def.core, next_id("rb")));
    let displaced_existed = target.exists();
    if displaced_existed {
        fs::rename(&target, &displaced).map_err(|e| format!("暂存当前内核失败：{e}"))?;
    }
    if let Err(e) = fs::rename(&backup_path, &target) {
        if displaced_existed {
            let _ = fs::rename(&displaced, &target);
        }
        return Err(format!("恢复历史内核失败：{e}"));
    }
    if displaced_existed {
        let _ = fs::remove_dir_all(&displaced);
    }
    if let Some(prev) = backup.previous_record {
        state.installed.insert(def.core.clone(), prev);
    } else {
        state.installed.remove(&def.core);
    }
    save_state(data_root, &state)?;
    Ok(build_source_view(data_root, def, &state))
}

fn build_source_view(data_root: &Path, def: &RuntimeSourceDef, state: &InstalledSourcesState) -> RuntimeSourceView {
    let exe_path = data_root.join("cores").join(&def.core).join(&def.exe);
    let installed = exe_path.is_file();
    let installed_version = if installed { core_version(&exe_path) } else { String::new() };
    let marker = def.version.trim().trim_start_matches(['v', 'V']).to_ascii_lowercase();
    let matches_manifest_version = installed
        && !installed_version.is_empty()
        && installed_version.to_ascii_lowercase().contains(&marker);
    let installed_record = state.installed.get(&def.core).cloned();
    let backups = state.backups.get(&def.core).map(|v| v.as_slice()).unwrap_or(&[]);
    let latest_backup = backups.last();
    RuntimeSourceView {
        id: def.id.clone(),
        name: def.name.clone(),
        version: def.version.clone(),
        core: def.core.clone(),
        asset: def.asset.clone(),
        url: def.url.clone(),
        sha256: def.sha256.clone(),
        exe: def.exe.clone(),
        license: def.license.clone(),
        project: def.project.clone(),
        installed,
        executable_path: exe_path.to_string_lossy().to_string(),
        installed_version,
        installed_sha256: installed_record.as_ref().map(|r| r.sha256.clone()).unwrap_or_default(),
        installed_record,
        matches_manifest_version,
        backup_available: latest_backup.is_some(),
        backup_version: latest_backup.map(|b| b.version.clone()).unwrap_or_default(),
        backup_path: latest_backup.map(|b| b.path.clone()).unwrap_or_default(),
        backup_count: backups.len(),
    }
}

pub(super) fn build_runtime_sources_view(data_root: &Path) -> Vec<RuntimeSourceView> {
    let Ok(manifest) = manifest() else {
        return Vec::new();
    };
    let state = load_state(data_root);
    manifest
        .sources
        .iter()
        .map(|def| build_source_view(data_root, def, &state))
        .collect()
}

#[tauri::command]
pub fn standalone_runtime_sources(app: tauri::AppHandle) -> Result<Vec<RuntimeSourceView>, String> {
    let root = standalone_root(&app)?;
    Ok(build_runtime_sources_view(&root))
}

#[tauri::command]
pub async fn standalone_install_runtime_source(
    app: tauri::AppHandle,
    source_id: String,
    mirror_base_url: Option<String>,
) -> Result<StandaloneView, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let _guard = op_lock().lock().map_err(|_| "操作锁异常".to_string())?;
        let data_root = standalone_root(&app)?;
        if runtime_slot().lock().map(|g| g.is_some()).unwrap_or(false) {
            return Err("独立内核正在运行，请先停止内核再安装或更新内核".to_string());
        }
        install_runtime_source(&data_root, &source_id, mirror_base_url.as_deref())?;
        build_view(&app, &data_root, None)
    })
    .await
    .map_err(|e| format!("安装内核任务失败：{e}"))?
}

#[tauri::command]
pub async fn standalone_import_runtime_archive(
    app: tauri::AppHandle,
    source_id: String,
    archive_path: String,
) -> Result<StandaloneView, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let _guard = op_lock().lock().map_err(|_| "操作锁异常".to_string())?;
        let data_root = standalone_root(&app)?;
        if runtime_slot().lock().map(|g| g.is_some()).unwrap_or(false) {
            return Err("独立内核正在运行，请先停止内核再离线导入内核".to_string());
        }
        import_runtime_archive(&data_root, &source_id, &archive_path)?;
        build_view(&app, &data_root, None)
    })
    .await
    .map_err(|e| format!("离线导入内核任务失败：{e}"))?
}

#[tauri::command]
pub async fn standalone_rollback_runtime_source(app: tauri::AppHandle, source_id: String) -> Result<StandaloneView, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let _guard = op_lock().lock().map_err(|_| "操作锁异常".to_string())?;
        let data_root = standalone_root(&app)?;
        if runtime_slot().lock().map(|g| g.is_some()).unwrap_or(false) {
            return Err("独立内核正在运行，请先停止内核再回滚内核".to_string());
        }
        rollback_runtime_source(&data_root, &source_id)?;
        build_view(&app, &data_root, None)
    })
    .await
    .map_err(|e| format!("回滚内核任务失败：{e}"))?
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_root(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "gatedock-runtime-sources-{tag}-{}-{}",
            std::process::id(),
            next_id("test")
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn test_def(core: &str, version: &str, sha: &str) -> RuntimeSourceDef {
        RuntimeSourceDef {
            id: core.to_string(),
            name: core.to_string(),
            version: version.to_string(),
            core: core.to_string(),
            asset: format!("{core}-{version}.zip"),
            url: format!("https://example.invalid/{core}-{version}.zip"),
            sha256: sha.to_string(),
            exe: format!("{core}.exe"),
            license: "MIT".to_string(),
            project: "https://example.invalid".to_string(),
        }
    }

    #[test]
    fn manifest_entries_have_https_and_sha256() {
        let manifest = manifest().unwrap();
        assert!(manifest.sources.len() >= 3);
        for def in &manifest.sources {
            assert!(def.url.starts_with("https://"), "{} url must be https", def.id);
            assert_eq!(def.sha256.len(), 64, "{} sha256 length", def.id);
            assert!(def.sha256.chars().all(|c| c.is_ascii_hexdigit()));
            assert!(!def.exe.is_empty());
        }
    }

    #[test]
    fn sha256_file_matches_known_vector() {
        let dir = temp_root("sha");
        let file = dir.join("abc.txt");
        fs::write(&file, b"abc").unwrap();
        assert_eq!(
            sha256_file(&file).unwrap(),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn atomic_replace_and_rollback_restores_previous_core() {
        let root = temp_root("rollback");
        let cores = root.join("cores");
        fs::create_dir_all(cores.join("sing-box")).unwrap();
        fs::write(cores.join("sing-box").join("sing-box.exe"), b"old-core").unwrap();
        fs::write(cores.join("sing-box").join("geoip.dat"), b"geo").unwrap();

        let def_v1 = test_def("sing-box", "v1.0.0", &"a".repeat(64));
        let state = InstalledSourcesState {
            schema_version: 1,
            installed: HashMap::from([(
                "sing-box".to_string(),
                InstalledRuntimeRecord {
                    id: def_v1.id.clone(),
                    version: def_v1.version.clone(),
                    asset: def_v1.asset.clone(),
                    sha256: def_v1.sha256.clone(),
                    url: def_v1.url.clone(),
                    installed_at: 1,
                },
            )]),
            backups: HashMap::new(),
        };
        save_state(&root, &state).unwrap();

        let staging = cores.join(".staging-sing-box-test");
        fs::create_dir_all(&staging).unwrap();
        fs::write(staging.join("sing-box.exe"), b"new-core").unwrap();
        let def_v2 = test_def("sing-box", "v2.0.0", &"b".repeat(64));
        let view = install_prepared_dir(&root, &def_v2, &staging).unwrap();
        assert!(view.installed);
        assert!(view.backup_available);
        assert_eq!(view.backup_version, "v1.0.0");
        assert_eq!(fs::read(cores.join("sing-box").join("sing-box.exe")).unwrap(), b"new-core");
        assert!(!staging.exists(), "staging dir should be moved into place");

        let rolled = rollback_runtime_source(&root, "sing-box").unwrap();
        assert_eq!(fs::read(cores.join("sing-box").join("sing-box.exe")).unwrap(), b"old-core");
        assert_eq!(fs::read(cores.join("sing-box").join("geoip.dat")).unwrap(), b"geo");
        assert!(!rolled.backup_available);
        assert_eq!(rolled.installed_record.unwrap().version, "v1.0.0");

        assert!(rollback_runtime_source(&root, "sing-box").is_err(), "empty backup stack must error");
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn rollback_without_previous_record_removes_installed_record() {
        let root = temp_root("local");
        let cores = root.join("cores");
        fs::create_dir_all(cores.join("xray")).unwrap();
        fs::write(cores.join("xray").join("xray.exe"), b"local-xray").unwrap();
        let def = test_def("xray", "v1.0.0", &"c".repeat(64));
        let staging = cores.join(".staging-xray-test");
        fs::create_dir_all(&staging).unwrap();
        fs::write(staging.join("xray.exe"), b"new-xray").unwrap();
        install_prepared_dir(&root, &def, &staging).unwrap();
        assert!(load_state(&root).installed.contains_key("xray"));
        rollback_runtime_source(&root, "xray").unwrap();
        assert_eq!(fs::read(cores.join("xray").join("xray.exe")).unwrap(), b"local-xray");
        assert!(!load_state(&root).installed.contains_key("xray"));
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn mirror_url_rewrites_official_url_and_rejects_invalid_scheme() {
        let official = "https://github.com/SagerNet/sing-box/releases/download/v1.14.10/file.zip";
        assert_eq!(resolve_download_url(official, None).unwrap(), official);
        assert_eq!(
            resolve_download_url(official, Some("https://mirror.example/")).unwrap(),
            format!("https://mirror.example/{official}")
        );
        assert_eq!(
            resolve_download_url(official, Some("https://mirror.example/proxy?url={url}")).unwrap(),
            format!("https://mirror.example/proxy?url={official}")
        );
        assert!(resolve_download_url(official, Some("file:///tmp/mirror")).is_err());
        assert!(resolve_download_url(official, Some("https://mirror.example/\nbad")).is_err());
    }

    #[test]
    fn offline_import_rejects_missing_and_non_zip_files() {
        let root = temp_root("offline");
        let err = import_runtime_archive(&root, "sing-box", "Z:\\missing\\core.zip").unwrap_err();
        assert!(err.contains("不存在"), "unexpected error: {err}");
        let txt = root.join("core.txt");
        fs::write(&txt, b"not-zip").unwrap();
        let err = import_runtime_archive(&root, "sing-box", &txt.to_string_lossy()).unwrap_err();
        assert!(err.contains("仅支持"), "unexpected error: {err}");
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn rejects_archive_with_wrong_sha256() {
        let root = temp_root("badsha");
        let zip = root.join("fake.zip");
        fs::write(&zip, b"not-a-real-archive").unwrap();
        let def = test_def("mihomo", "v1.0.0", &"0".repeat(64));
        let err = install_archive_file(&root, &def, &zip).unwrap_err();
        assert!(err.contains("校验失败"), "unexpected error: {err}");
        assert!(!zip.exists(), "corrupted download must be removed");
        assert!(!root.join("cores").join("mihomo").exists());
        let _ = fs::remove_dir_all(&root);
    }
}