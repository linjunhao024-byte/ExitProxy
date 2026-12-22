# 性能与资源占用优化（v0.11.0 → v0.13.3）

本文记录 v0.11.0 已落地的性能优化、v0.12.1 的基准方法与实测基线，以及后续可继续挖掘的方向。v0.12.1 引入可复现的 260 / 1000 节点运行时基准（`scripts/benchmark-runtime.ps1`），量化冷启动、内存、空闲 CPU 与发布体积，便于后续版本防回退。

## 1. 本版本已实施

### 1.1 原生系统探测替代子进程（主要 CPU / 启动开销优化）

- `is_process_running`：由每次渲染/巡检执行 `tasklist.exe` 改为 `CreateToolhelp32Snapshot` + `Process32FirstW/NextW` 直接枚举进程名。省去控制台子进程创建、管道读取与字符串解析，降低每 45 秒健康巡检、托盘刷新、守护探测与首页加载的瞬时 CPU 与句柄开销。
- `is_tun_adapter_present`：由 `ipconfig.exe` 改为 `GetIfTable2` 枚举网卡 `Alias` / `Description`，匹配 `singbox_tun` / `sing-tun` / `wintun` / `v2ui_tun`。避免每次健康检查/托盘刷新都拉起子进程。
- 依赖新增 `windows-sys`（仅启用 Foundation / Toolhelp / IpHelper / Ndis 所需 feature），未引入额外运行时服务。

### 1.2 托盘刷新只查主键

- `update_tray_status` 原实现调用 `read_db_snapshot(root)` 加载全部节点和 `ProfileExItem` 扩展表，仅为取活动节点备注；现改为 `read_profile_remarks(root, active_id)`，使用参数化 `SELECT Remarks FROM ProfileItem WHERE IndexId = ?1 LIMIT 1`。
- 节点数越多收益越明显，同时减少只读连接占用时间与 SQLite 排序/聚合开销。

### 1.3 首页 Dashboard 去重解析与克隆

- `build_dashboard` 中每个节点的 `ProtoExtra` / `TransportExtra` 由各解析两次（共 4 次 `serde_json::from_str`）改为每个字段只解析一次，再从中读取 Flow / VlessEncryption / Host / Path。
- 去除 `snapshot.ext.get(&row.id).cloned().unwrap_or_default()` 的整对象克隆，改为借用读取 delay/speed/message。
- 公开辅助函数 `parse_extra_json` / `json_text_field_from` 仍保留原 `json_text_field` 行为，其他调用方无需改动。

### 1.4 后台轮询自适应（v0.11.0 初版）

- 配置监视线程原固定 450 ms 轮询三个文件元数据；v0.11.0 先改为根据主窗口可见性调整（可见 450 ms、隐藏到托盘 1800 ms），保留 350 ms 防抖。

### 1.4.1 事件驱动配置监视（v0.11.0 收尾）

- Windows 下 `spawn_config_watcher` 改为 `FindFirstChangeNotificationW` / `FindNextChangeNotification` + `WaitForSingleObject` 事件驱动：监听 v2rayN 数据目录的文件名与最后写入变化，空闲时每 2.5 秒仅醒来检查退出标志和根目录切换，不再反复读取三个文件元数据；收到变化后使用 350 ms 防抖合并连续写入（如 SQLite WAL/临时文件），再比对文件签名并触发 `config-changed` 与托盘刷新。
- 监视句柄失效、目录暂不可用或切换 v2rayN 数据目录时自动重建句柄；非 Windows 平台保留低频轮询实现，便于未来 macOS 适配。
- 全量配置签名比对仅在实际发生变化后执行，正常空闲状态下几乎零磁盘 I/O。

### 1.4.2 健康巡检与托盘刷新合并采集

- 新增 `RuntimeStatusSnapshot` 与 `collect_runtime_snapshot`：一次读取 `guiNConfig.json`、按主键查活动节点备注、原生探测 v2rayN 进程/本地端口/TUN/系统代理；`apply_tray_status` 与 `RuntimeStatusSnapshot::health_issues()` 共用同一份快照。
- 原先每个 45 秒健康巡检周期会把托盘刷新与健康问题收集拆成两次读取配置/进程/端口探测，现合并为一次；发现异常需要二次复测时再重新采集并同步更新托盘。健康守护或主窗口关闭时无额外常驻线程。

### 1.4.3 运行中 v2rayN 路径探测改为原生 Win32 API

- `running_v2rayn_dir` 原实现通过拉起 PowerShell 子进程查询进程路径；现改为 `CreateToolhelp32Snapshot` 遍历进程、`OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION)` + `QueryFullProcessImageNameW` 读取 `v2rayN.exe` 完整路径，消除窗口启动时的子进程尖峰与黑窗风险，同时不再依赖用户手工填写个人路径即可发现运行中的 v2rayN。仅在快速路径失败时回退到标准安装目录扫描。
- 前端已有的可见性保护（`visibilityState !== "visible"` 跳过 30 s 自动刷新）保留。

### 1.5 依赖与构建体积

- 移除完全未使用的 `tauri-plugin-fs`、`tauri-plugin-shell`（Rust 与 npm 依赖、初始化代码一并删除），减少链接体积与未使用 IPC 插件攻击面。
- 新增 `[profile.release]`：固定 `lto = false`、`codegen-units = 16`、`strip = true`，剥离发布 exe 符号并保持本地/CI 构建速度。`lto = "thin"` 与 `codegen-units = 1` 经评估会显著拉长全量编译时间，本版本未默认启用，后续可在夜间/发布专用构建中作为可选配置启用。
- 性能与体积验证：2026-12-20 使用 `strip = true` release 配置完成 Rust 测试 **24 passed / 0 failed**（含新增的旧数据目录递归复制测试），前端单测 **17/17**、设计检查 0 error / 0 warning、视觉回归 10/10 且差异 0.000%、发布卫生扫描通过。发布 exe 实测 **19,702,784 字节**，较 v0.10.0（21,782,016 字节）减少 **2,079,232 字节（约 9.5%）**。

### 1.6 先前版本已具备的轻量机制（保持）

- 流量条 `get_traffic_snapshot(includeConnections=false)` 不构造/排序/序列化连接明细；活动连接面板独立按需轮询。
- 节点列表 ≥ 120 项虚拟滚动；`NodeCard` / `NodeTableRow` memo 化；搜索使用 `useDeferredValue`；分组映射预计算。
- 历史统计与健康守护默认关闭，不开启时不产生额外写盘/探测线程开销。

## 2. 后续可继续挖掘的方向（未在本版本实施）

| 方向 | 说明 | 收益 / 风险 |
| --- | --- | --- |
| 配置监视改为事件驱动 | ~~Windows 使用目录变更通知替代轮询~~ **已落地**：`FindFirstChangeNotificationW` + 防抖，非 Windows 保留低频轮询 | 空闲时几乎零元数据轮询；仍需每 2.5 秒检查退出/根目录切换 |
| 健康巡检合并读取 | ~~合并托盘刷新与健康问题收集~~ **已落地**：`RuntimeStatusSnapshot` 单次采集复用；异常复测时再采集一次 | 45 秒周期内配置/进程/端口读取减半 |
| 运行中 v2rayN 路径探测 | ~~PowerShell 查询改为原生 Toolhelp + QueryFullProcessImageNameW~~ **已落地** | 消除启动时子进程与黑窗风险 |
| 路由/节点 SQL 查询裁剪 | 按视图选择列：列表页不读取全部协议字段，详情页再按需查询 | 大节点数下减少内存分配与序列化；需要调整 snapshot 结构与前端类型 |
| 序列化零拷贝 | `get_dashboard` 对大节点列表使用 `Serialize` 借用结构 | 降低全量 JSON 序列化分配；可能增加代码复杂度 |
| 首屏分段数据 | 先返回活动节点/核心状态，再异步补充大列表 | 首屏更快；增加前端加载态与竞态处理 |
| 内核检查缓存 | `core_version` 在 `build_view` 与 `runtimeSources` 中会各执行一次 exe；可缓存版本结果并按 mtime 失效 | 降低独立模式视图刷新时的子进程次数；需处理内核替换后的缓存失效；**v0.12.1 起纳入后续专项** |
| 定期资源基准 | ~~在固定节点数（260 / 1000）下记录启动时间、内存、空闲 CPU、exe 大小~~ **v0.12.1 已落地**：`scripts/benchmark-runtime.ps1` + `docs/performance-baseline-v0.12.1.json` | 需要每次发版前在同机运行并记录，防止回退 |
| 前端渲染剖析 | React Profiler / 事件计数验证刷新时面板重渲染范围 | 视测量结果再拆分 context 或继续 memo 化 |
| 前端首屏拆分 | ~~对 `preview-mock` 与 `StandalonePanel` 已做动态 import；可进一步评估将低频面板与重图表按路由/面板懒加载~~ **v0.13.3 已落地**：`NodeDetail`、诊断/路由/连接/日志/历史/守护/备份中心、`CommandPalette`、`OnboardingWizard` 全部改为 `React.lazy`，主入口 JS 404.26 kB → 248.89 kB（gzip 123.11 kB → 76.77 kB，约 -38.4%） | 降低首屏 JS 解析与常驻内存；首次打开某个面板时异步加载对应 chunk，已配统一 `Suspense` 占位 |
| 节点列表增量更新 | 大列表刷新时仅更新变化节点，减少 260/1000 节点下整表 diff 与重排 | 降低刷新峰值 CPU；需稳定的节点签名与虚拟列表 key 策略 |
| 配置 SQL 按需读取 | 列表页只取必要列，详情页按节点 ID 再查完整协议字段 | 降低大节点数下反序列化与内存峰值；需要调整 snapshot 与前端类型 |
| 后端工作线程数 | 审查 watcher / health / guard / history 在托盘隐藏与主窗口可见时的唤醒合并，减少同时活跃线程 | 进一步降低隐藏空闲 CPU；风险是逻辑耦合增加，需要仔细处理并发与退出 |
| 托盘与主窗通知节流 | 隐藏到托盘时把 `config-changed` / 托盘刷新合并到更长防抖；限制非关键 re-render | 降低后台 CPU 与 WebView2 唤醒次数；需保证状态及时更新 |

## 3. v0.12.1 可复现基准方法

```powershell
# 生成确定性夹具（1–10000 节点），例如：
python scripts/make-v2rayn-fixture.py "$env:TEMP\gatedock-fixture-260" --nodes 260
python scripts/make-v2rayn-fixture.py "$env:TEMP\gatedock-fixture-1000" --nodes 1000

# 运行基准（默认 260 / 1000 节点，隔离配置目录，输出 JSON；推荐 10 秒稳定窗）
pwsh -File scripts/benchmark-runtime.ps1 `
  -ExePath .\src-tauri\target\release\gatedock.exe `
  -SettleSeconds 10 -IdleSeconds 15 `
  -OutputPath docs\performance-baseline-v0.13.3.json
```

- 隔离配置目录：脚本写入 `%TEMP%\gatedock-bench-fixtures\config-<N>\settings.json`，通过 `GATEDOCK_CONFIG_DIR` 启动被测 exe，使应用跳过旧数据迁移且不接触真实 `%APPDATA%\com.gatedock.app` 数据。
- 自动退出：通过 `GATEDOCK_AUTO_EXIT_MS` 在采样完成后自动退出，避免基准残留进程；`benchmark-runtime.ps1` 会等待进程退出并记录退出码。
- 采集指标：冷启动到主窗口出现耗时（`coldStartToWindowMs`）、ready 耗时（`readyMs`）、GateDock + WebView2 进程树工作集内存（`workingSetMb`）、私有内存（`privateMemoryMb`）、空闲期间 CPU 时间与单核/全核百分比（`idleCpuTimeMs` / `idleCpuPercentOneCore` / `idleCpuPercentAllCores`）、进程数（`processCount`）、exe 字节大小（`exeBytes`）与 SHA-256。
- 基准环境固定本机当前用户桌面、同一电源模式与同一 exe；每次对比应记录系统负载与是否开启历史统计/健康守护/独立内核（基准默认均为关闭）。

## 4. v0.12.1 实测基线（2026-12-21）

环境：Windows 11（NT 10.0.26200）、AMD64 16 逻辑处理器、15.3 GB 内存；GateDock v0.12.1 发布件 `GateDock-v0.12.1-windows-x64.exe`（20,010,496 字节，SHA-256 `5104914b…dc7af9`）。本次采样为 `-SettleSeconds 4 -IdleSeconds 15`（脚本默认是 6 / 30），原始数据见 `docs/performance-baseline-v0.12.1.json`。

| 节点数 | 进程树进程数 | 冷启动到窗口 | ready | 稳定期工作集 | 空闲 15s 后工作集 | 私有内存 | 空闲 CPU 时间 | 单核占用 | 全核占用 |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 260 | 7 | 859 ms | 872 ms | 444.39 MB | 453.14 MB | 486.44 MB | 390.63 ms | 2.604% | 0.163% |
| 1000 | 7 | 83 ms | 83 ms | 540.58 MB | 540.91 MB | 578.85 MB | 421.87 ms | 2.812% | 0.176% |

解读与继续优化方向：

- **启动**：260 节点首次运行为 859 ms；1000 节点紧接其后运行仅 83 ms，主要是 Windows 文件缓存与 WebView2 进程/运行时已预热导致的暖启动，不能解读为 1000 节点更快。后续应在每次基准前重启 WebView2 或交替执行多轮取中位数。
- **内存**：工作集包含 GateDock 与 WebView2 全部子进程（7 个），260 → 1000 节点增加约 96.19 MB（+21.6%），主要来自前端节点数组、React 状态与 WebView2 渲染对象；绝对占用偏高，下一步优先做“首屏分段数据 + 列表按需字段 + 节点增量更新”，并评估 WebView2 共享浏览器进程复用/托盘隐藏时释放渲染缓存。
- **空闲 CPU**：15 秒内单核约 2.6%–2.8%（全核 0.16%–0.18%），对应前端 30 秒定时刷新、流量条轻量轮询与配置监视唤醒；下一步把可见态定时刷新改为仅在数据变化时更新、隐藏到托盘后延长流量轮询并评估合并 `config-changed` 刷新。
- **体积**：相对 v0.11.1 发布件（19,857,408 字节）增加 153,088 字节（约 +0.77%），来自平台抽象层、独立内核来源管理 UI/命令与首启向导；仍在 20 MB 量级。
- 以上优化项尚未在 v0.12.1 全部实施，已列为下一版本 P2 的优先挖掘清单，避免“为优化而优化”前先有可复现基线可对比。

## 4.1 v0.13.0 资源占用相关说明与后续继续挖掘

v0.13.0 新增“完整包内置内核 / 更新检查”，设计上保持轻量化，不新增常驻线程或周期网络请求：

- 内置内核启用（`ensure_bundled_cores`）只在独立模式根目录初始化时运行；当数据目录已安装任意核心 exe 或运行的是精简包（无 `cores/` 目录）时仅做若干 `Path::exists`/目录读取，不复制文件、不启动子进程。首次启用时才复制一次 sing-box 与 `wintun.dll`。
- 更新检查（`standalone_check_runtime_updates`）仅在用户打开独立内核页/点击“检查内核更新”或更新完成后触发，结果缓存 6 小时（错误缓存 5 分钟）；不进入健康巡检、托盘刷新或配置监视线程，因此空闲 CPU 与内存基线不受影响。
- 每次安装最新版都会重新查询上游并复用已有下载/解压/备份路径；旧内核备份仍最多保留 3 份，避免磁盘占用无界增长。

后续继续挖掘的性能方向（在原有清单基础上补充）：

| 方向 | 说明 | 收益 / 风险 |
| --- | --- | --- |
| 内核版本探测缓存 | ~~`core_version` 在 `build_view` 与 `runtimeSources` 中会各执行一次 exe；按可执行文件规范路径 + mtime/len 缓存并在安装/回滚后清空~~ **v0.13.1 已落地** | 降低独立模式面板刷新时的短命子进程次数；缓存随文件时间戳/大小变化自然失效 |
| 更新检查按需节流 | 前端挂载 `RuntimeSourcesCard` 时读取后端缓存的更新结果，不重复触发网络请求；可进一步在设置中提供“仅手动检查”开关 | 避免每次进入页面产生 3 次 GitHub API 请求；注意 GitHub 未认证限额 60 次/小时 |
| 安装包体积分层 | 完整包包含 sing-box 与 wintun 会显著增大下载体积；评估提供“单文件完整 exe（自解压资源）”或安装器以减少重复分发，同时保留精简 exe | 改善首次使用体验；需保持许可证、SBOM 与校验链完整 |
| 完整包启动扫描延迟 | ~~当前 `ensure_bundled_cores` 每次 `standalone_root` 调用都会检查内置目录；可用 `OnceLock`/一次性标记在进程内只检查一次~~ **v0.13.1 已落地**：按数据目录在进程内只检查一次；**v0.13.2 已落地**：在 Tauri `.setup` 启动阶段立即做首次检查与启用，不再等订阅调度器首个 45 秒 tick | 减少独立模式多次视图刷新时的文件系统探测，并确保完整包首次启动即启用内置内核；测试需注意每进程仅首次启用 |

> v0.13.0–0.13.2 未重新跑 260 / 1000 节点性能基准，沿用 v0.12.1 基线作为回归参照；v0.13.3 已补测，见 4.2。

## 4.2 v0.13.3 实测基线（2026-12-22）

环境与 v0.12.1 相同机器（Windows 11 NT 10.0.26200、AMD64 16 逻辑处理器、15.3 GB 内存），被测发布件 `GateDock-v0.13.3-windows-x64.exe`（20,320,768 字节，SHA-256 `165f0e5b…b0fe3`）。本次使用 `-SettleSeconds 10 -IdleSeconds 15`（原始数据见 `docs/performance-baseline-v0.13.3.json`）：实测发现 4–6 秒 settle 会混入 WebView2/首屏收尾工作导致空闲 CPU 偏高（同一 exe 4 秒 settle 时 9.3%–3.9%，10 秒后回落到 2.7%），因此新基线固定 10 秒稳定窗。

| 节点数 | 进程树进程数 | 冷启动到窗口 | ready | 稳定期工作集 | 空闲 15s 后工作集 | 私有内存 | 空闲 CPU 时间 | 单核占用 | 全核占用 |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 260 | 7 | 213 ms | 216 ms | 445.54 MB | 449.05 MB | 517.02 MB | 406.25 ms | 2.708% | 0.169% |
| 1000 | 7 | 161 ms | 179 ms | 532.20 MB | 532.12 MB | 610.82 MB | 609.37 ms | 4.062% | 0.254% |

与 v0.12.1 对比与解读：

- 首屏 JS 从 404.26 kB 降到 248.89 kB（gzip 123.11 → 76.77 kB），260 节点稳定工作集 453.14 → 449.05 MB、1000 节点 540.91 → 532.12 MB，分别减少约 4.1 MB / 8.8 MB；内存绝对量仍主要由 WebView2 进程树占据，继续优化的重点应放在隐藏到托盘时释放渲染缓存与列表增量更新。
- 冷启动数字受 Windows 文件缓存与 WebView2 预热门槛影响较大（首次 260 节点 213 ms、随后 1000 节点 161 ms，均明显低于 v0.12.1 的 859 ms 首启），不宜单独作为版本快慢结论；后续基准则固定 10 秒 settle 并记录预热状态。
- 空闲 CPU 仍为 2.7%–4.1% 单核（全核 0.17%–0.25%），与 v0.12.1 同量级但 1000 节点偏高；采样噪声和 WebView2 后台任务占比较大，后续评估托盘隐藏时暂停流量条轮询/释放渲染资源的收益。

## 5. 后续验证建议

后续引入对比时建议固定以下口径：

1. 机器与系统版本、电源模式、目标 v2rayN 数据副本（节点数 260 / 1000）；
2. 冷启动至窗口可见耗时（冷缓存/暖缓存分开）、常驻或稳定采样后的工作集内存与 CPU 时间、托盘隐藏状态下轮询唤醒次数；
3. 发布 exe 大小与 `SHA256SUMS`；
4. 对比 v0.11.1 / v0.12.1 与后续版本时同时记录是否启用历史统计、健康守护与独立内核。