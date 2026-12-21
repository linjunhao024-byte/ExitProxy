# v2rayN 集成 / 内嵌方案评估

> 结论先行：**不建议把完整 v2rayN 直接内嵌进 GateDock 作为内置组件**。当前（v0.13.0）采用“外部可选 v2rayN + 只读数据兼容 + 独立内核运行时（sing-box / Mihomo / Xray）+ 精简包/完整包双发行”的结构；完整包在 Windows Release 中附带未修改的官方 sing-box 与 `wintun.dll`，首次启动自动启用，精简包可在线安装、离线导入或检查更新。这样既不需要用户事先安装 v2rayN，也避免承担打包整个 C#/.NET 桌面程序的许可证、体积与维护成本。

## 1. 现状依赖到底重在哪

- 主模式只做**只读**：打开 v2rayN 7.x 的 `guiConfigs/guiNDB.db` 与 `guiNConfig.json`，写入前先备份。退出码/开关等行为依赖 v2rayN 自身运行。
- 独立模式首次导入/准备运行时时，默认从 GateDock 自己的运行时管理器获取内核与规则集（完整包可先自动启用内置 sing-box + `wintun.dll`）；仍保留从本机 v2rayN 目录复制作为兼容回退。
- 因此“依赖重”主要不是代码库依赖，而是**运行时资产获取与版本匹配**依赖本机 v2rayN 目录；一旦 v2rayN 升级/换目录，独立模式的首次准备体验会受影响。

## 2. 可选方案对比

| 方案 | 做法 | 优点 | 主要问题 / 风险 | 结论 |
| --- | --- | --- | --- | --- |
| A. 保持外部可选依赖（当前） | 主模式只读兼容 v2rayN；独立模式允许从 v2rayN 目录导入内核/规则集 | 实现简单；许可证边界清晰；升级风险低 | 首次使用独立模式依赖本机存在 v2rayN 或手动准备内核 | **近期保留** |
| B. GateDock 自管独立内核（推荐演进） | 独立模式自行下载/校验/更新官方 sing-box、Mihomo、Xray 二进制与规则集；支持用户手动指定本地二进制；不要求 v2rayN 存在 | 与 v2rayN 解耦；可做 SHA-256/签名校验、版本清单、失败回滚；主模式仍可选兼容 v2rayN | 需要实现下载源配置、校验、更新与许可提示；需要处理网络/代理下载与离线导入 | **中期主线** |
| C. 把 v2rayN 可执行文件或源码内嵌/打包 | 在安装包中直接放入 v2rayN.exe 或其源码，由 GateDock 管理其进程与配置 | 用户开箱即用 | v2rayN 是 GPL-3.0 的 C#/.NET Windows 桌面程序，不是可嵌入库；打包需承担 GPL 源码/许可证义务；体积与 .NET 运行时依赖大；与 v2rayN 版本强耦合，UI/数据格式变更会连带破坏；进程管理与安全攻击面扩大 | **不推荐** |
| D. Fork v2rayN 代码合入本项目 | 合并 C# 代码与功能 | 可深度复用 | 技术栈割裂（C#/.NET + Rust/Tauri）、许可证与维护成本极高、上游合并冲突长期存在 | **不推荐** |

## 3. 许可证角度的关键点

- GateDock 以 **GPL-3.0-only** 发布，与 sing-box / Mihomo / v2rayN 的 GPL-3.0 生态方向一致；Xray-core 为 MPL-2.0；`wintun.dll` 采用 Wintun Prebuilt Binaries License（WireGuard LLC，允许随通过公开 API 使用它的软件一起分发、禁止逆向/修改/未经书面同意的单独再分发）。
- 若发布包**捆绑**了 GPL-3.0 上游程序（v2rayN、sing-box 或 Mihomo），发布者必须履行 GPL 的对应源码提供与许可证告知义务；v0.13.0 Windows 完整包随附 `licenses/THIRD_PARTY_NOTICES.md`、`sing-box-LICENSE.txt`、`wintun-LICENSE.txt`、`SOURCE_AVAILABILITY.md` 与 `sbom.cdx.json`，并保留二进制原样。仅在源码仓库中引用/兼容数据格式不构成捆绑；源码仓库不存放上游二进制。
- 当前实现：精简 exe 不含第三方内核；完整包内置 sing-box 1.14.10（GPL-3.0-or-later）与 Wintun 0.14.1（Prebuilt Binaries License），其余内核由 GateDock 更新检查按上游 GitHub Release 官方资产摘要校验后下载，缺少官方摘要时需用户明确确认并记录为未校验安装。
- 不要在名称、图标、README 或界面中暗示与 v2rayN 官方有关联；本仓库在 README、NOTICE 与界面中均明确非官方声明。

## 4. 推荐的工程路线

### 阶段 1（v0.11.x，保持现状并加固）
1. 主模式继续只读兼容 v2rayN 7.x 数据目录，作为可选伙伴；
2. 独立模式保留从 v2rayN 目录导入的能力，但将“导入”与“运行时准备”解耦；
3. 文档与界面明确第三方内核的许可证和非官方关系。

### 阶段 2（运行时管理器，v0.11.0 → v0.13.0 已落地扩展）
1. 增加 `runtime-sources.json`（内核名、版本、官方 URL、SHA-256、许可证链接、资产名模板）——**已落地**（v0.11.0 收尾，v0.13.0 增加 `assetTemplate` 与 GitHub Release 更新检查）；
2. 下载到临时目录 → 校验哈希 → 原子替换 → 失败回滚——**已落地**；
3. 支持完全离线导入本地二进制；支持自定义镜像但默认校验哈希——**已落地**；
4. 内置完整包（`scripts/bundled-runtime.json` + `scripts/build-full-package.ps1`），随包附带未修改的官方 sing-box 与 `wintun.dll` 及完整许可证/源码说明/SBOM；首次启动自动启用内置内核——**已落地（v0.13.0 Windows）**；
5. `wintun.dll` 许可证为 Wintun Prebuilt Binaries License；界面与文档已纠正早期“GPL-2.0”误写。

### 阶段 3（协议/版本适配层）
1. 将 v2rayN 数据库字段映射封装在 `v2rayn-compat` 模块（单独的 schema 检测与降级）；
2. 对 v2rayN 新版本字段变更做版本探测与只读兼容，不修改其数据库结构；
3. 独立模式不再需要 v2rayN 目录即可完整运行。

## 5. 何时才考虑“直接集成 v2rayN”

仅当满足以下全部条件时才值得重新评估：

- 明确接受 GPL-3.0 的分发合规成本与 C#/.NET 运行时体积；
- 上游提供稳定的库/进程接口而非桌面 UI 单体；
- 团队有能力持续跟进 v2rayN 上游安全更新与版本变更；
- 用户场景强依赖 v2rayN 独有功能而非通用的代理节点/路由/TUN 面板能力。

在当前产品定位下，方案 B（自管独立内核）+ 主模式只读兼容，比内嵌 v2rayN 的风险、体积与维护成本都更低。