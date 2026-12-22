# GateDock

[English](README.en.md) · **简体中文**

一个面向 Windows 的本地代理节点、订阅与运行状态桌面控制台，使用 **Tauri 2 + Rust + React + TypeScript + Vite** 构建。兼容读取 v2rayN 7.x 的本地数据目录，并提供独立内核（sing-box / Mihomo / Xray）导入、接管与回滚能力。

当前版本：**v0.13.4**

> **非官方关联声明**  
> GateDock 是独立开源项目，与 v2rayN、sing-box、Mihomo、Xray、Wintun / WireGuard 等项目的官方团队、维护者或公司**没有隶属、合作、赞助或背书关系**。项目名称、界面与文档中出现的第三方名称仅用于说明兼容目标、协议/数据格式或随包组件来源；相关商标与版权归各自权利人所有。  
> 源码仓库不包含第三方二进制程序；GitHub Release 另外提供“完整包（full）”用于开箱即用：其中仅原样附带固定版本的官方 sing-box 与 wintun.dll，并附各自许可证、第三方声明、源码获取说明与 SBOM。精简包（lite exe）不内置内核，由用户通过内核管理器从官方渠道下载/离线导入或自行编译。详见 [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md) 与 [docs/V2RAYN-INTEGRATION.md](docs/V2RAYN-INTEGRATION.md)。

## 截图

| 主界面 | 独立内核与来源管理 | 首启向导 |
| --- | --- | --- |
| ![主界面](docs/assets/screenshot-main.png) | ![独立内核](docs/assets/screenshot-standalone.png) | ![首启向导](docs/assets/screenshot-onboarding.png) |

截图由浏览器预览模式（`?preview=1`）的样例数据生成，不含真实节点或个人信息；可用 `npm run screenshots:readme` 重新生成。动态 GIF 演示计划在后续版本补充。

## 亮点

- **主模式兼容 v2rayN 数据**：只读 `guiConfigs/guiNDB.db` 与 `guiNConfig.json`，展示节点、活动节点、代理端口、TUN、系统代理和路由状态；所有写操作（切换节点、编辑/移动/启停/删除路由规则）先自动备份，保留未知高级字段。
- **独立内核模式**：直接驱动 sing-box（主力）、Mihomo / Clash Meta（Clash 融合）与 Xray（适配器），支持 VLESS / VMess / Trojan / Shadowsocks / Hysteria2 / TUIC v5 / AnyTLS；支持策略组、规则提供者、订阅导入、正式接管与一键回滚。
- **独立内核管理器**：发布“完整包 + 精简包”双产物。完整包内置固定版本的 sing-box（含 `libcronet.dll`）与官方 `wintun.dll`，首次启动自动启用内置内核，不再要求先联网下载；精简包（单 exe）可在线安装/离线导入 Xray-core / Mihomo 等内核。支持“检查内核更新”：查询三个上游 GitHub 最新稳定 Release，对比已安装/清单版本，展示更新说明与来源，并优先用 GitHub 官方资产 SHA-256 摘要校验；上游缺少可信摘要时明确提示确认后才继续，并自动备份旧内核支持回滚。
- **首启向导**：首次启动引导选择主模式（v2rayN 数据目录）或独立内核模式，说明本地优先、写前备份与可回滚原则；可跳过且只显示一次，浏览器预览不弹出。
- **诊断与运维**：一键体检 2.0（健康分级、P0/P1 优先处理清单、脱敏诊断包）、路由命中解释链、规则冲突体检、可选健康守护（维护窗口 / 自动回退 / 一键回滚）、活动连接聚合与批量处置、统一备份与恢复中心。
- **统计与趋势**：实时流量双曲线（60s / 5min）、轻量流量条轮询、可选本地 SQLite 历史统计（延迟与核心可用率、故障时间线、CSV/JSON 导出与可复制简报）。
- **桌面体验**：深色 / 浅色 / 跟随系统三态主题；关闭窗口最小化到托盘；`Ctrl+Alt+V` 全局呼出；`Ctrl+K` 快捷命令面板；节点列表卡片/紧凑双密度与虚拟滚动；窄屏布局与键盘可访问性。
- **安全与供应链基线**：严格 CSP、最小 Tauri 权限集（仅 dialog / notification / core）、原生 Win32 API 进程/网卡探测、事件驱动配置监视与合并健康巡检；发布产物含 SHA-256、可选 Authenticode 签名、GitHub 构建来源证明与 SBOM 证明，配套 `scripts/verify-release.ps1` 校验脚本；`main` 分支与 `v*` 标签受保护并启用 Secret Scanning / Push Protection。
- **跨平台基础**：`src-tauri/src/platform.rs` 抽象进程、TUN 网卡、自启、系统代理与打开目录等平台差异；CI 增加 macOS 交叉编译检查。macOS 打包、签名/公证与完整接管/TUN 仍为后续工作。

## 文档导航

| 文档 | 内容 |
| --- | --- |
| [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md) | 产品架构、模块划分、数据流、存储布局与跨平台抽象边界 |
| [docs/V2RAYN-INTEGRATION.md](docs/V2RAYN-INTEGRATION.md) | 是否内嵌 / 集成 v2rayN 的方案对比与推荐路线 |
| [docs/CROSS-PLATFORM.md](docs/CROSS-PLATFORM.md) | macOS / Android 可行性、阻塞点与分阶段路线 |
| [docs/PERFORMANCE.md](docs/PERFORMANCE.md) | 性能与资源占用优化说明、基准方法、实测基线与后续挖掘方向 |
| [docs/RELEASE.md](docs/RELEASE.md) | 本地发布、CI 工作流、校验和、代码签名、构建来源证明与验证 |
| [SECURITY.md](SECURITY.md) | 安全策略、威胁模型、权限与漏洞上报 |
| [CONTRIBUTING.md](CONTRIBUTING.md) | 开发环境、提交规范与 PR 要求 |
| [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md) | 第三方组件与上游项目许可说明 |

## 功能概览

### 主模式（兼容 v2rayN 数据目录）

- **节点总览**：读取 `guiConfigs/guiNDB.db` 与 `guiNConfig.json`；活动节点主卡、运行/同步状态、统计卡、流量趋势；支持切换数据目录。
- **节点管理**：搜索语法（`delay<150`、`proto:`、`group:`、`fav:1`、`port:`、`addr:` 等）与最多 12 个保存预设；按订阅分组 / 平铺；卡片 / 紧凑表格双密度；节点数 ≥ 120 自动虚拟滚动；多选、批量测速（并发 1–8、可停止）、批量收藏、节点详情抽屉（概览 / 测速 / 配置）。
- **特定网址响应与批测**：通过当前节点测试指定网址的 HTTP 状态、总耗时与 TTFB，支持全部节点并发批测、进度、停止、排序与复制。
- **路由与直连**：查看启用路由；添加本地直连规则；上移/下移、启用/禁用、编辑（带修改对比）；路由命中诊断（目标 → 命中规则 → 最终出口链路）；重复/冲突/可达性规则体检。
- **活动连接**：通过 Clash API 读取实时连接；按域名/IP/进程/规则/链路筛选；列表 / 按域名 / 按进程 / 按链路聚合；Top 排行；单条关闭、批量关闭（二次确认）、批量复制与跳转路由诊断；暂停 / 继续自动刷新。
- **历史统计（可选）**：默认关闭且不建库；手动开启后在本机写入 SQLite，支持 3/7/14/30 天保留期、24h/7d 窗口、节点筛选、故障时间线、CSV/JSON 导出与可复制简报。
- **健康守护（可选，默认关闭）**：周期探测当前节点，达到阈值后按备用顺序探测并切换；支持维护窗口、冷却、事件记录、托盘与前端通知、一键回滚上次自动切换；切换全程串行化并先备份。
- **备份与恢复中心**：统一查看主模式与独立内核备份、JSON 字段差异、SQLite 表差异与接管快照；恢复前自动另存当前文件；主模式恢复时优雅关闭并在完成后重启 v2rayN。
- **诊断与日志**：一键体检、运行日志搜索/级别筛选/暂停滚动/打开目录；导出 Markdown / JSON 报告到下载目录。
- **托盘与快捷键**：托盘菜单显示当前节点与运行状态，支持体检、重启 v2rayN（需确认）、开机自启（并最小化）、刷新；`Ctrl+Alt+V` 呼出/隐藏主窗口；单实例运行与窗口位置/尺寸记忆。

### 独立内核模式（sing-box × Mihomo × Xray）

- **隔离运行**：默认使用 `127.0.0.1:20808`（HTTP/SOCKS 混合）与 `127.0.0.1:20814`（Clash API），TUN 与系统代理关闭，不触碰 v2rayN 的 10808/10814、TUN 和系统代理。
- **独立存储**：`%APPDATA%\com.gatedock.app\standalone` 保存 `store.json`、`runtime/` 与 `rulesets/`；从 v2rayN 只读导入节点、路由、DNS/TUN 偏好与订阅，并把内核与规则集复制到独立目录。
- **官方内核来源与更新检查**：`src-tauri/runtime-sources.json` 内置 sing-box / Xray-core / Mihomo 官方发布地址、版本、Windows 资产模板与 SHA-256 校验值。`standalone_install_runtime_source` 优先使用完整包内置内核；精简包通过 `curl.exe` 下载、逐字节 SHA-256 校验、`tar.exe` 解压，再以 `cores/.staging-*` 原子替换到 `cores/<core>`，旧内核自动保留最近 3 份备份；`standalone_rollback_runtime_source` 可一键回滚。校验失败会丢弃下载文件且不改动现有内核；支持镜像前缀（`https://mirror.example/`）或模板（`https://mirror.example/?url={url}`）重写下载地址，也支持本地 `.zip` 离线导入。`standalone_check_runtime_updates` 查询上游 GitHub `releases/latest` 并缓存结果（成功 6 小时 / 失败 5 分钟，可手动强制刷新）；`standalone_install_latest_runtime_source` 在更新前重新核对上游资产与官方摘要，若上游没有可用的 SHA-256 摘要则要求前端显式确认（`acceptUnverified=true`）并在安装记录中标记“未经官方摘要校验”，同时保留回滚备份。
- **完整包自动启用**：`standalone_root` 初始化时会调用 `ensure_bundled_cores`：若程序目录存在随包 `cores/sing-box/sing-box.exe` 且数据目录尚无内核，就把内置 sing-box 原子复制到独立数据目录并登记为已验证版本；内置 `wintun.dll` 会复制到数据根目录、`cores/sing-box/` 与 `cores/xray/`。已有任何版本内核时不会被完整包悄悄覆盖。运行 `scripts/release-windows.ps1` 或 GitHub Release 工作流会同时生成 `GateDock-v<version>-windows-x64.exe`（精简包）与 `GateDock-v<version>-windows-x64-full.zip`（完整包，含 `GateDock.exe`、`cores/sing-box/`、`wintun.dll`、`licenses/`、`BUNDLED_RUNTIME.json` 与 `sbom.cdx.json`）。
- **完整管理**：节点 CRUD 与分享链接解析；Clash YAML / Base64 订阅；路由规则 CRUD 与排序启停；DNS（直连 / 远程 / Bootstrap / FakeIP）；TUN 模式；Mihomo 策略组与 `file` / `http` 规则提供者；策略组批量测速；隔离配置校验与实机自测。
- **正式接管与回滚**：校验通过后备份原独立配置与系统代理，优雅关闭 v2rayN，切换到 10808/10814 并启用 TUN / 系统代理；失败自动恢复；支持一键回滚到隔离模式。TUN 自动路由排除 `100.64.0.0/10`，避免劫持 Tailscale 管理流量。
- **内置自测**：`gatedock.exe --self-test <工作目录>` 校验 Clash 配置解析、YAML 订阅、三内核配置检查与 Mihomo 实机 API/链路/规则提供者；设置 `GATEDOCK_TUN_SMOKE=1` 可追加真实 TUN 烟测（兼容旧变量 `V2UI_TUN_SMOKE`）。

## 浏览器预览与视觉回归

前端内置样例数据预览模式：未运行在 Tauri 中或 URL 带 `?preview=1` 时，会自动注入样例 IPC 数据，不读写真实 v2rayN 配置；顶栏显示“样例预览”。支持 `?theme=light` / `?theme=dark` 与 `&nodes=260`。

```powershell
npm run build
npm run preview -- --host 127.0.0.1 --port 4173
# http://127.0.0.1:4173/?preview=1
# http://127.0.0.1:4173/?preview=1&theme=light
# http://127.0.0.1:4173/?preview=1&nodes=260

npm run test:unit                 # Node 测试运行器（17 项前端纯逻辑用例）
npm run test:visual               # 与 tests/visual/baseline 逐像素对比（10 张）
npm run test:visual -- --update   # 重建视觉基线
```

视觉回归使用 `playwright-core`（不随包下载浏览器）；首次需执行 `npx playwright-core install chromium-headless-shell`，或用 `GATEDOCK_CHROME`（兼容旧变量 `V2UI_CHROME`）指定 Chromium/Chrome。失败时实际截图与差异图写入 `tests/visual/artifacts/`，报告写入 `tests/visual/report.json`（均已在 `.gitignore` 中排除）。

## 数据与安全

- **数据目录**：v0.11.1 起应用标识为 `com.gatedock.app`，默认配置目录为 `%APPDATA%\com.gatedock.app`。首次启动若新目录不存在或为空，会优先从 `%APPDATA%\com.exitproxy.app`、其次从 `%APPDATA%\com.v2rayn.webui` 复制旧设置、历史、守护与独立内核数据（旧目录保留用于回退）。
- **写前备份**：所有写操作先备份目标数据库/配置文件，主模式备份名为 `*.bak-webui-<时间戳>`（同目录）；独立内核 `store.json` 写入前生成时间戳备份；正式接管保存 `takeover-backup.json`。
- **数据不出本机**：历史统计与健康守护默认关闭；开启后仅写入本机应用配置目录，不上传任何数据。测速结果默认仅在内存中，只有开启历史统计后才记录采样。
- **不杀进程**：重启 v2rayN 使用正常关闭主窗口流程（`CloseMainWindow`），超时取消，不强杀。
- **开机自启**：写入 `HKCU\Software\Microsoft\Windows\CurrentVersion\Run\GateDock`，值为 `"<当前 exe 路径>" --minimized`；升级时会自动清理旧键 `ExitProxy` 与 `V2rayN-WebUI`。可在顶栏或托盘菜单关闭。
- **权限与 CSP**：Tauri capability 仅授权 `core:default`、`dialog:default`、`notification:default`；未使用 `fs` / `shell` 插件已移除；生产 CSP 禁止内联脚本与 `object-src`，主题初始化已外置为 `src/theme-boot.ts`。
- **发布安全**：CI 执行类型检查、单测、设计与构建检查、Rust 测试，并在 macOS 上做交叉编译检查；发布产物同时包含精简包 exe 与完整包 full zip，生成覆盖两者的 `SHA256SUMS.txt` 与内嵌随包组件条目的 `sbom.cdx.json`，支持通过证书密钥对 exe 进行 Authenticode 签名（未配置证书时构建为未签名），并附加 GitHub 构建来源证明与 SBOM 证明；`scripts/verify-release.ps1` 可校验本地资产、签名状态与 `gh attestation verify`（完整包 ZIP 以校验和与来源证明校验，解压后可再校验内部 exe）。详见 [docs/RELEASE.md](docs/RELEASE.md)。

## 完整包与精简包（v0.13.0 起）

GitHub Release 同时提供两种 Windows x64 产物：

| 产物 | 内容 | 适用场景 |
| --- | --- | --- |
| `GateDock-v<version>-windows-x64-full.zip` | `GateDock.exe`、`cores/sing-box/sing-box.exe`（含 `libcronet.dll` 与上游 LICENSE）、`wintun.dll`、`licenses/`（GateDock 许可、第三方声明、sing-box / Wintun 许可、源码获取说明）、`BUNDLED_RUNTIME.json`、`sbom.cdx.json` | 希望开箱即用的用户：解压后直接运行，首次启动自动启用内置 sing-box 与 wintun，无需先下载内核 |
| `GateDock-v<version>-windows-x64.exe` | 单个 GateDock 可执行文件，不含内核与 Wintun | 已有内核目录、想自行选择 sing-box / Mihomo / Xray 版本，或只做主模式兼容的用户 |

完整包不修改第三方二进制：sing-box 与 Wintun 均按上游官方压缩包的 SHA-256 校验后原样打包，许可证与源码链接随包附带；`BUNDLED_RUNTIME.json` 记录随包版本与哈希。完整包不会在已有内核的情况下覆盖用户当前内核，内置版本仅作为缺省来源；界面中会显示“完整包内置”和“启用内置/用内置重装”按钮。精简包仍可通过内核管理器下载、镜像加速、离线导入或更新检查获得内核。

### 内核更新检查与校验规则

1. 点击“检查内核更新”会查询 `SagerNet/sing-box`、`XTLS/Xray-core`、`MetaCubeX/mihomo` 的 GitHub 最新稳定 Release（`releases/latest`）；结果缓存 6 小时（检查失败缓存 5 分钟），再次点击强制刷新。
2. 与已安装版本（未安装时与内置清单版本）比较后，展示上游最新版本、发布时间、更新说明和 Release 来源。
3. 更新前重新查询上游资产，优先使用 GitHub Release API 提供的官方 `sha256` 资产摘要（`github-release-digest`）校验；若上游未提供可靠摘要，则界面与二次确认框明确提示“无法验证下载包”，只有用户确认后后端才接受 `acceptUnverified=true`，并记录为“未经官方摘要校验”。
4. 无论是否校验成功，旧内核都会先进入最多 3 份的备份栈，可随时回滚；安装过程先写入暂存目录再原子替换，运行中的内核不会被热替换。

## 未签名发布、校验与 SmartScreen 说明

- **当前公开发布为未签名构建**：项目未购买商业代码签名证书时，`release.yml` 仍会产出 Windows x64 可执行文件，但不会包含 Authenticode 数字签名。Windows Defender SmartScreen 可能显示“Windows 已保护你的电脑”或“未知发布者”，这是未签名/新发布者信誉不足的常见提示，**不代表程序被检测为恶意软件**；请通过本仓库 GitHub Releases 页面下载，并核对下方校验和后再运行。
- **如何自行校验**：
  ```powershell
  # 在下载目录执行（路径以实际为准）
  certutil -hashfile .\GateDock-v0.13.4-windows-x64.exe SHA256
  certutil -hashfile .\GateDock-v0.13.4-windows-x64-full.zip SHA256
  # 与 release/SHA256SUMS.txt 或 Release 页面附带的 SHA256SUMS.txt 对照，必须完全一致
  pwsh -File scripts/verify-release.ps1 -AssetPath .\GateDock-v0.13.4-windows-x64.exe
  pwsh -File scripts/verify-release.ps1 -AssetPath .\GateDock-v0.13.4-windows-x64-full.zip
  ```
- **信任来源**：只从本仓库的 GitHub Releases 或源码自行构建；不要从网盘、群聊或第三方镜像下载二次打包版本。若校验和不一致，请立即删除文件并通过 GitHub Issues 反馈。
- **如果要继续运行**：确认校验和与来源无误后，可在 SmartScreen 提示中选择“更多信息 → 仍要运行”；企业环境请自行配置代码签名策略或允许列表。
- **项目维护者说明**：代码签名需要付费证书与私钥保管流程，本项目当前未承诺提供签名构建；`release.yml` 已预留 `WINDOWS_CERT_PFX_BASE64` / `WINDOWS_CERT_PASSWORD`（可选 `WINDOWS_TIMESTAMP_URL`）仓库 Secrets，配置后会自动签名并时间戳。详见 [docs/RELEASE.md](docs/RELEASE.md)。
- **仓库安全控制**：`main` 分支要求 `build-and-test` 检查、PR 合并、管理员同样受限且禁止强推/删除；`v*` 标签通过 ruleset 防止更新/删除/强推；Secret Scanning 与 Push Protection 已启用。非提供商模式扫描与有效性检查受当前公开仓库套餐限制，已在文档中标注为已知限制。
- **SBOM 与依赖审计**：每次 CI 生成 CycloneDX 1.5 格式 `sbom.cdx.json` 作为工作流产物；发布流程会将 SBOM 与 exe、`SHA256SUMS.txt` 一并附到 GitHub Release。CI 另有报告性质的 `npm audit` 与 `cargo audit` 任务，结果供维护者复核。

## 开发与构建

环境要求：Windows 10/11、Node.js `22.23.2`（见 `.nvmrc`）、Rust `1.97.1`（见 `rust-toolchain.toml`）、MSVC 构建工具；Tauri 2 需要 WebView2 Runtime。依赖锁定在 `package-lock.json` 与 `src-tauri/Cargo.lock`，CI 使用 `npm ci` 与 `cargo ... --locked`。

```powershell
npm ci
npm run build

# 仅构建 Rust release（须启用 custom-protocol 以嵌入 dist 前端资源）
Set-Location src-tauri
cargo build --release --features tauri/custom-protocol --locked

# 生成隐私安全的最小 v2rayN 测试夹具（不含个人路径/节点），支持 --nodes N
python scripts/make-v2rayn-fixture.py "$env:TEMP\v2rayN-fixture" --nodes 260
$env:GATEDOCK_TEST_V2RAYN_DIR = "$env:TEMP\v2rayN-fixture"

# Rust 测试（带夹具后会实际执行路由/体检/导入等集成用例）
cargo test --release --features tauri/custom-protocol --locked -- --test-threads=1

# 运行时性能基准（260 / 1000 节点，隔离配置目录，输出 JSON）
pwsh -File scripts/benchmark-runtime.ps1 -ExePath .\src-tauri\target\release\gatedock.exe -SettleSeconds 10 -IdleSeconds 15

# 生成 CycloneDX SBOM
python scripts/generate-sbom.py --output release/sbom.cdx.json

# 本地一键发布（构建前端、Rust 测试、release 构建、校验和）
pwsh -File scripts/release-windows.ps1
```

- 构建产物：`src-tauri/target/release/gatedock.exe`；发布脚本会复制为 `release/GateDock-v<version>-windows-x64.exe`（精简包），并通过 `scripts/build-full-package.ps1` 生成 `release/GateDock-v<version>-windows-x64-full.zip`（完整包），最后把两个文件的 SHA-256 写入 `release/SHA256SUMS.txt`。
- 完整包构建脚本会校验并缓存官方 sing-box 压缩包与 Wintun 压缩包（SHA-256 分别来自 `src-tauri/runtime-sources.json` 与 `scripts/bundled-runtime.json`），再打包许可证、第三方声明、源码获取说明与 SBOM；本地缓存位于 `release/.cache/`（已被 `.gitignore` 排除）。
- 低内存环境可设置 `CARGO_BUILD_JOBS=1`。
- **测试可复现性**：`scripts/make-v2rayn-fixture.py` 用纯标准库生成最小 `guiConfigs/guiNDB.db`、`guiNConfig.json` 与日志夹具，不依赖真实 v2rayN 安装；设置 `GATEDOCK_TEST_V2RAYN_DIR` 后相关集成测试不再跳过。依赖真实内核二进制（sing-box / Xray / Mihomo）的实机校验用例在夹具缺少对应 exe 时自动跳过，CI 与普通开发者机器均可稳定运行纯逻辑/夹具测试。工具链版本由 `.nvmrc` 与 `rust-toolchain.toml` 锁定，CI 与发布工作流显式使用同一版本。

## 集成 v2rayN 的说明

当前建议**不内嵌完整 v2rayN**，保持“外部可选依赖 + 只读数据兼容 + 独立内核运行时”的结构：

1. 主模式继续兼容 v2rayN 7.x 数据目录，v2rayN 作为可选外部伙伴程序；
2. 独立模式逐步演进为自行管理 sing-box / Mihomo / Xray 二进制与校验，减少对 v2rayN 安装目录的复制依赖；
3. 不把 v2rayN（C# / .NET 桌面程序，GPL-3.0）作为库或内置组件打包进本项目——这会引入许可证分发义务、版本耦合、额外体积/攻击面与更新责任。

完整方案对比、许可证与工程取舍见 [docs/V2RAYN-INTEGRATION.md](docs/V2RAYN-INTEGRATION.md)。

## 跨平台可能性

当前 v0.13.4 仍是 Windows 优先实现，但前端（React + Tauri 2）与大部分 Rust 逻辑可复用，并已落地 `platform` 抽象层与 macOS CI 编译检查。macOS 完整打包、签名/公证与系统代理/TUN/正式接管仍未完成；Android 需要单独的 VPN Service 与移动端内核方案，不能直接照搬桌面模式。后续若扩展到 macOS / Android，完整包思路仍可复用（分别打包对应平台的 sing-box 与 TUN 组件），但需要各自平台的 TUN、系统代理、签名公证与安装包/应用商店流程。详见 [docs/CROSS-PLATFORM.md](docs/CROSS-PLATFORM.md)。

## 常见问题（FAQ）

**GateDock 是 v2rayN 官方客户端或分支吗？**
不是。GateDock 是独立开源项目，只提供可选的 v2rayN 7.x 本地数据只读兼容模式，不内嵌 v2rayN，也不隶属于 v2rayN 或获得其官方背书。

**必须安装 v2rayN 吗？**
不是。独立内核模式可直接管理 sing-box / Mihomo / Xray；完整包已内置 sing-box 与 wintun.dll，解压即可启动，精简包也可通过校验下载、离线导入 zip 或更新检查获取内核。主模式仅面向已在 Windows 安装 v2rayN 7.x 的用户。

**完整包和精简包怎么选？**
追求开箱即用选 `-full.zip`；已有自己的内核目录、想使用 Mihomo/Xray，或只做主模式兼容，选单文件 exe。两者共用同一套数据目录与配置，后续可随时在内核管理器中切换版本或回滚。

**更新内核时如何保证安全？**
优先核对上游 GitHub Release 资产自带的官方 SHA-256 摘要；若上游未提供可信摘要，会先提示确认，并把安装标记为“未经官方摘要校验”。每次更新都会保留旧内核备份用于回滚。

**为什么 Windows 会提示 SmartScreen 未知发布者？**
当前公开发布为未签名构建。运行前请核对 SHA-256 并用 `scripts/verify-release.ps1` 验证 GitHub 构建来源证明，详见上文。

**会上传遥测、订阅或节点吗？**
不会。项目没有账号、遥测或云端依赖；诊断包在导出前会脱敏。历史统计与健康守护默认关闭。

**为什么 macOS / Linux 还不能使用全部功能？**
v0.13.4 已保留 `platform` 抽象层与 macOS 编译检查，但 TUN、系统代理、正式接管、自启与打包签名目前仍以 Windows 为先，进展见 [docs/CROSS-PLATFORM.md](docs/CROSS-PLATFORM.md)。

**独立内核设置里为什么显示 `wintun.dll` 许可？**
Windows 上的 TUN 使用 Wintun，其官方分发包采用 **Wintun Prebuilt Binaries License**（允许随仅通过公开 API 使用它的软件一并分发，但限制逆向、修改和单独再分发）。完整包仅原样附带官方 `wintun.dll` 与完整许可文本；精简包不内置，需要用户自行从官方渠道获取，详见 [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md)。

**如何报告安全问题？**
请按 [SECURITY.md](SECURITY.md) 使用 GitHub 私密漏洞报告，不要在公开 Issue 中披露利用细节。

## 贡献与许可

- 欢迎提交 Issue 与 Pull Request；提交前请阅读 [CONTRIBUTING.md](CONTRIBUTING.md) 与 [SECURITY.md](SECURITY.md)。
- 本项目以 **GNU General Public License v3.0 only（GPL-3.0-only）** 发布，完整条款见 [LICENSE](LICENSE)。Copyright (C) 2026 GateDock contributors。
- 第三方组件、上游项目与许可证说明见 [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md)。