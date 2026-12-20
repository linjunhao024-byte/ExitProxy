import { useEffect, useMemo, useRef, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { confirm } from "@tauri-apps/plugin-dialog";
import {
  AlertTriangle,
  BarChart3,
  Check,
  Database,
  Download,
  FileText,
  Info,
  Loader2,
  RefreshCw,
  Trash2,
} from "lucide-react";
import Modal from "./Modal";
import type {
  HistoryLatencyBucket,
  HistorySettingsView,
  HistoryStats,
  HistoryTrafficBucket,
} from "../types";
import { copyToClipboard, formatBytes, formatDateTime, formatRate } from "../utils";
import {
  buildAvailabilityTimeline,
  buildFaultWindows,
  buildHistoryCsv,
  buildHistoryReportText,
  formatCsvTime,
} from "../history-insights";

interface HistoryPanelProps {
  onClose: () => void;
  onToast: (message: string) => void;
}

type HistoryWindow = "24h" | "7d";

function pad2(value: number): string {
  return String(value).padStart(2, "0");
}

function bucketText(ts: number, range: HistoryWindow): string {
  const date = new Date(ts * 1000);
  const clock = `${pad2(date.getHours())}:${pad2(date.getMinutes())}`;
  if (range === "24h") return clock;
  return `${pad2(date.getMonth() + 1)}-${pad2(date.getDate())}`;
}

function percentText(value: number, hasSamples: boolean): string {
  return hasSamples ? `${value.toFixed(1)}%` : "—";
}

function niceCeil(value: number): number {
  if (!Number.isFinite(value) || value <= 0) return 1;
  const power = 10 ** Math.floor(Math.log10(value));
  const normalized = value / power;
  const step = normalized <= 1 ? 1 : normalized <= 2 ? 2 : normalized <= 5 ? 5 : 10;
  return step * power;
}

function ChartAxis({ series, range }: { series: { ts: number }[]; range: HistoryWindow }) {
  const first = series[0]?.ts ?? 0;
  const middle = series[Math.floor(series.length / 2)]?.ts ?? 0;
  const last = series[series.length - 1]?.ts ?? 0;
  return (
    <div className="history-chart-axis" aria-hidden="true">
      <span>{bucketText(first, range)}</span>
      <span>{bucketText(middle, range)}</span>
      <span>{bucketText(last, range)}</span>
    </div>
  );
}

function TrafficBars({
  series,
  range,
}: {
  series: HistoryTrafficBucket[];
  range: HistoryWindow;
}) {
  const peakDown = Math.max(0, ...series.map((bucket) => bucket.downBps));
  const peakUp = Math.max(0, ...series.map((bucket) => bucket.upBps));
  const maxRate = niceCeil(Math.max(1, peakDown, peakUp));
  const hasData = series.some((bucket) => bucket.samples > 0);
  if (!hasData) {
    return (
      <div className="history-chart-empty">
        <BarChart3 size={20} aria-hidden="true" />
        <span>该时间窗口内还没有流量采样记录。</span>
      </div>
    );
  }
  return (
    <div className="history-chart">
      <div className="history-chart-y" aria-hidden="true">
        <span>{formatRate(maxRate)}</span>
        <span>0</span>
      </div>
      <div className="history-chart-main">
        <div
          className="history-bars"
          role="img"
          aria-label={`流量趋势：下行峰值 ${formatRate(peakDown)}，上行峰值 ${formatRate(peakUp)}`}
        >
          {series.map((bucket) => {
            const noData = bucket.samples === 0;
            const downHeight = noData ? 0 : Math.max(3, Math.round((bucket.downBps / maxRate) * 100));
            const upHeight = noData ? 0 : Math.max(3, Math.round((bucket.upBps / maxRate) * 100));
            const title = noData
              ? `${formatDateTime(bucket.ts)} · 无记录`
              : `${formatDateTime(bucket.ts)} · 下行 ${formatRate(bucket.downBps)} · 上行 ${formatRate(bucket.upBps)} · 可用 ${bucket.available}/${bucket.samples} 样本`;
            return (
              <div key={bucket.ts} className={`history-bar-col ${noData ? "is-empty" : ""}`} title={title}>
                <div className="history-bar-pair">
                  <span className="history-bar is-down" style={{ height: `${downHeight}%` }} />
                  <span className="history-bar is-up" style={{ height: `${upHeight}%` }} />
                </div>
              </div>
            );
          })}
        </div>
        <ChartAxis series={series} range={range} />
      </div>
    </div>
  );
}

function LatencyBars({
  series,
  range,
}: {
  series: HistoryLatencyBucket[];
  range: HistoryWindow;
}) {
  const okBuckets = series.filter((bucket) => bucket.ok > 0);
  const peakAvg = Math.max(0, ...okBuckets.map((bucket) => bucket.avgMs));
  const maxMs = niceCeil(Math.max(1, peakAvg));
  const hasSamples = series.some((bucket) => bucket.samples > 0);
  if (!hasSamples) {
    return (
      <div className="history-chart-empty">
        <BarChart3 size={20} aria-hidden="true" />
        <span>暂无节点延迟样本，在首页测速后会自动记录。</span>
      </div>
    );
  }
  return (
    <div className="history-chart">
      <div className="history-chart-y" aria-hidden="true">
        <span>{Math.round(maxMs)} ms</span>
        <span>0</span>
      </div>
      <div className="history-chart-main">
        <div
          className="history-bars"
          role="img"
          aria-label={`延迟趋势：时段平均延迟峰值 ${peakAvg} 毫秒`}
        >
          {series.map((bucket) => {
            const noData = bucket.samples === 0;
            const allFail = !noData && bucket.ok === 0;
            const height = noData ? 0 : allFail ? 4 : Math.max(4, Math.round((bucket.avgMs / maxMs) * 100));
            const title = noData
              ? `${formatDateTime(bucket.ts)} · 无记录`
              : allFail
                ? `${formatDateTime(bucket.ts)} · 全部测速失败（${bucket.fail} 次）`
                : `${formatDateTime(bucket.ts)} · 平均 ${bucket.avgMs} ms · 最低 ${bucket.minMs} ms · 最高 ${bucket.maxMs} ms · 成功 ${bucket.ok} / ${bucket.samples}`;
            return (
              <div
                key={bucket.ts}
                className={`history-bar-col ${noData ? "is-empty" : ""} ${allFail ? "is-fail" : ""}`}
                title={title}
              >
                <div className="history-bar-pair is-single">
                  <span
                    className={`history-bar is-latency ${bucket.fail > 0 ? "has-fail" : ""}`}
                    style={{ height: `${height}%` }}
                  >
                    {bucket.fail > 0 && <i className="history-fail-dot" aria-hidden="true" />}
                  </span>
                </div>
              </div>
            );
          })}
        </div>
        <ChartAxis series={series} range={range} />
      </div>
    </div>
  );
}

export default function HistoryPanel({ onClose, onToast }: HistoryPanelProps) {
  const [settings, setSettings] = useState<HistorySettingsView | null>(null);
  const [stats, setStats] = useState<HistoryStats | null>(null);
  const [range, setRange] = useState<HistoryWindow>("24h");
  const [nodeFilter, setNodeFilter] = useState("");
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<string | null>(null);
  const [statsLoading, setStatsLoading] = useState(false);
  const [statsError, setStatsError] = useState<string | null>(null);
  const [saving, setSaving] = useState(false);
  const [clearing, setClearing] = useState(false);
  const [exporting, setExporting] = useState<"csv" | "json" | null>(null);
  const [exportedPath, setExportedPath] = useState<string | null>(null);
  const [copiedBrief, setCopiedBrief] = useState(false);
  const mounted = useRef(true);
  const statsRequest = useRef(0);
  const rangeRef = useRef<HistoryWindow>("24h");
  const nodeRef = useRef("");

  useEffect(() => {
    mounted.current = true;
    rangeRef.current = range;
    nodeRef.current = nodeFilter;
    void refreshAll(true, range, nodeFilter);
    return () => {
      mounted.current = false;
      statsRequest.current += 1;
    };
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);

  async function loadStats(nextRange: HistoryWindow, nextNode: string) {
    const request = ++statsRequest.current;
    setStatsLoading(true);
    setStatsError(null);
    try {
      const next = await invoke<HistoryStats>("get_history_stats", {
        window: nextRange,
        nodeId: nextNode || null,
      });
      if (!mounted.current || request !== statsRequest.current) return;
      setStats(next);
    } catch (err) {
      if (!mounted.current || request !== statsRequest.current) return;
      setStatsError(String(err));
    } finally {
      if (mounted.current && request === statsRequest.current) setStatsLoading(false);
    }
  }

  async function refreshAll(
    showLoading = false,
    nextRange: HistoryWindow = rangeRef.current,
    nextNode: string = nodeRef.current,
  ) {
    if (showLoading) setLoading(true);
    setError(null);
    setStatsError(null);
    const request = ++statsRequest.current;
    try {
      const [nextSettings, nextStats] = await Promise.all([
        invoke<HistorySettingsView>("get_history_settings"),
        invoke<HistoryStats>("get_history_stats", {
          window: nextRange,
          nodeId: nextNode || null,
        }),
      ]);
      if (!mounted.current || request !== statsRequest.current) return;
      setSettings(nextSettings);
      setStats(nextStats);
      setStatsLoading(false);
    } catch (err) {
      if (!mounted.current || request !== statsRequest.current) return;
      if (!settings) setError(String(err));
      else setStatsError(String(err));
      setStatsLoading(false);
    } finally {
      if (mounted.current) setLoading(false);
    }
  }

  async function updateSettings(enabled: boolean, retentionDays: number, message: string) {
    if (saving || clearing) return;
    setSaving(true);
    try {
      const next = await invoke<HistorySettingsView>("update_history_settings", {
        enabled,
        retentionDays,
      });
      if (!mounted.current) return;
      setSettings(next);
      onToast(message);
      void loadStats(rangeRef.current, nodeRef.current);
    } catch (err) {
      if (mounted.current) onToast(`保存历史设置失败：${String(err)}`);
    } finally {
      if (mounted.current) setSaving(false);
    }
  }

  async function handleToggle() {
    if (!settings) return;
    const nextEnabled = !settings.enabled;
    await updateSettings(
      nextEnabled,
      settings.retentionDays,
      nextEnabled ? "已开启本地历史记录（仅保存在本机）" : "已关闭本地历史记录，已有历史保留在本机",
    );
  }

  async function handleRetention(nextDays: number) {
    if (!settings || nextDays === settings.retentionDays) return;
    await updateSettings(
      settings.enabled,
      nextDays,
      `历史保留期限已设为 ${nextDays} 天`,
    );
  }

  async function handleClear() {
    if (!settings || clearing || saving) return;
    const total = settings.totalLatencySamples + settings.totalTrafficSamples;
    if (total === 0) {
      onToast("本地历史数据库中没有可清空的记录");
      return;
    }
    const ok = await confirm(
      `将清空本地 history.db 中的 ${settings.totalTrafficSamples} 条流量样本和 ${settings.totalLatencySamples} 条延迟样本，且不可恢复。\n\n当前开关状态不会改变。`,
      {
        title: "清空本地历史记录",
        kind: "warning",
        okLabel: "确认清空",
        cancelLabel: "取消",
      },
    );
    if (!ok) return;
    setClearing(true);
    try {
      const next = await invoke<HistorySettingsView>("clear_history");
      if (!mounted.current) return;
      setSettings(next);
      nodeRef.current = "";
      setNodeFilter("");
      onToast("已清空本地历史数据库");
      void loadStats(rangeRef.current, "");
    } catch (err) {
      if (mounted.current) onToast(`清空历史记录失败：${String(err)}`);
    } finally {
      if (mounted.current) setClearing(false);
    }
  }

  async function handleExportHistory(format: "csv" | "json") {
    if (!stats || exporting) return;
    setExporting(format);
    try {
      const content =
        format === "csv" ? `\uFEFF${buildHistoryCsv(stats)}` : JSON.stringify(stats, null, 2);
      const path = await invoke<string>("export_history_file", { format, content });
      if (!mounted.current) return;
      setExportedPath(path);
      onToast(`已导出历史统计 ${format.toUpperCase()}`);
    } catch (err) {
      if (mounted.current) onToast(`导出历史统计失败：${String(err)}`);
    } finally {
      if (mounted.current) setExporting(null);
    }
  }

  async function copyBrief() {
    if (!stats) return;
    const node = nodes.find((item) => item.nodeId === nodeFilter);
    const text = buildHistoryReportText(stats, range === "7d" ? "7 天" : "24 小时", node?.nodeName ?? "");
    const ok = await copyToClipboard(text);
    setCopiedBrief(ok);
    window.setTimeout(() => setCopiedBrief(false), 1600);
    onToast(ok ? "已复制历史统计简报" : "复制失败，请检查剪贴板权限");
  }

  function changeRange(next: HistoryWindow) {
    if (next === rangeRef.current) return;
    rangeRef.current = next;
    setRange(next);
    void loadStats(next, nodeRef.current);
  }

  function changeNode(next: string) {
    if (next === nodeRef.current) return;
    nodeRef.current = next;
    setNodeFilter(next);
    void loadStats(rangeRef.current, next);
  }

  const retentionOptions = useMemo(() => {
    const base = [3, 7, 14, 30];
    const current = settings?.retentionDays;
    if (current && !base.includes(current)) return [...base, current].sort((a, b) => a - b);
    return base;
  }, [settings?.retentionDays]);

  const nodes = stats?.nodes ?? [];
  const selectedNodeName = nodes.find((node) => node.nodeId === nodeFilter)?.nodeName ?? "";
  const availabilityTimeline = useMemo(
    () => (stats ? buildAvailabilityTimeline(stats) : []),
    [stats],
  );
  const faultWindows = useMemo(
    () => (stats ? buildFaultWindows(stats, selectedNodeName || "节点") : []),
    [stats, selectedNodeName],
  );
  const hasAnyData = Boolean(stats && (stats.trafficSamples > 0 || stats.latencySamples > 0));
  const showStats = Boolean(stats) && (Boolean(settings?.enabled) || hasAnyData);
  const rangeDays = range === "7d" ? 7 : 1;
  const retentionShort = Boolean(settings && settings.retentionDays < rangeDays);
  const peakDown = stats ? Math.max(0, ...stats.trafficSeries.map((bucket) => bucket.downBps)) : 0;
  const peakUp = stats ? Math.max(0, ...stats.trafficSeries.map((bucket) => bucket.upBps)) : 0;

  return (
    <Modal
      title="历史统计"
      eyebrow="LOCAL HISTORY"
      icon={<BarChart3 size={18} aria-hidden="true" />}
      size="xl"
      onClose={onClose}
      subtitle="可选本地 SQLite 历史记录 · 默认关闭 · 数据仅保存在本机、不上传"
      footer={
        <>
          <span className="modal-foot-note history-foot-note">关闭开关不会删除已有历史</span>
          <div className="modal-foot-actions">
            <button
              type="button"
              className="btn btn-secondary btn-sm"
              onClick={() => void refreshAll(true)}
              disabled={loading || saving || clearing}
            >
              {loading ? (
                <Loader2 size={14} className="btn-spin" aria-hidden="true" />
              ) : (
                <RefreshCw size={14} aria-hidden="true" />
              )}
              刷新
            </button>
            <button type="button" className="btn btn-primary btn-sm" onClick={onClose}>
              关闭
            </button>
          </div>
        </>
      }
    >
      {loading && !settings ? (
        <div className="backup-state" role="status">
          <Loader2 size={18} className="btn-spin" aria-hidden="true" />
          <span>正在读取本地历史设置…</span>
        </div>
      ) : error && !settings ? (
        <div className="backup-state is-error" role="alert">
          <AlertTriangle size={18} aria-hidden="true" />
          <div>
            <p>读取历史统计失败：{error}</p>
            <button type="button" className="btn btn-secondary btn-sm" onClick={() => void refreshAll(true)}>
              重试
            </button>
          </div>
        </div>
      ) : settings ? (
        <>
          <section className="history-settings" aria-label="本地历史设置">
            <div className="history-settings-main">
              <div className="history-settings-head">
                <div className="history-settings-icon" aria-hidden="true">
                  <Database size={18} />
                </div>
                <div className="history-settings-copy">
                  <div className="history-settings-title">
                    <h3>本地历史记录</h3>
                    <span className={`history-pill ${settings.enabled ? "is-on" : ""}`}>
                      {settings.enabled ? "已开启" : "默认关闭"}
                    </span>
                  </div>
                  <p>
                    开启后后台约每 {settings.sampleIntervalSecs} 秒记录核心可用性与上下行速率，节点测速结果在测速时写入；仅保存在本机 SQLite，不上传。
                  </p>
                </div>
              </div>
              <div className="history-meta-grid">
                <div className="history-meta-item">
                  <span>数据库大小</span>
                  <strong>{formatBytes(settings.dbSizeBytes)}</strong>
                </div>
                <div className="history-meta-item">
                  <span>流量样本</span>
                  <strong>{settings.totalTrafficSamples.toLocaleString("zh-CN")}</strong>
                </div>
                <div className="history-meta-item">
                  <span>延迟样本</span>
                  <strong>{settings.totalLatencySamples.toLocaleString("zh-CN")}</strong>
                </div>
                <div className="history-meta-item">
                  <span>记录跨度</span>
                  <strong>{settings.oldestTs > 0 ? `${formatDateTime(settings.oldestTs)} 起` : "暂无记录"}</strong>
                </div>
              </div>
            </div>
            <div className="history-settings-side">
              <div className="history-control-row">
                <span>启用本地记录</span>
                <button
                  type="button"
                  role="switch"
                  aria-checked={settings.enabled}
                  aria-label="启用本地历史记录"
                  className={`history-switch ${settings.enabled ? "is-on" : ""}`}
                  onClick={() => void handleToggle()}
                  disabled={saving || clearing}
                >
                  <span className="history-switch-knob" />
                </button>
              </div>
              <label className="history-control-row" htmlFor="history-retention-select">
                <span>保留期限</span>
                <select
                  id="history-retention-select"
                  className="history-select history-retention-select"
                  value={settings.retentionDays}
                  onChange={(event) => void handleRetention(Number(event.target.value))}
                  disabled={saving || clearing}
                >
                  {retentionOptions.map((days) => (
                    <option key={days} value={days}>
                      {days} 天
                    </option>
                  ))}
                </select>
              </label>
              <button
                type="button"
                className="btn btn-secondary btn-sm history-clear-btn"
                onClick={() => void handleClear()}
                disabled={saving || clearing || settings.totalLatencySamples + settings.totalTrafficSamples === 0}
                title="清空本地历史数据库中的全部样本"
              >
                {clearing ? (
                  <Loader2 size={14} className="btn-spin" aria-hidden="true" />
                ) : (
                  <Trash2 size={14} aria-hidden="true" />
                )}
                清空历史
              </button>
            </div>
          </section>
          <div className="history-settings-foot">
            <span className="history-db-path" title={settings.dbPath}>
              <Database size={12} aria-hidden="true" />
              <code>{settings.dbPath}</code>
            </span>
            {settings.newestTs > 0 && <span>最近记录 {formatDateTime(settings.newestTs)}</span>}
          </div>

          {!settings.enabled && !hasAnyData && (
            <div className="inline-note history-note">
              <Info size={15} aria-hidden="true" />
              <span>
                当前为内存模式：首页只在界面内保留最近 60 次测速与 5 分钟流量曲线。开启后会写入本地 SQLite，随时可关闭或清空。
              </span>
            </div>
          )}
          {settings.enabled && !hasAnyData && (
            <div className="inline-note history-note">
              <Info size={15} aria-hidden="true" />
              <span>
                已开启本地记录：保持应用运行即可积累数据；核心可用性与流量约每 {settings.sampleIntervalSecs} 秒采样一次，节点延迟在每次测速后写入。
              </span>
            </div>
          )}

          {showStats && stats && (
            <>
              <div className="history-toolbar">
                <div className="traffic-window-switch history-range-switch" role="tablist" aria-label="历史统计时间窗口">
                  <button
                    type="button"
                    role="tab"
                    aria-selected={range === "24h"}
                    className={range === "24h" ? "is-active" : ""}
                    onClick={() => changeRange("24h")}
                  >
                    24 小时
                  </button>
                  <button
                    type="button"
                    role="tab"
                    aria-selected={range === "7d"}
                    className={range === "7d" ? "is-active" : ""}
                    onClick={() => changeRange("7d")}
                  >
                    7 天
                  </button>
                </div>
                <div className="history-filter">
                  <label htmlFor="history-node-filter">节点筛选</label>
                  <select
                    id="history-node-filter"
                    className="history-select history-node-select"
                    value={nodeFilter}
                    onChange={(event) => changeNode(event.target.value)}
                    disabled={nodes.length === 0}
                  >
                    <option value="">全部节点</option>
                    {nodes.map((node) => (
                      <option key={node.nodeId} value={node.nodeId}>
                        {node.nodeName}（{node.samples} 次）
                      </option>
                    ))}
                  </select>
                </div>
              </div>

              <div className="history-export-bar" role="group" aria-label="导出与简报">
                <button
                  type="button"
                  className="btn btn-secondary btn-sm"
                  onClick={() => void copyBrief()}
                  disabled={!stats}
                  title="复制当前时间窗口的统计摘要与异常时段简报"
                >
                  {copiedBrief ? <Check size={14} aria-hidden="true" /> : <FileText size={14} aria-hidden="true" />}
                  {copiedBrief ? "已复制简报" : "复制简报"}
                </button>
                <button
                  type="button"
                  className="btn btn-secondary btn-sm"
                  onClick={() => void handleExportHistory("csv")}
                  disabled={!stats || exporting !== null}
                  title="导出当前时间窗口的流量与延迟分桶 CSV"
                >
                  {exporting === "csv" ? (
                    <Loader2 size={14} className="btn-spin" aria-hidden="true" />
                  ) : (
                    <Download size={14} aria-hidden="true" />
                  )}
                  导出 CSV
                </button>
                <button
                  type="button"
                  className="btn btn-ghost btn-sm"
                  onClick={() => void handleExportHistory("json")}
                  disabled={!stats || exporting !== null}
                  title="导出当前时间窗口的完整 JSON 统计"
                >
                  {exporting === "json" ? (
                    <Loader2 size={14} className="btn-spin" aria-hidden="true" />
                  ) : (
                    <Download size={14} aria-hidden="true" />
                  )}
                  导出 JSON
                </button>
                {exportedPath && (
                  <span className="history-export-path" title={exportedPath}>
                    已导出：<code>{exportedPath}</code>
                  </span>
                )}
              </div>

              {retentionShort && (
                <div className="inline-note is-warn history-retention-note">
                  <AlertTriangle size={15} aria-hidden="true" />
                  <span>
                    当前保留期限为 {settings.retentionDays} 天，7 天视图仅覆盖保留期内已记录的数据。
                  </span>
                </div>
              )}
              {statsError && (
                <div className="inline-note is-warn history-retention-note" role="alert">
                  <AlertTriangle size={15} aria-hidden="true" />
                  <span>读取统计失败：{statsError}</span>
                  <button
                    type="button"
                    className="btn btn-secondary btn-sm"
                    onClick={() => void loadStats(rangeRef.current, nodeRef.current)}
                  >
                    重试
                  </button>
                </div>
              )}

              <div className={`history-cards ${statsLoading ? "is-loading" : ""}`}>
                <div className="history-card">
                  <span className="history-card-label">节点延迟可用率</span>
                  <strong className="history-card-value">
                    {percentText(stats.latencyAvailabilityPct, stats.latencySamples > 0)}
                  </strong>
                  <span className="history-card-sub">
                    {stats.latencySamples > 0
                      ? `成功 ${stats.latencyOk} / ${stats.latencySamples} 次 · 平均 ${stats.latencyAvgMs} ms`
                      : "暂无节点测速样本"}
                  </span>
                </div>
                <div className="history-card">
                  <span className="history-card-label">核心可用率</span>
                  <strong className="history-card-value">
                    {percentText(stats.trafficAvailabilityPct, stats.trafficSamples > 0)}
                  </strong>
                  <span className="history-card-sub">
                    {stats.trafficSamples > 0
                      ? `可用 ${stats.trafficAvailable} / ${stats.trafficSamples} 个 30 秒样本`
                      : "暂无流量采样样本"}
                  </span>
                </div>
                <div className="history-card">
                  <span className="history-card-label">下行流量（估算）</span>
                  <strong className="history-card-value">≈ {formatBytes(stats.downBytes)}</strong>
                  <span className="history-card-sub">
                    最新速率 {formatRate(stats.latestDownBps)} · 按 30 秒采样估算
                  </span>
                </div>
                <div className="history-card">
                  <span className="history-card-label">上行流量（估算）</span>
                  <strong className="history-card-value">≈ {formatBytes(stats.upBytes)}</strong>
                  <span className="history-card-sub">
                    最新速率 {formatRate(stats.latestUpBps)} · 按 30 秒采样估算
                  </span>
                </div>
              </div>

              <div className="history-charts">
                <section className="history-chart-card" aria-label="流量趋势">
                  <header className="history-chart-head">
                    <div>
                      <h3>流量趋势</h3>
                      <p>{range === "24h" ? "每小时平均速率" : "每 6 小时平均速率"} · 30 秒采样桶</p>
                    </div>
                    <div className="history-legend" aria-hidden="true">
                      <span className="is-down">下行</span>
                      <span className="is-up">上行</span>
                    </div>
                  </header>
                  <TrafficBars series={stats.trafficSeries} range={range} />
                  <footer className="history-chart-foot">
                    <span>峰值下行 {formatRate(peakDown)}</span>
                    <span>峰值上行 {formatRate(peakUp)}</span>
                    <span>{stats.trafficSeries.length} 个时段</span>
                  </footer>
                </section>

                <section className="history-chart-card" aria-label="延迟趋势">
                  <header className="history-chart-head">
                    <div>
                      <h3>延迟趋势</h3>
                      <p>
                        {nodeFilter ? "所选节点" : "全部节点"} · {range === "24h" ? "每小时" : "每 6 小时"}平均延迟
                      </p>
                    </div>
                    <div className="history-legend" aria-hidden="true">
                      <span className="is-latency">平均延迟</span>
                      <span className="is-fail">红点＝有失败样本</span>
                    </div>
                  </header>
                  <LatencyBars series={stats.latencySeries} range={range} />
                  <footer className="history-chart-foot">
                    <span>平均 {stats.latencySamples > 0 ? `${stats.latencyAvgMs} ms` : "—"}</span>
                    <span>最低 {stats.latencyOk > 0 ? `${stats.latencyMinMs} ms` : "—"}</span>
                    <span>最高 {stats.latencyOk > 0 ? `${stats.latencyMaxMs} ms` : "—"}</span>
                  </footer>
                </section>
              </div>

              <section className="history-insights" aria-label="可用率时间线与故障时段">
                <div className="history-insight-block history-avail-block">
                  <header className="history-insights-head">
                    <div>
                      <h3>可用率时间线</h3>
                      <p>每段一个采样桶 · 核心采样优先，无核心样本时回退到节点测速可用率</p>
                    </div>
                    <div className="history-avail-legend" aria-hidden="true">
                      <span className="is-ok">100%</span>
                      <span className="is-warn">80–99%</span>
                      <span className="is-bad">&lt;80%</span>
                      <span className="is-none">无样本</span>
                    </div>
                  </header>
                  <div className="history-avail-strip" role="img" aria-label="可用率时间线">
                    {availabilityTimeline.map((point, index) => (
                      <span
                        key={`${point.ts}-${index}`}
                        className={`history-avail-seg is-${point.tone}`}
                        title={point.title}
                      />
                    ))}
                  </div>
                  <div className="history-avail-axis" aria-hidden="true">
                    <span>{availabilityTimeline[0] ? formatCsvTime(availabilityTimeline[0].ts) : "—"}</span>
                    <span>
                      {availabilityTimeline.length > 0
                        ? formatCsvTime(availabilityTimeline[availabilityTimeline.length - 1].ts)
                        : ""}
                    </span>
                  </div>
                </div>
                <div className="history-insight-block history-fault-block">
                  <header className="history-insights-head">
                    <div>
                      <h3>故障时段时间线</h3>
                      <p>连续降级/失败采样合并为时段，最多展示最近 10 段</p>
                    </div>
                    <span className={`history-pill ${faultWindows.length > 0 ? "is-warn" : "is-on"}`}>
                      {faultWindows.length > 0 ? `${faultWindows.length} 段异常` : "无异常时段"}
                    </span>
                  </header>
                  {faultWindows.length === 0 ? (
                    <p className="history-empty-inline">该时间窗口内未发现可用率下降或测速失败时段。</p>
                  ) : (
                    <ol className="history-fault-list">
                      {faultWindows.map((fault) => (
                        <li key={fault.key} className={`history-fault-row is-${fault.severity}`}>
                          <span className={`history-fault-dot is-${fault.kind}`} aria-hidden="true" />
                          <span className="history-fault-time mono">
                            {formatCsvTime(fault.startTs).slice(5)} ~ {formatCsvTime(fault.endTs).slice(11)}
                          </span>
                          <span className="history-fault-copy">
                            <strong>{fault.label}</strong>
                            <small>{fault.detail}</small>
                          </span>
                        </li>
                      ))}
                    </ol>
                  )}
                </div>
              </section>

              <section className="history-nodes" aria-label="节点延迟明细">
                <header className="history-nodes-head">
                  <h3>节点延迟明细</h3>
                  <span>点击行可筛选该节点 · 共 {nodes.length} 个节点</span>
                </header>
                {nodes.length === 0 ? (
                  <p className="history-empty-inline">该时间窗口内还没有节点测速记录。</p>
                ) : (
                  <div className="history-node-list" role="list">
                    {nodes.map((node) => {
                      const active = nodeFilter === node.nodeId;
                      return (
                        <button
                          key={node.nodeId}
                          type="button"
                          role="listitem"
                          className={`history-node-row ${active ? "is-active" : ""}`}
                          onClick={() => changeNode(active ? "" : node.nodeId)}
                          aria-pressed={active}
                          title={active ? "点击取消筛选" : `点击只看 ${node.nodeName}`}
                        >
                          <span className="history-node-main">
                            <strong>{node.nodeName}</strong>
                            <small>最近 {formatDateTime(node.lastAt)}</small>
                          </span>
                          <span className="history-node-metrics">
                            <span>
                              可用率 <strong>{node.availablePct.toFixed(1)}%</strong>
                            </span>
                            <span>
                              平均 <strong>{node.avgMs} ms</strong>
                            </span>
                            <span className="history-node-count">{node.samples} 次</span>
                          </span>
                        </button>
                      );
                    })}
                  </div>
                )}
              </section>
            </>
          )}
        </>
      ) : null}
    </Modal>
  );
}