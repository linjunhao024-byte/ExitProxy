# 跨平台（macOS / Android）可行性说明

> 适用于 v0.13.0。当前仍为 Windows 优先实现：桌面主体可在 macOS 编译检查，但 macOS 的打包、签名/公证、系统代理、TUN 与正式接管尚未完成；这份文档说明已落地的边界与后续路线，包括把“完整包 + 内核更新检查”思路延展到 macOS 与 Android 的可能性。

## 1. 可以复用的部分

- React + TypeScript 前端与纯函数模块（节点筛选、虚拟滚动数学、主题偏好、历史/守护计算、预览 mock）与操作系统无关。
- Tauri 2 支持 Windows / macOS / Linux 桌面端，主体 UI 壳与 IPC 结构可复用。
- Rust 侧与平台无关的部分：SQLite 读取、路由规则模型与诊断、历史统计、备份差异、配置生成/校验（`standalone/config.rs`、`standalone/parser.rs` 的大部分）。
- v0.12.1 新增 `src-tauri/src/platform.rs` 平台抽象：进程探测、TUN 网卡探测、开机自启、系统代理查询、打开目录与 `curl` 程序选择均通过统一函数分发。Windows 实现保持原生 Win32 API（Toolhelp / IP Helper / 注册表）；非 Windows 实现使用 `pgrep`/`ps`、Linux sysfs、macOS LaunchAgent、Linux XDG autostart 与 `scutil --proxy`。
- v0.13.0 的“完整包随包内核 / Wintun、首次启动自动启用、`runtime-sources.json` 资产模板与 GitHub Release 官方摘要校验、更新检查缓存”是平台无关的产品机制：macOS 可复用同一套 Rust 逻辑与 UI，只需改为打包对应 arch 的 darwin 内核（通常使用 `utun`，不需要 `wintun.dll`）；Android 则需把桌面进程模型替换为 `VpnService` + `libbox` 等移动端内核，但“固定版本 + 许可证/第三方声明/SBOM + 更新检查”的发布框架可以复用（详见第 6 节）。

## 2. 当前 Windows 绑定点

| 能力 | 现状位置（v0.12.1） | 跨平台阻塞 |
| --- | --- | --- |
| 进程探测 | `platform::is_process_running` / `process_names_by_pid`：Windows 原生 Toolhelp / `tasklist`，其他 `pgrep`/`ps` | macOS 可工作但依赖系统命令；后续可换 `proc_listpids`/`sysctl` 或 NSWorkspace |
| 网卡 / TUN 探测 | `platform::is_tun_adapter_present`：Windows IP Helper，Linux sysfs，macOS 当前保守返回 `false` | macOS 需 `SystemConfiguration`/`ifaddrs`/`utun` 实现 |
| 开机自启 | `platform::autostart_enabled` / `apply_autostart` / `cleanup_legacy_autostart`：Windows HKCU `Run`，macOS LaunchAgent（`~/Library/LaunchAgents/com.gatedock.app.plist`），Linux XDG autostart | macOS/Linux 自启文件写入逻辑已实现，仍需真机验证 |
| 单实例 / 窗口置前 | Win32 互斥量与 `ShowWindow` | macOS NSApplication activation / Tauri single-instance plugin |
| 托盘通知 | Windows 托盘图标/气泡 | Tauri 2 tray 支持 macOS/Linux，但交互细节不同 |
| 管理员提权 | Windows UAC 重启 | macOS 无 UAC；需要授权 helper（SMJobBless / osascript）管理 TUN/系统代理 |
| 系统代理 / TUN / 正式接管 | `platform::system_proxy_enabled` 查询已分层；`standalone/takeover.rs` 写入仍仅 Windows，非 Windows 明确返回“仅支持 Windows / 请先使用隔离模式” | macOS 网络服务 `networksetup`、Linux TUN 权限与桌面代理设置；需要 helper 与回滚测试 |
| 连接端口枚举 | 主模式中仍有 Windows `netstat.exe` 调用 | macOS/Linux 需要 `lsof`/`ss` 或 netlink 适配 |
| 第三方内核 | Windows `.exe`、`wintun.dll`；v0.13.0 完整包内置 sing-box 与 wintun | macOS 完整包需改为 darwin 通用/双架构二进制（`sing-box` / `mihomo` / `xray` 的 darwin 构建），TUN 使用系统 `utun`（不需要 wintun）；Android 需要 `libbox` / Android 专用核心与 `VpnService`，不能直接打包桌面 exe |
| v2rayN 数据兼容 | Windows v2rayN 7.x 路径/数据库 | v2rayN 本身是 Windows 桌面程序；macOS 只能支持独立模式或导入其数据的用户副本 |

## 3. macOS 路线（可行性较高）

1. **平台抽象层**（v0.12.1 已完成初版）：`platform.rs` 集中进程、网卡、自启、系统代理查询与 `open_path`/`curl_program`；Windows 行为保持原生 API，不再在非 Windows 调用 PowerShell。
2. **Tauri 2 macOS 构建**：`.github/workflows/ci.yml` 已新增 `macos-cross-platform` job，执行 `npm ci`、前端单测与构建、`cargo check --locked --features tauri/custom-protocol`。配置 `.app`/`.dmg` 打包、`icon.icns` 已在仓库中；签名与 notarization 需 Apple Developer 账号。
3. **独立模式优先**：macOS 用户不安装 v2rayN，直接走自管 sing-box / Mihomo 内核；下一步需要实现 macOS TUN（用户授权 helper 或 Network Extension）与系统代理 `networksetup`/`scutil` 写入及回滚。
4. **主模式降级**：macOS 上主模式仅作为“只读导入/兼容数据查看”，不作为主推路径；运行中 v2rayN 目录探测返回“无”，不尝试调用 Windows 命令。
5. **验证矩阵**：macOS 13+ Intel/Apple Silicon 双架构；CI 编译检查已就位，打包、签名/公证与运行测试放到后续发布流程。

## 4. Android 路线（可行性中等，工作量大）

Android 与桌面端有本质差异：

- **不能直接复用桌面进程模型**：Android 以 App + VPNService 为核心，TUN 由系统 VPN 授权提供，不能像 Windows 那样复制 `wintun.dll` 或管理桌面进程。
- **内核选择**：sing-box 官方提供 `libbox` 及 Mihomo Android 方案；更现实的是把 Rust 配置生成逻辑保留，运行时换为 Android 可用的核心库/二进制（需评估 ABI、体积与 GPL 合规）。
- **UI**：React + Tauri 2 mobile 可复用大部分界面，但 VPN 授权、前台服务通知、电池优化、分应用代理需原生插件（Kotlin）桥接；也可以单独做 Kotlin/Compose 前端，共享协议模型文档。
- **数据兼容**：Android 上没有 v2rayN 安装目录，主模式意义有限；以独立模式（订阅导入 + 自管内核）为唯一主路径。
- **发布**：Google Play 对 VPN 应用有专门政策（VpnService 声明、隐私政策、加密出口合规），国内商店另需备案/合规评估。

## 5. 分阶段建议

1. **v0.12.x 跨平台收口**：依据 macOS CI 日志修正 `platform.rs` 与条件编译细节；把主模式中剩余的 Windows 命令（端口枚举、系统代理写入、接管、提权）全部显式隔离或在非 Windows 返回清晰提示。
2. **macOS 预览版**：复用 Tauri 2 与独立内核模式，完成打包、签名/公证与基本 TUN/系统代理回滚测试。
3. **Android 可行性验证（PoC）**：先做只读节点列表 + sing-box `libbox` 连接验证，不先做完整 UI；确认 VPNService、后台保活、策略合规后再投入完整开发。

> 任何平台移植都不应破坏 Windows 现有的安全边界：最小权限 capability、严格 CSP、写前备份、不静默提权、不杀进程原则应保持一致。

## 6. 完整包与更新检查的跨平台复用设想

Windows v0.13.0 已经验证了“精简包 + 完整包”的双产物模式，后续平台可以沿用同一工程框架，但每个平台的产物格式、TUN 组件与签名流程必须独立：

| 平台 | 可能的完整包形态 | 随包内核 / TUN 组件 | 关键前置工作 |
| --- | --- | --- | --- |
| Windows（已实现） | NSIS 安装器（当前用户）、便携 exe、完整包 `.zip`（`GateDock.exe` + `cores/sing-box/` + `wintun.dll` + `licenses/` + SBOM） | 官方 sing-box 1.14.10 + Wintun 0.14.1（Prebuilt Binaries License） | 已完成安装器与应用自更新（v0.14.x）；可选 Authenticode 代码签名待证书 |
| macOS | `.app`（可再封装 `.dmg`），`Contents/Resources/cores/sing-box/` 与 `Resources/licenses/`；`bundled_cores_root` 已有 `Resources/cores` 查找分支 | 对应 `darwin-amd64` / `darwin-arm64` 的官方 sing-box（TUN 走系统 `utun`，不打包 wintun）或 universal 组合 | Tauri macOS 打包、Apple Developer 签名与 notarization、Network Extension / helper 授权、`networksetup` 系统代理写入与回滚、真机 TUN 测试、`assetTemplate` 增加平台/架构字段 |
| Android | APK/AAB（可选“内置内核”变体）；不使用桌面 exe 与 `cores/` 目录，而是随 APK 打包对应 ABI 的 `libbox` / Android 原生库 | sing-box `libbox` 或 Android 兼容核心；TUN 由 `VpnService` 提供 | 原生 VPNService 插件与前台通知、ABI 拆分/体积控制、Google Play VPN 政策与隐私声明、签名与商店/渠道分发；内核更新检查需改为查询可用的 Android 内核版本并在应用内安全替换或提示升级 APK |

- 更新检查清单可以扩展为“每平台独立 manifest”：在 `runtime-sources.json` 增加 `platform` / `arch` 与对应 `assetTemplate`、`sha256`，或按平台拆分为 `runtime-sources-windows.json` / `runtime-sources-macos.json` / `runtime-sources-android.json`，保持同样的人工确认与回滚机制。
- 许可证与 SBOM 仍需随每个平台的完整包/APK 附带：GPL 组件必须提供对应源码获取说明；macOS 不需要 Wintun 许可；Android 需核对 `libbox` 与 ABI 库的许可证及 Play 政策。
- 上述内容仅为后续可能性与工程拆分说明，**不属于 v0.13.0 已实现范围**；当前仅 Windows 构建与发布工作流已落地。