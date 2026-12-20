import { useEffect, useMemo, useRef, useState, type KeyboardEvent as ReactKeyboardEvent, type ReactNode } from "react";
import { invoke } from "@tauri-apps/api/core";
import {
  Activity,
  BarChart3,
  ChevronRight,
  Cpu,
  FileText,
  FolderOpen,
  GitBranch,
  History,
  Moon,
  Network,
  Power,
  RefreshCw,
  Search,
  Server,
  ShieldAlert,
  Sun,
  X,
} from "lucide-react";
import type { NodeInfo, PanelKind, RoutingRuleInfo, RoutingView } from "../types";

interface CommandPaletteProps {
  open: boolean;
  configPath: string;
  nodes: NodeInfo[];
  activeId: string;
  theme: "dark" | "light";
  autostart: boolean;
  onClose: () => void;
  onOpenNode: (nodeId: string) => void;
  onSwitchNode: (node: NodeInfo) => void;
  onOpenPanel: (panel: PanelKind) => void;
  onRefresh: () => void;
  onToggleTheme: () => void;
  onOpenFolder: () => void;
  onToggleAutostart: () => void;
}

type PaletteGroupName = "面板" | "快捷操作" | "节点" | "路由规则";

interface PaletteItem {
  id: string;
  kind: "action" | "panel" | "node" | "rule";
  group: PaletteGroupName;
  label: string;
  hint: string;
  keywords: string;
  icon: ReactNode;
  badge?: string;
  action: () => void;
  secondary?: {
    label: string;
    action: () => void;
  };
}

interface IndexedPaletteGroup {
  name: PaletteGroupName;
  items: Array<PaletteItem & { index: number }>;
}

const MAX_NODES = 8;
const MAX_RULES = 6;

function nodeSearchText(node: NodeInfo): string {
  return [
    node.tag,
    node.protocol,
    node.address,
    node.port,
    node.sni,
    node.network,
    node.security,
    node.active ? "活动 active" : "",
  ]
    .join(" ")
    .toLowerCase();
}

function ruleSearchText(rule: RoutingRuleInfo): string {
  return [
    rule.remarks,
    rule.outboundTag,
    rule.domains.join(" "),
    rule.ips.join(" "),
    rule.ports,
    rule.processes.join(" "),
    rule.enabled ? "启用 enabled" : "停用 disabled",
  ]
    .join(" ")
    .toLowerCase();
}

function ruleLabel(rule: RoutingRuleInfo): string {
  const remark = rule.remarks.trim();
  if (remark) return remark;
  const domain = rule.domains[0];
  if (domain) return domain;
  const ip = rule.ips[0];
  if (ip) return ip;
  return `规则 #${rule.id}`;
}

function ruleHint(rule: RoutingRuleInfo): string {
  const parts = [`出口 ${rule.outboundTag || "未指定"}`];
  if (rule.domains.length > 0) parts.push(`${rule.domains.length} 个域名`);
  if (rule.ips.length > 0) parts.push(`${rule.ips.length} 个 IP`);
  if (rule.ports) parts.push(`端口 ${rule.ports}`);
  return parts.join(" · ");
}

function matchesQuery(item: PaletteItem, tokens: string[]): boolean {
  if (tokens.length === 0) return true;
  const haystack = `${item.group} ${item.label} ${item.hint} ${item.keywords}`.toLowerCase();
  return tokens.every((token) => haystack.includes(token));
}

export default function CommandPalette({
  open,
  configPath,
  nodes,
  activeId,
  theme,
  autostart,
  onClose,
  onOpenNode,
  onSwitchNode,
  onOpenPanel,
  onRefresh,
  onToggleTheme,
  onOpenFolder,
  onToggleAutostart,
}: CommandPaletteProps) {
  const [query, setQuery] = useState("");
  const [activeIndex, setActiveIndex] = useState(0);
  const [rules, setRules] = useState<RoutingRuleInfo[]>([]);
  const [rulesLoading, setRulesLoading] = useState(false);
  const [rulesError, setRulesError] = useState<string | null>(null);
  const inputRef = useRef<HTMLInputElement>(null);
  const listRef = useRef<HTMLDivElement>(null);
  const previousFocusRef = useRef<HTMLElement | null>(null);

  useEffect(() => {
    if (!open) return;
    const previous = document.activeElement instanceof HTMLElement ? document.activeElement : null;
    previousFocusRef.current = previous;
    const previousOverflow = document.body.style.overflow;
    document.body.style.overflow = "hidden";
    setQuery("");
    setActiveIndex(0);
    const frame = window.requestAnimationFrame(() => inputRef.current?.focus());
    return () => {
      window.cancelAnimationFrame(frame);
      document.body.style.overflow = previousOverflow;
      if (previous && document.contains(previous)) previous.focus();
    };
  }, [open]);

  useEffect(() => {
    if (!open) return;
    if (!configPath) {
      setRules([]);
      setRulesError(null);
      setRulesLoading(false);
      return;
    }
    let cancelled = false;
    setRulesLoading(true);
    setRulesError(null);
    void invoke<RoutingView>("get_routing_rules", { configPath })
      .then((view) => {
        if (!cancelled) setRules(Array.isArray(view.rules) ? view.rules : []);
      })
      .catch((err) => {
        if (!cancelled) {
          setRules([]);
          setRulesError(String(err));
        }
      })
      .finally(() => {
        if (!cancelled) setRulesLoading(false);
      });
    return () => {
      cancelled = true;
    };
  }, [open, configPath]);

  const sections = useMemo<IndexedPaletteGroup[]>(() => {
    const tokens = query.trim().toLowerCase().split(/\s+/).filter(Boolean);

    const panelItems: PaletteItem[] = [
      {
        id: "panel-diagnostics",
        kind: "panel",
        group: "面板",
        label: "打开一键体检",
        hint: "检查配置、核心、代理端口、TUN、系统代理与 Clash API",
        keywords: "diagnostics health check 体检 诊断 检查",
        icon: <Activity size={16} aria-hidden="true" />,
        action: () => onOpenPanel("diagnostics"),
      },
      {
        id: "panel-routing",
        kind: "panel",
        group: "面板",
        label: "打开路由规则",
        hint: "查看当前路由、管理本地直连与规则优先级",
        keywords: "routing rules direct 路由 规则 直连 分流",
        icon: <GitBranch size={16} aria-hidden="true" />,
        action: () => onOpenPanel("routing"),
      },
      {
        id: "panel-connections",
        kind: "panel",
        group: "面板",
        label: "打开活动连接",
        hint: "查看实时流量、活动连接、按应用统计并管理单条连接",
        keywords: "connections traffic connection process app 连接 流量 域名 进程 应用 关闭 暂停 筛选",
        icon: <Network size={16} aria-hidden="true" />,
        action: () => onOpenPanel("connections"),
      },
      {
        id: "panel-logs",
        kind: "panel",
        group: "面板",
        label: "打开运行日志",
        hint: "搜索并筛选 v2rayN GUI 运行日志",
        keywords: "logs 日志 运行 排查",
        icon: <FileText size={16} aria-hidden="true" />,
        action: () => onOpenPanel("logs"),
      },
      {
        id: "panel-guard",
        kind: "panel",
        group: "面板",
        label: "打开健康守护",
        hint: "可选周期探测当前活动节点，连续失败后按顺序自动回退备用节点（默认关闭）",
        keywords: "guard health auto failover fallback 健康 守护 自动 回退 切换 备用",
        icon: <ShieldAlert size={16} aria-hidden="true" />,
        action: () => onOpenPanel("guard"),
      },
      {
        id: "panel-history",
        kind: "panel",
        group: "面板",
        label: "打开历史统计",
        hint: "可选本地 SQLite 历史记录：24 小时 / 7 天延迟可用率与流量趋势",
        keywords: "history stats sqlite 历史 统计 趋势 可用率 流量 延迟 24h 7d",
        icon: <BarChart3 size={16} aria-hidden="true" />,
        action: () => onOpenPanel("history"),
      },
      {
        id: "panel-backups",
        kind: "panel",
        group: "面板",
        label: "打开备份与恢复中心",
        hint: "查看主模式与独立内核历史备份、字段/表级差异并安全恢复",
        keywords: "backups backup restore 备份 恢复 差异 回滚",
        icon: <History size={16} aria-hidden="true" />,
        action: () => onOpenPanel("backups"),
      },
      {
        id: "panel-standalone",
        kind: "panel",
        group: "面板",
        label: "打开独立内核",
        hint: "驱动 sing-box / Mihomo / Xray，管理订阅、路由与接管",
        keywords: "standalone kernel sing-box mihomo xray 内核 独立",
        icon: <Cpu size={16} aria-hidden="true" />,
        action: () => onOpenPanel("standalone"),
      },
    ];

    const actionItems: PaletteItem[] = [
      {
        id: "action-refresh",
        kind: "action",
        group: "快捷操作",
        label: "刷新配置",
        hint: "重新读取 v2rayN 节点与当前运行状态",
        keywords: "refresh reload 刷新 重新读取 配置",
        icon: <RefreshCw size={16} aria-hidden="true" />,
        action: onRefresh,
      },
      {
        id: "action-theme",
        kind: "action",
        group: "快捷操作",
        label: theme === "dark" ? "切换到浅色主题" : "切换到深色主题",
        hint: "立即切换界面主题并记住选择",
        keywords: "theme light dark 主题 浅色 深色 切换",
        icon: theme === "dark" ? <Sun size={16} aria-hidden="true" /> : <Moon size={16} aria-hidden="true" />,
        action: onToggleTheme,
      },
      {
        id: "action-folder",
        kind: "action",
        group: "快捷操作",
        label: "打开配置目录",
        hint: configPath || "v2rayN 配置目录",
        keywords: "folder directory open 配置 目录 文件夹",
        icon: <FolderOpen size={16} aria-hidden="true" />,
        action: onOpenFolder,
      },
      {
        id: "action-autostart",
        kind: "action",
        group: "快捷操作",
        label: autostart ? "关闭开机自启" : "开启开机自启",
        hint: autostart ? "当前已开启，点击关闭" : "开启后启动时最小化到托盘",
        keywords: "autostart startup 开机 自启 启动",
        icon: <Power size={16} aria-hidden="true" />,
        badge: autostart ? "已开启" : "已关闭",
        action: onToggleAutostart,
      },
    ];

    const nodeItems: PaletteItem[] = nodes.map((node) => {
      const isActive = node.active || node.id === activeId;
      return {
        id: `node-${node.id}`,
        kind: "node",
        group: "节点",
        label: node.tag,
        hint: `${node.protocol.toUpperCase()} · ${node.address}:${node.port}`,
        keywords: nodeSearchText(node),
        icon: <Server size={16} aria-hidden="true" />,
        badge: isActive ? "当前活动" : undefined,
        action: () => onOpenNode(node.id),
        secondary: isActive
          ? undefined
          : {
              label: "切换",
              action: () => onSwitchNode(node),
            },
      };
    });

    const ruleItems: PaletteItem[] = rules.map((rule) => ({
      id: `rule-${rule.id}`,
      kind: "rule",
      group: "路由规则",
      label: ruleLabel(rule),
      hint: ruleHint(rule),
      keywords: ruleSearchText(rule),
      icon: <GitBranch size={16} aria-hidden="true" />,
      badge: rule.enabled ? "启用" : "停用",
      action: () => onOpenPanel("routing"),
    }));

    const filteredNodes = nodeItems.filter((item) => matchesQuery(item, tokens)).slice(0, MAX_NODES);
    const filteredRules = ruleItems.filter((item) => matchesQuery(item, tokens)).slice(0, MAX_RULES);
    const filteredPanels = panelItems.filter((item) => matchesQuery(item, tokens));
    const filteredActions = actionItems.filter((item) => matchesQuery(item, tokens));

    const ordered: Array<{ name: PaletteGroupName; items: PaletteItem[] }> = [
      { name: "节点", items: filteredNodes },
      { name: "面板", items: filteredPanels },
      { name: "快捷操作", items: filteredActions },
      { name: "路由规则", items: filteredRules },
    ];

    let cursor = 0;
    return ordered
      .filter((group) => group.items.length > 0)
      .map((group) => ({
        name: group.name,
        items: group.items.map((item) => {
          const index = cursor;
          cursor += 1;
          return { ...item, index };
        }),
      }));
  }, [query, nodes, activeId, rules, theme, autostart, configPath, onOpenNode, onSwitchNode, onOpenPanel, onRefresh, onToggleTheme, onOpenFolder, onToggleAutostart]);

  const flatItems = useMemo(() => sections.flatMap((section) => section.items), [sections]);

  useEffect(() => {
    setActiveIndex((prev) => {
      if (flatItems.length === 0) return 0;
      return Math.min(prev, flatItems.length - 1);
    });
  }, [flatItems.length]);

  useEffect(() => {
    if (!open) return;
    const item = flatItems[activeIndex];
    if (!item) return;
    const node = listRef.current?.querySelector<HTMLElement>(`[data-palette-index="${item.index}"]`);
    node?.scrollIntoView({ block: "nearest" });
  }, [activeIndex, flatItems, open]);

  if (!open) return null;

  const activeItem = flatItems[activeIndex] ?? null;

  function runItem(item: PaletteItem) {
    item.action();
  }

  function handleInputKeyDown(event: ReactKeyboardEvent<HTMLInputElement>) {
    if (event.key === "Escape") {
      event.preventDefault();
      onClose();
      return;
    }
    if (event.key === "ArrowDown") {
      event.preventDefault();
      if (flatItems.length > 0) setActiveIndex((prev) => (prev + 1) % flatItems.length);
      return;
    }
    if (event.key === "ArrowUp") {
      event.preventDefault();
      if (flatItems.length > 0) setActiveIndex((prev) => (prev - 1 + flatItems.length) % flatItems.length);
      return;
    }
    if (event.key === "Enter") {
      event.preventDefault();
      if (!activeItem) return;
      if ((event.ctrlKey || event.metaKey) && activeItem.secondary) {
        activeItem.secondary.action();
        return;
      }
      runItem(activeItem);
    }
  }

  const statusText = rulesLoading
    ? "正在读取路由规则…"
    : rulesError
      ? `路由规则加载失败（仍可打开路由面板）：${rulesError}`
      : `${rules.length} 条路由规则可搜索`;

  return (
    <div
      className="palette-overlay"
      onMouseDown={(event) => {
        if (event.target === event.currentTarget) onClose();
      }}
    >
      <section
        className="palette-panel"
        role="dialog"
        aria-modal="true"
        aria-label="快捷命令面板"
        onKeyDown={(event) => {
          if (event.key === "Escape") {
            event.preventDefault();
            event.stopPropagation();
            onClose();
          }
        }}
      >
        <div className="palette-input-row">
          <Search size={18} className="palette-search-icon" aria-hidden="true" />
          <input
            ref={inputRef}
            className="palette-input"
            type="text"
            value={query}
            onChange={(event) => {
              setQuery(event.target.value);
              setActiveIndex(0);
            }}
            onKeyDown={handleInputKeyDown}
            placeholder="搜索节点、路由规则、面板或操作…"
            aria-label="搜索节点、路由规则、面板或操作"
            aria-controls="palette-results"
            aria-activedescendant={activeItem ? `palette-opt-${activeItem.index}` : undefined}
            autoComplete="off"
            spellCheck={false}
          />
          <button type="button" className="palette-close" onClick={onClose} aria-label="关闭快捷命令面板">
            <X size={16} aria-hidden="true" />
          </button>
        </div>

        <div className="palette-results" id="palette-results" role="listbox" ref={listRef}>
          {sections.length > 0 ? (
            sections.map((section) => (
              <div className="palette-section" key={section.name}>
                <div className="palette-section-label">
                  <span>{section.name}</span>
                  <b>{section.items.length}</b>
                </div>
                {section.items.map((item) => {
                  const selected = item.index === activeIndex;
                  return (
                    <div
                      key={item.id}
                      className={`palette-row ${selected ? "is-active" : ""}`}
                      onMouseEnter={() => setActiveIndex(item.index)}
                    >
                      <button
                        type="button"
                        id={`palette-opt-${item.index}`}
                        data-palette-index={item.index}
                        className="palette-item-main"
                        role="option"
                        aria-selected={selected}
                        onClick={() => runItem(item)}
                      >
                        <span className="palette-item-icon" aria-hidden="true">
                          {item.icon}
                        </span>
                        <span className="palette-item-copy">
                          <strong>{item.label}</strong>
                          <small>{item.hint}</small>
                        </span>
                        {item.badge && <span className="palette-item-badge">{item.badge}</span>}
                        <ChevronRight size={14} className="palette-item-arrow" aria-hidden="true" />
                      </button>
                      {item.secondary && (
                        <button
                          type="button"
                          className="palette-secondary-btn"
                          onClick={() => item.secondary?.action()}
                          title={`将「${item.label}」设为活动节点`}
                        >
                          {item.secondary.label}
                        </button>
                      )}
                    </div>
                  );
                })}
              </div>
            ))
          ) : (
            <div className="palette-empty">
              <Search size={20} aria-hidden="true" />
              <strong>没有匹配的结果</strong>
              <p>换一个关键词，试试节点名、协议、域名、IP 或“体检”“刷新”“主题”。</p>
            </div>
          )}
        </div>

        <div className="palette-footer">
          <span className="palette-status">{statusText}</span>
          <div className="palette-keys" aria-hidden="true">
            <span><kbd>↑</kbd><kbd>↓</kbd>选择</span>
            <span><kbd>Enter</kbd>打开</span>
            <span><kbd>Esc</kbd>关闭</span>
          </div>
        </div>
      </section>
    </div>
  );
}