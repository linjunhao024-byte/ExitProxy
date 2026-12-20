import type { HistoryLatencyBucket, HistoryStats, HistoryTrafficBucket } from "./types";

export interface HistoryFaultWindow {
  key: string;
  startTs: number;
  endTs: number;
  kind: "traffic" | "latency";
  severity: "outage" | "degraded";
  label: string;
  detail: string;
}

export interface HistoryAvailabilityPoint {
  ts: number;
  pct: number | null;
  tone: "ok" | "warn" | "bad" | "none";
  title: string;
}

function pad2(value: number): string {
  return String(value).padStart(2, "0");
}

export function formatCsvTime(ts: number): string {
  const date = new Date(ts * 1000);
  return `${date.getFullYear()}-${pad2(date.getMonth() + 1)}-${pad2(date.getDate())} ${pad2(date.getHours())}:${pad2(date.getMinutes())}`;
}

function csvCell(value: string | number): string {
  const text = String(value);
  return /[",\r\n]/.test(text) ? `"${text.replace(/"/g, '""')}"` : text;
}

export function buildHistoryCsv(stats: HistoryStats): string {
  const trafficByTs = new Map<number, HistoryTrafficBucket>();
  const latencyByTs = new Map<number, HistoryLatencyBucket>();
  for (const bucket of stats.trafficSeries) trafficByTs.set(bucket.ts, bucket);
  for (const bucket of stats.latencySeries) latencyByTs.set(bucket.ts, bucket);
  const stamps = Array.from(new Set([...trafficByTs.keys(), ...latencyByTs.keys()])).sort((a, b) => a - b);
  const header = [
    "time",
    "traffic_down_bps",
    "traffic_up_bps",
    "traffic_samples",
    "traffic_available",
    "latency_avg_ms",
    "latency_min_ms",
    "latency_max_ms",
    "latency_samples",
    "latency_ok",
    "latency_fail",
  ];
  const rows = stamps.map((ts) => {
    const traffic = trafficByTs.get(ts);
    const latency = latencyByTs.get(ts);
    return [
      formatCsvTime(ts),
      traffic?.downBps ?? "",
      traffic?.upBps ?? "",
      traffic?.samples ?? 0,
      traffic?.available ?? 0,
      latency?.avgMs ?? "",
      latency?.minMs ?? "",
      latency?.maxMs ?? "",
      latency?.samples ?? 0,
      latency?.ok ?? 0,
      latency?.fail ?? 0,
    ]
      .map(csvCell)
      .join(",");
  });
  return [header.join(","), ...rows].join("\r\n");
}

function contiguousGroups<T extends { ts: number }>(items: T[], bucketSecs: number, predicate: (item: T) => boolean): T[][] {
  const groups: T[][] = [];
  let current: T[] = [];
  let lastTs = 0;
  const maxGap = Math.max(1, bucketSecs) * 1.5;
  for (const item of items) {
    if (!predicate(item)) {
      if (current.length > 0) {
        groups.push(current);
        current = [];
      }
      continue;
    }
    if (current.length > 0 && item.ts - lastTs > maxGap) {
      groups.push(current);
      current = [];
    }
    current.push(item);
    lastTs = item.ts;
  }
  if (current.length > 0) groups.push(current);
  return groups;
}

export function buildFaultWindows(stats: HistoryStats, nodeLabel = ""): HistoryFaultWindow[] {
  const bucketSecs = Math.max(1, stats.bucketSecs || 1800);
  const windows: HistoryFaultWindow[] = [];
  const trafficGroups = contiguousGroups(
    stats.trafficSeries,
    bucketSecs,
    (bucket) => bucket.samples > 0 && bucket.available < bucket.samples,
  );
  for (const group of trafficGroups) {
    const samples = group.reduce((sum, bucket) => sum + bucket.samples, 0);
    const available = group.reduce((sum, bucket) => sum + bucket.available, 0);
    const severity = available === 0 ? "outage" : "degraded";
    const pct = samples > 0 ? Math.round((available / samples) * 1000) / 10 : 0;
    const suffix = bucketSecs >= 3600 ? "小时" : "分钟";
    windows.push({
      key: `traffic-${group[0].ts}-${group[group.length - 1].ts}`,
      startTs: group[0].ts,
      endTs: group[group.length - 1].ts + bucketSecs,
      kind: "traffic",
      severity,
      label: severity === "outage" ? "核心完全中断" : "核心部分降级",
      detail: `可用样本 ${available}/${samples}（${pct.toFixed(1)}%） · 每段约 ${Math.max(1, Math.round(bucketSecs / (suffix === "小时" ? 3600 : 60)))} ${suffix}`,
    });
  }
  const latencyGroups = contiguousGroups(
    stats.latencySeries,
    bucketSecs,
    (bucket) => bucket.samples > 0 && bucket.fail > 0,
  );
  for (const group of latencyGroups) {
    const samples = group.reduce((sum, bucket) => sum + bucket.samples, 0);
    const fail = group.reduce((sum, bucket) => sum + bucket.fail, 0);
    const ok = samples - fail;
    const severity = ok === 0 ? "outage" : "degraded";
    windows.push({
      key: `latency-${group[0].ts}-${group[group.length - 1].ts}`,
      startTs: group[0].ts,
      endTs: group[group.length - 1].ts + bucketSecs,
      kind: "latency",
      severity,
      label: `${nodeLabel || "节点"}测速${severity === "outage" ? "全部失败" : "部分失败"}`,
      detail: `失败 ${fail} / ${samples} 次 · 成功 ${ok} 次`,
    });
  }
  return windows.sort((a, b) => b.startTs - a.startTs).slice(0, 10);
}

export function buildAvailabilityTimeline(stats: HistoryStats): HistoryAvailabilityPoint[] {
  return stats.trafficSeries.map((traffic, index) => {
    const latency = stats.latencySeries[index];
    if (traffic.samples > 0) {
      const pct = Math.round((traffic.available / traffic.samples) * 1000) / 10;
      const tone: HistoryAvailabilityPoint["tone"] = pct >= 100 ? "ok" : pct >= 80 ? "warn" : "bad";
      return {
        ts: traffic.ts,
        pct,
        tone,
        title: `${formatCsvTime(traffic.ts)} · 核心可用率 ${pct.toFixed(1)}%（${traffic.available}/${traffic.samples} 样本）`,
      };
    }
    if (latency && latency.samples > 0) {
      const pct = Math.round((latency.ok / latency.samples) * 1000) / 10;
      const tone: HistoryAvailabilityPoint["tone"] = pct >= 100 ? "ok" : pct >= 80 ? "warn" : "bad";
      return {
        ts: latency.ts,
        pct,
        tone,
        title: `${formatCsvTime(latency.ts)} · 节点测速可用率 ${pct.toFixed(1)}%（${latency.ok}/${latency.samples} 次）`,
      };
    }
    return {
      ts: traffic.ts,
      pct: null,
      tone: "none",
      title: `${formatCsvTime(traffic.ts)} · 无样本`,
    };
  });
}

export function buildHistoryReportText(
  stats: HistoryStats,
  rangeLabel: string,
  nodeLabel = "",
): string {
  const faults = buildFaultWindows(stats, nodeLabel);
  const peakDown = Math.max(0, ...stats.trafficSeries.map((bucket) => bucket.downBps));
  const peakUp = Math.max(0, ...stats.trafficSeries.map((bucket) => bucket.upBps));
  const lines = [
    `ExitProxy 历史统计简报（${rangeLabel}${nodeLabel ? ` · 节点：${nodeLabel}` : " · 全部节点"}）`,
    `生成时间：${formatCsvTime(stats.generatedAt)}`,
    "",
    `核心可用率：${stats.trafficSamples > 0 ? `${stats.trafficAvailabilityPct.toFixed(1)}%` : "—"}（可用 ${stats.trafficAvailable}/${stats.trafficSamples} 样本）`,
    `节点延迟可用率：${stats.latencySamples > 0 ? `${stats.latencyAvailabilityPct.toFixed(1)}%` : "—"}（成功 ${stats.latencyOk}/${stats.latencySamples} 次，平均 ${stats.latencyAvgMs} ms）`,
    `流量估算：下行 ${(stats.downBytes / 1024 / 1024).toFixed(1)} MiB · 上行 ${(stats.upBytes / 1024 / 1024).toFixed(1)} MiB`,
    `速率峰值：下行 ${(peakDown / 1024).toFixed(1)} KiB/s · 上行 ${(peakUp / 1024).toFixed(1)} KiB/s`,
    "",
    faults.length === 0
      ? "异常时段：未发现可用率下降或测速失败时段。"
      : `异常时段：共 ${faults.length} 段（最多展示最近 10 段）`,
    ...faults.map(
      (fault) =>
        `- ${formatCsvTime(fault.startTs)} ~ ${formatCsvTime(fault.endTs)} · ${fault.label} · ${fault.detail}`,
    ),
  ];
  return lines.join("\n");
}