use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::Mutex;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

const REPO: &str = "linjunhao024-byte/GateDock";
const RELEASES_LATEST_API: &str = "https://api.github.com/repos/linjunhao024-byte/GateDock/releases/latest";
const RELEASE_DOWNLOAD_PREFIX: &str = "https://github.com/linjunhao024-byte/GateDock/releases/download/";
const CHECK_INTERVAL_SECS: u64 = 600;

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct AppUpdateInfo {
    pub current_version: String,
    pub latest_version: String,
    pub available: bool,
    pub release_url: String,
    pub asset_name: String,
    pub install_url: String,
    pub sha256: String,
    pub published_at: String,
    pub notes: String,
    pub kind: String,
    pub checked_at: u64,
}

fn now_unix() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

fn cache_slot() -> &'static Mutex<Option<AppUpdateInfo>> {
    static SLOT: std::sync::OnceLock<Mutex<Option<AppUpdateInfo>>> = std::sync::OnceLock::new();
    SLOT.get_or_init(|| Mutex::new(None))
}

fn curl_bytes(url: &str, timeout_secs: u32) -> Result<Vec<u8>, String> {
    let mut cmd = Command::new(crate::platform::curl_program());
    crate::hide_window(&mut cmd);
    cmd.args([
        "-fsSL",
        "--retry",
        "2",
        "--connect-timeout",
        "15",
        "--max-time",
        &timeout_secs.to_string(),
        "-H",
        "Accept: application/vnd.github+json",
        "-H",
        "User-Agent: GateDock-AppUpdater",
    ])
    .arg(url)
    .stdin(Stdio::null());
    let out = cmd.output().map_err(|e| format!("无法启动下载工具：{e}"))?;
    if !out.status.success() {
        let detail = String::from_utf8_lossy(&out.stderr);
        return Err(format!("请求 GitHub 失败：{}", detail.trim().chars().take(300).collect::<String>()));
    }
    Ok(out.stdout)
}

fn parse_version(input: &str) -> Option<(u64, u64, u64)> {
    let cleaned = input.trim().trim_start_matches(['v', 'V']);
    let core = cleaned.split(['-', '+']).next().unwrap_or(cleaned);
    let mut parts = core.split('.');
    let major = parts.next()?.parse().ok()?;
    let minor = parts.next().unwrap_or("0").parse().ok()?;
    let patch = parts.next().unwrap_or("0").parse().ok()?;
    Some((major, minor, patch))
}

fn is_newer(latest: &str, current: &str) -> bool {
    match (parse_version(latest), parse_version(current)) {
        (Some(a), Some(b)) => a > b,
        _ => false,
    }
}

fn pick_asset(assets: &[serde_json::Value], installed: bool) -> Option<(String, String, String)> {
    let url_of = |a: &serde_json::Value| {
        a.get("browser_download_url").and_then(|v| v.as_str()).unwrap_or("").to_string()
    };
    let mut setup = None;
    let mut portable = None;
    for asset in assets {
        let name = asset.get("name").and_then(|v| v.as_str()).unwrap_or("");
        let lower = name.to_ascii_lowercase();
        if lower.ends_with("-setup.exe") {
            setup = Some((name.to_string(), url_of(asset), "installer".to_string()));
        } else if lower.ends_with(".exe") && !lower.contains("setup") {
            portable = Some((name.to_string(), url_of(asset), "portable".to_string()));
        }
    }
    if installed {
        setup.or(portable)
    } else {
        portable.or(setup)
    }
}

fn is_installed_exe_path(exe: &Path, local_appdata: Option<&Path>) -> bool {
    let Some(local) = local_appdata else { return false; };
    let Some(parent) = exe.parent() else { return false; };
    let expected = local.join("GateDock");
    parent
        .to_string_lossy()
        .eq_ignore_ascii_case(&expected.to_string_lossy())
}

fn current_install_is_installed() -> bool {
    #[cfg(target_os = "windows")]
    {
        let Ok(exe) = std::env::current_exe() else { return false; };
        let local = std::env::var_os("LOCALAPPDATA").map(PathBuf::from);
        is_installed_exe_path(&exe, local.as_deref())
    }
    #[cfg(not(target_os = "windows"))]
    {
        false
    }
}

fn parse_checksum(files_text: &str, asset_name: &str) -> Option<String> {
    for line in files_text.lines() {
        let mut parts = line.split_whitespace();
        let (Some(hash), Some(name)) = (parts.next(), parts.next()) else { continue; };
        let normalized = name.trim_start_matches('*');
        if normalized == asset_name && hash.len() == 64 && hash.chars().all(|c| c.is_ascii_hexdigit()) {
            return Some(hash.to_ascii_lowercase());
        }
    }
    None
}

fn sha256_file(path: &Path) -> Result<String, String> {
    let bytes = fs::read(path).map_err(|e| format!("读取更新包失败：{e}"))?;
    let mut hasher = Sha256::new();
    hasher.update(&bytes);
    Ok(hasher.finalize().iter().map(|b| format!("{b:02x}")).collect())
}

fn fetch_latest() -> Result<AppUpdateInfo, String> {
    let body = curl_bytes(RELEASES_LATEST_API, 30)?;
    let release: serde_json::Value = serde_json::from_slice(&body).map_err(|e| format!("解析版本信息失败：{e}"))?;
    let tag = release.get("tag_name").and_then(|v| v.as_str()).unwrap_or("").trim().trim_start_matches(['v', 'V']);
    if tag.is_empty() {
        return Err("GitHub Release 缺少版本标签".to_string());
    }
    let current = env!("CARGO_PKG_VERSION").to_string();
    let assets = release.get("assets").and_then(|v| v.as_array()).cloned().unwrap_or_default();
    let Some((asset_name, install_url, kind)) = pick_asset(&assets, current_install_is_installed()) else {
        return Err("最新 Release 中没有可用的 Windows 安装包或可执行文件".to_string());
    };
    if !install_url.starts_with(RELEASE_DOWNLOAD_PREFIX) {
        return Err("更新文件地址不在预期仓库范围内".to_string());
    }
    if asset_name.contains(['/', '\\']) || asset_name.contains("..") {
        return Err("更新文件名无效".to_string());
    }
    let sums_url = assets
        .iter()
        .find(|a| a.get("name").and_then(|v| v.as_str()) == Some("SHA256SUMS.txt"))
        .and_then(|a| a.get("browser_download_url").and_then(|v| v.as_str()))
        .map(|s| s.to_string());
    let mut sha256 = String::new();
    if let Some(url) = sums_url {
        if url.starts_with(RELEASE_DOWNLOAD_PREFIX) {
            if let Ok(bytes) = curl_bytes(&url, 20) {
                let txt = String::from_utf8_lossy(&bytes);
                sha256 = parse_checksum(&txt, &asset_name).unwrap_or_default();
            }
        }
    }
    Ok(AppUpdateInfo {
        current_version: current.clone(),
        available: is_newer(tag, &current),
        latest_version: tag.to_string(),
        release_url: release.get("html_url").and_then(|v| v.as_str()).unwrap_or("").to_string(),
        asset_name,
        install_url,
        sha256,
        published_at: release.get("published_at").and_then(|v| v.as_str()).unwrap_or("").to_string(),
        notes: release.get("body").and_then(|v| v.as_str()).unwrap_or("").chars().take(1200).collect(),
        kind,
        checked_at: now_unix(),
    })
}

fn check_inner(force: bool) -> Result<AppUpdateInfo, String> {
    if !force {
        if let Ok(guard) = cache_slot().lock() {
            if let Some(info) = guard.as_ref() {
                if now_unix().saturating_sub(info.checked_at) < CHECK_INTERVAL_SECS {
                    return Ok(info.clone());
                }
            }
        }
    }
    let info = fetch_latest()?;
    if let Ok(mut guard) = cache_slot().lock() {
        *guard = Some(info.clone());
    }
    Ok(info)
}

#[tauri::command]
pub async fn app_update_check(force: Option<bool>) -> Result<AppUpdateInfo, String> {
    tauri::async_runtime::spawn_blocking(move || check_inner(force.unwrap_or(false)))
        .await
        .map_err(|e| format!("检查更新失败：{e}"))?
}

fn updates_dir() -> PathBuf {
    #[cfg(target_os = "windows")]
    {
        if let Some(local) = std::env::var_os("LOCALAPPDATA") {
            return PathBuf::from(local).join("GateDock").join("updates");
        }
    }
    std::env::temp_dir().join("gatedock-updates")
}

fn download_file(url: &str, target: &Path) -> Result<(), String> {
    if let Some(parent) = target.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("创建更新目录失败：{e}"))?;
    }
    let part = target.with_extension("part");
    let _ = fs::remove_file(&part);
    let mut cmd = Command::new(crate::platform::curl_program());
    crate::hide_window(&mut cmd);
    cmd.args(["-fL", "--retry", "2", "--connect-timeout", "20", "--max-time", "900"])
        .arg("-o")
        .arg(&part)
        .arg(url)
        .stdin(Stdio::null());
    let out = cmd.output().map_err(|e| format!("启动下载失败：{e}"))?;
    if !out.status.success() {
        let stderr = String::from_utf8_lossy(&out.stderr);
        return Err(format!("下载更新包失败：{}", stderr.trim().chars().take(300).collect::<String>()));
    }
    fs::rename(&part, target).map_err(|e| format!("保存更新包失败：{e}"))?;
    Ok(())
}

fn write_installer_script(dir: &Path, installer: &Path, launch: &Path) -> Result<PathBuf, String> {
    let script = dir.join("apply-update.ps1");
    let pid = std::process::id();
    let text = format!(
        r#"param()
$ErrorActionPreference = 'Stop'
try {{
  $p = Get-Process -Id {pid} -ErrorAction SilentlyContinue
  if ($p) {{ $null = $p.WaitForExit(20000) }}
}} catch {{}}
Start-Sleep -Milliseconds 700
$installer = '{installer}'
$launch = '{launch}'
$proc = Start-Process -FilePath $installer -ArgumentList '/S' -PassThru -Wait
if ($proc.ExitCode -ne 0) {{ exit $proc.ExitCode }}
$candidates = @((Join-Path $env:LOCALAPPDATA 'GateDock\gatedock.exe'), $launch)
foreach ($candidate in $candidates) {{
  if ($candidate -and (Test-Path -LiteralPath $candidate)) {{
    Start-Process -FilePath $candidate
    break
  }}
}}
"#,
        pid = pid,
        installer = installer.to_string_lossy().replace('\'', "''"),
        launch = launch.to_string_lossy().replace('\'', "''"),
    );
    fs::write(&script, text).map_err(|e| format!("写入更新脚本失败：{e}"))?;
    Ok(script)
}

fn write_portable_script(dir: &Path, downloaded: &Path, target: &Path) -> Result<PathBuf, String> {
    let script = dir.join("apply-update.ps1");
    let pid = std::process::id();
    let text = format!(
        r#"param()
$ErrorActionPreference = 'Stop'
try {{
  $p = Get-Process -Id {pid} -ErrorAction SilentlyContinue
  if ($p) {{ $null = $p.WaitForExit(20000) }}
}} catch {{}}
Start-Sleep -Milliseconds 700
$src = '{src}'
$dst = '{dst}'
$old = "$dst.old"
if (Test-Path -LiteralPath $old) {{ Remove-Item -LiteralPath $old -Force -ErrorAction SilentlyContinue }}
if (Test-Path -LiteralPath $dst) {{ Move-Item -LiteralPath $dst -Destination $old -Force }}
Copy-Item -LiteralPath $src -Destination $dst -Force
Remove-Item -LiteralPath $old -Force -ErrorAction SilentlyContinue
Start-Process -FilePath $dst
"#,
        pid = pid,
        src = downloaded.to_string_lossy().replace('\'', "''"),
        dst = target.to_string_lossy().replace('\'', "''"),
    );
    fs::write(&script, text).map_err(|e| format!("写入更新脚本失败：{e}"))?;
    Ok(script)
}

#[tauri::command]
pub async fn app_update_install(app: tauri::AppHandle) -> Result<String, String> {
    tauri::async_runtime::spawn_blocking(move || -> Result<String, String> {
        let info = check_inner(true)?;
        if !info.available {
            return Err(format!("当前已是最新版本 v{}", info.current_version));
        }
        if info.sha256.is_empty() {
            return Err("最新 Release 缺少 SHA-256 校验值，已拒绝更新".to_string());
        }
        let dir = updates_dir();
        fs::create_dir_all(&dir).map_err(|e| format!("创建更新目录失败：{e}"))?;
        let target = dir.join(&info.asset_name);
        download_file(&info.install_url, &target)?;
        let actual = sha256_file(&target)?;
        if actual != info.sha256 {
            let _ = fs::remove_file(&target);
            return Err("更新包 SHA-256 校验失败，已删除下载文件".to_string());
        }
        let exe = std::env::current_exe().map_err(|e| format!("读取当前程序路径失败：{e}"))?;
        let script = if info.kind == "installer" {
            write_installer_script(&dir, &target, &exe)?
        } else {
            write_portable_script(&dir, &target, &exe)?
        };
        let mut cmd = Command::new("powershell.exe");
        crate::hide_window(&mut cmd);
        cmd.args(["-NoProfile", "-ExecutionPolicy", "Bypass", "-WindowStyle", "Hidden", "-File"])
            .arg(&script)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null());
        cmd.spawn().map_err(|e| format!("启动更新程序失败：{e}"))?;
        std::thread::sleep(Duration::from_millis(500));
        app.exit(0);
        Ok(format!("正在更新到 v{}", info.latest_version))
    })
    .await
    .map_err(|e| format!("安装更新失败：{e}"))?
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn version_compare_handles_prefix_and_prerelease() {
        assert!(is_newer("v0.14.0", "0.13.5"));
        assert!(is_newer("0.14.0-beta.1", "0.13.9"));
        assert!(!is_newer("0.13.5", "0.13.5"));
        assert!(!is_newer("0.13.4", "0.13.5"));
    }

    #[test]
    fn picks_installer_for_installed_and_portable_for_portable() {
        let assets = vec![
            serde_json::json!({"name": "GateDock-v0.14.0-windows-x64.exe", "browser_download_url": "https://github.com/linjunhao024-byte/GateDock/releases/download/v0.14.0/GateDock-v0.14.0-windows-x64.exe"}),
            serde_json::json!({"name": "GateDock-v0.14.0-windows-x64-setup.exe", "browser_download_url": "https://github.com/linjunhao024-byte/GateDock/releases/download/v0.14.0/GateDock-v0.14.0-windows-x64-setup.exe"}),
        ];
        let installed = pick_asset(&assets, true).unwrap();
        assert_eq!(installed.0, "GateDock-v0.14.0-windows-x64-setup.exe");
        assert_eq!(installed.2, "installer");
        let portable = pick_asset(&assets, false).unwrap();
        assert_eq!(portable.0, "GateDock-v0.14.0-windows-x64.exe");
        assert_eq!(portable.2, "portable");
    }

    #[test]
    fn detects_installed_location_only_under_localappdata_gatedock() {
        let local = Path::new("C:\\Users\\demo\\AppData\\Local");
        assert!(is_installed_exe_path(
            Path::new("C:\\Users\\demo\\AppData\\Local\\GateDock\\gatedock.exe"),
            Some(local)
        ));
        assert!(!is_installed_exe_path(
            Path::new("D:\\Software\\GateDock\\GateDock.exe"),
            Some(local)
        ));
        assert!(!is_installed_exe_path(
            Path::new("C:\\Users\\demo\\AppData\\Local\\GateDock\\nested\\gatedock.exe"),
            Some(local)
        ));
        assert!(!is_installed_exe_path(Path::new("C:\\GateDock\\gatedock.exe"), None));
    }

    #[test]
    fn checksum_parser_matches_exact_asset() {
        let txt = "ABCDEF0123456789abcdef0123456789abcdef0123456789abcdef0123456789  GateDock-v0.14.0-windows-x64-setup.exe\n0000000000000000000000000000000000000000000000000000000000000000  other.exe\n";
        assert_eq!(parse_checksum(txt, "GateDock-v0.14.0-windows-x64-setup.exe").as_deref(), Some("abcdef0123456789abcdef0123456789abcdef0123456789abcdef0123456789"));
        assert!(parse_checksum(txt, "missing.exe").is_none());
    }
}