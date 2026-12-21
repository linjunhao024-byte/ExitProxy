//! Cross-platform OS abstraction layer.
//!
//! Windows keeps the native Win32 fast paths (Toolhelp / IP Helper / registry);
//! macOS and Linux use small command-line or file based fallbacks so the core
//! UI and standalone runtime can be compiled and previewed on other desktops.

use std::collections::HashMap;

#[cfg(target_os = "windows")]
mod imp {
    use super::*;
    use std::ffi::c_void;
    use std::process::Command;

    pub fn is_process_running(image_name: &str) -> bool {
        use windows_sys::Win32::Foundation::{CloseHandle, INVALID_HANDLE_VALUE};
        use windows_sys::Win32::System::Diagnostics::ToolHelp::{
            CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W,
            TH32CS_SNAPPROCESS,
        };
        unsafe {
            let snapshot = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
            if snapshot == INVALID_HANDLE_VALUE {
                return false;
            }
            let mut entry: PROCESSENTRY32W = std::mem::zeroed();
            entry.dwSize = std::mem::size_of::<PROCESSENTRY32W>() as u32;
            let mut has_entry = Process32FirstW(snapshot, &mut entry) != 0;
            while has_entry {
                let len = entry
                    .szExeFile
                    .iter()
                    .position(|&c| c == 0)
                    .unwrap_or(entry.szExeFile.len());
                if let Ok(name) = String::from_utf16(&entry.szExeFile[..len]) {
                    if name.eq_ignore_ascii_case(image_name) {
                        CloseHandle(snapshot);
                        return true;
                    }
                }
                has_entry = Process32NextW(snapshot, &mut entry) != 0;
            }
            CloseHandle(snapshot);
            false
        }
    }

    pub fn process_names_by_pid() -> HashMap<u32, String> {
        let mut cmd = Command::new("tasklist.exe");
        crate::hide_window(&mut cmd);
        cmd.args(["/FO", "CSV", "/NH"]);
        let Ok(output) = cmd.output() else {
            return HashMap::new();
        };
        let text = String::from_utf8_lossy(&output.stdout);
        let mut names = HashMap::new();
        for line in text.lines() {
            let mut cols = line.split("\",\"");
            let Some(name) = cols.next() else { continue };
            let Some(pid_text) = cols.next() else { continue };
            if let Ok(pid) = pid_text.trim_matches('"').trim().parse::<u32>() {
                names.insert(pid, name.trim_matches('"').to_lowercase());
            }
        }
        names
    }

    fn wide_z_to_lower(buf: &[u16]) -> String {
        let len = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
        String::from_utf16_lossy(&buf[..len]).to_lowercase()
    }

    pub fn is_tun_adapter_present() -> bool {
        use windows_sys::Win32::NetworkManagement::IpHelper::{
            FreeMibTable, GetIfTable2, MIB_IF_ROW2, MIB_IF_TABLE2,
        };
        let mut table: *mut MIB_IF_TABLE2 = std::ptr::null_mut();
        unsafe {
            if GetIfTable2(&mut table) != 0 || table.is_null() {
                return false;
            }
            let entries = &*table;
            let rows = std::slice::from_raw_parts(
                entries.Table.as_ptr() as *const MIB_IF_ROW2,
                entries.NumEntries as usize,
            );
            let mut present = false;
            for row in rows {
                let alias = wide_z_to_lower(&row.Alias);
                let description = wide_z_to_lower(&row.Description);
                if ["singbox_tun", "sing-tun", "wintun", "v2ui_tun"]
                    .iter()
                    .any(|keyword| alias.contains(keyword) || description.contains(keyword))
                {
                    present = true;
                    break;
                }
            }
            FreeMibTable(table as *const c_void);
            present
        }
    }

    const RUN_KEY: &str = r"HKCU\Software\Microsoft\Windows\CurrentVersion\Run";

    fn autostart_value_exists(name: &str) -> bool {
        let mut cmd = Command::new("reg.exe");
        crate::hide_window(&mut cmd);
        cmd.args(["query", RUN_KEY, "/v", name]);
        cmd.output()
            .map(|out| {
                out.status.success()
                    && String::from_utf8_lossy(&out.stdout)
                        .to_lowercase()
                        .contains(&name.to_lowercase())
            })
            .unwrap_or(false)
    }

    pub fn autostart_enabled(primary: &str, legacy: &[&str]) -> bool {
        autostart_value_exists(primary) || legacy.iter().any(|name| autostart_value_exists(name))
    }

    fn delete_autostart_value_quietly(name: &str) {
        let mut cmd = Command::new("reg.exe");
        crate::hide_window(&mut cmd);
        cmd.args(["delete", RUN_KEY, "/v", name, "/f"]);
        let _ = cmd.output();
    }

    pub fn cleanup_legacy_autostart(legacy: &[&str]) {
        for name in legacy {
            delete_autostart_value_quietly(name);
        }
    }

    pub fn apply_autostart(enabled: bool, primary: &str, legacy: &[&str]) -> Result<bool, String> {
        let mut cmd = Command::new("reg.exe");
        crate::hide_window(&mut cmd);
        if enabled {
            let exe = std::env::current_exe().map_err(|e| format!("无法定位当前程序路径：{e}"))?;
            let value = format!("\"{}\" --minimized", exe.to_string_lossy());
            cmd.args([
                "add", RUN_KEY, "/v", primary, "/t", "REG_SZ", "/d", &value, "/f",
            ]);
        } else {
            cmd.args(["delete", RUN_KEY, "/v", primary, "/f"]);
        }
        let out = cmd
            .output()
            .map_err(|e| format!("调用注册表工具失败：{e}"))?;
        if enabled && !out.status.success() {
            return Err(format!(
                "设置开机自启失败：{}",
                String::from_utf8_lossy(&out.stderr).trim()
            ));
        }
        cleanup_legacy_autostart(legacy);
        if !enabled && !out.status.success() && autostart_enabled(primary, legacy) {
            return Err(format!(
                "取消开机自启失败：{}",
                String::from_utf8_lossy(&out.stderr).trim()
            ));
        }
        Ok(enabled)
    }

    pub fn system_proxy_enabled() -> Option<bool> {
        let mut cmd = Command::new("reg.exe");
        crate::hide_window(&mut cmd);
        cmd.args(["query", r"HKCU\Internet Settings", "/v", "ProxyEnable"]);
        let output = cmd.output().ok()?;
        if !output.status.success() {
            return None;
        }
        let text = String::from_utf8_lossy(&output.stdout);
        for line in text.lines() {
            if line.to_lowercase().contains("proxyenable") {
                let token = line.split_whitespace().last()?;
                return Some(token == "0x1" || token == "1");
            }
        }
        None
    }
}

#[cfg(not(target_os = "windows"))]
mod imp {
    use super::*;
    use std::fs;
    use std::path::PathBuf;
    use std::process::Command;

    pub fn is_process_running(image_name: &str) -> bool {
        let Ok(out) = Command::new("pgrep").args(["-x", image_name]).output() else {
            return false;
        };
        out.status.success() && !String::from_utf8_lossy(&out.stdout).trim().is_empty()
    }

    pub fn process_names_by_pid() -> HashMap<u32, String> {
        let Ok(out) = Command::new("ps").args(["-eo", "pid=,comm="]).output() else {
            return HashMap::new();
        };
        let mut names = HashMap::new();
        for line in String::from_utf8_lossy(&out.stdout).lines() {
            let mut parts = line.trim().splitn(2, char::is_whitespace);
            let Some(pid_text) = parts.next() else { continue };
            let Some(comm) = parts.next() else { continue };
            if let Ok(pid) = pid_text.trim().parse::<u32>() {
                let base = comm.trim().rsplit('/').next().unwrap_or("").to_lowercase();
                if !base.is_empty() {
                    names.insert(pid, base);
                }
            }
        }
        names
    }

    pub fn is_tun_adapter_present() -> bool {
        #[cfg(target_os = "macos")]
        {
            // macOS exposes utun interfaces for every VPN/TUN; without a native
            // Network Extension helper GateDock does not claim a specific TUN adapter.
            return false;
        }
        #[cfg(not(target_os = "macos"))]
        {
            let Ok(entries) = fs::read_dir("/sys/class/net") else {
                return false;
            };
            entries.flatten().any(|entry| {
                let name = entry.file_name().to_string_lossy().to_lowercase();
                ["singbox_tun", "sing-tun", "wintun", "v2ui_tun"]
                    .iter()
                    .any(|keyword| name.contains(keyword))
            })
        }
    }

    #[cfg(target_os = "macos")]
    fn autostart_file() -> Option<PathBuf> {
        std::env::var_os("HOME")
            .map(PathBuf::from)
            .map(|home| home.join("Library/LaunchAgents/com.gatedock.app.plist"))
    }

    #[cfg(not(target_os = "macos"))]
    fn autostart_file() -> Option<PathBuf> {
        std::env::var_os("XDG_CONFIG_HOME")
            .map(PathBuf::from)
            .or_else(|| std::env::var_os("HOME").map(|home| PathBuf::from(home).join(".config")))
            .map(|base| base.join("autostart/gatedock.desktop"))
    }

    pub fn autostart_enabled(_primary: &str, _legacy: &[&str]) -> bool {
        autostart_file().map(|path| path.is_file()).unwrap_or(false)
    }

    pub fn cleanup_legacy_autostart(_legacy: &[&str]) {}

    pub fn apply_autostart(enabled: bool, _primary: &str, legacy: &[&str]) -> Result<bool, String> {
        let path = autostart_file().ok_or_else(|| "无法定位开机自启目录".to_string())?;
        if !enabled {
            if path.is_file() {
                fs::remove_file(&path).map_err(|e| format!("取消开机自启失败：{e}"))?;
            }
            cleanup_legacy_autostart(legacy);
            return Ok(false);
        }
        let exe = std::env::current_exe().map_err(|e| format!("无法定位当前程序路径：{e}"))?;
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).map_err(|e| format!("创建开机自启目录失败：{e}"))?;
        }
        #[cfg(target_os = "macos")]
        let content = format!(
            "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<!DOCTYPE plist PUBLIC \"-//Apple//DTD PLIST 1.0//EN\" \"http://www.apple.com/DTDs/PropertyList-1.0.dtd\">\n<plist version=\"1.0\"><dict>\n<key>Label</key><string>com.gatedock.app</string>\n<key>ProgramArguments</key><array><string>{}</string><string>--minimized</string></array>\n<key>RunAtLoad</key><true/>\n</dict></plist>\n",
            exe.to_string_lossy()
        );
        #[cfg(not(target_os = "macos"))]
        let content = format!(
            "[Desktop Entry]\nType=Application\nName=GateDock\nExec=\"{}\" --minimized\nX-GNOME-Autostart-enabled=true\n",
            exe.to_string_lossy()
        );
        fs::write(&path, content).map_err(|e| format!("设置开机自启失败：{e}"))?;
        cleanup_legacy_autostart(legacy);
        Ok(true)
    }

    pub fn system_proxy_enabled() -> Option<bool> {
        #[cfg(target_os = "macos")]
        {
            let out = Command::new("scutil").arg("--proxy").output().ok()?;
            if !out.status.success() {
                return None;
            }
            let text = String::from_utf8_lossy(&out.stdout);
            for line in text.lines() {
                let trimmed = line.trim();
                if let Some(value) = trimmed.strip_prefix("HTTPEnable :") {
                    return Some(value.trim() == "1");
                }
            }
            Some(false)
        }
        #[cfg(not(target_os = "macos"))]
        {
            None
        }
    }
}

pub use imp::{
    apply_autostart, autostart_enabled, cleanup_legacy_autostart, is_process_running,
    is_tun_adapter_present, process_names_by_pid, system_proxy_enabled,
};

pub fn open_path(path: &std::path::Path) -> Result<(), String> {
    let program = if cfg!(target_os = "windows") {
        "explorer.exe"
    } else if cfg!(target_os = "macos") {
        "open"
    } else {
        "xdg-open"
    };
    let mut cmd = std::process::Command::new(program);
    crate::hide_window(&mut cmd);
    cmd.arg(path)
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn()
        .map(|_| ())
        .map_err(|e| format!("打开目录失败：{e}"))
}

pub fn curl_program() -> &'static str {
    if cfg!(target_os = "windows") {
        "curl.exe"
    } else {
        "curl"
    }
}

#[allow(dead_code)]
pub fn platform_label() -> &'static str {
    if cfg!(target_os = "windows") {
        "windows"
    } else if cfg!(target_os = "macos") {
        "macos"
    } else {
        "linux"
    }
}

#[allow(dead_code)]
pub fn path_exists(path: &std::path::Path) -> bool {
    path.exists()
}