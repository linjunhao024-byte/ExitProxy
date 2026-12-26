# GateDock

Windows 代理桌面客户端。支持读取 v2rayN 7.x 数据，也支持直接管理 sing-box、Mihomo 与 Xray。

[English](README.en.md) · [下载](https://github.com/linjunhao024-byte/GateDock/releases/latest) · [文档](#文档)

![主界面](docs/assets/screenshot-main.png)

## 功能

- **v2rayN 模式**：读取 `guiConfigs/guiNDB.db` 与 `guiNConfig.json`，查看节点、路由、流量和运行状态；切换节点与修改规则前自动备份。
- **独立内核**：不依赖 v2rayN，支持 sing-box、Mihomo、Xray，提供节点与订阅、路由、策略组、规则提供者、TUN、系统代理接管与回滚。
- **原生配置直通**：导入 sing-box JSON、Xray JSON 或 Mihomo YAML，原文件直通内核执行，GateDock 负责激活切换、校验与删除。
- **内核管理**：完整包内置 sing-box 与 `wintun.dll`，首次启动自动启用；精简包可在线安装、镜像下载、离线导入、检查更新与回滚。
- **自动更新**：检测 GitHub 新版本，一键校验并静默安装。
- **诊断与运维**：一键体检、路由命中分析、活动连接管理、日志、备份与恢复、可选本地历史和健康守护。
- **桌面体验**：深色 / 浅色主题、托盘、`Ctrl+Alt+V` 呼出、`Ctrl+K` 命令面板、虚拟滚动节点列表。

## 下载

从 [Releases](https://github.com/linjunhao024-byte/GateDock/releases/latest) 下载：

| 文件 | 说明 |
| --- | --- |
| `GateDock-v<version>-windows-x64-setup.exe` | 安装器，当前用户安装，无需管理员权限 |
| `GateDock-v<version>-windows-x64-full.zip` | 完整包，解压即用，内置 sing-box 与 `wintun.dll` |
| `GateDock-v<version>-windows-x64.exe` | 精简便携版，单文件，不含内核 |

Windows 构建当前未签名，SmartScreen 可能提示“未知发布者”。可使用 `SHA256SUMS.txt` 校验文件，或运行：

```powershell
pwsh -File scripts/verify-release.ps1 -AssetPath .\GateDock-v<version>-windows-x64-setup.exe
```

## 快速开始

1. 运行安装器，或解压完整包 / 直接运行精简版。
2. 选择 **v2rayN**、**独立内核**，或直接导入原生配置文件（sing-box JSON / Xray JSON / Mihomo YAML）。

更多说明见 [docs/](docs/) 与 [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md)。

## 文档

- [架构](docs/ARCHITECTURE.md)
- [发布与校验](docs/RELEASE.md)
- [性能](docs/PERFORMANCE.md)
- [跨平台说明](docs/CROSS-PLATFORM.md)
- [安全策略](SECURITY.md)
- [参与开发](CONTRIBUTING.md)

## 开发

```powershell
npm ci
npm run test:unit
npm run build
npm run test:visual
cargo test --release --features tauri/custom-protocol --locked --manifest-path src-tauri/Cargo.toml
```

## 许可证

GPL-3.0-only。GateDock 与 v2rayN、sing-box、Mihomo、Xray 等项目无官方关联。随包第三方组件及许可证见 [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md)。