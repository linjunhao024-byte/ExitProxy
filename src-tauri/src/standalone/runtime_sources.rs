use super::*;
use sha2::{Digest, Sha256};

const MANIFEST_JSON: &str = include_str!("../../runtime-sources.json");
const STATE_FILE: &str = "installed-sources.json";
const UPDATE_CACHE_FILE: &str = "update-check.json";
const UPDATE_CACHE_TTL_SECS: u64 = 6 * 60 * 60;
const UPDATE_CACHE_ERROR_TTL_SECS: u64 = 5 * 60;
const UPDATE_NOTES_MAX_CHARS: usize = 700;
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
    #[serde(default)]
    pub asset_template: String,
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

fn default_verification() -> String {
    "verified".to_string()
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
    #[serde(default = "default_verification")]
    pub verification: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RuntimeUpdateView {
    pub id: String,
    pub name: String,
    pub manifest_version: String,
    pub installed_version: String,
    pub latest_version: String,
    pub update_available: bool,
    pub verified: bool,
    pub verification_method: String,
    pub sha256: String,
    pub asset_name: String,
    pub download_url: String,
    pub release_url: String,
    pub published_at: String,
    pub notes: String,
    pub checked_at: u64,
    pub error: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RuntimeUpdateCheckView {
    pub checked_at: u64,
    pub from_cache: bool,
    pub sources: Vec<RuntimeUpdateView>,
}

#[derive(Debug, Default, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
struct RuntimeUpdateCache {
    schema_version: u32,
    checked_at: u64,
    sources: Vec<RuntimeUpdateView>,
}

#[derive(Debug, Clone)]
struct LatestReleaseCandidate {
    version: String,
    asset_name: String,
    download_url: String,
    release_url: String,
    published_at: String,
    notes: String,
    sha256: String,
    verified: bool,
    verification_method: String,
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
    pub installed_verification: String,
    pub matches_manifest_version: bool,
    pub bundled_available: bool,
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
fn install_prepared_dir(
    data_root: &Path,
    def: &RuntimeSourceDef,
    staging: &Path,
    verification: &str,
) -> Result<RuntimeSourceView, String> {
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
        verification: verification.to_string(),
    };
    state.installed.insert(def.core.clone(), record);
    if let Some(backup) = backup {
        state.backups.entry(def.core.clone()).or_default().push(backup);
        prune_backups(&mut state, &cores_dir, &def.core);
    }
    save_state(data_root, &state)?;
    clear_core_version_cache();
    Ok(build_source_view(data_root, def, &state))
}

fn install_archive_file(
    data_root: &Path,
    def: &RuntimeSourceDef,
    zip: &Path,
    verification: &str,
) -> Result<RuntimeSourceView, String> {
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
        install_prepared_dir(data_root, def, &staging, verification)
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

fn copy_dir_recursive(src: &Path, dst: &Path) -> Result<(), String> {
    fs::create_dir_all(dst).map_err(|e| format!("创建目录 {} 失败：{e}", dst.display()))?;
    for entry in fs::read_dir(src).map_err(|e| format!("读取目录 {} 失败：{e}", src.display()))? {
        let entry = entry.map_err(|e| format!("读取目录项失败：{e}"))?;
        let from = entry.path();
        let to = dst.join(entry.file_name());
        if from.is_dir() {
            copy_dir_recursive(&from, &to)?;
        } else {
            fs::copy(&from, &to).map_err(|e| format!("复制 {} 失败：{e}", from.display()))?;
        }
    }
    Ok(())
}

fn bundled_cores_root() -> Option<PathBuf> {
    let exe = std::env::current_exe().ok()?;
    let dir = exe.parent()?;
    let mut candidates = vec![dir.join("cores"), dir.join("resources").join("cores")];
    if let Some(parent) = dir.parent() {
        candidates.push(parent.join("Resources").join("cores"));
        candidates.push(parent.join("Resources").join("resources").join("cores"));
    }
    candidates.into_iter().find(|path| path.is_dir())
}

fn bundled_wintun_file() -> Option<PathBuf> {
    let exe = std::env::current_exe().ok()?;
    let dir = exe.parent()?;
    let candidates = [dir.join("wintun.dll"), dir.join("resources").join("wintun.dll")];
    candidates.into_iter().find(|path| path.is_file())
}

fn bundled_source_dir(def: &RuntimeSourceDef) -> Option<PathBuf> {
    let root = bundled_cores_root()?;
    for core in [def.core.as_str(), def.id.as_str()] {
        let dir = root.join(core);
        if dir.join(&def.exe).is_file() {
            return Some(dir);
        }
    }
    None
}

fn bundled_source_available(def: &RuntimeSourceDef) -> bool {
    bundled_source_dir(def).is_some()
}

fn provision_bundled_wintun(data_root: &Path) -> Result<(), String> {
    let Some(src) = bundled_wintun_file() else {
        return Ok(());
    };
    let targets = [
        data_root.join("wintun.dll"),
        data_root.join("cores").join("sing-box").join("wintun.dll"),
        data_root.join("cores").join("xray").join("wintun.dll"),
    ];
    for dst in targets {
        if dst.is_file() {
            continue;
        }
        if let Some(parent) = dst.parent() {
            fs::create_dir_all(parent).map_err(|e| format!("创建 TUN 组件目录失败：{e}"))?;
        }
        fs::copy(&src, &dst).map_err(|e| format!("启用内置 wintun.dll 失败：{e}"))?;
    }
    Ok(())
}

/// 完整包首次启动时，把随包附带的固定版本内核复制到独立数据目录。
/// 已存在任何版本的内核时不覆盖，避免悄悄回退用户主动安装的新版本。
pub(super) fn ensure_bundled_cores(data_root: &Path) -> Vec<String> {
    static CHECKED: OnceLock<Mutex<HashSet<PathBuf>>> = OnceLock::new();
    let mut provisioned = Vec::new();
    {
        let key = fs::canonicalize(data_root).unwrap_or_else(|_| data_root.to_path_buf());
        let Ok(mut checked) = CHECKED.get_or_init(|| Mutex::new(HashSet::new())).lock() else {
            return provisioned;
        };
        if !checked.insert(key) {
            return provisioned;
        }
    }
    let Ok(manifest) = manifest() else {
        return provisioned;
    };
    for def in &manifest.sources {
        if bundled_source_dir(def).is_none() || core_exe(data_root, &def.core).is_file() {
            continue;
        }
        if provision_bundled_source(data_root, def).is_ok() {
            provisioned.push(def.name.clone());
        }
    }
    let _ = provision_bundled_wintun(data_root);
    provisioned
}

fn install_bundled_dir(data_root: &Path, def: &RuntimeSourceDef, src: &Path) -> Result<RuntimeSourceView, String> {
    if !src.join(&def.exe).is_file() {
        return Err(format!("完整包内未找到内置 {} 内核", def.name));
    }
    let cores_dir = data_root.join("cores");
    fs::create_dir_all(&cores_dir).map_err(|e| format!("创建内核目录失败：{e}"))?;
    let staging = cores_dir.join(format!(".staging-bundled-{}-{}", def.core, next_id("rt")));
    let _ = fs::remove_dir_all(&staging);
    let result = (|| -> Result<RuntimeSourceView, String> {
        copy_dir_recursive(src, &staging)?;
        install_prepared_dir(data_root, def, &staging, "verified")
    })();
    let _ = fs::remove_dir_all(&staging);
    let _ = provision_bundled_wintun(data_root);
    result
}

fn provision_bundled_source(data_root: &Path, def: &RuntimeSourceDef) -> Result<RuntimeSourceView, String> {
    let src = bundled_source_dir(def)
        .ok_or_else(|| format!("完整包内未找到内置 {} 内核", def.name))?;
    install_bundled_dir(data_root, def, &src)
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
    if bundled_source_available(def) {
        return provision_bundled_source(data_root, def);
    }
    let url = resolve_download_url(&def.url, mirror_base_url)?;
    let zip = runtime_dir(data_root)
        .join("downloads")
        .join(format!("{}-{}.zip", def.id, next_id("dl")));
    download_archive(def, &url, &zip)?;
    install_archive_file(data_root, def, &zip, "verified")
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
    install_archive_file(data_root, def, &temp, "verified")
}

fn truncate_chars(input: &str, max_chars: usize) -> String {
    let mut out: String = input.chars().take(max_chars).collect();
    if input.chars().count() > max_chars {
        out.push('…');
    }
    out
}

fn github_repo_slug(project: &str) -> Option<String> {
    let trimmed = project.trim().trim_end_matches('/').trim_end_matches(".git");
    let rest = trimmed.strip_prefix("https://github.com/")?;
    let mut parts = rest.split('/').filter(|part| !part.is_empty());
    let owner = parts.next()?;
    let repo = parts.next()?;
    Some(format!("{owner}/{repo}"))
}

fn github_api_json(url: &str) -> Result<Value, String> {
    let mut cmd = Command::new(crate::platform::curl_program());
    hide_window(&mut cmd);
    cmd.args([
        "-sS",
        "--connect-timeout",
        "8",
        "--max-time",
        "25",
        "-H",
        "User-Agent: GateDock",
        "-H",
        "Accept: application/vnd.github+json",
    ])
    .arg(url)
    .stdin(Stdio::null());
    let out = cmd
        .output()
        .map_err(|e| format!("调用网络工具查询更新失败：{e}"))?;
    if !out.status.success() {
        let stderr = String::from_utf8_lossy(&out.stderr);
        return Err(format!(
            "请求更新信息失败：{}",
            truncate_chars(stderr.trim(), 300)
        ));
    }
    let value: Value = serde_json::from_slice(&out.stdout)
        .map_err(|e| format!("解析上游 Release 响应失败：{e}"))?;
    if value.get("tag_name").is_none() {
        let message = value
            .get("message")
            .and_then(Value::as_str)
            .unwrap_or("响应缺少 tag_name");
        return Err(format!(
            "GitHub API 返回异常：{}",
            truncate_chars(message, 240)
        ));
    }
    Ok(value)
}

fn render_asset_template(def: &RuntimeSourceDef, tag: &str) -> String {
    let template = if def.asset_template.trim().is_empty() {
        def.asset.as_str()
    } else {
        def.asset_template.as_str()
    };
    template
        .replace("{tag}", tag)
        .replace("{version}", tag.trim_start_matches(['v', 'V']))
}

fn parse_release_candidate(def: &RuntimeSourceDef, release: &Value) -> Result<LatestReleaseCandidate, String> {
    let tag = release
        .get("tag_name")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|tag| !tag.is_empty())
        .ok_or_else(|| "上游 Release 缺少版本标签".to_string())?;
    let asset_name = render_asset_template(def, tag);
    let assets = release
        .get("assets")
        .and_then(Value::as_array)
        .ok_or_else(|| format!("上游 {} 最新 Release 缺少资产列表", def.name))?;
    let asset = assets
        .iter()
        .find(|item| {
            item.get("name")
                .and_then(Value::as_str)
                .map(|name| name.eq_ignore_ascii_case(&asset_name))
                .unwrap_or(false)
        })
        .ok_or_else(|| format!("上游最新版本 {tag} 未提供 Windows 资产 {asset_name}"))?;
    let download_url = asset
        .get("browser_download_url")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|url| url.starts_with("https://"))
        .ok_or_else(|| format!("上游资产 {asset_name} 缺少 HTTPS 下载地址"))?
        .to_string();
    let digest = asset
        .get("digest")
        .and_then(Value::as_str)
        .map(str::trim)
        .unwrap_or("");
    let (verified, verification_method, sha256) = match digest.strip_prefix("sha256:") {
        Some(hex) if hex.len() == 64 && hex.chars().all(|c| c.is_ascii_hexdigit()) => {
            (true, "github-release-digest".to_string(), hex.to_ascii_lowercase())
        }
        _ => (false, "none".to_string(), String::new()),
    };
    let release_url = release
        .get("html_url")
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_string();
    let published_at = release
        .get("published_at")
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_string();
    let notes = truncate_chars(
        release.get("body").and_then(Value::as_str).unwrap_or("").trim(),
        UPDATE_NOTES_MAX_CHARS,
    );
    Ok(LatestReleaseCandidate {
        version: tag.to_string(),
        asset_name,
        download_url,
        release_url,
        published_at,
        notes,
        sha256,
        verified,
        verification_method,
    })
}

fn fetch_latest_release(def: &RuntimeSourceDef) -> Result<LatestReleaseCandidate, String> {
    let slug = github_repo_slug(&def.project)
        .ok_or_else(|| format!("{} 的项目地址不是 GitHub 仓库：{}", def.name, def.project))?;
    let url = format!("https://api.github.com/repos/{slug}/releases/latest");
    let release = github_api_json(&url)?;
    parse_release_candidate(def, &release)
}

fn parse_semver_triplet(raw: &str) -> Option<(u64, u64, u64)> {
    let bytes = raw.as_bytes();
    let mut i = 0usize;
    while i < bytes.len() {
        if !bytes[i].is_ascii_digit() {
            i += 1;
            continue;
        }
        let mut nums = [0u64; 3];
        let mut count = 0usize;
        let mut j = i;
        while count < 3 {
            let start = j;
            while j < bytes.len() && bytes[j].is_ascii_digit() {
                j += 1;
            }
            if j == start {
                break;
            }
            let Ok(number) = raw[start..j].parse::<u64>() else {
                break;
            };
            nums[count] = number;
            count += 1;
            if count < 3 {
                if j < bytes.len() && bytes[j] == b'.' {
                    j += 1;
                } else {
                    break;
                }
            }
        }
        if count == 3 {
            return Some((nums[0], nums[1], nums[2]));
        }
        i = j.max(i + 1);
    }
    None
}

fn version_is_newer(latest: &str, current: &str) -> bool {
    match (parse_semver_triplet(latest), parse_semver_triplet(current)) {
        (Some(latest), Some(current)) => latest > current,
        _ => {
            let latest = latest.trim();
            !latest.is_empty() && latest != current.trim()
        }
    }
}

fn update_cache_path(data_root: &Path) -> PathBuf {
    runtime_dir(data_root).join(UPDATE_CACHE_FILE)
}

fn load_update_cache(data_root: &Path) -> Option<RuntimeUpdateCache> {
    fs::read_to_string(update_cache_path(data_root))
        .ok()
        .and_then(|text| serde_json::from_str(text.trim_start_matches('\u{feff}')).ok())
}

fn save_update_cache(data_root: &Path, cache: &RuntimeUpdateCache) -> Result<(), String> {
    let dir = runtime_dir(data_root);
    fs::create_dir_all(&dir).map_err(|e| format!("创建更新缓存目录失败：{e}"))?;
    let text = serde_json::to_string_pretty(cache).map_err(|e| format!("序列化更新检查缓存失败：{e}"))?;
    let target = update_cache_path(data_root);
    let temp = dir.join(format!("{UPDATE_CACHE_FILE}.tmp-{}", next_id("uc")));
    fs::write(&temp, text).map_err(|e| format!("写入更新检查缓存失败：{e}"))?;
    if target.is_file() {
        let _ = fs::remove_file(&target);
    }
    fs::rename(&temp, &target).map_err(|e| format!("提交更新检查缓存失败：{e}"))
}

fn query_runtime_update(data_root: &Path, def: &RuntimeSourceDef, now: u64) -> RuntimeUpdateView {
    let exe_path = data_root.join("cores").join(&def.core).join(&def.exe);
    let installed_version = if exe_path.is_file() {
        core_version(&exe_path)
    } else {
        String::new()
    };
    match fetch_latest_release(def) {
        Ok(candidate) => {
            let update_available = version_is_newer(
                &candidate.version,
                if installed_version.trim().is_empty() {
                    def.version.as_str()
                } else {
                    installed_version.as_str()
                },
            );
            RuntimeUpdateView {
                id: def.id.clone(),
                name: def.name.clone(),
                manifest_version: def.version.clone(),
                installed_version,
                latest_version: candidate.version.clone(),
                update_available,
                verified: candidate.verified,
                verification_method: candidate.verification_method,
                sha256: candidate.sha256,
                asset_name: candidate.asset_name,
                download_url: candidate.download_url,
                release_url: candidate.release_url,
                published_at: candidate.published_at,
                notes: candidate.notes,
                checked_at: now,
                error: String::new(),
            }
        }
        Err(error) => RuntimeUpdateView {
            id: def.id.clone(),
            name: def.name.clone(),
            manifest_version: def.version.clone(),
            installed_version,
            latest_version: String::new(),
            update_available: false,
            verified: false,
            verification_method: String::new(),
            sha256: String::new(),
            asset_name: String::new(),
            download_url: String::new(),
            release_url: String::new(),
            published_at: String::new(),
            notes: String::new(),
            checked_at: now,
            error,
        },
    }
}

pub(super) fn check_runtime_updates(data_root: &Path, force: bool) -> Result<RuntimeUpdateCheckView, String> {
    let now = now_unix();
    if let Some(cache) = load_update_cache(data_root) {
        if cache.schema_version == 1 && !cache.sources.is_empty() {
            let has_error = cache.sources.iter().any(|item| !item.error.is_empty());
            let ttl = if has_error {
                UPDATE_CACHE_ERROR_TTL_SECS
            } else {
                UPDATE_CACHE_TTL_SECS
            };
            if !force && now.saturating_sub(cache.checked_at) < ttl {
                return Ok(RuntimeUpdateCheckView {
                    checked_at: cache.checked_at,
                    from_cache: true,
                    sources: cache.sources,
                });
            }
        }
    }
    let manifest = manifest()?;
    let sources: Vec<RuntimeUpdateView> = manifest
        .sources
        .iter()
        .map(|def| query_runtime_update(data_root, def, now))
        .collect();
    let cache = RuntimeUpdateCache {
        schema_version: 1,
        checked_at: now,
        sources: sources.clone(),
    };
    let _ = save_update_cache(data_root, &cache);
    Ok(RuntimeUpdateCheckView {
        checked_at: now,
        from_cache: false,
        sources,
    })
}

pub(super) fn install_latest_runtime_source(
    data_root: &Path,
    source_id: &str,
    mirror_base_url: Option<&str>,
    accept_unverified: bool,
) -> Result<RuntimeSourceView, String> {
    let manifest = manifest()?;
    let def = manifest
        .sources
        .iter()
        .find(|s| s.id == source_id || s.core == source_id)
        .ok_or_else(|| format!("未在 runtime-sources.json 中找到内核来源：{source_id}"))?;
    let candidate = fetch_latest_release(def)?;
    let mut effective = def.clone();
    effective.version = candidate.version.clone();
    effective.asset = candidate.asset_name.clone();
    effective.url = candidate.download_url.clone();
    let verification = if candidate.verified && !candidate.sha256.is_empty() {
        effective.sha256 = candidate.sha256.clone();
        "verified"
    } else if accept_unverified {
        effective.sha256.clear();
        "unverified"
    } else {
        return Err(format!(
            "上游 {} {} 未提供可校验的官方 SHA-256 摘要；继续更新将无法验证下载的压缩包。GateDock 会先备份当前内核以支持回滚。确认继续请显式允许未校验更新。",
            def.name, candidate.version
        ));
    };
    let url = resolve_download_url(&effective.url, mirror_base_url)?;
    let zip = runtime_dir(data_root)
        .join("downloads")
        .join(format!("{}-{}.zip", effective.id, next_id("dl")));
    download_archive(&effective, &url, &zip)?;
    if verification == "unverified" {
        effective.sha256 = sha256_file(&zip)?;
    }
    install_archive_file(data_root, &effective, &zip, verification)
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
    clear_core_version_cache();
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
    let installed_verification = installed_record
        .as_ref()
        .map(|r| r.verification.clone())
        .unwrap_or_default();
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
        installed_verification,
        matches_manifest_version,
        bundled_available: bundled_source_available(def),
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

#[tauri::command]
pub async fn standalone_check_runtime_updates(
    app: tauri::AppHandle,
    force: Option<bool>,
) -> Result<RuntimeUpdateCheckView, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let data_root = standalone_root(&app)?;
        check_runtime_updates(&data_root, force.unwrap_or(false))
    })
    .await
    .map_err(|e| format!("检查内核更新任务失败：{e}"))?
}

#[tauri::command]
pub async fn standalone_install_latest_runtime_source(
    app: tauri::AppHandle,
    source_id: String,
    mirror_base_url: Option<String>,
    accept_unverified: Option<bool>,
) -> Result<StandaloneView, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let _guard = op_lock().lock().map_err(|_| "操作锁异常".to_string())?;
        let data_root = standalone_root(&app)?;
        if runtime_slot().lock().map(|g| g.is_some()).unwrap_or(false) {
            return Err("独立内核正在运行，请先停止内核再更新内核".to_string());
        }
        install_latest_runtime_source(
            &data_root,
            &source_id,
            mirror_base_url.as_deref(),
            accept_unverified.unwrap_or(false),
        )?;
        build_view(&app, &data_root, None)
    })
    .await
    .map_err(|e| format!("更新内核任务失败：{e}"))?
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
            asset_template: format!("{core}-{{tag}}.zip"),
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
                    verification: "verified".to_string(),
                },
            )]),
            backups: HashMap::new(),
        };
        save_state(&root, &state).unwrap();

        let staging = cores.join(".staging-sing-box-test");
        fs::create_dir_all(&staging).unwrap();
        fs::write(staging.join("sing-box.exe"), b"new-core").unwrap();
        let def_v2 = test_def("sing-box", "v2.0.0", &"b".repeat(64));
        let view = install_prepared_dir(&root, &def_v2, &staging, "verified").unwrap();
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
        install_prepared_dir(&root, &def, &staging, "verified").unwrap();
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
        let err = install_archive_file(&root, &def, &zip, "verified").unwrap_err();
        assert!(err.contains("校验失败"), "unexpected error: {err}");
        assert!(!zip.exists(), "corrupted download must be removed");
        assert!(!root.join("cores").join("mihomo").exists());
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn manifest_asset_templates_render_expected_windows_assets() {
        let manifest = manifest().unwrap();
        let sing_box = manifest.sources.iter().find(|s| s.id == "sing-box").unwrap();
        let xray = manifest.sources.iter().find(|s| s.id == "xray").unwrap();
        let mihomo = manifest.sources.iter().find(|s| s.id == "mihomo").unwrap();
        assert_eq!(render_asset_template(sing_box, "v1.15.0"), "sing-box-1.15.0-windows-amd64.zip");
        assert_eq!(render_asset_template(xray, "v26.12.1"), "Xray-windows-64.zip");
        assert_eq!(render_asset_template(mihomo, "v1.20.0"), "mihomo-windows-amd64-v1.20.0.zip");
    }

    #[test]
    fn release_candidate_requires_digest_for_trust_and_picks_matching_asset() {
        let def = test_def("sing-box", "v1.0.0", &"a".repeat(64));
        let release: Value = serde_json::from_str(
            r#"{
              "tag_name": "v1.2.3",
              "html_url": "https://github.com/example/sing-box/releases/tag/v1.2.3",
              "published_at": "2026-01-01T00:00:00Z",
              "body": "notes",
              "assets": [
                {"name": "sing-box-v1.2.3.zip", "browser_download_url": "https://example.invalid/sing-box-v1.2.3.zip", "digest": "sha256:0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef"}
              ]
            }"#,
        )
        .unwrap();
        let candidate = parse_release_candidate(&def, &release).unwrap();
        assert_eq!(candidate.version, "v1.2.3");
        assert_eq!(candidate.asset_name, "sing-box-v1.2.3.zip");
        assert!(candidate.verified);
        assert_eq!(candidate.verification_method, "github-release-digest");
        assert_eq!(candidate.sha256.len(), 64);

        let no_digest: Value = serde_json::from_str(
            r#"{
              "tag_name": "v1.2.4",
              "assets": [
                {"name": "sing-box-v1.2.4.zip", "browser_download_url": "https://example.invalid/sing-box-v1.2.4.zip"}
              ]
            }"#,
        )
        .unwrap();
        let candidate = parse_release_candidate(&def, &no_digest).unwrap();
        assert!(!candidate.verified);
        assert_eq!(candidate.verification_method, "none");
        assert!(candidate.sha256.is_empty());

        let missing_asset: Value = serde_json::from_str(
            r#"{"tag_name": "v1.2.5", "assets": []}"#,
        )
        .unwrap();
        assert!(parse_release_candidate(&def, &missing_asset).is_err());
    }

    #[test]
    fn semver_triplet_parsing_and_update_comparison_work() {
        assert_eq!(parse_semver_triplet("sing-box version 1.14.10\nEnvironment"), Some((1, 14, 10)));
        assert_eq!(parse_semver_triplet("Xray 26.11.9 (Xray, Penetrates Everything.)"), Some((26, 11, 9)));
        assert_eq!(parse_semver_triplet("Mihomo Meta v1.19.35 windows"), Some((1, 19, 35)));
        assert!(version_is_newer("v1.15.0", "1.14.10"));
        assert!(!version_is_newer("v1.14.10", "sing-box version 1.14.10"));
        assert!(!version_is_newer("v1.14.10", "1.15.0"));
        assert_eq!(github_repo_slug("https://github.com/SagerNet/sing-box/").as_deref(), Some("SagerNet/sing-box"));
        assert!(github_repo_slug("https://example.invalid/nope").is_none());
    }

    #[test]
    fn bundled_dir_install_switches_core_and_rolls_back() {
        let root = temp_root("bundled");
        let cores = root.join("cores");
        fs::create_dir_all(cores.join("sing-box")).unwrap();
        fs::write(cores.join("sing-box").join("sing-box.exe"), b"old-core").unwrap();
        let def = test_def("sing-box", "v1.14.10", &"d".repeat(64));
        let bundled = root.join("package-cores").join("sing-box");
        fs::create_dir_all(&bundled).unwrap();
        fs::write(bundled.join("sing-box.exe"), b"bundled-core").unwrap();
        fs::write(bundled.join("libcronet.dll"), b"cronet").unwrap();
        let view = install_bundled_dir(&root, &def, &bundled).unwrap();
        assert!(view.installed);
        assert_eq!(view.installed_record.as_ref().unwrap().version, "v1.14.10");
        assert!(view.installed_record.as_ref().unwrap().verification == "verified");
        assert_eq!(fs::read(cores.join("sing-box").join("sing-box.exe")).unwrap(), b"bundled-core");
        assert_eq!(fs::read(cores.join("sing-box").join("libcronet.dll")).unwrap(), b"cronet");
        rollback_runtime_source(&root, "sing-box").unwrap();
        assert_eq!(fs::read(cores.join("sing-box").join("sing-box.exe")).unwrap(), b"old-core");

        let empty = root.join("empty-bundle");
        fs::create_dir_all(&empty).unwrap();
        assert!(install_bundled_dir(&root, &def, &empty).is_err());
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn update_cache_round_trips_and_respects_ttl() {
        let root = temp_root("update-cache");
        let now = now_unix();
        let cache = RuntimeUpdateCache {
            schema_version: 1,
            checked_at: now,
            sources: vec![RuntimeUpdateView {
                id: "sing-box".to_string(),
                name: "sing-box".to_string(),
                manifest_version: "v1.14.10".to_string(),
                installed_version: String::new(),
                latest_version: "v1.15.0".to_string(),
                update_available: true,
                verified: true,
                verification_method: "github-release-digest".to_string(),
                sha256: "a".repeat(64),
                asset_name: "sing-box-1.15.0-windows-amd64.zip".to_string(),
                download_url: "https://example.invalid/core.zip".to_string(),
                release_url: "https://example.invalid/release".to_string(),
                published_at: String::new(),
                notes: "notes".to_string(),
                checked_at: now,
                error: String::new(),
            }],
        };
        save_update_cache(&root, &cache).unwrap();
        let loaded = load_update_cache(&root).unwrap();
        assert_eq!(loaded.checked_at, now);
        assert_eq!(loaded.sources.len(), 1);
        assert_eq!(loaded.sources[0].latest_version, "v1.15.0");
        assert!(loaded.sources[0].verified);
        let _ = fs::remove_dir_all(&root);
    }
}