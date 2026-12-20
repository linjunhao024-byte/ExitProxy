import { useEffect, useRef, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import {
  ArrowDown,
  ArrowUp,
  BarChart3,
  ChevronDown,
  ChevronRight,
  Copy,
  GitBranch,
  Loader2,
  Network,
  Pause,
  Play,
  RefreshCw,
  Search,
  ShieldCheck,
  X,
  XCircle,
} from "lucide-react";
import Modal from "./Modal";
import type { ConnectionInfo, TrafficSnapshot } from "../types";
import {
  buildAppTrafficRanks,
  connectionFilterOptions,
  connectionTarget,
  filterConnections,
  formatConnectionInfo,
  groupConnections,
  processLabel,
  type ConnectionGroup,
  type ConnectionGroupMode,
} from "../connections";
import { copyToClipboard, formatBytes, formatRate } from "../utils";

interface ConnectionsPanelProps {
  configPath: string;
  onClose: () => void;
  onDirectTarget: (target: string) => void;
  onExplainRoute: (target: string, port?: number) => void;
  onToast: (message: string) => void;
}

function startLabel(raw: string): string {
  if (!raw) return "—";
  const date = new Date(raw);
  if (Number.isNaN(date.getTime())) return raw;
  return date.toLocaleTimeString("zh-CN", { hour12: false });
}

function destinationText(conn: ConnectionInfo): string {
  const host = conn.host || conn.destination || "未知目标";
  if (!conn.destination || conn.destination === host) {
    return conn.port ? `${host}:${conn.port}` : host;
  }
  return `${host} → ${conn.destination}${conn.port ? `:${conn.port}` : ""}`;
}


function shareLabel(value: number, total: number): string {
  if (total <= 0 || value <= 0) return "0%";
  const pct = (value / total) * 100;
  return pct < 1 ? "<1%" : `${Math.round(pct)}%`;
}

export default function ConnectionsPanel({
  configPath,
  onClose,
  onDirectTarget,
  onExplainRoute,
  onToast,
}: ConnectionsPanelProps) {
  const [snapshot, setSnapshot] = useState<TrafficSnapshot | null>(null);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<string | null>(null);
  const [query, setQuery] = useState("");
  const [paused, setPaused] = useState(false);
  const [processFilter, setProcessFilter] = useState("all");
  const [ruleFilter, setRuleFilter] = useState("all");
  const [chainFilter, setChainFilter] = useState("all");
  const [groupMode, setGroupMode] = useState<ConnectionGroupMode>("none");
  const [collapsedGroups, setCollapsedGroups] = useState<Set<string>>(new Set());
  const [selectedIds, setSelectedIds] = useState<Set<string>>(new Set());
  const [bulkClosing, setBulkClosing] = useState(false);
  const [confirmBulkClose, setConfirmBulkClose] = useState(false);
  const [closingId, setClosingId] = useState<string | null>(null);
  const [confirmCloseId, setConfirmCloseId] = useState<string | null>(null);
  const mounted = useRef(true);
  const busy = useRef(false);
  const pausedRef = useRef(false);
  const requestSeq = useRef(0);

  useEffect(() => {
    mounted.current = true;
    pausedRef.current = false;
    setPaused(false);
    setQuery("");
    setProcessFilter("all");
    setRuleFilter("all");
    setChainFilter("all");
    setGroupMode("none");
    setCollapsedGroups(new Set());
    setSelectedIds(new Set());
    setConfirmBulkClose(false);
    setConfirmCloseId(null);
    void load(false);
    const timer = window.setInterval(() => {
      if (pausedRef.current) return;
      if (document.visibilityState !== "visible") return;
      void load(true);
    }, 2500);
    return () => {
      mounted.current = false;
      window.clearInterval(timer);
    };
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [configPath]);

  useEffect(() => {
    if (!confirmCloseId) return;
    const timer = window.setTimeout(() => {
      setConfirmCloseId((current) => (current === confirmCloseId ? null : current));
    }, 4000);
    return () => window.clearTimeout(timer);
  }, [confirmCloseId]);

  useEffect(() => {
    if (!confirmBulkClose) return;
    const timer = window.setTimeout(() => setConfirmBulkClose(false), 4000);
    return () => window.clearTimeout(timer);
  }, [confirmBulkClose]);

  useEffect(() => {
    setSelectedIds((prev) => {
      if (prev.size === 0) return prev;
      const liveIds = new Set((snapshot?.connections ?? []).map((conn) => conn.id));
      let changed = false;
      const next = new Set<string>();
      for (const id of prev) {
        if (liveIds.has(id)) next.add(id);
        else changed = true;
      }
      return changed ? next : prev;
    });
  }, [snapshot]);

  async function load(silent: boolean, force = false) {
    if (busy.current && !force) return;
    busy.current = true;
    const seq = ++requestSeq.current;
    if (!silent) {
      setLoading(true);
      setError(null);
    }
    try {
      const data = await invoke<TrafficSnapshot>("get_traffic_snapshot", { configPath });
      if (mounted.current && seq === requestSeq.current) {
        setSnapshot(data);
        setError(null);
      }
    } catch (err) {
      if (mounted.current && seq === requestSeq.current && !silent) setError(String(err));
    } finally {
      if (seq === requestSeq.current) {
        busy.current = false;
        if (mounted.current && !silent) setLoading(false);
      }
    }
  }

  function togglePaused() {
    const next = !paused;
    pausedRef.current = next;
    setPaused(next);
  }

  function clearFilters() {
    setQuery("");
    setProcessFilter("all");
    setRuleFilter("all");
    setChainFilter("all");
  }

  async function handleCloseConnection(conn: ConnectionInfo) {
    const id = conn.id.trim();
    if (!id || closingId) return;
    if (confirmCloseId !== id) {
      setConfirmCloseId(id);
      return;
    }
    setConfirmCloseId(null);
    setClosingId(id);
    const target = connectionTarget(conn) || destinationText(conn);
    try {
      await invoke("close_connection", { configPath, connectionId: id });
      if (mounted.current) {
        setSnapshot((prev) => {
          if (!prev) return prev;
          return {
            ...prev,
            totalConnections: Math.max(0, prev.totalConnections - 1),
            connections: prev.connections.filter((item) => item.id !== id),
          };
        });
        setSelectedIds((prev) => {
          if (!prev.has(id)) return prev;
          const next = new Set(prev);
          next.delete(id);
          return next;
        });
        onToast(`已关闭连接：${target}`);
      }
      void load(true, true);
    } catch (err) {
      onToast(`关闭连接失败：${String(err)}`);
    } finally {
      if (mounted.current) setClosingId(null);
    }
  }

  async function copyText(text: string, okMessage: string) {
    if (!text) return;
    const ok = await copyToClipboard(text);
    onToast(ok ? okMessage : "复制失败，请检查剪贴板权限");
  }

  async function copyTarget(target: string) {
    if (!target) return;
    const ok = await copyToClipboard(target);
    if (ok) {
      onToast(`已复制：${target}`);
    } else {
      onToast("复制失败，请检查剪贴板权限");
    }
  }

  function toggleConnectionSelected(id: string) {
    if (!id) return;
    setConfirmBulkClose(false);
    setSelectedIds((prev) => {
      const next = new Set(prev);
      if (next.has(id)) next.delete(id);
      else next.add(id);
      return next;
    });
  }

  function toggleGroupCollapsed(key: string) {
    setCollapsedGroups((prev) => {
      const next = new Set(prev);
      if (next.has(key)) next.delete(key);
      else next.add(key);
      return next;
    });
  }

  function selectGroup(group: ConnectionGroup) {
    setConfirmBulkClose(false);
    setSelectedIds((prev) => {
      const next = new Set(prev);
      for (const conn of group.connections) if (conn.id) next.add(conn.id);
      return next;
    });
  }

  function toggleAllFiltered() {
    setConfirmBulkClose(false);
    setSelectedIds((prev) => {
      const next = new Set(prev);
      const allSelected = filteredConnections.length > 0 && filteredConnections.every((conn) => next.has(conn.id));
      for (const conn of filteredConnections) {
        if (!conn.id) continue;
        if (allSelected) next.delete(conn.id);
        else next.add(conn.id);
      }
      return next;
    });
  }

  async function copySelectedTargets() {
    const targets = Array.from(
      new Set(selectedConnections.map((conn) => connectionTarget(conn)).filter(Boolean)),
    );
    if (targets.length === 0) return;
    await copyText(targets.join("\n"), `已复制 ${targets.length} 个目标`);
  }

  async function handleBulkClose() {
    if (bulkClosing || selectedConnections.length === 0) return;
    if (!confirmBulkClose) {
      setConfirmBulkClose(true);
      return;
    }
    setConfirmBulkClose(false);
    setBulkClosing(true);
    const targets = selectedConnections.filter((conn) => conn.id.trim());
    const results = await Promise.allSettled(
      targets.map((conn) => invoke("close_connection", { configPath, connectionId: conn.id.trim() })),
    );
    if (!mounted.current) return;
    const closedIds = new Set<string>();
    for (let index = 0; index < targets.length; index += 1) {
      if (results[index].status === "fulfilled") closedIds.add(targets[index].id);
    }
    const failed = targets.length - closedIds.size;
    if (closedIds.size > 0) {
      setSnapshot((prev) => {
        if (!prev) return prev;
        return {
          ...prev,
          totalConnections: Math.max(0, prev.totalConnections - closedIds.size),
          connections: prev.connections.filter((item) => !closedIds.has(item.id)),
        };
      });
      setSelectedIds(new Set());
    }
    onToast(
      closedIds.size > 0
        ? `已批量关闭 ${closedIds.size} 条连接${failed > 0 ? `，失败 ${failed} 条` : ""}`
        : `关闭所选连接失败${failed > 0 ? `（${failed} 条）` : ""}`,
    );
    setBulkClosing(false);
    void load(true, true);
  }

  const connections = snapshot?.connections ?? [];
  const { processes, rules, chains } = connectionFilterOptions(connections);
  const keyword = query.trim();
  const filteredConnections = filterConnections(connections, {
    keyword,
    process: processFilter,
    rule: ruleFilter,
    chain: chainFilter,
  });
  const groupedConnections = groupConnections(filteredConnections, groupMode);
  const selectedConnections = connections.filter((conn) => selectedIds.has(conn.id));
  const allFilteredSelected =
    filteredConnections.length > 0 && filteredConnections.every((conn) => selectedIds.has(conn.id));
  const hasActiveFilters = Boolean(keyword) || processFilter !== "all" || ruleFilter !== "all" || chainFilter !== "all";

  const totalTraffic = connections.reduce((sum, conn) => sum + conn.upload + conn.download, 0);
  const domainMap = new Map<string, { key: string; host: string; upload: number; download: number; count: number }>();
  for (const conn of connections) {
    const host = connectionTarget(conn) || "未知目标";
    const key = host.toLowerCase();
    const current = domainMap.get(key);
    if (current) {
      current.upload += conn.upload;
      current.download += conn.download;
      current.count += 1;
    } else {
      domainMap.set(key, { key, host, upload: conn.upload, download: conn.download, count: 1 });
    }
  }
  const domainRanks = [...domainMap.values()]
    .map((item) => ({ ...item, total: item.upload + item.download }))
    .sort((a, b) => b.total - a.total)
    .slice(0, 5);
  const domainMax = domainRanks[0]?.total ?? 0;
  const appRanks = buildAppTrafficRanks(connections).slice(0, 5);
  const appMax = appRanks[0]?.total ?? 0;
  const connectionRanks = [...connections]
    .map((conn) => ({ conn, total: conn.upload + conn.download }))
    .sort((a, b) => b.total - a.total)
    .slice(0, 5);
  const connectionMax = connectionRanks[0]?.total ?? 0;
  const partialSnapshot =
    snapshot && snapshot.totalConnections > connections.length
      ? ` · 当前返回 ${connections.length}/${snapshot.totalConnections} 条`
      : "";

  function renderConnectionItem(conn: ConnectionInfo) {
    const target = connectionTarget(conn);
    const closing = closingId === conn.id;
    const confirming = confirmCloseId === conn.id;
    const selected = Boolean(conn.id && selectedIds.has(conn.id));
    return (
      <li
        key={conn.id || `${conn.destination}-${conn.port}-${conn.start}`}
        className={`conn-item ${selected ? "is-selected" : ""}`}
      >
        <div className="conn-main">
          <div className="conn-head">
            <input
              type="checkbox"
              className="node-select-check conn-select-check"
              checked={selected}
              onChange={() => toggleConnectionSelected(conn.id)}
              disabled={!conn.id}
              aria-label={selected ? `取消选择连接 ${destinationText(conn)}` : `选择连接 ${destinationText(conn)}`}
            />
            <strong className="conn-dest" title={destinationText(conn)}>
              {destinationText(conn)}
            </strong>
            <span className="mini-tag">{conn.network ? conn.network.toUpperCase() : "TCP"}</span>
          </div>
          <div className="conn-sub">
            <span className="conn-process" title={conn.process ? `进程：${conn.process}` : "进程信息未记录"}>
              进程：{conn.process ? processLabel(conn.process) : "未记录"}
            </span>
            <span title={conn.chains.join(" → ")}>
              链路：{conn.chains.length > 0 ? conn.chains.join(" → ") : "—"}
            </span>
            {(conn.rule || conn.rulePayload) && (
              <span className="conn-rule" title={`${conn.rule} ${conn.rulePayload}`}>
                规则：{conn.rule || "匹配"}
                {conn.rulePayload ? ` · ${conn.rulePayload}` : ""}
              </span>
            )}
            <span>开始：{startLabel(conn.start)}</span>
          </div>
        </div>
        <div className="conn-side">
          <div className="conn-stats" aria-label="连接流量">
            <span className="conn-stat">
              <ArrowUp size={13} aria-hidden="true" />
              {formatBytes(conn.upload)}
            </span>
            <span className="conn-stat">
              <ArrowDown size={13} aria-hidden="true" />
              {formatBytes(conn.download)}
            </span>
          </div>
          <div className="conn-actions">
            <button
              type="button"
              className="btn btn-ghost btn-icon btn-xs"
              onClick={() => void copyTarget(target)}
              disabled={!target}
              title={target ? `复制目标：${target}` : "没有可复制的目标"}
              aria-label="复制目标域名或 IP"
            >
              <Copy size={14} aria-hidden="true" />
            </button>
            <button
              type="button"
              className="btn btn-ghost btn-icon btn-xs"
              onClick={() => void copyText(formatConnectionInfo(conn), "已复制连接信息")}
              title="复制完整连接信息（目标、进程、链路、规则与流量）"
              aria-label="复制完整连接信息"
            >
              <Copy size={13} aria-hidden="true" />
            </button>
            <button
              type="button"
              className="btn btn-secondary btn-xs"
              onClick={() => onExplainRoute(target, conn.port || undefined)}
              disabled={!target}
              title="打开路由命中诊断并预填该目标与端口"
            >
              <GitBranch size={13} aria-hidden="true" />
              解释路由
            </button>
            <button
              type="button"
              className="btn btn-secondary btn-xs"
              onClick={() => onDirectTarget(target)}
              disabled={!target}
              title="把该目标填入本地直连规则"
            >
              <ShieldCheck size={13} aria-hidden="true" />
              设为直连
            </button>
            <button
              type="button"
              className={`btn btn-xs${confirming ? " btn-danger" : " btn-ghost conn-close-btn"}`}
              onClick={() => void handleCloseConnection(conn)}
              disabled={!conn.id || closing}
              title={
                !conn.id
                  ? "该连接没有 ID，无法关闭"
                  : confirming
                    ? "再次点击确认关闭此连接（仅影响这一条连接）"
                    : "关闭此单条连接（不影响其他连接）"
              }
              aria-label={confirming ? "确认关闭此连接" : "关闭此连接"}
            >
              {closing ? (
                <Loader2 size={13} className="btn-spin" aria-hidden="true" />
              ) : (
                <XCircle size={13} aria-hidden="true" />
              )}
              {closing ? "关闭中" : confirming ? "确认关闭" : "关闭"}
            </button>
          </div>
        </div>
      </li>
    );
  }

  return (
    <Modal
      title="活动连接"
      eyebrow="Connections"
      icon={<Network size={19} aria-hidden="true" />}
      size="xl"
      onClose={onClose}
      subtitle={
        snapshot?.available
          ? `${snapshot.totalConnections} 条连接 · ${formatRate(snapshot.upBps)} 上行 · ${formatRate(snapshot.downBps)} 下行`
          : "通过 Clash API 读取当前连接"
      }
      footer={
        <>
          <span className="foot-hint">
            {paused ? "已暂停自动刷新 · 可手动刷新当前快照" : "每 2.5 秒自动刷新 · 排行随活动连接更新"}
          </span>
          <button
            type="button"
            className={`btn btn-secondary btn-sm${paused ? " is-on" : ""}`}
            onClick={togglePaused}
            aria-pressed={paused}
            title={paused ? "恢复每 2.5 秒自动刷新连接快照" : "暂停自动刷新，保留当前连接快照"}
          >
            {paused ? <Play size={14} aria-hidden="true" /> : <Pause size={14} aria-hidden="true" />}
            {paused ? "继续刷新" : "暂停刷新"}
          </button>
          <button
            type="button"
            className="btn btn-secondary btn-sm"
            onClick={() => void load(false, true)}
            disabled={loading}
          >
            <RefreshCw size={14} className={loading ? "btn-spin" : ""} aria-hidden="true" />
            立即刷新
          </button>
        </>
      }
    >
      {loading && !snapshot ? (
        <div className="panel-empty">
          <Loader2 size={20} className="btn-spin" aria-hidden="true" />
          <span>正在读取活动连接…</span>
        </div>
      ) : error ? (
        <div className="panel-error">
          <XCircle size={18} aria-hidden="true" />
          <span>{error}</span>
        </div>
      ) : snapshot && !snapshot.available ? (
        <div className="panel-error">
          <XCircle size={18} aria-hidden="true" />
          <span>{snapshot.error ?? "实时流量接口不可用，请确认 TUN / sing-box 核心服务正在运行。"}</span>
        </div>
      ) : (
        <>
          {snapshot?.error && (
            <div className="inline-note is-warn">
              <XCircle size={15} aria-hidden="true" />
              <span>{snapshot.error}</span>
            </div>
          )}
          {paused && (
            <div className="inline-note is-warn" role="status">
              <Pause size={15} aria-hidden="true" />
              <span>已暂停自动刷新，当前显示暂停时刻的连接快照；点击底部“继续刷新”恢复自动更新。</span>
            </div>
          )}
          {connections.length > 0 && (
            <section className="conn-rank" aria-label="流量排行">
              <div className="conn-rank-head">
                <span className="conn-rank-title">
                  <BarChart3 size={15} aria-hidden="true" />
                  <h3>流量排行</h3>
                </span>
                <span className="conn-rank-hint">Top 5 · 按当前活动连接累计流量统计{partialSnapshot}</span>
              </div>
              <div className="conn-rank-grid">
                <article className="conn-rank-card">
                  <header className="conn-rank-card-head">
                    <h4>Top 域名</h4>
                    <span>按域名聚合</span>
                  </header>
                  <ol className="conn-rank-list">
                    {domainRanks.map((item, index) => (
                      <li className="conn-rank-item" key={item.key}>
                        <span className="conn-rank-no">{String(index + 1).padStart(2, "0")}</span>
                        <div className="conn-rank-main">
                          <div className="conn-rank-line">
                            <strong title={item.host}>{item.host}</strong>
                            <span className="conn-rank-total mono">{formatBytes(item.total)}</span>
                          </div>
                          <div className="conn-rank-bar" aria-hidden="true">
                            <span style={{ width: `${domainMax > 0 && item.total > 0 ? Math.max(4, (item.total / domainMax) * 100) : 0}%` }} />
                          </div>
                          <div className="conn-rank-sub">
                            <span>{item.count} 条连接</span>
                            <span>占 {shareLabel(item.total, totalTraffic)}</span>
                          </div>
                        </div>
                      </li>
                    ))}
                  </ol>
                </article>

                <article className="conn-rank-card">
                  <header className="conn-rank-card-head">
                    <h4>Top 应用</h4>
                    <span>按进程聚合</span>
                  </header>
                  <ol className="conn-rank-list">
                    {appRanks.map((item, index) => (
                      <li className="conn-rank-item" key={item.key}>
                        <span className="conn-rank-no">{String(index + 1).padStart(2, "0")}</span>
                        <div className="conn-rank-main">
                          <div className="conn-rank-line">
                            <strong title={item.path ? `${item.label} · ${item.path}` : "未知进程"}>{item.label}</strong>
                            <span className="conn-rank-total mono">{formatBytes(item.total)}</span>
                          </div>
                          <div className="conn-rank-bar" aria-hidden="true">
                            <span style={{ width: `${appMax > 0 && item.total > 0 ? Math.max(4, (item.total / appMax) * 100) : 0}%` }} />
                          </div>
                          <div className="conn-rank-sub">
                            <span title={`${item.count} 条连接 · 上行 ${formatBytes(item.upload)} · 下行 ${formatBytes(item.download)}`}>
                              {item.count} 条连接 · ↑ {formatBytes(item.upload)} ↓ {formatBytes(item.download)}
                            </span>
                            <span>占 {shareLabel(item.total, totalTraffic)}</span>
                          </div>
                        </div>
                      </li>
                    ))}
                  </ol>
                </article>

                <article className="conn-rank-card">
                  <header className="conn-rank-card-head">
                    <h4>Top 连接</h4>
                    <span>按单条累计流量</span>
                  </header>
                  <ol className="conn-rank-list">
                    {connectionRanks.map(({ conn, total }, index) => {
                      const host = connectionTarget(conn) || "未知目标";
                      const target = conn.port ? `${host}:${conn.port}` : host;
                      const chainText = conn.chains.length > 0 ? conn.chains.join(" → ") : "—";
                      const key = conn.id || `${conn.destination}-${conn.port}-${conn.start}`;
                      return (
                        <li className="conn-rank-item" key={`${key}-${index}`}>
                          <span className="conn-rank-no">{String(index + 1).padStart(2, "0")}</span>
                          <div className="conn-rank-main">
                            <div className="conn-rank-line">
                              <strong title={`${target} · 上行 ${formatBytes(conn.upload)} · 下行 ${formatBytes(conn.download)}`}>
                                {target}
                              </strong>
                              <span className="conn-rank-total mono">{formatBytes(total)}</span>
                            </div>
                            <div className="conn-rank-bar" aria-hidden="true">
                              <span style={{ width: `${connectionMax > 0 && total > 0 ? Math.max(4, (total / connectionMax) * 100) : 0}%` }} />
                            </div>
                            <div className="conn-rank-sub">
                              <span title={`链路：${chainText}`}>链路：{chainText}</span>
                              <span>占 {shareLabel(total, totalTraffic)}</span>
                            </div>
                          </div>
                        </li>
                      );
                    })}
                  </ol>
                </article>
              </div>
            </section>
          )}
          {connections.length > 0 && (
            <div className="conn-toolbar">
              <div className="conn-toolbar-top">
                <div className="conn-search">
                  <Search size={15} aria-hidden="true" />
                  <input
                    className="route-input"
                    type="text"
                    value={query}
                    onChange={(e) => setQuery(e.target.value)}
                    placeholder="搜索域名、IP、进程、规则或链路…"
                    aria-label="搜索活动连接"
                  />
                  {query && (
                    <button
                      type="button"
                      className="btn btn-ghost btn-icon btn-xs"
                      onClick={() => setQuery("")}
                      aria-label="清除连接搜索"
                      title="清除搜索"
                    >
                      <X size={14} aria-hidden="true" />
                    </button>
                  )}
                </div>
                <div className="conn-toolbar-meta">
                  <span className="conn-filter-count">
                    显示 {filteredConnections.length} / {connections.length} 条
                  </span>
                  {hasActiveFilters && (
                    <button type="button" className="btn btn-ghost btn-xs" onClick={clearFilters}>
                      清空筛选
                    </button>
                  )}
                </div>
              </div>
              <div className="conn-filters" role="group" aria-label="按进程、规则或链路筛选连接">
                <label className="conn-filter-field">
                  <span>进程</span>
                  <select
                    className="conn-filter-select"
                    value={processFilter}
                    onChange={(e) => setProcessFilter(e.target.value)}
                    disabled={processes.length === 0}
                    aria-label="按进程筛选"
                  >
                    <option value="all">全部进程</option>
                    {processes.map((process) => (
                      <option key={process} value={process} title={process}>
                        {processLabel(process)}
                      </option>
                    ))}
                  </select>
                </label>
                <label className="conn-filter-field">
                  <span>规则</span>
                  <select
                    className="conn-filter-select"
                    value={ruleFilter}
                    onChange={(e) => setRuleFilter(e.target.value)}
                    disabled={rules.length === 0}
                    aria-label="按规则筛选"
                  >
                    <option value="all">全部规则</option>
                    {rules.map((rule) => (
                      <option key={rule} value={rule}>
                        {rule}
                      </option>
                    ))}
                  </select>
                </label>
                <label className="conn-filter-field">
                  <span>链路</span>
                  <select
                    className="conn-filter-select"
                    value={chainFilter}
                    onChange={(e) => setChainFilter(e.target.value)}
                    disabled={chains.length === 0}
                    aria-label="按链路筛选"
                  >
                    <option value="all">全部链路</option>
                    {chains.map((chain) => (
                      <option key={chain} value={chain}>
                        {chain}
                      </option>
                    ))}
                  </select>
                </label>
              </div>
              <div className="conn-view-row">
                <div className="conn-group-switch" role="group" aria-label="连接聚合方式">
                  <button
                    type="button"
                    className={groupMode === "none" ? "is-active" : ""}
                    aria-pressed={groupMode === "none"}
                    onClick={() => setGroupMode("none")}
                  >
                    列表
                  </button>
                  <button
                    type="button"
                    className={groupMode === "domain" ? "is-active" : ""}
                    aria-pressed={groupMode === "domain"}
                    onClick={() => setGroupMode("domain")}
                  >
                    按域名
                  </button>
                  <button
                    type="button"
                    className={groupMode === "process" ? "is-active" : ""}
                    aria-pressed={groupMode === "process"}
                    onClick={() => setGroupMode("process")}
                  >
                    按进程
                  </button>
                  <button
                    type="button"
                    className={groupMode === "chain" ? "is-active" : ""}
                    aria-pressed={groupMode === "chain"}
                    onClick={() => setGroupMode("chain")}
                  >
                    按链路
                  </button>
                </div>
                <label className="conn-select-all">
                  <input
                    type="checkbox"
                    className="node-select-check"
                    checked={allFilteredSelected}
                    onChange={toggleAllFiltered}
                    disabled={filteredConnections.length === 0}
                  />
                  选择当前 {filteredConnections.length} 条
                </label>
              </div>
              {selectedConnections.length > 0 && (
                <div className="selection-bar conn-bulk-bar" role="group" aria-label="已选连接批量操作">
                  <span className="selection-count">
                    已选 <b>{selectedConnections.length}</b> 条
                  </span>
                  <button type="button" className="btn btn-ghost btn-xs" onClick={() => void copySelectedTargets()}>
                    <Copy size={12} aria-hidden="true" />
                    复制目标
                  </button>
                  <button
                    type="button"
                    className={`btn btn-xs${confirmBulkClose ? " btn-danger" : " btn-secondary"}`}
                    onClick={() => void handleBulkClose()}
                    disabled={bulkClosing}
                  >
                    {bulkClosing ? (
                      <Loader2 size={12} className="btn-spin" aria-hidden="true" />
                    ) : (
                      <XCircle size={12} aria-hidden="true" />
                    )}
                    {bulkClosing ? "关闭中…" : confirmBulkClose ? "再次点击确认关闭" : "关闭所选"}
                  </button>
                  <button
                    type="button"
                    className="btn btn-ghost btn-xs"
                    onClick={() => {
                      setSelectedIds(new Set());
                      setConfirmBulkClose(false);
                    }}
                  >
                    <X size={12} aria-hidden="true" />
                    取消选择
                  </button>
                </div>
              )}
            </div>
          )}
          {connections.length === 0 ? (
            <div className="panel-empty">
              <Network size={20} aria-hidden="true" />
              <span>当前没有活动连接</span>
            </div>
          ) : filteredConnections.length === 0 ? (
            <div className="panel-empty">
              <Network size={20} aria-hidden="true" />
              <span>没有匹配当前筛选的连接</span>
              <button type="button" className="btn btn-secondary btn-sm" onClick={clearFilters}>
                清空筛选
              </button>
            </div>
          ) : groupMode !== "none" ? (
            <div className="conn-groups">
              {groupedConnections.map((group) => {
                const collapsed = collapsedGroups.has(group.key);
                return (
                  <section className="conn-group" key={group.key}>
                    <div className="conn-group-head">
                      <button
                        type="button"
                        className="conn-group-toggle"
                        aria-expanded={!collapsed}
                        onClick={() => toggleGroupCollapsed(group.key)}
                      >
                        {collapsed ? (
                          <ChevronRight size={15} aria-hidden="true" />
                        ) : (
                          <ChevronDown size={15} aria-hidden="true" />
                        )}
                        <strong title={group.label}>{group.label}</strong>
                        <span className="chip-count">{group.count}</span>
                      </button>
                      <span className="conn-group-meta mono">
                        ↑ {formatBytes(group.upload)} · ↓ {formatBytes(group.download)}
                      </span>
                      <button
                        type="button"
                        className="btn btn-ghost btn-xs"
                        onClick={() => selectGroup(group)}
                      >
                        选择本组
                      </button>
                    </div>
                    {!collapsed && (
                      <ul className="conn-list">
                        {group.connections.map((conn) => renderConnectionItem(conn))}
                      </ul>
                    )}
                  </section>
                );
              })}
            </div>
          ) : (
            <ul className="conn-list">{filteredConnections.map((conn) => renderConnectionItem(conn))}</ul>
          )}
        </>
      )}
    </Modal>
  );
}