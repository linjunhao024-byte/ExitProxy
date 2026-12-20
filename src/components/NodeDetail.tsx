import { Fragment, useEffect, useMemo, useRef, useState, type FormEvent } from "react";
import { invoke } from "@tauri-apps/api/core";
import {
  Activity,
  Check,
  ChevronDown,
  ChevronRight,
  Copy,
  Download,
  Globe,
  Loader2,
  Play,
  RotateCcw,
  Star,
  X,
  Zap,
} from "lucide-react";
import LatencyChart from "./LatencyChart";
import type {
  DelayPoint,
  DelayView,
  NodeInfo,
  UrlBatchConfig,
  UrlBatchRequest,
  UrlBatchScope,
  UrlBatchState,
  UrlProbeResult,
} from "../types";
import {
  delayClass,
  delayLabel,
  delaySourceLabel,
  flowLabel,
  formatBytes,
  formatSpeed,
  networkLabel,
  protocolLabel,
  securityLabel,
} from "../utils";
import {
  URL_BATCH_CONCURRENCY_OPTIONS,
  URL_BATCH_RETRY_OPTIONS,
  URL_BATCH_TIMEOUT_OPTIONS,
  loadUrlBatchPrefs,
  saveUrlBatchPrefs,
} from "../node-prefs";

interface NodeDetailProps {
  node: NodeInfo;
  nodes: NodeInfo[];
  configPath: string;
  delay: DelayView;
  history: DelayPoint[];
  testing: boolean;
  favorite: boolean;
  urlBatch: UrlBatchState | null;
  visibleNodeIds: string[];
  favoriteNodeIds: string[];
  onClose: () => void;
  onTest: () => void | Promise<void>;
  onToggleFavorite: () => void;
  onRunUrlBatch: (request: UrlBatchRequest) => void;
  onCancelUrlBatch: () => void;
  onSelectNode: (nodeId: string) => void;
  onSwitched: () => void;
  onToast: (message: string) => void;
}

const URL_PRESETS = [
  { label: "Google 204", url: "https://www.gstatic.com/generate_204" },
  { label: "Cloudflare Trace", url: "https://www.cloudflare.com/cdn-cgi/trace" },
  { label: "GitHub", url: "https://github.com" },
] as const;

const AUTO_SAMPLE_INTERVAL_MS = 30_000;
const BOOKMARK_STORAGE_KEY = "v2rayn-probe-urls";
const MAX_URL_BOOKMARKS = 8;
const PROBE_URL_HINT = "请输入以 http:// 或 https:// 开头的完整网址";

type BatchSortKey = "latency-asc" | "latency-desc" | "status" | "name";
type BatchFilterKey = "all" | "normal" | "abnormal" | "failed";

interface BatchRow {
  nodeId: string;
  name: string;
  result: UrlProbeResult | null;
  order: number;
}

interface ProbeUrlBookmark {
  url: string;
  pinned: boolean;
  lastUsedAt: number;
}

function isValidProbeUrl(value: string): boolean {
  return /^https?:\/\//i.test(value.trim());
}

function isPresetUrl(value: string): boolean {
  const url = value.trim();
  return URL_PRESETS.some((preset) => preset.url === url);
}

function sortBookmarks(list: ProbeUrlBookmark[]): ProbeUrlBookmark[] {
  return [...list].sort((a, b) => Number(b.pinned) - Number(a.pinned) || b.lastUsedAt - a.lastUsedAt);
}

function loadBookmarks(): ProbeUrlBookmark[] {
  try {
    const raw = localStorage.getItem(BOOKMARK_STORAGE_KEY);
    if (!raw) return [];
    const parsed: unknown = JSON.parse(raw);
    if (!Array.isArray(parsed)) return [];
    const seen = new Set<string>();
    const list: ProbeUrlBookmark[] = [];
    for (const item of parsed) {
      if (!item || typeof item !== "object") continue;
      const rec = item as Record<string, unknown>;
      if (typeof rec.url !== "string" || !isValidProbeUrl(rec.url)) continue;
      const url = rec.url.trim();
      if (seen.has(url)) continue;
      seen.add(url);
      list.push({
        url,
        pinned: Boolean(rec.pinned),
        lastUsedAt: typeof rec.lastUsedAt === "number" && Number.isFinite(rec.lastUsedAt) ? rec.lastUsedAt : 0,
      });
    }
    return sortBookmarks(list).slice(0, MAX_URL_BOOKMARKS);
  } catch {
    return [];
  }
}

function formatProbeTime(unixSeconds: number): string {
  const date = new Date(unixSeconds * 1000);
  if (Number.isNaN(date.getTime())) return "—";
  const pad = (value: number) => String(value).padStart(2, "0");
  return `${date.getFullYear()}-${pad(date.getMonth() + 1)}-${pad(date.getDate())} ${pad(date.getHours())}:${pad(
    date.getMinutes(),
  )}:${pad(date.getSeconds())}`;
}

function probeUrlSummary(rawUrl: string): string {
  try {
    const parsed = new URL(rawUrl);
    const host = parsed.hostname.replace(/^www\./i, "");
    const path = parsed.pathname === "/" ? "" : parsed.pathname.replace(/\/$/, "");
    const summary = `${host}${path}`;
    return summary.length > 42 ? `${summary.slice(0, 39)}…` : summary;
  } catch {
    return rawUrl;
  }
}

function urlChipLabel(rawUrl: string): string {
  try {
    const parsed = new URL(rawUrl);
    const host = parsed.hostname.replace(/^www\./i, "");
    const path = parsed.pathname === "/" ? "" : parsed.pathname.replace(/\/$/, "");
    const label = `${host}${path}`;
    return label.length > 26 ? `${label.slice(0, 25)}…` : label;
  } catch {
    return rawUrl;
  }
}

function probeStatusText(result: UrlProbeResult): string {
  if (!result.ok) return "请求失败";
  if (result.status < 300) return "响应正常";
  if (result.status < 400) return "重定向结束";
  if (result.status < 500) return "客户端错误";
  return "服务端错误";
}

function probeTone(result: UrlProbeResult | null): "is-ok" | "is-warn" | "is-error" | "is-pending" {
  if (!result) return "is-pending";
  if (!result.ok) return "is-error";
  return result.status < 400 ? "is-ok" : "is-warn";
}

function stageMs(value: number | undefined): number {
  return typeof value === "number" && Number.isFinite(value) ? Math.max(0, Math.round(value)) : 0;
}

function probeStages(result: UrlProbeResult) {
  const dns = stageMs(result.dnsMs);
  const tcp = stageMs(result.tcpMs);
  const tls = stageMs(result.tlsMs);
  const wait = stageMs(result.waitMs);
  const download = Math.max(0, Math.round(result.latencyMs) - Math.round(result.ttfbMs));
  return [
    { key: "dns", label: "DNS", title: "域名解析", ms: dns },
    { key: "tcp", label: "TCP", title: "建立连接", ms: tcp },
    { key: "tls", label: "TLS", title: "TLS 握手", ms: tls },
    { key: "wait", label: "首字节", title: "等待首字节", ms: wait },
    { key: "download", label: "下载", title: "内容下载", ms: download },
  ];
}

function StageBreakdown({ result, compact = false }: { result: UrlProbeResult; compact?: boolean }) {
  const stages = probeStages(result);
  const total = stages.reduce((sum, stage) => sum + stage.ms, 0);
  return (
    <div className={`url-stages ${compact ? "is-compact" : ""}`}>
      <div className="url-stage-bar" aria-hidden="true">
        {total > 0 &&
          stages.map((stage) =>
            stage.ms > 0 ? (
              <span
                key={stage.key}
                className={`url-stage-seg is-${stage.key}`}
                style={{ flexGrow: Math.max(stage.ms, 0.5) }}
                title={`${stage.title} ${stage.ms} ms`}
              />
            ) : null,
          )}
      </div>
      <div className="url-stage-grid">
        {stages.map((stage) => (
          <div key={stage.key} className={`url-stage-cell is-${stage.key}`} title={`${stage.title} ${stage.ms} ms`}>
            <span>{stage.label}</span>
            <strong>{stage.ms} ms</strong>
          </div>
        ))}
      </div>
    </div>
  );
}

function probeResultText(nodeName: string, result: UrlProbeResult): string {
  const lines = [
    `节点：${nodeName}`,
    `目标网址：${result.url}`,
    `结果：${result.ok ? `HTTP ${result.status} · ${probeStatusText(result)}` : "请求失败"}`,
  ];
  if (result.ok) {
    const stages = probeStages(result);
    lines.push(
      `总耗时：${result.latencyMs} ms`,
      `首字节 TTFB：${result.ttfbMs} ms`,
      `HTTP 状态：${result.status}`,
      `阶段耗时：${stages.map((stage) => `${stage.label} ${stage.ms} ms`).join(" · ")}`,
    );
    const finalUrl = (result.finalUrl || "").trim();
    if (finalUrl && finalUrl !== result.url) lines.push(`最终地址：${finalUrl}`);
    if (result.remoteIp) lines.push(`远端 IP：${result.remoteIp}`);
    if (typeof result.redirects === "number") lines.push(`重定向：${result.redirects} 次`);
    if (typeof result.sizeBytes === "number") lines.push(`下载大小：${formatBytes(result.sizeBytes)}`);
  } else {
    lines.push(`错误：${result.error || "请求失败"}`);
  }
  if ((result.attempts ?? 1) > 1) lines.push(`尝试次数：${result.attempts} 次`);
  lines.push(`测试时间：${formatProbeTime(result.testedAt)}`);
  return lines.join("\n");
}

function batchStateLabel(result: UrlProbeResult | null): string {
  if (!result) return "未测试";
  if (!result.ok) return "失败";
  if (result.status < 400) return "正常";
  return "异常";
}

function batchResultMatchesFilter(result: UrlProbeResult | null, filter: BatchFilterKey): boolean {
  if (filter === "all") return true;
  if (!result) return false;
  if (filter === "failed") return !result.ok;
  if (filter === "normal") return result.ok && result.status < 400;
  return result.ok && result.status >= 400;
}

function csvCell(value: string | number | boolean | null | undefined): string {
  let text = value == null ? "" : String(value);
  if (/^[=+\-@\t\r]/.test(text)) text = `'${text}`;
  return `"${text.replace(/"/g, '""')}"`;
}

function buildBatchCsv(rows: BatchRow[], batch: UrlBatchState): string {
  const header = [
    "节点ID",
    "节点名称",
    "结果",
    "HTTP状态",
    "总耗时ms",
    "首字节TTFBms",
    "DNSms",
    "TCPms",
    "TLSms",
    "首字节等待ms",
    "下载字节",
    "远端IP",
    "重定向次数",
    "最终URL",
    "尝试次数",
    "错误",
    "测试时间",
    "目标网址",
  ];
  const lines = [header.map(csvCell).join(",")];
  for (const row of rows) {
    const r = row.result;
    lines.push(
      [
        row.nodeId,
        row.name,
        batchStateLabel(r),
        r?.ok ? r.status : "",
        r?.ok ? r.latencyMs : "",
        r?.ok ? r.ttfbMs : "",
        r?.ok ? stageMs(r.dnsMs) : "",
        r?.ok ? stageMs(r.tcpMs) : "",
        r?.ok ? stageMs(r.tlsMs) : "",
        r?.ok ? stageMs(r.waitMs) : "",
        r?.ok ? (r.sizeBytes ?? 0) : "",
        r?.remoteIp ?? "",
        r?.redirects ?? "",
        r?.finalUrl ?? "",
        r ? (r.attempts ?? 1) : "",
        r?.error ?? "",
        r ? formatProbeTime(r.testedAt) : "",
        batch.url,
      ]
        .map(csvCell)
        .join(","),
    );
  }
  return lines.join("\r\n");
}

function buildBatchJson(rows: BatchRow[], batch: UrlBatchState, stats: BatchStats | null) {
  return {
    exportedAt: new Date().toISOString(),
    targetUrl: batch.url,
    startedAt: batch.startedAt,
    config: batch.config,
    summary: {
      total: batch.total,
      completed: stats?.completed ?? 0,
      normal: stats?.normal ?? 0,
      abnormal: stats?.abnormal ?? 0,
      failed: stats?.failed ?? 0,
      exported: rows.length,
    },
    results: rows.map((row) => ({
      nodeId: row.nodeId,
      nodeName: row.name,
      state: batchStateLabel(row.result),
      tested: Boolean(row.result),
      ...(row.result ?? {}),
    })),
  };
}

interface BatchStats {
  normal: number;
  abnormal: number;
  failed: number;
  completed: number;
}

function nodeSummary(node: NodeInfo): string {
  return [
    node.tag || "未命名节点",
    `${protocolLabel(node.protocol)} ${node.address}:${node.port}`,
    `网络 ${networkLabel(node.network)} · 安全 ${securityLabel(node.security)}`,
    node.sni ? `SNI ${node.sni}` : "",
    node.flow ? `Flow ${flowLabel(node.flow)}` : "",
  ]
    .filter(Boolean)
    .join("\n");
}

export default function NodeDetail({
  node,
  nodes,
  configPath,
  delay,
  history,
  testing,
  favorite,
  urlBatch,
  visibleNodeIds,
  favoriteNodeIds,
  onClose,
  onTest,
  onToggleFavorite,
  onRunUrlBatch,
  onCancelUrlBatch,
  onSelectNode,
  onSwitched,
  onToast,
}: NodeDetailProps) {
  const [copied, setCopied] = useState<string | null>(null);
  const [detailTab, setDetailTab] = useState<"overview" | "speed" | "config">("overview");
  const [speedTab, setSpeedTab] = useState<"latency" | "url">("latency");
  const [confirmSwitch, setConfirmSwitch] = useState(false);
  const [switching, setSwitching] = useState(false);
  const [switchError, setSwitchError] = useState<string | null>(null);
  const [switchNote, setSwitchNote] = useState<string | null>(null);
  const [autoSample, setAutoSample] = useState(false);
  const [probeUrl, setProbeUrl] = useState<string>(URL_PRESETS[0].url);
  const [probing, setProbing] = useState(false);
  const [probeResult, setProbeResult] = useState<UrlProbeResult | null>(null);
  const [probeClientError, setProbeClientError] = useState<string | null>(null);
  const [bookmarks, setBookmarks] = useState<ProbeUrlBookmark[]>(loadBookmarks);
  const [batchSort, setBatchSort] = useState<BatchSortKey>("latency-asc");
  const [batchFilter, setBatchFilter] = useState<BatchFilterKey>("all");
  const [batchScope, setBatchScope] = useState<UrlBatchScope>("all");
  const [initialBatchPrefs] = useState(loadUrlBatchPrefs);
  const [batchConcurrency, setBatchConcurrency] = useState(initialBatchPrefs.concurrency);
  const [batchTimeout, setBatchTimeout] = useState(initialBatchPrefs.timeoutSec);
  const [batchRetries, setBatchRetries] = useState(initialBatchPrefs.retries);
  const [expandedBatchRow, setExpandedBatchRow] = useState<string | null>(null);
  const [exporting, setExporting] = useState<"csv" | "json" | null>(null);
  const onTestRef = useRef(onTest);
  onTestRef.current = onTest;

  useEffect(() => {
    try {
      localStorage.setItem(BOOKMARK_STORAGE_KEY, JSON.stringify(bookmarks));
    } catch {
      // ignore storage failures
    }
  }, [bookmarks]);

  useEffect(() => {
    saveUrlBatchPrefs({
      concurrency: batchConcurrency,
      timeoutSec: batchTimeout,
      retries: batchRetries,
    });
  }, [batchConcurrency, batchTimeout, batchRetries]);

  useEffect(() => {
    function handleKeyDown(e: KeyboardEvent) {
      if (e.key === "Escape") onClose();
    }
    window.addEventListener("keydown", handleKeyDown);
    return () => window.removeEventListener("keydown", handleKeyDown);
  }, [onClose]);

  useEffect(() => {
    setProbeResult(null);
    setProbeClientError(null);
    setAutoSample(false);
    setDetailTab("overview");
    setSpeedTab("latency");
    setConfirmSwitch(false);
    setSwitchError(null);
    setSwitchNote(null);
  }, [node.id]);

  useEffect(() => {
    setBatchFilter("all");
    setExpandedBatchRow(null);
  }, [urlBatch?.startedAt]);

  useEffect(() => {
    if (!autoSample) return;
    void onTestRef.current();
    const timer = window.setInterval(() => {
      if (document.visibilityState === "visible") {
        void onTestRef.current();
      }
    }, AUTO_SAMPLE_INTERVAL_MS);
    return () => window.clearInterval(timer);
  }, [autoSample, node.id]);

  const historyStats = useMemo(() => {
    const values = history.filter((point) => point.ok && point.delay > 0).map((point) => point.delay);
    if (!values.length) return null;
    return {
      min: Math.min(...values),
      max: Math.max(...values),
      avg: Math.round(values.reduce((sum, value) => sum + value, 0) / values.length),
      latest: values[values.length - 1],
      failures: history.length - values.length,
    };
  }, [history]);

  const latestTone = historyStats
    ? historyStats.latest < 220
      ? "is-good"
      : historyStats.latest < 450
        ? "is-mid"
        : "is-slow"
    : "";

  const probeTarget = probeUrl.trim();
  const probeUrlValid = isValidProbeUrl(probeTarget);
  const probeIsPreset = isPresetUrl(probeTarget);
  const probeBookmark = bookmarks.find((item) => item.url === probeTarget) ?? null;
  const probePinned = Boolean(probeBookmark?.pinned);
  const bookmarkChips = bookmarks.filter((item) => !isPresetUrl(item.url));

  const batchScopeCounts = {
    all: nodes.length,
    filtered: visibleNodeIds.length,
    favorites: favoriteNodeIds.length,
  } as const;

  const batchScopedIds = useMemo(() => {
    if (batchScope === "filtered") return visibleNodeIds;
    if (batchScope === "favorites") return favoriteNodeIds;
    return nodes.map((item) => item.id);
  }, [batchScope, nodes, visibleNodeIds, favoriteNodeIds]);

  const batchScopeLabel =
    batchScope === "filtered" ? "当前筛选" : batchScope === "favorites" ? "收藏节点" : "全部节点";

  const sortedBatchRows = useMemo<BatchRow[]>(() => {
    if (!urlBatch) return [];
    const nodeMap = new Map(nodes.map((item) => [item.id, item]));
    const rows: BatchRow[] = urlBatch.nodeIds.map((nodeId, index) => {
      const nodeInfo = nodeMap.get(nodeId);
      return {
        nodeId,
        name: nodeInfo?.tag || nodeId,
        result: urlBatch.results[nodeId] ?? null,
        order: index,
      };
    });
    const statusTier = (result: UrlProbeResult | null) => {
      if (!result) return 3;
      if (!result.ok) return 2;
      if (result.status >= 400) return 1;
      return 0;
    };
    rows.sort((a, b) => {
      if (batchSort === "name") return a.name.localeCompare(b.name) || a.order - b.order;
      if (batchSort === "status") {
        const ta = statusTier(a.result);
        const tb = statusTier(b.result);
        if (ta !== tb) return ta - tb;
        const sa = a.result?.status ?? Number.MAX_SAFE_INTEGER;
        const sb = b.result?.status ?? Number.MAX_SAFE_INTEGER;
        if (sa !== sb) return sa - sb;
        return (a.result?.latencyMs ?? Number.MAX_SAFE_INTEGER) - (b.result?.latencyMs ?? Number.MAX_SAFE_INTEGER);
      }
      const ta = a.result?.ok ? 0 : a.result ? 1 : 2;
      const tb = b.result?.ok ? 0 : b.result ? 1 : 2;
      if (ta !== tb) return ta - tb;
      const la = a.result?.ok ? a.result.latencyMs : Number.MAX_SAFE_INTEGER;
      const lb = b.result?.ok ? b.result.latencyMs : Number.MAX_SAFE_INTEGER;
      if (la !== lb) return batchSort === "latency-asc" ? la - lb : lb - la;
      return a.order - b.order;
    });
    return rows;
  }, [urlBatch, nodes, batchSort]);

  const batchRows = useMemo(
    () => sortedBatchRows.filter((row) => batchResultMatchesFilter(row.result, batchFilter)),
    [sortedBatchRows, batchFilter],
  );

  const batchStats = useMemo<BatchStats | null>(() => {
    if (!urlBatch) return null;
    let normal = 0;
    let abnormal = 0;
    let failed = 0;
    let completed = 0;
    for (const nodeId of urlBatch.nodeIds) {
      const result = urlBatch.results[nodeId];
      if (!result) continue;
      completed += 1;
      if (result.ok && result.status < 400) normal += 1;
      else if (result.ok) abnormal += 1;
      else failed += 1;
    }
    return { normal, abnormal, failed, completed };
  }, [urlBatch]);

  const batchRetryIds = useMemo(() => {
    if (!urlBatch || urlBatch.running) return [];
    return urlBatch.nodeIds.filter((nodeId) => {
      const result = urlBatch.results[nodeId];
      return !result || !result.ok;
    });
  }, [urlBatch]);

  const batchConfig: UrlBatchConfig = {
    scope: batchScope,
    concurrency: batchConcurrency,
    timeoutSec: batchTimeout,
    retries: batchRetries,
  };
  const batchControlsDisabled = Boolean(urlBatch?.running) || probing;

  function rememberUrl(rawUrl: string) {
    const url = rawUrl.trim();
    if (!isValidProbeUrl(url) || isPresetUrl(url)) return;
    const now = Math.floor(Date.now() / 1000);
    setBookmarks((prev) => {
      const exists = prev.some((item) => item.url === url);
      const next = exists
        ? prev.map((item) => (item.url === url ? { ...item, lastUsedAt: now } : item))
        : [{ url, pinned: false, lastUsedAt: now }, ...prev];
      return sortBookmarks(next).slice(0, MAX_URL_BOOKMARKS);
    });
  }

  function toggleUrlBookmark() {
    const target = probeUrl.trim();
    setProbeClientError(null);
    if (!isValidProbeUrl(target)) {
      setProbeClientError(PROBE_URL_HINT);
      return;
    }
    if (isPresetUrl(target)) return;
    const willPin = !probeBookmark?.pinned;
    const now = Math.floor(Date.now() / 1000);
    setBookmarks((prev) => {
      const existing = prev.find((item) => item.url === target);
      const next = existing
        ? prev.map((item) =>
            item.url === target ? { ...item, pinned: willPin, lastUsedAt: item.lastUsedAt || now } : item,
          )
        : [{ url: target, pinned: true, lastUsedAt: now }, ...prev];
      return sortBookmarks(next).slice(0, MAX_URL_BOOKMARKS);
    });
    onToast(willPin ? "已收藏该测试网址" : "已取消收藏，保留在最近使用中");
  }

  function startUrlBatch() {
    if (probing || urlBatch?.running) return;
    const target = probeUrl.trim();
    setProbeClientError(null);
    if (!isValidProbeUrl(target)) {
      setProbeClientError(PROBE_URL_HINT);
      return;
    }
    if (!batchScopedIds.length) {
      onToast(`「${batchScopeLabel}」范围内没有可测试的节点`);
      return;
    }
    rememberUrl(target);
    onRunUrlBatch({ url: target, nodeIds: [...batchScopedIds], config: batchConfig });
  }

  function retryFailedBatch() {
    if (!urlBatch || urlBatch.running || !batchRetryIds.length) return;
    onRunUrlBatch({ url: urlBatch.url, nodeIds: [...batchRetryIds], config: urlBatch.config });
  }

  function buildBatchText(): string {
    if (!urlBatch) return "";
    const lines = [
      `目标网址：${urlBatch.url}`,
      `测试开始：${formatProbeTime(urlBatch.startedAt)}`,
      `批测参数：并发 ${urlBatch.config.concurrency} · 超时 ${urlBatch.config.timeoutSec}s · 失败重试 ${urlBatch.config.retries} 次`,
      `节点数量：${urlBatch.total}`,
      "",
    ];
    for (const row of batchRows) {
      if (!row.result) {
        lines.push(`${row.name} | 未测试`);
      } else if (!row.result.ok) {
        lines.push(
          `${row.name} | 请求失败 | ${row.result.error || "请求失败"} | 尝试 ${row.result.attempts ?? 1} 次 | ${formatProbeTime(row.result.testedAt)}`,
        );
      } else {
        const r = row.result;
        const stageText = probeStages(r)
          .map((stage) => `${stage.label} ${stage.ms} ms`)
          .join(" · ");
        const finalUrl = (r.finalUrl || "").trim();
        lines.push(
          `${row.name} | HTTP ${r.status} | 总耗时 ${r.latencyMs} ms | TTFB ${r.ttfbMs} ms | ${stageText}` +
            (r.remoteIp ? ` | IP ${r.remoteIp}` : "") +
            (typeof r.redirects === "number" ? ` | 重定向 ${r.redirects} 次` : "") +
            (typeof r.sizeBytes === "number" ? ` | 下载 ${formatBytes(r.sizeBytes)}` : "") +
            (finalUrl && finalUrl !== r.url ? ` | 最终地址 ${finalUrl}` : "") +
            ` | 尝试 ${r.attempts ?? 1} 次 | ${formatProbeTime(r.testedAt)}`,
        );
      }
    }
    return lines.join("\n");
  }

  async function exportBatch(format: "csv" | "json") {
    if (!urlBatch || exporting) return;
    if (!batchRows.length) {
      onToast("当前列表没有可导出的节点");
      return;
    }
    setExporting(format);
    try {
      const content =
        format === "csv"
          ? `\uFEFF${buildBatchCsv(batchRows, urlBatch)}`
          : JSON.stringify(buildBatchJson(batchRows, urlBatch, batchStats), null, 2);
      const path = await invoke<string>("export_url_batch_file", { format, content });
      onToast(`已导出 ${format.toUpperCase()} 到 ${path}`);
    } catch (err) {
      onToast(`导出失败：${err}`);
    } finally {
      setExporting(null);
    }
  }

  async function runUrlProbe(e?: FormEvent) {
    e?.preventDefault();
    if (probing) return;
    const target = probeUrl.trim();
    setProbeClientError(null);
    if (!isValidProbeUrl(target)) {
      setProbeResult(null);
      setProbeClientError(PROBE_URL_HINT);
      return;
    }
    rememberUrl(target);
    setProbing(true);
    const maxAttempts = 1 + batchRetries;
    let attemptsUsed = 0;
    let latest: UrlProbeResult | null = null;
    try {
      for (let attempt = 1; attempt <= maxAttempts; attempt += 1) {
        attemptsUsed = attempt;
        try {
          latest = await invoke<UrlProbeResult>("test_node_url", {
            configPath,
            nodeId: node.id,
            url: target,
            timeoutSec: batchTimeout,
          });
        } catch (err) {
          latest = {
            nodeId: node.id,
            url: target,
            ok: false,
            status: 0,
            latencyMs: 0,
            ttfbMs: 0,
            error: String(err),
            testedAt: Math.floor(Date.now() / 1000),
          };
        }
        if (latest.ok) break;
        if (attempt < maxAttempts) {
          await new Promise((resolve) => window.setTimeout(resolve, 220));
        }
      }
      if (latest) setProbeResult({ ...latest, attempts: Math.max(1, attemptsUsed) });
    } finally {
      setProbing(false);
    }
  }

  async function copyText(text: string, label: string) {
    try {
      if (navigator.clipboard?.writeText) {
        await navigator.clipboard.writeText(text);
      } else {
        throw new Error("clipboard unavailable");
      }
    } catch {
      try {
        const ta = document.createElement("textarea");
        ta.value = text;
        ta.style.position = "fixed";
        ta.style.opacity = "0";
        document.body.appendChild(ta);
        ta.select();
        document.execCommand("copy");
        document.body.removeChild(ta);
      } catch {
        setCopied("复制失败");
        window.setTimeout(() => setCopied(null), 1600);
        return;
      }
    }
    setCopied(label);
    window.setTimeout(() => setCopied(null), 1600);
  }

  async function switchActive() {
    if (switching) return;
    setSwitching(true);
    setSwitchError(null);
    try {
      const message = await invoke<string>("switch_active_node", {
        configPath,
        nodeId: node.id,
      });
      setSwitchNote(message);
      setConfirmSwitch(false);
      onToast(message);
      onSwitched();
    } catch (err) {
      setSwitchError(String(err));
    } finally {
      setSwitching(false);
    }
  }

  return (
    <div
      className="detail-overlay"
      onMouseDown={(e) => {
        if (e.target === e.currentTarget) onClose();
      }}
    >
      <aside className="detail-drawer" role="dialog" aria-modal="true" aria-label={`节点详情 ${node.tag}`}>
        <header className="detail-head">
          <div className="detail-title-wrap">
            <span className="eyebrow">节点详情</span>
            <h2>{node.tag || "未命名节点"}</h2>
          </div>
          <button type="button" className="btn btn-ghost btn-icon" onClick={onClose} aria-label="关闭详情">
            <X size={18} aria-hidden="true" />
          </button>
        </header>

        <div className="detail-status-row">
          <span className={`protocol-badge proto-${node.protocol.toLowerCase()}`}>
            {protocolLabel(node.protocol)}
          </span>
          {node.active && (
            <span className="active-chip">
              <span className="dot dot-ok" />
              当前节点
            </span>
          )}
          <span className={`delay-pill ${delayClass(delay)}`}>{delayLabel(delay)}</span>
        </div>

        <div className="detail-delay-note">
          <strong>{delaySourceLabel(delay)}</strong>
          {delay.source === "failed" && delay.error && <span className="detail-error-text">{delay.error}</span>}
        </div>

        <div className="detail-tabs" role="tablist" aria-label="节点详情分区">
          <button
            type="button"
            role="tab"
            id="detail-tab-overview"
            className={`detail-tab ${detailTab === "overview" ? "is-active" : ""}`}
            aria-selected={detailTab === "overview"}
            aria-controls="detail-panel-overview"
            onClick={() => setDetailTab("overview")}
          >
            概览
          </button>
          <button
            type="button"
            role="tab"
            id="detail-tab-speed"
            className={`detail-tab ${detailTab === "speed" ? "is-active" : ""}`}
            aria-selected={detailTab === "speed"}
            aria-controls="detail-panel-speed"
            onClick={() => setDetailTab("speed")}
          >
            测速
          </button>
          <button
            type="button"
            role="tab"
            id="detail-tab-config"
            className={`detail-tab ${detailTab === "config" ? "is-active" : ""}`}
            aria-selected={detailTab === "config"}
            aria-controls="detail-panel-config"
            onClick={() => setDetailTab("config")}
          >
            配置
          </button>
        </div>

        <div className="detail-body">
          {detailTab === "overview" && (
            <div
              className="detail-tab-panel detail-overview"
              id="detail-panel-overview"
              role="tabpanel"
              aria-labelledby="detail-tab-overview"
            >
              <div className="detail-kpi-grid">
                <div className="detail-kpi is-primary">
                  <span>当前延迟</span>
                  <strong className={delay.ok ? delayClass(delay) : undefined}>
                    {delay.ok ? (
                      <>
                        {delay.delay}
                        <small>ms</small>
                      </>
                    ) : (
                      delayLabel(delay)
                    )}
                  </strong>
                  <em>{delaySourceLabel(delay)}</em>
                </div>
                <div className="detail-kpi">
                  <span>历史平均</span>
                  <strong>
                    {historyStats ? (
                      <>
                        {historyStats.avg}
                        <small>ms</small>
                      </>
                    ) : (
                      "—"
                    )}
                  </strong>
                  <em>{history.length > 0 ? `最近 ${history.length} 次样本` : "暂无样本"}</em>
                </div>
                <div className="detail-kpi">
                  <span>历史最低</span>
                  <strong>
                    {historyStats ? (
                      <>
                        {historyStats.min}
                        <small>ms</small>
                      </>
                    ) : (
                      "—"
                    )}
                  </strong>
                  <em>{historyStats && historyStats.failures > 0 ? `失败 ${historyStats.failures} 次` : "仅内存记录"}</em>
                </div>
              </div>

              <section className="detail-section detail-summary" aria-label="连接摘要">
                <div className="detail-item">
                  <span>协议</span>
                  <strong>
                    {protocolLabel(node.protocol)} · {networkLabel(node.network)}
                  </strong>
                </div>
                <div className="detail-item">
                  <span>服务器</span>
                  <strong className="mono selectable">
                    {node.address}:{node.port}
                  </strong>
                </div>
                <div className="detail-item">
                  <span>传输安全</span>
                  <strong>{securityLabel(node.security)}</strong>
                </div>
                <div className="detail-item">
                  <span>SNI</span>
                  <strong className="selectable">{node.sni || "—"}</strong>
                </div>
              </section>

              <div className="detail-quick-nav" role="group" aria-label="跳转到详情分区">
                <button type="button" className="btn btn-secondary btn-sm" onClick={() => setDetailTab("speed")}>
                  <Activity size={14} aria-hidden="true" />
                  查看测速详情
                </button>
                <button type="button" className="btn btn-secondary btn-sm" onClick={() => setDetailTab("config")}>
                  查看完整配置
                </button>
              </div>

              <div className="detail-copy-row" role="group" aria-label="复制节点信息">
                <button type="button" className="btn btn-ghost btn-xs" onClick={() => void copyText(nodeSummary(node), "信息")}>
                  {copied === "信息" ? <Check size={12} aria-hidden="true" /> : <Copy size={12} aria-hidden="true" />}
                  {copied === "信息" ? "已复制信息" : "复制信息"}
                </button>
                <button
                  type="button"
                  className="btn btn-ghost btn-xs"
                  onClick={() => void copyText(`${node.address}:${node.port}`, "地址")}
                >
                  {copied === "地址" ? <Check size={12} aria-hidden="true" /> : <Copy size={12} aria-hidden="true" />}
                  {copied === "地址" ? "已复制地址" : "复制地址"}
                </button>
                <button type="button" className="btn btn-ghost btn-xs" onClick={() => void copyText(node.tag, "名称")}>
                  {copied === "名称" ? <Check size={12} aria-hidden="true" /> : <Copy size={12} aria-hidden="true" />}
                  {copied === "名称" ? "已复制名称" : "复制名称"}
                </button>
              </div>
            </div>
          )}

          {detailTab === "speed" && (
            <div
              className="detail-tab-panel"
              id="detail-panel-speed"
              role="tabpanel"
              aria-labelledby="detail-tab-speed"
            >
              <div className="detail-subtabs" role="tablist" aria-label="测速类型">
                <button
                  type="button"
                  role="tab"
                  className={`detail-subtab ${speedTab === "latency" ? "is-active" : ""}`}
                  aria-selected={speedTab === "latency"}
                  onClick={() => setSpeedTab("latency")}
                >
                  节点延迟
                </button>
                <button
                  type="button"
                  role="tab"
                  className={`detail-subtab ${speedTab === "url" ? "is-active" : ""}`}
                  aria-selected={speedTab === "url"}
                  onClick={() => setSpeedTab("url")}
                >
                  特定网址响应
                </button>
              </div>

              {speedTab === "latency" && (
        <section className="detail-metrics latency-panel" aria-label="延迟走势">
          <div className="metric-head">
            <div>
              <h3>
                <Activity size={14} aria-hidden="true" />
                节点延迟
              </h3>
              <p>最近 60 次实测 · 仅内存记录，关闭应用后清空</p>
            </div>
            <button
              type="button"
              className={`auto-sample-btn ${autoSample ? "is-on" : ""}`}
              aria-pressed={autoSample}
              onClick={() => setAutoSample((value) => !value)}
              title="每 30 秒自动测速一次，窗口不可见时暂停"
            >
              <span className="auto-sample-dot" aria-hidden="true" />
              {autoSample ? "自动采样中 · 30s" : "自动采样 30s"}
            </button>
          </div>
          {history.length >= 2 ? (
            historyStats ? (
              <>
                <div className="latency-kpi-grid">
                  <div className="latency-kpi is-primary">
                    <span>最近实测</span>
                    <strong className={latestTone}>
                      {historyStats.latest}
                      <small>ms</small>
                    </strong>
                  </div>
                  <div className="latency-kpi">
                    <span>平均</span>
                    <strong>
                      {historyStats.avg}
                      <small>ms</small>
                    </strong>
                  </div>
                  <div className="latency-kpi">
                    <span>最低</span>
                    <strong>
                      {historyStats.min}
                      <small>ms</small>
                    </strong>
                  </div>
                  <div className="latency-kpi">
                    <span>最高</span>
                    <strong>
                      {historyStats.max}
                      <small>ms</small>
                    </strong>
                  </div>
                </div>
                <LatencyChart points={history} width={360} height={126} />
                <div className="latency-chart-foot">
                  <span>共 {history.length} 次样本</span>
                  {historyStats.failures > 0 && (
                    <span className="is-fail">失败 {historyStats.failures} 次</span>
                  )}
                  <span className="latency-chart-hint">悬停曲线查看单次结果</span>
                </div>
              </>
            ) : (
              <p className="metric-empty">最近 {history.length} 次实测均失败，暂无可用延迟样本。</p>
            )
          ) : (
            <p className="metric-empty">至少需要 2 次实测才能绘制曲线。点击「实测延迟」或开启自动采样。</p>
          )}
        </section>
              )}

              {speedTab === "url" && (
        <section className="detail-metrics" aria-label="特定网址响应测试">
          <div className="metric-head">
            <div>
              <h3>
                <Globe size={14} aria-hidden="true" />
                特定网址响应测试
              </h3>
              <p>
                通过节点对应的独立测速核心（Xray / sing-box）请求目标网址，支持 Hysteria2 / TUIC / AnyTLS，最多跟随 3 次重定向；当前超时 {batchTimeout} 秒、失败重试 {batchRetries} 次，批测并发 {batchConcurrency}，可在下方调整。
              </p>
            </div>
          </div>
          <form className="url-probe-form" onSubmit={(e) => void runUrlProbe(e)} noValidate>
            <input
              type="url"
              className="url-probe-input"
              value={probeUrl}
              onChange={(e) => {
                setProbeUrl(e.target.value);
                if (probeClientError) setProbeClientError(null);
              }}
              placeholder="https://example.com"
              aria-label="要测试的网址"
              spellCheck={false}
              autoComplete="off"
              inputMode="url"
            />
            <button
              type="button"
              className={`url-bookmark-btn ${probePinned ? "is-on" : ""}`}
              onClick={toggleUrlBookmark}
              disabled={!probeUrlValid || probeIsPreset}
              aria-pressed={probePinned}
              aria-label={probePinned ? "取消收藏当前网址" : "收藏当前网址"}
              title={probeIsPreset ? "预设网址无需收藏" : probePinned ? "取消收藏当前网址" : "收藏当前网址"}
            >
              <Star size={14} fill={probePinned ? "currentColor" : "none"} aria-hidden="true" />
            </button>
            <button type="submit" className="btn btn-secondary btn-sm" disabled={probing || !probeUrl.trim()}>
              {probing ? (
                <Loader2 size={13} className="btn-spin" aria-hidden="true" />
              ) : (
                <Play size={13} aria-hidden="true" />
              )}
              {probing ? "请求中…" : "测试响应"}
            </button>
          </form>
          <div className="url-presets" role="group" aria-label="常用测试网址">
            {URL_PRESETS.map((preset) => (
              <button
                key={preset.url}
                type="button"
                className={`preset-chip ${probeUrl === preset.url ? "is-active" : ""}`}
                aria-pressed={probeUrl === preset.url}
                onClick={() => {
                  setProbeUrl(preset.url);
                  setProbeClientError(null);
                }}
              >
                {preset.label}
              </button>
            ))}
          </div>
          {bookmarkChips.length > 0 && (
            <div className="url-presets url-bookmark-chips" role="group" aria-label="收藏与最近使用的网址">
              {bookmarkChips.map((item) => (
                <button
                  key={item.url}
                  type="button"
                  className={`preset-chip bookmark-chip ${probeUrl === item.url ? "is-active" : ""} ${
                    item.pinned ? "is-pinned" : ""
                  }`}
                  aria-pressed={probeUrl === item.url}
                  title={`${item.pinned ? "已收藏" : "最近使用"} · ${item.url}`}
                  onClick={() => {
                    setProbeUrl(item.url);
                    setProbeClientError(null);
                  }}
                >
                  {item.pinned && <Star size={10} fill="currentColor" aria-hidden="true" />}
                  <span>{urlChipLabel(item.url)}</span>
                </button>
              ))}
            </div>
          )}
          <div className="url-batch-config" role="group" aria-label="网址测试参数">
            <label className="url-config-field">
              <span>范围</span>
              <select
                value={batchScope}
                onChange={(e) => setBatchScope(e.target.value as UrlBatchScope)}
                disabled={batchControlsDisabled}
                aria-label="批测节点范围"
              >
                <option value="all">全部 ({batchScopeCounts.all})</option>
                <option value="filtered">筛选 ({batchScopeCounts.filtered})</option>
                <option value="favorites">收藏 ({batchScopeCounts.favorites})</option>
              </select>
            </label>
            <label className="url-config-field">
              <span>并发</span>
              <select
                value={batchConcurrency}
                onChange={(e) => setBatchConcurrency(Number(e.target.value))}
                disabled={batchControlsDisabled}
                aria-label="批测并发数"
              >
                {URL_BATCH_CONCURRENCY_OPTIONS.map((value) => (
                  <option key={value} value={value}>
                    {value}
                  </option>
                ))}
              </select>
            </label>
            <label className="url-config-field">
              <span>超时</span>
              <select
                value={batchTimeout}
                onChange={(e) => setBatchTimeout(Number(e.target.value))}
                disabled={batchControlsDisabled}
                aria-label="单次请求超时时间"
              >
                {URL_BATCH_TIMEOUT_OPTIONS.map((value) => (
                  <option key={value} value={value}>
                    {value}s
                  </option>
                ))}
              </select>
            </label>
            <label className="url-config-field">
              <span>重试</span>
              <select
                value={batchRetries}
                onChange={(e) => setBatchRetries(Number(e.target.value))}
                disabled={batchControlsDisabled}
                aria-label="失败重试次数"
              >
                {URL_BATCH_RETRY_OPTIONS.map((value) => (
                  <option key={value} value={value}>
                    {value === 0 ? "不重试" : `${value} 次`}
                  </option>
                ))}
              </select>
            </label>
          </div>
          <div className="url-batch-bar">
            <button
              type="button"
              className="btn btn-secondary btn-sm"
              onClick={startUrlBatch}
              disabled={!batchScopedIds.length || Boolean(urlBatch?.running) || probing || !probeUrl.trim()}
              title={
                batchScopedIds.length
                  ? `用当前网址测试${batchScopeLabel} ${batchScopedIds.length} 个节点（并发 ${batchConcurrency} · 超时 ${batchTimeout}s · 重试 ${batchRetries} 次）`
                  : `「${batchScopeLabel}」范围内没有可测试的节点`
              }
            >
              {urlBatch?.running ? (
                <Loader2 size={13} className="btn-spin" aria-hidden="true" />
              ) : (
                <Globe size={13} aria-hidden="true" />
              )}
              {urlBatch?.running
                ? urlBatch.stopping
                  ? "正在停止…"
                  : `批测中 ${urlBatch.done}/${urlBatch.total}`
                : `测试${batchScopeLabel} (${batchScopedIds.length})`}
            </button>
            {urlBatch?.running && (
              <button
                type="button"
                className="btn btn-ghost btn-sm"
                onClick={onCancelUrlBatch}
                disabled={urlBatch.stopping}
              >
                <X size={13} aria-hidden="true" />
                停止
              </button>
            )}
            {!urlBatch?.running && urlBatch && (
              <span className="url-batch-tip" title={urlBatch.url}>
                最近批测：{probeUrlSummary(urlBatch.url)}
              </span>
            )}
          </div>
          {probeClientError && (
            <p className="detail-error-text" role="alert">
              {probeClientError}
            </p>
          )}
          {probeResult && (
            <div className={`url-result ${probeTone(probeResult)}`} role="status">
              <div className="url-result-head">
                <span className="url-result-badge">
                  {probeResult.ok ? `HTTP ${probeResult.status}` : "请求失败"}
                </span>
                <span className="url-result-summary">
                  {probeResult.ok
                    ? `${probeStatusText(probeResult)} · ${probeUrlSummary(probeResult.url)}`
                    : probeUrlSummary(probeResult.url)}
                </span>
                <span className="url-result-url" title={probeResult.url}>
                  {probeResult.url}
                </span>
              </div>
              {probeResult.ok ? (
                <>
                  <div className="url-result-grid">
                    <div>
                      <span>总耗时</span>
                      <strong>{probeResult.latencyMs} ms</strong>
                    </div>
                    <div>
                      <span>首字节 TTFB</span>
                      <strong>{probeResult.ttfbMs} ms</strong>
                    </div>
                    <div>
                      <span>HTTP 状态</span>
                      <strong>{probeResult.status}</strong>
                    </div>
                  </div>
                  <div className="url-result-stages">
                    <span className="url-result-section-label">阶段耗时</span>
                    <StageBreakdown result={probeResult} />
                  </div>
                  <div className="url-result-meta">
                    <div className="is-wide">
                      <span>最终地址</span>
                      <strong className="is-mono selectable" title={probeResult.finalUrl || probeResult.url}>
                        {probeResult.finalUrl || probeResult.url}
                      </strong>
                    </div>
                    <div>
                      <span>远端 IP</span>
                      <strong className="is-mono">{probeResult.remoteIp || "—"}</strong>
                    </div>
                    <div>
                      <span>重定向</span>
                      <strong>{probeResult.redirects ?? 0} 次</strong>
                    </div>
                    <div>
                      <span>下载大小</span>
                      <strong>
                        {typeof probeResult.sizeBytes === "number" ? formatBytes(probeResult.sizeBytes) : "—"}
                      </strong>
                    </div>
                    {(probeResult.attempts ?? 1) > 1 && (
                      <div>
                        <span>尝试次数</span>
                        <strong>{probeResult.attempts} 次</strong>
                      </div>
                    )}
                  </div>
                </>
              ) : (
                <p className="detail-error-text">{probeResult.error || "请求失败"}</p>
              )}
              <div className="url-result-foot">
                <span className="url-result-time">测试时间 {formatProbeTime(probeResult.testedAt)}</span>
                <button
                  type="button"
                  className="url-copy-btn"
                  onClick={() => void copyText(probeResultText(node.tag || "未命名节点", probeResult), "结果")}
                  title="复制完整测试结果"
                >
                  {copied === "结果" ? (
                    <Check size={12} aria-hidden="true" />
                  ) : (
                    <Copy size={12} aria-hidden="true" />
                  )}
                  {copied === "结果" ? "已复制" : "复制结果"}
                </button>
              </div>
            </div>
          )}
          {urlBatch && (
            <div className="url-batch" aria-label="全部节点网址响应结果">
              <div className="url-batch-head">
                <div className="url-batch-title">
                  <strong>
                    <Globe size={12} aria-hidden="true" />
                    全部节点响应
                  </strong>
                  <span className="url-batch-url" title={urlBatch.url}>
                    {probeUrlSummary(urlBatch.url)}
                  </span>
                </div>
                <div className="url-batch-actions">
                  {!urlBatch.running && batchRetryIds.length > 0 && (
                    <button
                      type="button"
                      className="url-copy-btn is-retry"
                      onClick={retryFailedBatch}
                      title={`重新测试 ${batchRetryIds.length} 个失败或未完成的节点`}
                    >
                      <RotateCcw size={12} aria-hidden="true" />
                      重试失败项 ({batchRetryIds.length})
                    </button>
                  )}
                  <button
                    type="button"
                    className="url-copy-btn"
                    onClick={() => void exportBatch("csv")}
                    disabled={Boolean(exporting) || !batchRows.length || !batchStats || batchStats.completed === 0}
                    title="导出当前列表为 CSV 到下载目录"
                  >
                    {exporting === "csv" ? (
                      <Loader2 size={12} className="btn-spin" aria-hidden="true" />
                    ) : (
                      <Download size={12} aria-hidden="true" />
                    )}
                    CSV
                  </button>
                  <button
                    type="button"
                    className="url-copy-btn"
                    onClick={() => void exportBatch("json")}
                    disabled={Boolean(exporting) || !batchRows.length || !batchStats || batchStats.completed === 0}
                    title="导出当前列表为 JSON 到下载目录"
                  >
                    {exporting === "json" ? (
                      <Loader2 size={12} className="btn-spin" aria-hidden="true" />
                    ) : (
                      <Download size={12} aria-hidden="true" />
                    )}
                    JSON
                  </button>
                  <button
                    type="button"
                    className="url-copy-btn"
                    onClick={() => void copyText(buildBatchText(), "批测结果")}
                    disabled={!batchStats || batchStats.completed === 0}
                    title="复制当前列表的批测结果"
                  >
                    {copied === "批测结果" ? (
                      <Check size={12} aria-hidden="true" />
                    ) : (
                      <Copy size={12} aria-hidden="true" />
                    )}
                    {copied === "批测结果" ? "已复制" : "复制结果"}
                  </button>
                </div>
              </div>
              <div className="url-batch-sub">
                <span className="url-batch-stats">
                  {urlBatch.running
                    ? urlBatch.stopping
                      ? `正在停止 · 已完成 ${urlBatch.done}/${urlBatch.total}`
                      : `正在测试 ${urlBatch.done}/${urlBatch.total} 个节点`
                    : batchStats && (batchStats.abnormal > 0 || batchStats.failed > 0)
                      ? `正常 ${batchStats.normal} · 异常 ${batchStats.abnormal} · 失败 ${batchStats.failed}`
                      : `全部正常 ${batchStats?.normal ?? 0}/${urlBatch.total}`}
                </span>
                <div className="url-batch-sub-right">
                  <span className="url-batch-config-summary" title="本次批测参数">
                    并发 {urlBatch.config.concurrency} · 超时 {urlBatch.config.timeoutSec}s · 重试 {urlBatch.config.retries}
                  </span>
                  <label className="url-batch-sort">
                    <span>排序</span>
                    <select
                      value={batchSort}
                      onChange={(e) => setBatchSort(e.target.value as BatchSortKey)}
                      aria-label="批测结果排序方式"
                    >
                      <option value="latency-asc">总耗时从低到高</option>
                      <option value="latency-desc">总耗时从高到低</option>
                      <option value="status">HTTP 状态</option>
                      <option value="name">节点名称</option>
                    </select>
                  </label>
                </div>
              </div>
              <div className="url-batch-filters" role="group" aria-label="按结果筛选">
                {(
                  [
                    ["all", "全部", urlBatch.total],
                    ["normal", "正常", batchStats?.normal ?? 0],
                    ["abnormal", "异常", batchStats?.abnormal ?? 0],
                    ["failed", "失败", batchStats?.failed ?? 0],
                  ] as const
                ).map(([key, label, count]) => (
                  <button
                    key={key}
                    type="button"
                    className={`url-filter-chip ${batchFilter === key ? "is-active" : ""}`}
                    onClick={() => setBatchFilter(key)}
                    aria-pressed={batchFilter === key}
                  >
                    {label} <b>{count}</b>
                  </button>
                ))}
              </div>
              <div className="url-batch-table" role="table" aria-label="全部节点响应明细">
                <div className="url-batch-row is-head" role="row">
                  <span role="columnheader" title="HTTP 状态">HTTP</span>
                  <span role="columnheader">节点</span>
                  <span role="columnheader" className="is-num">总耗时</span>
                  <span role="columnheader" className="is-num">TTFB</span>
                  <span role="columnheader" className="url-batch-chevron-head" aria-label="诊断详情" />
                </div>
                {batchRows.length === 0 && <div className="url-batch-empty">当前筛选下暂无节点</div>}
                {batchRows.map((row) => {
                  const expanded = expandedBatchRow === row.nodeId;
                  const attempts = row.result?.attempts ?? 1;
                  return (
                    <Fragment key={row.nodeId}>
                      <div className={`url-batch-row ${probeTone(row.result)}`} role="row">
                        <span
                          className="url-batch-status"
                          role="cell"
                          title={
                            row.result
                              ? row.result.ok
                                ? `HTTP ${row.result.status} · ${probeStatusText(row.result)}`
                                : row.result.error || "请求失败"
                              : undefined
                          }
                        >
                          {row.result ? (
                            row.result.ok ? (
                              String(row.result.status)
                            ) : (
                              "失败"
                            )
                          ) : urlBatch.running && !urlBatch.stopping ? (
                            <Loader2 size={11} className="btn-spin" aria-label="测试中" />
                          ) : (
                            "—"
                          )}
                        </span>
                        <span className="url-batch-node-cell" role="cell">
                          <button
                            type="button"
                            className="url-batch-node"
                            onClick={() => onSelectNode(row.nodeId)}
                            title={`查看「${row.name}」详情`}
                          >
                            {row.name}
                          </button>
                        </span>
                        <span
                          className="url-batch-num is-num"
                          role="cell"
                          title={attempts > 1 ? `共尝试 ${attempts} 次` : undefined}
                        >
                          {row.result?.ok ? `${row.result.latencyMs} ms` : "—"}
                        </span>
                        <span className="url-batch-num is-num" role="cell">
                          {row.result?.ok ? `${row.result.ttfbMs} ms` : "—"}
                        </span>
                        <button
                          type="button"
                          className={`url-batch-expand ${expanded ? "is-open" : ""}`}
                          onClick={() => setExpandedBatchRow(expanded ? null : row.nodeId)}
                          disabled={!row.result}
                          aria-expanded={expanded}
                          aria-label={`${expanded ? "收起" : "展开"}「${row.name}」诊断详情`}
                          title={row.result ? `${expanded ? "收起" : "查看"}诊断详情` : "暂无结果"}
                        >
                          {expanded ? <ChevronDown size={13} aria-hidden="true" /> : <ChevronRight size={13} aria-hidden="true" />}
                        </button>
                      </div>
                      {expanded && row.result && (
                        <div className={`url-batch-detail ${probeTone(row.result)}`} role="row">
                          {row.result.ok ? (
                            <>
                              <StageBreakdown result={row.result} compact />
                              <div className="url-batch-detail-meta">
                                <span className="is-wide">
                                  <em>最终地址</em>
                                  <strong title={row.result.finalUrl || row.result.url}>
                                    {row.result.finalUrl || row.result.url}
                                  </strong>
                                </span>
                                <span>
                                  <em>远端 IP</em>
                                  <strong>{row.result.remoteIp || "—"}</strong>
                                </span>
                                <span>
                                  <em>重定向</em>
                                  <strong>{row.result.redirects ?? 0} 次</strong>
                                </span>
                                <span>
                                  <em>下载大小</em>
                                  <strong>
                                    {typeof row.result.sizeBytes === "number"
                                      ? formatBytes(row.result.sizeBytes)
                                      : "—"}
                                  </strong>
                                </span>
                                <span>
                                  <em>尝试次数</em>
                                  <strong>{attempts} 次</strong>
                                </span>
                              </div>
                            </>
                          ) : (
                            <p className="detail-error-text">{row.result.error || "请求失败"}</p>
                          )}
                          <div className="url-batch-detail-foot">
                            <span>测试时间 {formatProbeTime(row.result.testedAt)}</span>
                            {!row.result.ok && <span>尝试 {attempts} 次</span>}
                          </div>
                        </div>
                      )}
                    </Fragment>
                  );
                })}
              </div>
            </div>
          )}
        </section>
              )}
            </div>
          )}

          {detailTab === "config" && (
            <section
              className="detail-section detail-tab-panel"
              id="detail-panel-config"
              role="tabpanel"
              aria-labelledby="detail-tab-config"
              aria-label="连接参数"
            >
          <div className="detail-item">
            <span>服务器地址</span>
            <strong className="mono selectable">{node.address}</strong>
          </div>
          <div className="detail-item">
            <span>端口</span>
            <strong className="mono">{node.port}</strong>
          </div>
          <div className="detail-item">
            <span>传输协议</span>
            <strong>{networkLabel(node.network)}</strong>
          </div>
          <div className="detail-item">
            <span>传输安全</span>
            <strong>{securityLabel(node.security)}</strong>
          </div>
          <div className="detail-item">
            <span>SNI</span>
            <strong className="selectable">{node.sni || "—"}</strong>
          </div>
          <div className="detail-item">
            <span>Flow</span>
            <strong>{flowLabel(node.flow)}</strong>
          </div>
          <div className="detail-item">
            <span>加密</span>
            <strong>{node.encryption || "none"}</strong>
          </div>
          <div className="detail-item">
            <span>TLS 指纹</span>
            <strong>{node.fingerprint || "—"}</strong>
          </div>
          <div className="detail-item">
            <span>Short ID</span>
            <strong className="mono selectable">{node.shortId || "—"}</strong>
          </div>
          <div className="detail-item">
            <span>缓存速度</span>
            <strong>{formatSpeed(node.speed)}</strong>
          </div>
          <div className="detail-item">
            <span>节点 ID</span>
            <strong className="mono selectable">{node.id}</strong>
          </div>
          {node.message && (
            <div className="detail-item">
              <span>缓存备注</span>
              <strong>{node.message}</strong>
            </div>
          )}
        </section>
          )}
        </div>

        <div className="detail-footer">
        {confirmSwitch && (
          <div className="inline-confirm is-column" role="alert">
            <div className="confirm-copy">
              <strong>切换到「{node.tag}」？</strong>
              <span>需要短暂关闭并重启 v2rayN，当前代理连接会中断几秒；配置修改前会自动备份。</span>
            </div>
            <div className="confirm-actions">
              <button
                type="button"
                className="btn btn-ghost btn-sm"
                onClick={() => setConfirmSwitch(false)}
                disabled={switching}
              >
                取消
              </button>
              <button type="button" className="btn btn-primary btn-sm" onClick={() => void switchActive()} disabled={switching}>
                {switching ? (
                  <Loader2 size={14} className="btn-spin" aria-hidden="true" />
                ) : (
                  <Check size={14} aria-hidden="true" />
                )}
                {switching ? "正在切换…" : "确认切换并重启"}
              </button>
            </div>
          </div>
        )}
        {switchError && <p className="detail-error-text">{switchError}</p>}
        {switchNote && <p className="detail-ok-text">{switchNote}</p>}

        <div className="detail-actions">
          <button type="button" className="btn btn-primary" onClick={() => void onTest()} disabled={testing}>
            {testing ? (
              <Loader2 size={15} className="btn-spin" aria-hidden="true" />
            ) : (
              <Zap size={15} aria-hidden="true" />
            )}
            {testing ? "正在实测…" : "实测延迟"}
          </button>
          {!node.active && (
            <button
              type="button"
              className="btn btn-secondary"
              onClick={() => {
                setSwitchError(null);
                setConfirmSwitch(true);
              }}
              disabled={switching}
            >
              <Check size={15} aria-hidden="true" />
              设为当前节点
            </button>
          )}
          <button
            type="button"
            className={`btn btn-secondary favorite-detail-btn ${favorite ? "is-on" : ""}`}
            onClick={onToggleFavorite}
            aria-pressed={favorite}
          >
            <Star size={15} fill={favorite ? "currentColor" : "none"} aria-hidden="true" />
            {favorite ? "已收藏" : "收藏"}
          </button>
        </div>
        {copied === "复制失败" && <p className="detail-error-text">复制失败，请手动选择文本复制。</p>}
        </div>
      </aside>
    </div>
  );
}