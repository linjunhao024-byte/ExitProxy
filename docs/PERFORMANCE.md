# 性能与资源占用优化（v0.11.0）

本文记录 v0.11.0 已落地的性能优化、设计取舍与后续可继续挖掘的方向。由于“测试可复现性”工作暂后，本版本先以工程改动、单元测试与构建产物体积作为验证依据，量化基准测试在后续版本补齐。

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

### 1.4 后台轮询自适应

- 配置监视线程原固定 450 ms 轮询三个文件元数据；现根据主窗口可见性调整：可见 450 ms、隐藏到托盘 1800 ms，保留 350 ms 防抖。窗口隐藏时后台唤醒次数降至约 1/4。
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
| 配置监视改为事件驱动 | Windows 使用 `ReadDirectoryChangesW`（或 `notify` crate）替代轮询 | 空闲时几乎零唤醒；需处理事件合并、网络盘与异常降级 |
| 健康巡检合并读取 | `spawn_health_monitor` 每 45 s 同时读 `guiNConfig`、DB 与运行时配置，可复用解析结果并抽取 `collect_health_issues(gui, root)` | 进一步降低 45 s 周期内的重复 I/O；需保持通知逻辑一致 |
| 路由/节点 SQL 查询裁剪 | 按视图选择列：列表页不读取全部协议字段，详情页再按需查询 | 大节点数下减少内存分配与序列化；需要调整 snapshot 结构与前端类型 |
| 序列化零拷贝 | `get_dashboard` 对大节点列表使用 `Serialize` 借用结构 | 降低全量 JSON 序列化分配；可能增加代码复杂度 |
| 首屏分段数据 | 先返回活动节点/核心状态，再异步补充大列表 | 首屏更快；增加前端加载态与竞态处理 |
| 定期资源基准 | 在固定节点数（如 260 / 1000）下记录启动时间、内存、空闲 CPU、exe 大小 | 与测试可复现性一起建设，防止性能回退 |
| 前端渲染剖析 | React Profiler / 事件计数验证刷新时面板重渲染范围 | 视测量结果再拆分 context 或继续 memo 化 |

## 3. 验证建议

后续引入基准时建议固定以下口径：

1. 机器与系统版本、电源模式、目标 v2rayN 数据副本（节点数 260 / 1000）；
2. 冷启动至窗口可见耗时、常驻 5 分钟后的工作集内存与 CPU 时间、托盘隐藏 5 分钟内轮询唤醒次数；
3. 发布 exe 大小与 `SHA256SUMS`；
4. 对比 v0.10.0 与当前版本时同时记录是否启用历史统计、健康守护与独立内核。