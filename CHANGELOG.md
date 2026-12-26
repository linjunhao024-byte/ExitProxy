# 更新日志

## v0.14.1 — 2026-12-27

### 自更新修复
- 安装版（`%LOCALAPPDATA%\GateDock`）继续下载 NSIS 安装器并静默覆盖更新，更新后优先启动安装目录中的新版本。
- 便携版（独立 exe 或完整包解压目录）改为下载便携可执行文件并原地替换重启，不再被静默改装到 `%LOCALAPPDATA%`，也不再重启旧版本。
- 补齐自更新落点判断单测与文档。

## v0.14.0 — 2026-12-26

### 原生配置直通
- 独立模式可直接导入 sing-box JSON、Xray JSON 与 Mihomo YAML，原文件不经托管生成器改写，由 GateDock 管理激活、切换、删除与回滚。
- 原生配置缺少本地混合入站或控制端口时只做最小注入（sing-box 默认 `20808` / `20814`，Mihomo 默认 `mixed-port` / `external-controller`）；检测到 TUN 或控制端口冲突时给出提示。
- 原生配置模式下隐藏托管节点、策略组与路由页，禁用界面接管与设置改写；切回托管配置或导入 Clash 订阅即可恢复。

### 安装器与应用自更新
- Windows 发布新增 NSIS 安装器（当前用户安装，无需管理员权限）：`GateDock-v<version>-windows-x64-setup.exe`，保留便携 exe 与完整包。
- 应用启动后检查 GitHub Release；发现新版本时在界面顶部提示，一键下载、校验 `SHA256SUMS.txt`、静默安装并重新启动。便携版可直接替换自身可执行文件。
- 发布校验同步覆盖安装器与便携版；Authenticode 签名流程在提供证书后同时签名两者。

## v0.13.5 — 2026-12-25

### 文案收敛
- 精简首启向导：移除三步说明、安全原则清单与宣传文案，只保留 v2rayN / 独立内核两个入口。
- 精简独立内核界面：移除顶部大段介绍、内核管理说明、TUN 许可说明与重复提示，只保留必要状态与操作提示。
- 统一术语：“正式接管”改为“接管”，“已安装 · 匹配清单”改为“已安装”。
- 重写中英文 README：从长篇功能罗列改为产品简介、功能、下载、快速开始、文档与开发说明。

## v0.13.4 — 2026-12-22

### 发布供应链加固
- GitHub Actions 工作流中的全部第三方 Action 固定到完整 commit SHA（保留版本注释）：`actions/checkout`、`actions/setup-node`、`actions/setup-python`、`actions/upload-artifact`、`actions/attest-build-provenance`、`actions/attest`、`Swatinem/rust-cache`、`rustsec/audit-check`、`softprops/action-gh-release`，以及原先引用 `master` 分支的 `dtolnay/rust-toolchain`（固定到 2026-12-22 的 `d915a31d…`）。避免上游标签/分支被改写导致发布工作流被替换。

### 性能基线与测试可复现性
- 补测 v0.13.3 发布件在 260 / 1000 节点下的运行时基线（`docs/performance-baseline-v0.13.3.json`）：稳定期工作集 445.54 / 532.20 MB，较 v0.12.1 分别下降约 4.1 / 8.8 MB；空闲单核 CPU 2.71% / 4.06%。
- 基准文档补充 settle 窗口敏感性说明：4–6 秒 settle 会混入 WebView2 首屏收尾工作，后续基准固定 `-SettleSeconds 10 -IdleSeconds 15` 以稳定比较；同步更新 README 基准命令与 `docs/PERFORMANCE.md`。

## v0.13.3 — 2026-12-22

### 安全：清理 Vite 依赖告警
- 将 Vite 从 `5.4.21` 升级到 `6.4.6`（`@vitejs/plugin-react` 保持 `4.7.0`），一并修复其依赖 `esbuild` 的 10 项 Dependabot 告警（含 1 项 critical、1 项 high、7 项 medium、1 项 low）。
- `npm audit --registry=https://registry.npmjs.org` 结果：0 vulnerabilities；未采纳会引入大版本迁移风险的 Vite 8 / Tailwind 4 / React 19 Dependabot PR。

### P2：首屏按需加载与资源占用
- 将 `NodeDetail`、`DiagnosticsPanel`、`RoutingPanel`、`ConnectionsPanel`、`LogsPanel`、`BackupCenterPanel`、`HistoryPanel`、`GuardPanel`、`CommandPalette`、`OnboardingWizard` 改为 `React.lazy` 动态加载；这些面板仅在打开时下载并解析对应脚本，共享 `Suspense` 加载占位。
- 主入口 JS 从 `404.26 kB`（gzip `123.11 kB`）降至 `248.89 kB`（gzip `76.77 kB`），减少约 **38.4%** 首次解析与常驻内存；各低频面板拆分为 `4.37–37.63 kB` 独立 chunk，`StandalonePanel` 保持原有懒加载。
- 同步更新视觉回归基线至 v0.13.3，并补充性能文档中的已落地项。

## v0.13.2 — 2026-12-22

### 修复：完整包首次启动更早启用内置内核
- `standalone::prepare_runtime_root` 现在在 Tauri `.setup` 阶段直接初始化独立数据目录并触发 `ensure_bundled_cores`，不再等到首次打开独立模式视图或订阅调度器 45 秒后的首次 tick 才启用内置 sing-box / `wintun.dll`。
- 保持原有约束：每个数据目录在进程内仅检查一次、不覆盖用户已有内核；精简包（无内置 `cores/`）仍为空操作。
- 修复 cloud-pc-test 非交互启动观察到的首启未启用问题：v0.13.1 设置 8 秒自动退出时只写出 `settings.json`，原因是首启启用链路依赖延迟初始化；v0.13.2 完整包已在本机与 cloud-pc-test 交互式桌面会话中验证，首次启动即自动写入 sing-box / `wintun.dll` 并正常退出。

### 文档
- 更新 `docs/PERFORMANCE.md`、`README.md`、`README.en.md`、`docs/ARCHITECTURE.md`、`docs/RELEASE.md` 至 v0.13.2。

## v0.13.1 — 2026-12-21

### P2：资源占用优化
- 内核版本探测缓存：`standalone::runtime::core_version` 现在按可执行文件规范路径 + 修改时间/文件大小缓存版本输出，独立模式视图刷新与内核来源列表不再反复启动短命内核子进程；内核安装、更新与回滚后主动清空缓存。
- 完整包内置内核扫描节流：`ensure_bundled_cores` 在同一进程内对每个独立数据目录只检查/启用一次，减少后续 `standalone_root` 刷新时的重复文件系统探测；不会覆盖用户已有内核。

### 文档
- 更新 `docs/PERFORMANCE.md`（记录已落地优化与剩余 P2 方向）、`README.md`、`README.en.md`、`SECURITY.md`、`docs/ARCHITECTURE.md`、`docs/RELEASE.md` 至 v0.13.1。

## v0.13.0 — 2026-12-21

### 完整包与内置内核
- GitHub Release 在精简单 exe（lite）之外新增 Windows x64 完整包 `GateDock-v0.13.0-windows-x64-full.zip`：内置固定版本官方 sing-box `v1.14.10` 与 `wintun.dll` `0.14.1`，附 `licenses/`（GateDock、sing-box、Wintun 许可证、`THIRD_PARTY_NOTICES.md`、`SOURCE_AVAILABILITY.md`）、`BUNDLED_RUNTIME.json` 与 `sbom.cdx.json`；`SHA256SUMS.txt` 同时覆盖 exe 与完整包。
- 完整包首次启动时自动检测并启用内置 sing-box 与 `wintun.dll`（`runtime_sources::ensure_bundled_cores`），不覆盖用户已安装的内核；精简包仍可在线安装、离线导入或从更新检查获取内核。
- 新增 `scripts/build-full-package.ps1` 与 `scripts/bundled-runtime.json`，下载官方压缩包到 `release/.cache` 并校验固定 SHA-256、校验解压后的 `wintun.dll` 哈希后组装；`scripts/release-windows.ps1`、`scripts/generate-sbom.py`、`scripts/verify-release.ps1`、`.github/workflows/release.yml` 同步支持完整包、SBOM bundled 组件与完整包的 provenance / SBOM 证明。

### 内核更新检查与校验规则
- 新增“检查内核更新”：查询 sing-box / Mihomo / Xray 官方 GitHub `releases/latest`，按 `assetTemplate` 匹配 Windows 资产、读取 GitHub Release 资产官方 `digest`（`sha256:...`），与内置清单/已安装版本比较；展示上游版本、发布日期、更新说明、官方摘要校验状态与 Release 链接；结果缓存于 `runtime/update-check.json`（成功 6 小时、错误 5 分钟，可强制刷新）。
- 新增一键“更新到最新版本”：后端重新查询上游后下载；有官方 digest 时严格校验并记录 `verified`；上游无 digest 时需用户明确确认，记录 `unverified`；始终先备份旧内核并支持回滚，内核运行中禁止替换。
- 纠正 `wintun.dll` 许可证描述：实际为 Wintun Prebuilt Binaries License（WireGuard LLC），非 GPL-2.0；同步更新界面、README、`THIRD_PARTY_NOTICES.md` 与相关文档。

### 文档
- 更新 `README.md`、`README.en.md`、`docs/RELEASE.md`、`docs/ARCHITECTURE.md`、`docs/CROSS-PLATFORM.md`（补充完整包/更新检查在 macOS、Android 的复用设想与前置条件）、`docs/PERFORMANCE.md`、`docs/V2RAYN-INTEGRATION.md`、`SECURITY.md`、`THIRD_PARTY_NOTICES.md`。

## v0.12.1 — 2026-12-21

### 发布供应链修复
- 修复 SBOM 缺少 `serialNumber` 导致 `actions/attest-sbom` 校验失败（`Unsupported SBOM format`）：`scripts/generate-sbom.py` 现在基于版本与依赖集合的 SHA-256 生成确定性的 CycloneDX `serialNumber`（`urn:uuid:...`）。
- `release.yml` 的 SBOM 证明步骤改用 `actions/attest@v4`（`sbom-path` 输入），不再使用已弃用的 `actions/attest-sbom@v4`。
- 因 `v0.12.0` 标签受 ruleset 保护不可改写且其 Release workflow 失败于 SBOM 证明步骤，版本号统一升级为 `0.12.1` 并重新发布；`v0.12.0` 标签保留未动。
- 最终发布件实测（`-SettleSeconds 4 -IdleSeconds 15`，原始数据 `docs/performance-baseline-v0.12.1.json`）：260 节点冷启动 859 ms、工作集 444.39 MB、私有内存 486.44 MB、空闲单核 CPU 2.604%；1000 节点暖启动 83 ms、工作集 540.58 MB、私有内存 578.85 MB、空闲单核 CPU 2.812%；发布 exe 20,010,496 字节（SHA-256 `5104914bff4b253109799d144a46e19c56fb1a88af369f8d6e381a8ac0dc7af9`）。

## v0.12.0 — 2026-12-21

### P0：依赖与仓库治理
- 合并已通过的 Dependabot PR：`base64` 0.23.1、`actions/upload-artifact` v7、`postcss` 8.5.35、`typescript` 7.0.2、`serde` 1.0.230、`actions/checkout` v7、`cookie` 0.18.4、`serde_json` 1.0.157、`actions/setup-python` v7、`actions/setup-node` v7。
- 启用 `main` 分支保护（必需 `build-and-test`、PR 合并、管理员受限、禁止强推/删除）与 `v*` 标签 ruleset（禁止更新/删除/强推）；开启 Dependabot 安全更新、漏洞告警、Secret Scanning 与 Push Protection。
- 仍开放的高风险大版本依赖 PR（Tailwind CSS 4、React 19、Vite 8 / esbuild、`rusqlite` 0.41、`windows-sys` 0.61）因需要上游插件适配或存在合并冲突，保留待专项适配，不强行合并。

### P0：发布供应链加固
- `release.yml` 增加 `id-token` / `attestations` 权限，使用 `actions/attest-build-provenance` 与 `actions/attest-sbom` 为 exe、`SHA256SUMS.txt` 与 `sbom.cdx.json` 生成 GitHub 构建来源与 SBOM 证明。
- 新增 `scripts/verify-release.ps1`：校验资产 SHA-256 与 `SHA256SUMS.txt`、报告 Authenticode 状态、可选 `-RequireSignature`，并调用 `gh attestation verify`。
- `docs/RELEASE.md` 修正签名 Secrets 说明（`WINDOWS_CERT_PFX_BASE64`、`WINDOWS_CERT_PASSWORD`、可选 `WINDOWS_TIMESTAMP_URL`）并记录构建来源证明、验证流程与仓库安全控制已知限制。

### P1：独立内核管理器收口
- 官方内核来源支持镜像前缀或 `{url}` 模板重写下载地址，并新增离线 `.zip` 导入（`standalone_import_runtime_archive`：复制临时副本后做 SHA-256 校验与原子安装，不改动用户原文件）。
- 新增 `RuntimeSourcesCard`：在独立内核“设置与内核”中展示官方清单、已安装/版本匹配/备份状态、许可标签，提供安装/更新、离线导入、回滚、镜像地址输入与 `wintun.dll` 许可及本地检测状态（许可描述在 v0.13.0 纠正为 Wintun Prebuilt Binaries License）。
- 新增镜像 URL 重写与离线导入校验 Rust 单测；`runtimeMirrorUrl` 通过前端 `localStorage` 保存。

### P1：跨平台 platform 抽象层
- 新增 `src-tauri/src/platform.rs`：统一进程探测、TUN 适配器检测、开机自启、系统代理查询、打开目录与 `curl` 程序选择；Windows 保持原生 Win32 API，非 Windows 提供 macOS/Linux 实现（macOS LaunchAgent、XDG autostart、`scutil --proxy` 等）。
- 非 Windows 下正式接管写入路径返回清晰的“仅支持 Windows / 请先使用隔离模式”错误；移除运行中 v2rayN 目录探测的 PowerShell 依赖。
- `.github/workflows/ci.yml` 新增 `macos-cross-platform` job（`macos-latest`：前端单测/构建 + `cargo check --locked --features tauri/custom-protocol`）。
- 更新 `docs/CROSS-PLATFORM.md`、`docs/ARCHITECTURE.md` 的实装状态与后续 macOS/Android 路线。

### P1/P2：测试可复现性与性能基线
- `scripts/make-v2rayn-fixture.py` 支持 `--nodes N`（1–10000），按节点数生成确定性的分组/订阅与延迟数据，可复现 260 / 1000 节点夹具。
- 新增 `scripts/benchmark-runtime.ps1`：使用 `GATEDOCK_CONFIG_DIR` 隔离配置目录、`GATEDOCK_AUTO_EXIT_MS` 自动退出，记录 260 / 1000 节点下冷启动到主窗口耗时、readyMs、GateDock + WebView2 进程树工作集/私有内存、空闲 CPU 时间/百分比、exe 大小与 SHA-256，输出 JSON。
- Rust 新增 `GATEDOCK_CONFIG_DIR` 隔离配置目录与 `GATEDOCK_AUTO_EXIT_MS` 退出钩子，并将各模块 `app_config_dir` 统一改为 `crate::app_config_dir(&app)`。
- 性能基线与后续继续挖掘项见 `docs/PERFORMANCE.md` 与 `docs/performance-baseline-v0.12.1.json`。初测（临时构建，`-SettleSeconds 4 -IdleSeconds 15`）：260 节点冷启动 763 ms、工作集 445.89 MB、私有内存 491.45 MB、空闲单核 CPU 2.917%；1000 节点冷启动 134 ms（暖启动）、工作集 528.73 MB、私有内存 576.67 MB、空闲单核 CPU 3.750%；发布 exe 20,011,008 字节。该文件在 v0.12.1 中重命名并替换为最终发布件实测数据。
- 验证结果：Rust 测试 **32 passed / 0 failed**（含 2 个新增测试）、前端单测 **17/17**、设计检查 0 error / 0 warning、视觉回归 10/10（基线已更新）、发布卫生扫描 117 文件通过。

### P2：首启向导与开源展示
- 新增 `OnboardingWizard` 三步首启向导（选择数据来源、校验与启动、本地优先与回滚），只在 Tauri 首次启动显示一次（`localStorage: gatedock-onboarding-v1`），支持跳过；浏览器预览不显示，可用 `?onboarding=1` 预览。
- 新增英文 README `README.en.md`，中英文 README 互链；补充功能亮点、FAQ、截图与 `docs/assets/` 截图；新增 `scripts/capture-readme-screenshots.mjs`（`npm run screenshots:readme`）从预览模式生成截图。
- 版本号统一升级至 `0.12.0`；更新 `SECURITY.md`、`THIRD_PARTY_NOTICES.md`、`ARCHITECTURE.md`、`RELEASE.md` 等文档。

## v0.11.1 — 2026-12-21

### 正式定名 GateDock 与迁移收尾
- **产品更名 GateDock**：应用标识改为 `com.gatedock.app`（避免 Windows 上 `.desktop` 结尾的数据目录触发 WebView2 初始化崩溃），窗口标题、托盘、通知、单实例互斥名、自启注册表项（`GateDock`）、导出文件名、URL 探测 User-Agent 与体检/历史报告标题统一新品牌；应用图标沿用现有资源。
- **旧数据自动迁移**：首次启动若新配置目录不存在/为空，会优先从 `%APPDATA%\com.exitproxy.app`（临时过渡名称）复制旧设置、历史 DB、守护与独立模式数据，不存在时再回退到 `%APPDATA%\com.v2rayn.webui`；旧目录保留用于回退。自启同时兼容旧键 `ExitProxy` 与 `V2rayN-WebUI`，并在启用/关闭时清理。
- **仓库与发布产物**：本地仓库与 GitHub 仓库统一为 `GateDock`，Release 资产与校验文件名同步更名；移除旧品牌发布产物与桌面快捷方式。
- **版本升级**：版本号统一升级至 `0.11.1`；Rust 测试新增旧数据目录候选优先级用例，共 **30 passed / 0 failed**；前端单测 17 项、设计检查 0 error / 0 warning、视觉回归 10/10（基线已更新并复跑 0.000% 差异）、发布卫生扫描通过。

## v0.11.0 — 2026-12-20

### P0：开源前许可证与仓库卫生
- **许可证**：项目以 GPL-3.0-only 发布（新增 `LICENSE`、`THIRD_PARTY_NOTICES.md`）；README 增补非官方关联声明与上游第三方说明。
- **个人路径清理**：预览 mock、测试夹具与文档中的个人目录/用户名改为占位符或环境变量 `GATEDOCK_TEST_V2RAYN_DIR`。
- **仓库整理**：产品源码迁移至干净仓库目录，排除构建产物、备份、日志与测试包。

### P1：发布工程与安全加固
- 新增 `.github/workflows/ci.yml`、`release.yml`、Issue/PR 模板、`dependabot.yml`、`CONTRIBUTING.md`、`SECURITY.md`、`CODE_OF_CONDUCT.md`、`.gitignore`、`.gitattributes`、`.editorconfig`。
- 新增本地 `scripts/release-windows.ps1`（构建、测试、SHA-256 校验和与可选 Authenticode 签名）及 `scripts/check-release.ps1`（个人路径与敏感信息扫描）。
- **CSP 收紧**：生产环境 `script-src 'self'`、`object-src 'none'`、`frame-ancestors 'none'`；主题初始化脚本从 `index.html` 内联迁移到 `src/theme-boot.ts`。
- **插件面收敛**：移除未使用的 `tauri-plugin-fs` / `tauri-plugin-shell`（Rust 与 npm 依赖、初始化代码）。
- 文档新增架构、发布、安全、v2rayN 集成评估、跨平台与性能优化说明。

### P2：性能与资源占用优化
- **原生 Win32 探测**：进程检测改用 Toolhelp 快照、TUN 网卡检测改用 IP Helper `GetIfTable2`，不再为健康巡检/托盘状态拉起 `tasklist.exe` / `ipconfig.exe` 子进程。
- **托盘轻量查询**：`update_tray_status` 改为按主键单行查询活动节点备注，不再每 45 秒加载全量节点与扩展表。
- **Dashboard 解析优化**：`ProtoExtra` / `TransportExtra` 每节点各解析一次（原 4 次），去除扩展对象整体克隆。
- **自适应轮询**：配置监视在窗口隐藏到托盘后由 450ms 降为 1800ms。
- **构建优化**：Cargo release 配置为 `lto = false`、`codegen-units = 16`、`strip = true`（保持本地/CI 构建速度并剥离符号）；移除未用插件后发布 exe 实测 19,702,784 字节，较 v0.10.0 的 21,782,016 字节减少约 9.5%。
- 版本号统一升级至 `0.11.0`；Rust 测试新增旧数据目录递归复制用例，共 **24 passed / 0 failed**；前端单测 17 项、设计检查 0 error / 0 warning、视觉回归 10/10（差异 0.000%）、发布卫生扫描通过。

### 发布收尾（2026-12-21）
- **实机冒烟修复**：确认以 `.desktop` 结尾的应用标识会触发 WebView2 初始化崩溃，最终固定在 `.app` 后缀命名并同步文档/预览 mock；`running_v2rayn_dir` 改为原生 Toolhelp + `QueryFullProcessImageNameW` 读取正在运行的 `v2rayN.exe` 路径，不再依赖个人路径配置或 PowerShell 子进程。
- **测试可复现性与供应链**：新增 `.nvmrc`（Node 22.23.2）、`rust-toolchain.toml`（Rust 1.97.1）、`scripts/make-v2rayn-fixture.py`（隐私安全的最小 v2rayN 7.x 夹具）、`scripts/generate-sbom.py`（CycloneDX 1.5 SBOM）；CI/发布工作流锁定工具链、生成并向 Release 附带 SBOM，新增报告性质的 `npm audit` / `cargo audit` 任务；Rust 测试在夹具下覆盖路由/导入等集成用例。
- **独立内核来源清单**：新增 `src-tauri/runtime-sources.json` 与 `src-tauri/src/standalone/runtime_sources.rs`，内置 sing-box / Xray-core / Mihomo 官方版本、URL 与 SHA-256；支持下载校验、原子替换、最近 3 份备份、回滚与 `runtime/installed-sources.json` 记录，新增 `standalone_runtime_sources` / `standalone_install_runtime_source` / `standalone_rollback_runtime_source` 命令，并在 `StandaloneView.runtimeSources` 暴露状态。
- **性能继续优化**：配置监视改为 Windows 原生目录变更通知事件驱动（350ms 防抖，非 Windows 保留低频轮询）；新增 `RuntimeStatusSnapshot` 合并托盘刷新与健康巡检的配置/进程/端口/TUN/系统代理读取，异常时仅复测一次。
- **未签名发布说明**：README 与 `docs/RELEASE.md` 增补未签名构建、SmartScreen 提示、SHA-256 校验与签名 Secrets 配置说明；文档同步记录跨平台路线。

## v0.10.0 — 2026-12-20

### 新增（路由解释、连接批量处置、节点筛选预设、守护维护与回滚、诊断 2.0 与性能优化）
- **路由命中解释器与连接跳转**：路由诊断结果新增「目标 → 命中规则 → 最终出口」链路视图，代理出口显示当前活动节点，支持一键复制诊断结论；活动连接行新增「解释路由」按钮，直接打开路由面板并预填目标与端口自动诊断。
- **连接聚合与批量处置**：活动连接支持「列表 / 按域名 / 按进程 / 按链路」四种视图与可折叠分组（显示连接数、上下行合计）；支持单条/全选/按组勾选，批量复制目标与二次确认批量关闭；新增复制完整连接信息。
- **节点筛选语法与保存视图**：搜索框支持 `delay<150` / `delay>=200`、`proto:`、`group:`、`fav:1` / `is:fav`、`port:`、`addr:` 与普通关键词组合；支持保存最多 12 个筛选预设（含搜索语法、协议、收藏筛选与排序），存入 `localStorage` 并可选择/删除。
- **健康守护维护窗口与一键回滚**：守护面板新增「维护窗口」（暂停 30 分钟 / 2 小时 / 结束维护），期间暂停自动探测与切换并显示剩余时间与状态，仍可手动检测；自动切换会记录切换前节点 ID，支持二次确认一键回滚到切换前节点并写入事件与通知（新增 `guard_set_maintenance`、`guard_rollback_last_switch` 命令）。
- **诊断中心 2.0**：一键体检新增健康分级头部（通过率与异常/提醒/通过占比条）、「优先处理」P0/P1 清单、全部/待处理/已通过筛选、关联面板快捷入口（连接/路由/日志），以及隐藏用户名与 IP 的「复制脱敏诊断包」。
- **历史统计与故障时间线**：历史统计新增「复制简报」、「导出 CSV / JSON」（新增 `export_history_file` 命令）、可用率时间线条（100% / 80–99% / <80% / 无样本）与故障时段合并时间线（核心降级/中断与节点测速失败）。
- **性能与资源占用**：流量条改为内部轻量轮询 `get_traffic_snapshot(includeConnections=false)`，后端不再构造、排序与序列化连接明细，停止每 3 秒重渲染整个 App；`NodeCard` / `NodeTableRow` 使用 `memo` 减少无关重渲染；节点搜索使用 `useDeferredValue` 与预计算分组映射。
- **版本**：版本号统一升级至 `0.10.0`；前端单测增至 17 项，`check-design.py` 0 error / 0 warning。

## v0.9.0 — 2026-12-19

### 新增（导航收敛、双密度节点列表、详情 Tab 与 UI 精修）
- **顶栏与导航收敛**：第一行改为「品牌与状态 + 目录/搜索/刷新/主题 + 主导航」两行结构；一级入口为「节点」「流量」「规则」「工具」「更多」。工具菜单收纳一键体检、活动连接、运行日志、独立内核；更多菜单收纳配置目录（单行省略 + 复制 / 更换）、健康守护、历史统计、备份与恢复、开机自启、打开配置目录与主题三态选择。顶栏按钮由原有约 10 个收敛至 3 个高频按钮；新增「主模式 · v2rayN / 独立内核 · 接管中」模式徽标，点击直达独立内核面板切换。500 / 320 顶栏高度由约 150px 收敛至 86 / 82px。
- **节点列表双密度视图**：新增「卡片 / 紧凑」切换并持久化到 `v2rayn-node-prefs` 的 `layout` 字段（默认卡片）；紧凑表格展示节点（名称 + 协议 + 端点）、延迟、当前、收藏与测速操作，行高 44px、数值右对齐并保持等宽数字；节点数 ≥ 120 时使用新的 `VirtualNodeTable.tsx` 虚拟列表（按固定行高只渲染视口附近行，支持分组与平铺）；工具条在滚动节点列表时吸附于顶栏下方。
- **多选与批量操作**：卡片与紧凑行均新增勾选框，工具条在选择后显示「已选 N 个 / 全选当前 / 批量测速 / 批量收藏 / 取消选择」；批量测速复用并发与停止逻辑并在工具条显示进度条（`role="progressbar"`），批量收藏一次性写入收藏集合；取消筛选或分组折叠后自动清理不可见的选中项。
- **节点详情抽屉 Tab 化**：抽屉拆分为「概览 / 测速 / 配置」三个 Tab；概览页为首屏 KPI（当前延迟、历史平均、历史最低）、属性摘要、复制信息与快捷跳转；测速页内置「节点延迟 / 特定网址响应」子 Tab；配置页集中展示连接参数；底部操作区固定（内容超长时自身滚动），避免 320px 下长距离滚屏。
- **首页首屏重排**：当前活动节点主卡强化运行/离线边框层级，新增「切换节点」（打开快捷面板）按钮与空态入口；移动端将 4 个统计卡折叠为「统计与运行环境（4 项）」展开条，流量趋势图降为次级；统计卡与普通节点卡边框弱化，活动节点（绿色侧条）、异常节点（红色侧条）与选中态（强调色）层级更清晰。
- **UI 精修与可访问性**：新增「跟随系统」主题状态（`src/theme-pref.ts`，`v2rayn-theme-pref` 持久化，顶栏主题按钮三态循环，预览 `?theme=` 仍可强制）；主题切换、菜单展开、Tab 切换、进度条带轻量过渡并尊重 `prefers-reduced-motion`；新增控件统一 `focus-visible` 轮廓；触屏（`pointer: coarse`）下按钮、导航、Tab、勾选框提升至约 36–44px 命中区；浅色次级文字与 accent 在 accent-soft 上的对比度经计算均 ≥ 4.5:1（accent 文本采用 `color-mix(accent 80%, text)`，深色次级表格文字改用 `--text-dim`）。
- **视觉回归**：新增 `scripts/visual-regression.mjs`（`npm run test:visual`），使用 `playwright-core` 对预览 mock 固定时间与 reduced-motion，覆盖 500×766 / 320×568 × 明暗主题的首页、紧凑表格多选（吸顶工具条）与 500/320 浅色详情抽屉共 10 张基线；逐像素对比（通道容差 16/255，允许差异像素占比 0.15%），失败时输出实际截图与红色差异图到 `tests/visual/artifacts/`。
- **测试**：前端单测新增主题三态与节点列表密度解析用例，共 13 项通过；`check-design.py` 0 error / 0 warning；Rust 侧无逻辑改动（保持 23 项通过）。

### 版本
- 版本号统一升级至 `0.9.0`。

## v0.8.6 — 2026-12-19

### 新增（大列表性能与易用性优化）
- **节点列表虚拟滚动**：平铺与分组节点列表在单屏节点数达到 120 个时自动切换为虚拟网格（`VirtualNodeGrid.tsx`），按容器宽度计算列数、仅渲染视口附近的行并动态测量行高，节点列表副标题显示「虚拟滚动」提示；较小时仍使用原有 CSS Grid，无额外开销。
- **延迟批测取消与并发配置**：节点批测新增并发数下拉（1–8，默认 3，测试中禁用），运行时显示「停止测速」/分组内「停止测速」按钮；停止后等待在途请求返回并提示已完成数量，不再继续派发后续节点。预览 mock 节点测速改为 120–260ms 异步返回，便于验证进度与停止。
- **偏好持久化**：分组/平铺视图、排序方式、折叠的订阅分组与节点批测并发数保存到 `localStorage`（`v2rayn-node-prefs`）；URL 批测的并发数、超时与重试次数保存到 `v2rayn-url-batch-prefs`，并校验损坏数据与数值范围。
- **预览压测入口**：预览模式支持 `?preview=1&nodes=260` 动态追加「压测订阅」分组节点（上限 320），可同时验证平铺与分组下的虚拟滚动、批测进度和停止操作。
- **测试**：新增 `src/node-prefs.ts` 纯函数与 `tests/frontend.test.ts` 3 项用例（偏好解析/范围校正、URL 批测偏好校验、虚拟网格列数与可视行范围计算），前端单测增至 12 项；Rust 侧无逻辑改动（保持 23 项通过）。

### 版本
- 版本号统一升级至 `0.8.6`。

## v0.8.5 — 2026-12-19

### 新增（可选健康守护与自动回退）
- **默认关闭的后台健康守护**：新增「健康守护」面板（顶栏「守护」按钮与 Ctrl+K「打开健康守护」入口），默认 `enabled=false`，不探测、不切换、不产生后台写入。开启后后台线程按设定间隔探测当前活动节点（默认 `https://www.gstatic.com/generate_204`、30 秒、连续 2 次失败触发、单次超时 8 秒、切换冷却 5 分钟），探测网址仅接受 `http://` / `https://`，检测间隔 10–600 秒、阈值 1–10、冷却 30–86400 秒、超时 3–30 秒在后端归一化校验。
- **顺序回退与冷却**：达到连续失败阈值且不在冷却期时，按「回退顺序」逐个探测最多 8 个备用节点（自动跳过当前活动节点），命中首个健康节点后通过既有 `switch_active_node_blocking` 流程先备份再切换；切换或全部失败后进入冷却并记录原因，v2rayN 未运行或端口不可用时自动暂停并提示。所有节点切换统一经 `SWITCH_NODE_LOCK` 串行化，切换成功发送 `guard-switched` 事件与托盘通知。
- **可视化管理与事件**：面板包含概览指标卡（当前活动节点、当前状态、最近探测、累计切换与探测可用率、冷却剩余、核心与端口状态）、探测与回退规则表单（脏状态提示、网址校验、按钮防重入）、备用节点选择与排序（搜索、当前活动节点禁用、上移/下移/移除、最多 8 个）以及最近 80 条守护事件（探测成功/失败、自动切换、无候选、恢复、暂停/启用等，二次确认清空）；支持「立即检测」（守护关闭时只探测不切换，开启且达到阈值时按规则回退）与每 4 秒静默刷新（不覆盖未保存草稿）。
- **后端与测试**：新增 `main_guard.rs` 模块与 `get_guard_view`、`update_guard_settings`、`guard_run_check_now`、`guard_clear_events` 四个 Tauri 命令；设置保存至 `%APPDATA%\com.v2rayn.webui\guard-settings.json`，运行态与事件保存至 `guard-state.json`（事件上限 80 条，最新在前）。Rust 单测增至 23 项（新增守护默认关闭与设置归一化、守护状态/事件持久化与 `compute_phase` 覆盖率测试）；前端新增 `src/guard.ts` 纯函数与 `GuardPanel.tsx`，前端单测增至 9 项。
- **预览样例与样式**：预览 mock 支持启用守护、自动填充 3 个备用节点与一次 HK → home 切换样本事件、立即检测与二次确认清空；新增健康守护样式全部使用设计 token / color-mix，适配 500 / 320 视口与双主题，并补充通用弹窗标题均衡换行与底部按钮间距。

### 版本
- 版本号统一升级至 `0.8.5`。

## v0.8.4 — 2026-12-19

### 新增（主模式活动连接管控增强）
- **单连接关闭**：活动连接列表每条记录新增「关闭」按钮，首次点击进入「确认关闭」二次确认（4 秒内有效），确认后调用 Clash API `DELETE /connections/{id}` 仅关闭该条连接，成功后立即从列表移除并刷新快照；连接 ID 会做路径编码与非法字符校验，缺少 ID 或核心 API 不可用时禁用/提示失败原因。
- **暂停自动刷新**：底栏新增「暂停刷新 / 继续刷新」开关，暂停后保留当前连接快照并跳过 2.5 秒轮询，面板内显示暂停提示；手动「立即刷新」仍可使用并更新为最新快照。
- **按进程 / 规则 / 链路筛选**：连接工具栏新增进程、规则、链路三个下拉筛选器，与关键词搜索组合生效；关键词搜索同步覆盖进程路径，显示匹配数量与一键清空筛选。
- **按应用流量统计**：Top 排行新增「Top 应用」卡片，按进程聚合当前活动连接的连接数、上下行与累计流量、占比；连接列表同步展示进程名。
- **后端与测试**：`ConnectionInfo` 增加 `process` 字段（读取 Clash metadata `process` / `processPath`）；新增 `close_connection` Tauri 命令与纯 TCP HTTP DELETE 实现；抽出前端纯函数 `src/connections.ts`（进程名解析、组合筛选、应用流量聚合、筛选项收集），前端单测增至 7 项，Rust 单测增至 21 项（新增 DELETE 请求路径/编码与参数校验、进程解析覆盖）。
- **预览样例与样式**：预览 mock 为 6 条连接补充进程路径（Chrome / VS Code / Firefox / Telegram / svchost），支持关闭连接后从样例快照移除；排行区在宽屏为三列卡片，工具栏筛选器与底栏按钮适配 1280 / 500 / 320 视口及双主题。

### 版本
- 版本号统一升级至 `0.8.4`。

## v0.8.3 — 2026-12-19

### 新增（可选本地 SQLite 历史统计）
- **可选本地记录，默认关闭**：新增「历史统计」面板（顶栏「历史」入口与 Ctrl+K 命令面板入口），默认保持原有内存模式（最近 60 次节点测速 + 5 分钟流量曲线），不创建数据库、不写入磁盘；手动开启后才会在应用配置目录创建 `history.db` 与 `history-settings.json`，数据仅保存在本机、不上传。
- **采样与保留**：后台线程约每 30 秒读取一次活动核心的 Clash API 流量快照并按 30 秒桶写入 `traffic_samples`（含不可用样本）；每次节点测速返回后写入 `latency_samples`（节点 ID / 名称 / 延迟 / 成败 / 时间），主模式测速才会记录，不与独立内核混入。支持 3 / 7 / 14 / 30 天（后端上限 90 天）保留期限并在写入与切换时清理过期样本；关闭开关保留已有历史，清空历史需二次确认且不改变开关状态。
- **24 小时 / 7 天统计**：支持 24 小时（1 小时桶，24 点）与 7 天（6 小时桶，28 点）窗口及按节点筛选；展示节点延迟可用率、核心可用率、上下行估算流量（按 30 秒采样估算）、最新速率、平均 / 最低 / 最高延迟、时段流量趋势与平均延迟趋势图、节点延迟明细列表（可按行点击筛选）。若保留期限短于所选窗口会明确提示仅覆盖保留期内数据。
- **后端与测试**：新增 `main_history.rs` 模块，注册 `get_history_settings`、`update_history_settings`、`clear_history`、`get_history_stats` 四个 Tauri 命令；`test_node_delay` 在测速完成后按设置写入结果。Rust 单测增至 20 项，新增覆盖默认关闭不建库、启用后写入与聚合、节点筛选、24h/7d 分桶、保留期清理与清空保留设置。
- **预览样例与响应式**：预览 mock 支持历史设置启停、清空与 24h/7d 演示数据（开启后可见完整图表）；新增历史面板样式全部使用设计 token / color-mix，适配 1280 / 500 / 320 视口与双主题，并压缩窄屏顶栏按钮间距以容纳新增入口。

### 版本
- 版本号统一升级至 `0.8.3`。

## v0.8.2 — 2026-12-19

### 新增（主模式统一备份与恢复中心）
- **统一备份清单**：顶栏新增「备份」入口与 Ctrl+K 命令面板入口，打开「备份与恢复中心」；同时扫描主模式 `guiConfigs` 下的 `guiNDB.db.bak-webui-*`、`guiNConfig.json.bak-webui-*`，以及独立内核目录的 `store.json.bak-webui-*` 和 `takeover-backup.json` 接管快照，展示来源、类型、大小、修改时间与是否可恢复，支持按主模式 / 独立内核筛选。
- **差异预览**：JSON 配置按字段级对比（显示当前值 → 备份值、新增与移除字段，最多 220 行并提示截断）；`guiNDB.db` 按 SQLite 表对比行数变化与内容指纹（能识别行数不变但内容不同，并区分备份新增 / 备份移除 / 同数异内容）；接管快照以只读方式展示创建时间、接管前 v2rayN 状态、节点 / 订阅 / 路由 / 策略组数量与系统代理信息。
- **安全恢复**：恢复前校验备份内容（JSON 可解析、SQLite `quick_check` 通过）；主模式恢复前先把当前文件另存为 `*.bak-webui-*` 安全备份，若 v2rayN 正在运行则优雅关闭、覆盖后自动重启，失败时自动回滚；独立内核 store 恢复复用带操作锁与接管保护的保存流程，正式接管模式中禁止覆盖 store 备份，并明确提示接管快照需在独立内核中执行「回滚接管」。
- **后端与测试**：新增 `main_backups.rs` 模块与 `get_backup_center`、`preview_backup_diff`、`restore_backup_entry` 三个 Tauri 命令；独立内核抽出统一恢复函数并保留原有备份恢复入口。Rust 单测增至 19 项，新增覆盖统一列表、JSON 字段差异、SQLite 表内容指纹差异、接管快照预览、非法路径/不可恢复项拦截、主模式恢复安全备份与独立内核 store 恢复。
- **预览样例**：预览 mock 提供 5 个跨主模式 / 独立内核备份样例与差异化模拟，支持直接体验筛选、差异预览与恢复反馈。

### 版本
- 版本号统一升级至 `0.8.2`。

## v0.8.1 — 2026-12-19

### 新增（主模式路由命中诊断与规则体检）
- **路由命中诊断**：主模式路由面板新增「命中诊断」卡片，输入域名、完整网址或 IP（可选端口、TCP/UDP、进程）即可按当前规则顺序预演命中结果，展示最终出口（直连 / 代理 / 阻断或默认出站）、命中的规则序号与备注、匹配依据（`domain:`、`full:`、`keyword:`、`regexp:`、CIDR、端口、网络、进程）以及已评估/跳过数量。
- **保守跳过与说明**：对依赖 `geosite:` / `geoip:`、需要 DNS 解析才能判断的 IP 规则，以及缺少端口 / 网络 / 进程条件的规则，不伪造命中结论，而是计入跳过数并提示实际内核运行时可能提前命中。
- **规则体检**：加载路由规则时自动检测启用规则中的重复项、不同出站的冲突与被前置宽规则完全覆盖的条目，以及无条件全匹配规则导致后续规则不可达的情况；区分「冲突 / 不可达」警告与「重复」提示，并在对应规则条目上显示徽标。
- **后端与测试**：新增独立的 `main_routing_diag.rs` 模块（目标解析、域名/关键词/正则/CIDR/端口/网络/进程匹配、冲突检测与规则排序），提供 `diagnose_routing` Tauri 命令；`RoutingView` 增加 `issues` 字段。Rust 单测增至 18 项，覆盖命中诊断、默认出站、Geo/高级条件跳过、URL/端口解析、重复/冲突/不可达检测与条件不相交不误报。
- **预览样例**：预览 mock 扩充为 4 条规则并内置一条冲突样例，支持模拟 `diagnose_routing`，用于验证双主题与三个视口布局。

### 版本
- 版本号统一升级至 `0.8.1`。

## v0.8.0 — 2026-12-19

### 优化（架构拆分与测试基线）
- **Rust 后端按领域拆分**：`standalone.rs`（原约 6,989 行）拆为 `standalone/` 目录下的 `mod.rs`（模型与存储）、`config.rs`（三内核配置生成与校验）、`parser.rs`（分享链接/订阅/Clash YAML 解析与导入导出）、`runtime.rs`（内核生命周期、状态视图、Clash API、运行快照与备份）、`takeover.rs`（系统代理与接管回滚）、`commands.rs`（Tauri 命令与更新调度）、`selftest.rs`、`tests.rs`；`main.rs`（原约 4,632 行）拆出 `main_probe.rs`、`main_routing.rs`、`main_tests.rs`，主文件降至约 2,700 行。
- **独立内核前端拆分为控制器与标签组件**：`StandalonePanel.tsx` 由约 2,627 行降至约 150 行外壳；状态、副作用与命令调用集中到 `useStandaloneController.ts`，八个标签页拆分为 `src/components/standalone/*Tab.tsx`，纯函数抽到 `helpers.ts`。
- **可测试的纯逻辑抽取**：主模式节点订阅分组抽为 `src/node-groups.ts`（`buildNodeGroupSections`），独立内核表单/标签/策略组过滤等纯函数抽为 `standalone/helpers.ts`，界面与行为不变。
- **前端单元测试运行器**：新增 `npm run test:unit`（`scripts/run-unit-tests.mjs`，基于 esbuild 打包与 Node 内置 `node:test`，未新增依赖），首批 6 个用例覆盖订阅分组排序与历史/未分组归桶、策略组批测过滤嵌套组与 DIRECT/REJECT 等伪成员、延迟标签与状态样式、表单辅助函数等；Rust 既有单元测试保留并继续可运行。

### 版本
- 版本号统一升级至 `0.8.0`。

## v0.7.9 — 2026-12-19

### 新增（节点订阅分组与策略组批量测速）
- **主节点列表按订阅分组**：读取 v2rayN `SubItem` 订阅表，按节点的 `Subid` 归入对应订阅分组，保留订阅排序；未知订阅归入「历史订阅」，未绑定订阅归入「未分组」；分组视图内沿用搜索、协议/收藏筛选、排序与收藏操作。
- **分组折叠与摘要**：分组头显示节点数、已测数、最低延迟与实时批测进度，支持折叠/展开；标题区新增「已分组 / 分组」切换按钮，可随时回到平铺网格。
- **测速本组**：每个订阅分组提供独立的「测速本组」按钮，复用现有节点延迟测速流程并发 3 批测，与「测速当前列表」共享防重入保护与进度提示。
- **Clash 策略组批量测速**：独立内核的策略组卡片新增「测速本组」按钮，自动过滤嵌套策略组与 DIRECT / REJECT / REJECT-DROP / PASS / COMPATIBLE 等伪成员，对代理成员并发 3 调用 Clash API 测延迟；测速期间显示完成进度与失败数，禁用切换/其它测速操作，结束后保留最近一次「成功 / 失败」摘要。
- **成员结果覆盖**：策略组当前成员标签、成员 chip（成功毫秒 / 失败红态）与成员下拉项统一展示本次实测结果。
- **预览样例与样式**：预览 mock 扩充为 5 个独立节点、2 个策略组（含嵌套策略组与一个固定失败节点）及异步延迟模拟；新增分组头、分组切换、失败 chip、策略组操作按钮样式与响应式适配，沿用设计 token。

### 版本
- 版本号统一升级至 `0.7.9`。

## v0.7.8 — 2026-12-18

### 新增（流量趋势与排行）
- **流量时间序列**：首页实时流量卡片升级为双曲线面积图（下行蓝色、上行琥珀色），支持 60 秒 / 5 分钟窗口切换；纵轴按当前窗口峰值自动取整，横轴显示采样时钟，鼠标悬停可查看对应时刻的上下行速率。
- **采样与边界**：每 3 秒采样一次，内存保留最近 5 分钟最多 106 个样本；刚启动不足窗口时长时按已采集区间展示，样本不足 2 个时显示“正在积累流量样本”空态。
- **Top 域名排行**：活动连接面板新增流量排行，按域名聚合活动连接的累计上下行流量，展示 Top 5、连接数、占比与比例条；当前快照连接数被截断时明确提示返回数量。
- **Top 连接排行**：按单条连接累计流量展示 Top 5，显示目标域名/IP、链路、占比与比例条，窄屏自动堆叠为单列。
- **预览数据**：预览 mock 扩充到 6 条活动连接（含同域名的多条连接）用于验证域名聚合排行。

### 版本
- 版本号统一升级至 `0.7.8`。

## v0.7.7 — 2026-12-18

### 新增（全局快捷命令面板）
- **Ctrl+K 快捷面板**：顶栏新增「搜索 Ctrl K」入口，支持全局快捷键 `Ctrl+K` / `Cmd+K` 呼出或收起；打开后自动聚焦搜索框，Esc、关闭按钮或点击遮罩均可关闭。
- **统一搜索**：可同时搜索节点（名称、协议、地址、端口、SNI）、路由规则（备注、出口、域名、IP、端口、进程）以及面板与快捷操作（体检、路由、活动连接、日志、独立内核、刷新、主题、配置目录、开机自启）。
- **键盘导航**：方向键循环选择结果并自动滚动到可见区域，Enter 执行当前项，`Ctrl+Enter` 可对选中节点直接触发切换确认；节点行保留「切换」按钮，当前活动节点显示「当前活动」标记。
- **上下文跳转**：选择节点直接打开节点详情抽屉；选择路由规则打开路由面板；加载路由规则失败时仍可打开路由面板并显示错误提示。
- **响应式与预览**：320px 视口下页脚精简为快捷键提示、节点切换按钮保持可点；预览模式沿用 mock 路由规则与切换命令，可完整验收。

### 版本
- 版本号统一升级至 `0.7.7`。

## v0.7.6 — 2026-12-18

### 新增（新协议测速与 URL 探测诊断化）
- **新协议测速**：主界面延迟实测与特定网址响应测试在原有 Xray 协议（VLESS / VMess / Trojan / Shadowsocks）之外，新增 Hysteria2 / TUIC v5 / AnyTLS 支持，通过临时 sing-box 配置与独立端口完成探测；TUIC 补齐读取 v2rayN 的 `Username`（UUID）字段。
- **URL 探测诊断**：单次探测与批测结果新增 DNS、TCP、TLS、首字节等待、内容下载五个阶段耗时，以及最终地址、远端 IP、重定向次数、下载大小与尝试次数。
- **批测控制**：支持选择批测范围（全部节点 / 当前筛选 / 收藏节点）、并发数（1–5）、单次超时（5–30 秒）与失败重试次数（0–2 次）；批测完成后可一键重试失败或未完成的节点。
- **结果导出**：支持将当前批测列表导出为 CSV 或 JSON 文件到系统下载目录（UTF-8 BOM，CSV 字段做转义与公式前缀防护）。
- **批测表格增强**：新增正常 / 异常 / 失败筛选、行内展开诊断详情（阶段耗时条与元信息），保留排序、点击节点切换详情与整表文本复制。

### 优化（响应式与预览）
- 批测参数区在窄屏自动切换为 2×2 布局，阶段耗时在 320px 视口下采用 3 列换行，保持无横向滚动。
- `preview-mock.ts` 补充诊断字段模拟与导出命令模拟，便于在 Polypane 中验收。
- 新增样式全部使用设计 token / `color-mix`。

### 版本
- 版本号统一升级至 `0.7.6`。

## v0.7.5 — 2026-12-18

### 新增（URL 响应批量测试与结果增强）
- **全部节点 URL 批测**：节点详情的网址响应测试区新增「测试全部节点」按钮，复用 `test_node_url` 对全部节点并发 3 批量探测；实时显示完成进度，支持中途停止，完成后汇总正常 / 异常 / 失败数量；批测结果常驻本次会话，切换节点不丢失。
- **批测结果表**：逐行展示 HTTP 状态码、节点名称、总耗时与 TTFB；支持按总耗时升/降序、HTTP 状态、节点名称排序；点击节点名称可直接切换详情，支持一键复制完整批测文本结果。
- **单测结果增强**：目标网址摘要（域名 + 路径）与完整日期时间展示；新增「复制结果」按钮，输出包含节点、目标网址、HTTP 状态、总耗时、TTFB、错误原因与测试时间的完整文本。
- **自定义网址记忆**：最近使用的自定义网址与收藏网址写入 `localStorage`（键 `v2rayn-probe-urls`，不含延迟历史），自动去重并优先展示收藏项；输入框旁星标可收藏/取消收藏当前网址，预设网址不重复记录。

### 优化（响应式与预览）
- **窄屏适配**：320px 视口下批测表格自动压缩列宽，保持 HTTP 状态、节点、总耗时、TTFB 四列完整显示且无横向滚动。
- **浏览器预览**：`preview-mock.ts` 支持模拟混合 HTTP 状态（网址含 `404`）与全部失败（网址含 `fail`），便于在 Polypane 中验证排序与错误态样式。
- **设计规范**：新增样式全部使用设计 token / `color-mix`，`check-design.py` 0 error / 0 warning。

### 版本
- 版本号统一升级至 `0.7.5`。

## v0.7.4 — 2026-12-18

### 优化（Clash 风格延迟曲线与数据面板）
- **延迟曲线重做**：`LatencyChart` 改为 Clash 风格视觉——单调三次 Hermite 平滑曲线、向下渐隐的蓝色面积填充、细实线横向网格与清爽的 Y/X 轴 HTML 刻度标签；失败样本保留底部红点并断开曲线，最新成功点使用空心圆与外圈光晕。
- **刻度与交互**：Y 轴自动取整为易读的整档刻度（如 100 / 125 / 150 ms），X 轴仅保留首/中/尾三个时间点；悬停或触摸时显示垂直参考线、吸附高亮当前点与时间/延迟悬浮标签，移除原生 title 提示避免遮挡。
- **节点延迟面板**：详情抽屉延迟区改为 KPI 栏（最新实测大号数字 + 平均/最低/最高），下方为曲线与样本数量、失败次数及交互提示。
- **卡片迷你图**：节点卡片迷你延迟图同步改为平滑蓝线与淡渐变，尺寸微调为 58×20，与详情图表风格统一。
- **版本号**：统一升级至 `0.7.4`。

## v0.7.3 — 2026-12-18

### 新增（质量观测：延迟走势与特定网址响应测试）
- **节点延迟走势**：新增 `LatencyChart` 折线图组件；节点详情抽屉记录最近 60 次实测延迟（仅内存，不落盘、关闭应用即清空），失败样本以红点标记，并展示最新 / 平均 / 最低 / 最高与失败次数；支持每 30 秒自动采样（窗口不可见时暂停）。节点卡片在累计 2 次以上样本后显示迷你延迟折线。
- **特定网址响应测试**：节点详情新增指定 URL 探测区，通过当前节点的独立 xray 核心请求目标地址（仅 http/https，10 秒超时，最多跟随 3 次重定向），展示 HTTP 状态码、总耗时、首字节 TTFB 及失败原因；内置 Google 204、Cloudflare Trace、GitHub 预设，也支持自由输入。
- **后端 `test_node_url`**：新增 URL 校验、xray 临时配置探测、`curl.exe` 代理请求与写入参数解析，常见网络错误转为中文提示，并补充 Rust 单元测试。
- **测速互斥**：同一节点正在实测时忽略重复触发，避免自动采样、手动测速与批量测速并发冲突。
- **浏览器预览**：`preview-mock.ts` 补充动态延迟波动与 `test_node_url` 模拟结果，Polypane 预览可直接验证曲线与响应结果。

### 版本
- 版本号统一升级至 `0.7.3`。

## v0.7.2 — 2026-12-18

### 新增与优化（界面评审修复与 Polypane 浏览器预览）
- **浏览器预览模式**：新增 `src/preview-mock.ts`，在非 Tauri 环境或 URL 带 `?preview=1` 时通过官方 `mockIPC` 注入样例 Dashboard、流量、体检、路由、日志与独立内核视图，顶栏显示“样例预览”标记；支持 `?theme=light` / `?theme=dark` 强制主题，便于在 Polypane 中多视口检查。
- **响应式与顶栏**：宽度 ≤1240px 时顶栏自动换为两行，路径 chip 自适应；独立内核按钮改为轻量强调样式，避免与“测速当前节点”主按钮争抢焦点；按钮在隐藏文字时补齐 `aria-label`。
- **首屏 Bento 重排**：主卡 + 右侧 2×2 小卡（节点总数 / 最低延迟 / 测速覆盖 / 运行环境），压缩最低高度与空白，不再把三张统计卡拉高到 232px。
- **节点区提效**：排序与“测速当前列表”移入标题行，搜索与协议/收藏筛选合并到同一行；节点卡片压缩间距并缩短重复的“v2rayN 缓存”文案为“缓存”；卡片主打开动作改为真正的按钮（stretched-link 模式），修复嵌套交互控件与键盘焦点问题。
- **实时流量趋势**：`TrafficStrip` 增加仅内存的 30 点（近 90 秒）上下行迷你折线图、峰值提示与断连错误态，不落盘、不改变后端。
- **可访问性与对比度**：浅色主题元数据文字与状态色调整至 ≥4.5:1 对比度；筛选 chip 增加 `aria-pressed`；节点收藏/测速按钮补全带节点名的 `aria-label`；加载/断连状态使用语义化提示。
- **独立内核面板懒加载**：`StandalonePanel` 改为 `React.lazy` 按需加载并带加载态，主界面首屏不再加载 134KB 面板代码。

### 版本
- 版本号统一升级至 `0.7.2`。

## v0.7.1 — 2026-12-18

### 新增与修复（TUN 防断连与管理员链路实测）
- **TUN 防断连排除网段**：sing-box（`route_exclude_address`）与 Mihomo（`route-exclude-address`）的 TUN 配置统一排除 `100.64.0.0/10`（Tailscale / 运营商级 NAT 网段），开启自动路由或接管后不会劫持 Tailscale 管理流量（SSH / 远程桌面）。
- **TUN 适配器识别补齐**：`is_tun_adapter_present` 增加 `v2ui_tun` 适配器名匹配，修复默认 TUN 接口名导致的运行态 `tunActive` 误报。
- **管理员 / TUN 自测扩展**：设置环境变量 `V2UI_TUN_SMOKE=1` 运行 `--self-test <workDir>` 时追加管理员检测、非管理员预检拦截、sing-box/Mihomo 真实 TUN 启动（Wintun 适配器、直连 HTTP 204、防断连路由校验、停止后适配器回收）与接管等价端口（10808/10814 + TUN）烟测；可用 `V2UI_TUN_SMOKE_PEER` 指定防断连校验对端 IP。
- **启动预检可测试化**：新增 `start_core_internal_with_admin`，允许自测显式传入管理员状态验证非管理员拒绝分支。

### 版本
- 版本号统一升级至 `0.7.1`。
## v0.7.0 — 2026-12-18

### 新增（Phase D / E / F）
- **Mihomo 正式接管与 TUN 权限预检**：正式接管不再限定 sing-box，Mihomo 同样可接管 10808/10814 + TUN + 系统代理并支持回滚；新增管理员权限检测（`isAdmin`）、TUN/接管启动前置拦截与显式“以管理员身份重启”（仅手动触发 UAC）。
- **协议补齐**：VLESS / VMess / Trojan / Shadowsocks 之外新增 **Hysteria2、TUIC v5、AnyTLS**，覆盖分享链接（`hy2://` / `hysteria2://`、`tuic://`、`anytls://`）、Clash YAML（`hysteria2` / `tuic` / `anytls`）、sing-box 与 Mihomo 输出及手动节点表单。
- **三内核能力一致化**：sing-box 配置输出全部节点与 `selector` / `url-test` 策略组，规则支持指定策略组；新增内核能力矩阵（`capabilities`）驱动 UI 展示与禁用；Mihomo 支持 `rule / global / direct` 模式切换（Clash API PATCH 实时生效并持久化）。
- **完整 Clash YAML 订阅**：订阅新增“仅节点 / 完整 Clash YAML”更新模式；完整模式同步节点、策略组、规则与规则提供者，并按订阅来源（`source`）替换，保留手动规则。
- **运行监控**：新增“运行监控”页签，每 2 秒读取 Clash API 实时上下行速率、累计流量、活动连接（目标、命中规则、链路、流量）与内核日志尾部；支持关闭单条连接与“直连此域名”一键生成规则。
- **后台自动更新调度**：新增 `spawn_update_scheduler` 后台线程，到期自动更新订阅与 HTTP 规则提供者并回写状态、通知前端刷新；拉取直连模式显式使用 `--noproxy *`。
- **配置变更提示与备份恢复中心**：运行中检测配置 `dirty` 并提供一键重启生效；诊断页新增 store 备份列表与恢复（恢复前自动备份当前配置，接管模式禁止恢复）。

### 版本
- 版本号统一升级至 `0.7.0`。

## v0.6.0 — 2026-12-18

### 新增（v2rayN × Clash Verge Rev 融合）
- **第三内核 Mihomo（Clash Meta）**：独立模式新增 `mihomo` 内核选择，生成原生 Clash/Mihomo YAML 配置，支持配置校验、启动/停止/重启、CLI `--self-test` 自测与云主机离线验证；与 sing-box、Xray 并列可选。
- **策略组**：新增 `select` / `url-test` / `fallback` / `load-balance` 策略组 CRUD，规则可指定目标策略组；Mihomo 运行时通过 Clash API 实时读取策略组、当前选择、成员延迟，并支持一键切换成员与测速。
- **规则提供者**：支持 `file` / `http` 来源与 `yaml` / `mrs` / `text` 行为，独立面板可增删改、刷新并供规则引用。
- **Clash YAML 配置与订阅**：支持导入 Clash/Mihomo YAML 配置（合并或替换）、导出当前配置为 Clash YAML；订阅同时支持 Base64 分享链接与 Clash YAML 格式。
- **Clash API 联动**：新增独立 Clash API 状态、策略组切换、成员延迟测试等 Tauri 命令，与 Mihomo 内核运行态同步。
- **Mihomo 资产与 DNS**：内核资产区展示 Mihomo/`Country.mmdb`/`geoip.metadb`/`geosite.dat`，自动同步 Geo 数据到独立数据根目录；支持 Mihomo DNS（直连/远程/Bootstrap/FakeIP）与 TUN 配置生成。

### 修复
- 修复 Clash 规则解析中逻辑规则与 `no-resolve` / `src` 尾随选项处理。
- 修复规则提供者路径被 Mihomo SAFE_PATHS 拦截的问题。
- 修复自测中 Mihomo 延迟探测使用回环地址失败的问题，改用 `generate_204` 外部探测目标。

### 版本
- 版本号统一升级至 `0.6.0`；新增 `serde_yaml = "0.9"` 直接依赖。

## v0.5.0 — 2026-12-18

### 新增（独立内核 Phase 1–3）
- **独立存储与只读导入**：新增 `src-tauri/src/standalone.rs` 与独立数据目录；只读导入 v2rayN 节点、路由、DNS/TUN 偏好与带地址订阅；核心、geo 数据与 `.srs` 规则集复制到独立目录，支持无 v2rayN 启动降级。
- **sing-box 主内核 + Xray 适配器**：生成隔离端口 20808/20814 的 sing-box 配置与 Xray 配置，支持配置校验、启动/停止/重启、实时监听/日志/网卡状态；Xray 目录自动附带 `geoip.dat` / `geosite.dat`。
- **节点与订阅管理**：节点 CRUD、分享链接/Base64 订阅解析（VLESS/VMess/Trojan/SS）、订阅增删改与立即/全部/到期自动更新、独立节点测速（不持久化）。
- **路由/DNS/TUN/端口设置**：规则 CRUD、排序、启停与条件编辑；DNS（直连/远程/Bootstrap/FakeIP）、TUN、端口、最终出站与域名策略；设置保存后自动重生成并校验配置。
- **诊断**：`generate_204` 连通性、出口 IP 查询与本地路由命中诊断（域名/IP 规则）。
- **正式接管 / 回滚**：自动备份独立配置与系统代理注册表，优雅关闭 v2rayN 后切换 10808/10814 + sing-box TUN + 系统代理；任一步失败自动恢复并重启 v2rayN；支持手动回滚。
- **前端独立内核面板**：顶栏“独立内核”入口与错误页入口；五个分页（概览 / 节点与订阅 / 路由规则 / DNS·TUN·端口 / 诊断），复用现有 Liquid Glass 设计 token 与双主题，数据密集区不使用模糊。

### 修复（实测验收）
- **直连域名解析**：独立内核的直连 DNS / Bootstrap DNS 默认改为 `local`（调用 Windows 系统解析器，Xray 适配映射为 `localhost`），避免校园网/受限网络屏蔽直连 UDP 53 时直连规则域名解析超时；仍可在 DNS 设置中手动填写 `119.29.29.29`、DoH 等地址。
- **仅端口/仅进程规则**：修复 sing-box 配置生成时跳过“仅端口+TCP/UDP”或“仅进程路径”规则的问题，`阻断udp443` 与 Tailscale 进程直连等导入规则现可正常生效。

### 版本
- 版本号统一升级至 `0.5.0`；新增 `base64`、`regex` 直接依赖。

## v0.4.0 — 2026-12-17

### 新增
- **连接面板操作**：搜索活动连接，一键复制目标域名/IP，一键将目标填入本地直连规则并跳转路由面板。
- **配置实时同步**：Rust 后台线程以 450ms 轮询并做 350ms 稳定防抖，监听 `guiNDB.db`、`guiNConfig.json`、`binConfigs/config.json` 变化并即时刷新界面与托盘；窗口隐藏时停止界面轮询，仅保留后台监听。
- **托盘实用化**：托盘菜单显示当前节点/运行状态，新增“打开体检面板”“重启 v2rayN 服务”（确认后）与“开机自启并最小化到托盘”开关；同步更新 tooltip 状态。
- **自动体检与告警**：后台每 45 秒巡检进程、代理端口、TUN、系统代理；异常和恢复均发系统通知并记录事件（异常防抖 4 秒 / 按问题组合去重）。
- **Clash API 端口发现增强**：支持配置文件提示（`clash_api` / `external_controller` 等）、按进程名（sing-box/mihomo/clash）与监听端口扫描、端口范围与常见端口探测回退。
- **路由规则编辑能力**：支持规则上移/下移、启用/禁用、编辑已有规则；编辑表单提供写入前 diff 预览，后端保留未知字段并同样自动备份。
- **日志增强**：日志搜索、级别筛选（ERROR/WARN/INFO/DEBUG）、暂停/继续自动滚动、打开 `guiLogs` 目录。
- **体检报告导出**：支持导出 Markdown / JSON 体检报告到系统下载目录（无下载目录时回退到桌面），界面显示导出路径。
- **全局快捷键**：`Ctrl+Alt+V` 呼出/隐藏主窗口。
- **开机自启**：注册当前用户启动项并带 `--minimized` 静默启动；主窗口初始隐藏、前端就绪后再显示，避免启动闪白。

### 改进
- 应用与托盘使用统一的新图标（深色盾牌 + V 标识）。
- 版本号统一升级至 `0.4.0`；补充 `README.md` 与 `CHANGELOG.md`。
- 窗口隐藏/显示、托盘刷新、配置变化事件统一联动；新增 `open-panel`、`tray-restart-v2rayn`、`autostart-changed`、`health-alert` 等事件。
- 修复 release 构建未启用 `custom-protocol` 时加载 `localhost:1420` 开发地址的问题，改为将 `dist` 前端资源嵌入可执行文件。

### 保留约定
- 不做测速结果持久化。
- 任何写数据库/配置的操作均先备份；重启 v2rayN 仍使用优雅关闭，不杀进程。

## v0.3.0 — 2026-12-17

- 自动刷新（5s）、托盘常驻与单实例、一键体检、路由直连管理、实时流量/连接/日志、节点收藏与切换、重启 v2rayN 等基础能力。

## v0.2.0 — 2026-12-17

- 初版可用的节点总览与测速/切换面板。