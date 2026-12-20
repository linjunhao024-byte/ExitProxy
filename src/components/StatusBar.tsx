import { useEffect, useRef, useState } from "react";
import {
  Activity,
  BarChart3,
  Check,
  Copy,
  Cpu,
  FileText,
  FolderCog,
  FolderOpen,
  GitBranch,
  History,
  Monitor,
  Moon,
  MoreHorizontal,
  Network,
  Power,
  RefreshCw,
  Search,
  Server,
  ShieldAlert,
  ShieldCheck,
  Sun,
  Wrench,
} from "lucide-react";
import {
  THEME_PREF_OPTIONS,
  nextThemePref,
  themePrefLabel,
  type ThemePref,
} from "../theme-pref";

interface StatusBarProps {
  configPath: string;
  proxyListening: boolean;
  v2raynRunning: boolean;
  refreshing: boolean;
  theme: "dark" | "light";
  themePref: ThemePref;
  autostart: boolean;
  standaloneMode: "main" | "takeover";
  onRefresh: () => void;
  onChangePath: () => void;
  onOpenFolder: () => void;
  onSetThemePref: (pref: ThemePref) => void;
  onToggleAutostart: () => void;
  onOpenPalette: () => void;
  onOpenDiagnostics: () => void;
  onOpenConnections: () => void;
  onOpenLogs: () => void;
  onOpenRouting: () => void;
  onOpenHistory: () => void;
  onOpenBackups: () => void;
  onOpenGuard: () => void;
  onOpenStandalone: () => void;
  onOpenSection: (section: "nodes" | "traffic") => void;
  onToast: (message: string) => void;
}

type HeaderMenu = "tools" | "more" | null;
type NavSection = "nodes" | "traffic" | null;

function themeIcon(pref: ThemePref, resolved: "dark" | "light") {
  if (pref === "system") return <Monitor size={16} aria-hidden="true" />;
  return resolved === "dark" ? <Sun size={16} aria-hidden="true" /> : <Moon size={16} aria-hidden="true" />;
}

function themeOptionIcon(pref: ThemePref) {
  if (pref === "dark") return <Moon size={14} aria-hidden="true" />;
  if (pref === "light") return <Sun size={14} aria-hidden="true" />;
  return <Monitor size={14} aria-hidden="true" />;
}

export default function StatusBar({
  configPath,
  proxyListening,
  v2raynRunning,
  refreshing,
  theme,
  themePref,
  autostart,
  standaloneMode,
  onRefresh,
  onChangePath,
  onOpenFolder,
  onSetThemePref,
  onToggleAutostart,
  onOpenPalette,
  onOpenDiagnostics,
  onOpenConnections,
  onOpenLogs,
  onOpenRouting,
  onOpenHistory,
  onOpenBackups,
  onOpenGuard,
  onOpenStandalone,
  onOpenSection,
  onToast,
}: StatusBarProps) {
  const headerRef = useRef<HTMLElement | null>(null);
  const [menu, setMenu] = useState<HeaderMenu>(null);
  const [navActive, setNavActive] = useState<NavSection>("nodes");
  const [pathCopied, setPathCopied] = useState(false);
  const runtimeText = proxyListening ? "代理运行中" : v2raynRunning ? "核心未监听" : "代理未运行";
  const isPreview = document.documentElement.dataset.preview === "1";
  const nextPref = nextThemePref(themePref);

  useEffect(() => {
    const el = headerRef.current;
    if (!el) return;
    const update = () => {
      const height = Math.round(el.getBoundingClientRect().height);
      document.documentElement.style.setProperty("--app-header-h", `${height}px`);
    };
    update();
    const observer = new ResizeObserver(update);
    observer.observe(el);
    window.addEventListener("resize", update);
    return () => {
      observer.disconnect();
      window.removeEventListener("resize", update);
      document.documentElement.style.removeProperty("--app-header-h");
    };
  }, []);

  useEffect(() => {
    if (!menu) return;
    const onPointerDown = (event: MouseEvent) => {
      if (headerRef.current && !headerRef.current.contains(event.target as Node)) setMenu(null);
    };
    const onKeyDown = (event: KeyboardEvent) => {
      if (event.key === "Escape") setMenu(null);
    };
    document.addEventListener("mousedown", onPointerDown);
    window.addEventListener("keydown", onKeyDown);
    return () => {
      document.removeEventListener("mousedown", onPointerDown);
      window.removeEventListener("keydown", onKeyDown);
    };
  }, [menu]);

  function openSection(section: "nodes" | "traffic") {
    setNavActive(section);
    setMenu(null);
    onOpenSection(section);
  }

  function runMenuAction(action: () => void) {
    setMenu(null);
    setNavActive(null);
    action();
  }

  async function copyPath() {
    try {
      if (navigator.clipboard?.writeText) {
        await navigator.clipboard.writeText(configPath);
      } else {
        throw new Error("clipboard unavailable");
      }
      setPathCopied(true);
      window.setTimeout(() => setPathCopied(false), 1600);
    } catch {
      onToast("复制配置目录失败，请手动选择路径复制");
    }
  }

  return (
    <header className="app-header" ref={headerRef}>
      <div className="header-inner">
        <div className="brand">
          <div className="brand-mark" aria-hidden="true">
            <ShieldCheck size={21} strokeWidth={2} />
          </div>
          <div className="brand-copy">
            <div className="brand-line">
              <h1>ExitProxy</h1>
              <span className="version-chip">v0.11.0</span>
              {isPreview && (
                <span className="preview-chip" title="当前为浏览器样例数据预览，不会连接真实 v2rayN">
                  样例预览
                </span>
              )}
            </div>
            <div className="brand-sub" aria-live="polite">
              <span
                className={`status-dot ${proxyListening ? "is-online" : "is-offline"}`}
                title={v2raynRunning ? "v2rayN.exe 正在运行" : "v2rayN.exe 未运行"}
              />
              <span className="runtime-text">{runtimeText}</span>
              <button
                type="button"
                className={`mode-badge ${standaloneMode === "takeover" ? "is-takeover" : ""}`}
                onClick={onOpenStandalone}
                title={
                  standaloneMode === "takeover"
                    ? "当前由独立内核正式接管；点击打开独立内核面板管理或回滚"
                    : "当前为主模式 v2rayN；点击打开独立内核面板切换模式"
                }
                aria-label={
                  standaloneMode === "takeover"
                    ? "当前模式：独立内核接管中，打开独立内核面板"
                    : "当前模式：主模式 v2rayN，打开独立内核面板切换"
                }
              >
                <Cpu size={11} aria-hidden="true" />
                <span className="mode-long">{standaloneMode === "takeover" ? "独立内核 · 接管中" : "主模式 · v2rayN"}</span>
                <span className="mode-short">{standaloneMode === "takeover" ? "独立内核" : "主模式"}</span>
              </button>
            </div>
          </div>
        </div>

        <button
          type="button"
          className="path-chip"
          onClick={onChangePath}
          title={`更换 v2rayN 目录：${configPath}`}
          aria-label={`更换 v2rayN 目录：${configPath || "未选择"}`}
        >
          <FolderCog size={15} aria-hidden="true" />
          <span className="path-text">{configPath || "选择 v2rayN 目录"}</span>
        </button>

        <div className="header-actions">
          <button
            type="button"
            className="btn btn-secondary btn-sm palette-trigger"
            onClick={onOpenPalette}
            title="快捷搜索与命令 (Ctrl+K)"
            aria-label="打开快捷命令面板"
          >
            <Search size={15} aria-hidden="true" />
            <span className="btn-label">搜索</span>
            <kbd className="palette-trigger-kbd">Ctrl K</kbd>
          </button>
          <button
            type="button"
            className="btn btn-secondary btn-sm"
            onClick={onRefresh}
            disabled={refreshing}
            title="重新读取 v2rayN 配置"
            aria-label={refreshing ? "正在重新读取配置" : "刷新配置"}
          >
            <RefreshCw size={15} className={refreshing ? "btn-spin" : ""} aria-hidden="true" />
            <span className="btn-label">{refreshing ? "读取中" : "刷新"}</span>
          </button>
          <button
            type="button"
            className="btn btn-secondary btn-sm btn-icon"
            onClick={() => onSetThemePref(nextPref)}
            title={`主题：${themePrefLabel(themePref)}（点击切换为${themePrefLabel(nextPref)}）`}
            aria-label={`当前主题：${themePrefLabel(themePref)}，切换到${themePrefLabel(nextPref)}`}
          >
            {themeIcon(themePref, theme)}
          </button>
        </div>
      </div>

      <div className="header-nav-row">
        <nav className="primary-nav" aria-label="主导航">
          <button
            type="button"
            className={`nav-tab ${navActive === "nodes" ? "is-active" : ""}`}
            onClick={() => openSection("nodes")}
            aria-current={navActive === "nodes" ? "location" : undefined}
          >
            <Server size={15} aria-hidden="true" />
            <span>节点</span>
          </button>
          <button
            type="button"
            className={`nav-tab ${navActive === "traffic" ? "is-active" : ""}`}
            onClick={() => openSection("traffic")}
            aria-current={navActive === "traffic" ? "location" : undefined}
          >
            <BarChart3 size={15} aria-hidden="true" />
            <span>流量</span>
          </button>
          <button
            type="button"
            className="nav-tab"
            onClick={() => runMenuAction(onOpenRouting)}
          >
            <GitBranch size={15} aria-hidden="true" />
            <span>规则</span>
          </button>

          <div className="nav-menu-anchor">
            <button
              type="button"
              className={`nav-tab ${menu === "tools" ? "is-active" : ""}`}
              onClick={() => setMenu((prev) => (prev === "tools" ? null : "tools"))}
              aria-haspopup="menu"
              aria-expanded={menu === "tools"}
              aria-controls="header-tools-menu"
            >
              <Wrench size={15} aria-hidden="true" />
              <span>工具</span>
            </button>
            {menu === "tools" && (
              <div className="nav-menu" id="header-tools-menu" role="menu" aria-label="常用工具">
                <span className="nav-menu-label">常用工具</span>
                <button type="button" role="menuitem" className="nav-menu-item" onClick={() => runMenuAction(onOpenDiagnostics)}>
                  <Activity size={15} aria-hidden="true" />
                  <span>一键体检</span>
                  <small>配置 / 端口 / 路由</small>
                </button>
                <button type="button" role="menuitem" className="nav-menu-item" onClick={() => runMenuAction(onOpenConnections)}>
                  <Network size={15} aria-hidden="true" />
                  <span>活动连接</span>
                  <small>流量 / 进程</small>
                </button>
                <button type="button" role="menuitem" className="nav-menu-item" onClick={() => runMenuAction(onOpenLogs)}>
                  <FileText size={15} aria-hidden="true" />
                  <span>运行日志</span>
                  <small>筛选 / 排查</small>
                </button>
                <button type="button" role="menuitem" className="nav-menu-item" onClick={() => runMenuAction(onOpenStandalone)}>
                  <Cpu size={15} aria-hidden="true" />
                  <span>独立内核</span>
                  <small>sing-box / Mihomo</small>
                </button>
              </div>
            )}
          </div>

          <div className="nav-menu-anchor">
            <button
              type="button"
              className={`nav-tab ${menu === "more" ? "is-active" : ""}`}
              onClick={() => setMenu((prev) => (prev === "more" ? null : "more"))}
              aria-haspopup="menu"
              aria-expanded={menu === "more"}
              aria-controls="header-more-menu"
            >
              <MoreHorizontal size={15} aria-hidden="true" />
              <span>更多</span>
            </button>
            {menu === "more" && (
              <div className="nav-menu nav-menu-more" id="header-more-menu" role="menu" aria-label="更多功能与设置">
                <div className="nav-path">
                  <span className="nav-path-text" title={configPath || "未选择 v2rayN 目录"}>
                    {configPath || "未选择 v2rayN 目录"}
                  </span>
                  <button
                    type="button"
                    className="btn btn-secondary btn-xs"
                    onClick={() => void copyPath()}
                    title="复制完整配置目录"
                    aria-label="复制完整配置目录"
                  >
                    {pathCopied ? <Check size={12} aria-hidden="true" /> : <Copy size={12} aria-hidden="true" />}
                    {pathCopied ? "已复制" : "复制"}
                  </button>
                  <button
                    type="button"
                    className="btn btn-secondary btn-xs"
                    onClick={() => runMenuAction(onChangePath)}
                    title="更换 v2rayN 目录"
                  >
                    更换
                  </button>
                </div>

                <span className="nav-menu-label">低频面板</span>
                <button type="button" role="menuitem" className="nav-menu-item" onClick={() => runMenuAction(onOpenGuard)}>
                  <ShieldAlert size={15} aria-hidden="true" />
                  <span>健康守护</span>
                  <small>自动回退</small>
                </button>
                <button type="button" role="menuitem" className="nav-menu-item" onClick={() => runMenuAction(onOpenHistory)}>
                  <BarChart3 size={15} aria-hidden="true" />
                  <span>历史统计</span>
                  <small>24h / 7d</small>
                </button>
                <button type="button" role="menuitem" className="nav-menu-item" onClick={() => runMenuAction(onOpenBackups)}>
                  <History size={15} aria-hidden="true" />
                  <span>备份与恢复</span>
                  <small>差异 / 回滚</small>
                </button>

                <span className="nav-menu-label">外观与系统</span>
                <div className="nav-theme-options" role="group" aria-label="界面主题">
                  {THEME_PREF_OPTIONS.map((option) => (
                    <button
                      key={option}
                      type="button"
                      className={`nav-theme-btn ${themePref === option ? "is-active" : ""}`}
                      aria-pressed={themePref === option}
                      onClick={() => onSetThemePref(option)}
                    >
                      {themeOptionIcon(option)}
                      <span>{themePrefLabel(option)}</span>
                    </button>
                  ))}
                </div>
                <button
                  type="button"
                  role="menuitemcheckbox"
                  aria-checked={autostart}
                  className="nav-menu-item"
                  onClick={() => runMenuAction(onToggleAutostart)}
                >
                  <Power size={15} aria-hidden="true" />
                  <span>开机自启</span>
                  <small>{autostart ? "已开启" : "已关闭"}</small>
                </button>
                <button type="button" role="menuitem" className="nav-menu-item" onClick={() => runMenuAction(onOpenFolder)}>
                  <FolderOpen size={15} aria-hidden="true" />
                  <span>打开配置目录</span>
                </button>
              </div>
            )}
          </div>
        </nav>
      </div>
    </header>
  );
}