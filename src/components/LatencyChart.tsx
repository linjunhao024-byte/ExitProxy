import { useId, useRef, useState, type PointerEvent } from "react";
import type { DelayPoint } from "../types";

interface LatencyChartProps {
  points: DelayPoint[];
  width?: number;
  height?: number;
  compact?: boolean;
  ariaLabel?: string;
}

interface PlotPoint {
  x: number;
  y: number;
  point: DelayPoint;
  index: number;
}

function buildSmoothPath(segment: PlotPoint[]): string {
  if (segment.length === 0) return "";
  if (segment.length === 1) {
    return `M ${segment[0].x.toFixed(1)} ${segment[0].y.toFixed(1)}`;
  }

  const count = segment.length;
  const h: number[] = [];
  const slope: number[] = [];
  for (let i = 0; i < count - 1; i += 1) {
    const dx = segment[i + 1].x - segment[i].x;
    const dy = segment[i + 1].y - segment[i].y;
    h.push(dx);
    slope.push(dx > 0.0001 ? dy / dx : 0);
  }

  const tangents = new Array<number>(count).fill(0);
  tangents[0] = slope[0] ?? 0;
  tangents[count - 1] = slope[count - 2] ?? 0;
  for (let i = 1; i < count - 1; i += 1) {
    const s0 = slope[i - 1];
    const s1 = slope[i];
    if (s0 * s1 <= 0 || Math.abs(s0) < 0.000001 || Math.abs(s1) < 0.000001) {
      tangents[i] = 0;
      continue;
    }
    const h0 = h[i - 1];
    const h1 = h[i];
    if (h0 <= 0.0001 || h1 <= 0.0001) {
      tangents[i] = 0;
      continue;
    }
    const w1 = 2 * h1 + h0;
    const w2 = h1 + 2 * h0;
    tangents[i] = (w1 + w2) / (w1 / s0 + w2 / s1);
  }

  let path = `M ${segment[0].x.toFixed(1)} ${segment[0].y.toFixed(1)}`;
  for (let i = 0; i < count - 1; i += 1) {
    const p1 = segment[i];
    const p2 = segment[i + 1];
    const dx = p2.x - p1.x;
    if (dx <= 0.0001) {
      path += ` L ${p2.x.toFixed(1)} ${p2.y.toFixed(1)}`;
      continue;
    }
    const c1x = p1.x + dx / 3;
    const c1y = p1.y + (tangents[i] * dx) / 3;
    const c2x = p2.x - dx / 3;
    const c2y = p2.y - (tangents[i + 1] * dx) / 3;
    path += ` C ${c1x.toFixed(1)} ${c1y.toFixed(1)} ${c2x.toFixed(1)} ${c2y.toFixed(1)} ${p2.x.toFixed(1)} ${p2.y.toFixed(1)}`;
  }
  return path;
}

function formatClock(unixSeconds: number, withSeconds: boolean): string {
  const date = new Date(unixSeconds * 1000);
  return date.toLocaleTimeString("zh-CN", {
    hour12: false,
    hour: "2-digit",
    minute: "2-digit",
    ...(withSeconds ? { second: "2-digit" } : {}),
  });
}

function niceStep(value: number): number {
  const safe = Math.max(0.5, value);
  const magnitude = Math.pow(10, Math.floor(Math.log10(safe)));
  const norm = safe / magnitude;
  const nice = norm <= 1 ? 1 : norm <= 2 ? 2 : norm <= 2.5 ? 2.5 : norm <= 5 ? 5 : 10;
  return nice * magnitude;
}

function formatTick(value: number): string {
  return Number.isInteger(value) ? String(value) : value.toFixed(1);
}

export default function LatencyChart({
  points,
  width = 360,
  height = 126,
  compact = false,
  ariaLabel,
}: LatencyChartProps) {
  const gradientId = `latency-fill-${useId().replace(/:/g, "")}`;
  const [activeIndex, setActiveIndex] = useState<number | null>(null);
  const svgRef = useRef<SVGSVGElement>(null);

  if (points.length === 0) return null;

  const padLeft = compact ? 1.5 : 34;
  const padRight = compact ? 1.5 : 8;
  const padTop = compact ? 2 : 10;
  const padBottom = compact ? 2 : 8;
  const innerW = Math.max(1, width - padLeft - padRight);
  const innerH = Math.max(1, height - padTop - padBottom);
  const baseline = height - padBottom;

  const okPoints = points.filter((p) => p.ok && p.delay > 0);
  const values = okPoints.map((p) => p.delay);
  const minValue = values.length ? Math.min(...values) : 0;
  const maxValue = values.length ? Math.max(...values) : 1;
  let yMin = 0;
  let yMax = 1;
  let yTicks: number[] = [];
  let yStep = 1;
  if (values.length) {
    const span = maxValue - minValue;
    const pad = span > 0 ? span * 0.12 : Math.max(1, maxValue * 0.08);
    const rawLow = Math.max(0, minValue - pad);
    const rawHigh = maxValue + pad;
    yStep = niceStep((rawHigh - rawLow) / 2);
    let low = Math.floor(rawLow / yStep) * yStep;
    let high = Math.ceil(rawHigh / yStep) * yStep;
    if ((high - low) / yStep > 3) {
      yStep *= 2;
      low = Math.floor(rawLow / yStep) * yStep;
      high = Math.ceil(rawHigh / yStep) * yStep;
    }
    if (high === low) high = low + yStep * 2;
    yMin = Math.max(0, low);
    yMax = high;
    const tickCount = Math.round((yMax - yMin) / yStep);
    yTicks = Array.from({ length: tickCount + 1 }, (_, index) =>
      Math.round((yMin + index * yStep) * 10) / 10,
    ).reverse();
  }

  const minT = Math.min(...points.map((p) => p.t));
  const maxT = Math.max(...points.map((p) => p.t));
  const timeSpan = maxT - minT;

  const plotted: PlotPoint[] = points.map((point, index) => {
    const xRatio =
      timeSpan > 0
        ? (point.t - minT) / timeSpan
        : points.length > 1
          ? index / (points.length - 1)
          : 0.5;
    const x = padLeft + Math.min(1, Math.max(0, xRatio)) * innerW;
    const ok = point.ok && point.delay > 0;
    if (!ok) return { x, y: baseline, point, index };
    const yRatio = Math.min(1, Math.max(0, (point.delay - yMin) / Math.max(1, yMax - yMin)));
    return { x, y: padTop + (1 - yRatio) * innerH, point, index };
  });

  const segments: PlotPoint[][] = [];
  let current: PlotPoint[] = [];
  for (const item of plotted) {
    if (item.point.ok && item.point.delay > 0) {
      current.push(item);
    } else if (current.length > 0) {
      segments.push(current);
      current = [];
    }
  }
  if (current.length > 0) segments.push(current);

  const failed = plotted.filter((item) => !item.point.ok || item.point.delay <= 0);
  const okValues = okPoints.map((p) => p.delay);
  const avg = values.length
    ? Math.round(okValues.reduce((sum, value) => sum + value, 0) / okValues.length)
    : 0;
  const latest = okPoints.length ? okPoints[okPoints.length - 1].delay : 0;
  const failedCount = points.length - okPoints.length;
  const label =
    ariaLabel ??
    (okValues.length
      ? `延迟走势：共 ${points.length} 次，最新 ${latest} 毫秒，最低 ${Math.min(...okValues)} 毫秒，平均 ${avg} 毫秒，最高 ${Math.max(...okValues)} 毫秒${failedCount ? `，失败 ${failedCount} 次` : ""}`
      : `延迟走势：共 ${points.length} 次，全部失败`);

  const latestPlotted = plotted[plotted.length - 1];
  const latestIsOk = latestPlotted?.point.ok && latestPlotted.point.delay > 0;
  const activePlot =
    activeIndex !== null && activeIndex >= 0 && activeIndex < plotted.length
      ? plotted[activeIndex]
      : null;
  const activeOk = activePlot ? activePlot.point.ok && activePlot.point.delay > 0 : false;
  const activePct = activePlot ? Math.min(92, Math.max(8, (activePlot.x / width) * 100)) : 0;

  const yRange = Math.max(0.001, yMax - yMin);
  const yToCoord = (value: number) =>
    padTop + (1 - Math.min(1, Math.max(0, (value - yMin) / yRange))) * innerH;
  const gridTicks = compact ? [] : yTicks;

  const withSeconds = timeSpan > 0 && timeSpan < 180;
  const xTicks =
    timeSpan > 0
      ? [minT, minT + timeSpan / 2, maxT]
      : [minT, minT, maxT];

  function handlePointer(event: PointerEvent<HTMLDivElement>) {
    const svg = svgRef.current;
    if (!svg) return;
    const rect = svg.getBoundingClientRect();
    if (rect.width <= 0) return;
    const ratio = Math.min(1, Math.max(0, (event.clientX - rect.left) / rect.width));
    const targetX = ratio * width;
    let nearest = 0;
    let best = Number.POSITIVE_INFINITY;
    for (let i = 0; i < plotted.length; i += 1) {
      const distance = Math.abs(plotted[i].x - targetX);
      if (distance < best) {
        best = distance;
        nearest = i;
      }
    }
    setActiveIndex(nearest);
  }

  if (compact) {
    return (
      <svg
        className="latency-chart-svg is-compact"
        viewBox={`0 0 ${width} ${height}`}
        width={width}
        height={height}
        role="img"
        aria-label={label}
      >
        <defs>
          <linearGradient id={gradientId} x1="0" y1={padTop} x2="0" y2={baseline} gradientUnits="userSpaceOnUse">
            <stop offset="0%" className="latency-area-stop-top" />
            <stop offset="70%" className="latency-area-stop-mid" />
            <stop offset="100%" className="latency-area-stop-end" />
          </linearGradient>
        </defs>
        {segments.map((segment, index) => {
          if (segment.length === 1) {
            const item = segment[0];
            return <circle key={`single-${index}`} cx={item.x} cy={item.y} r={1.4} className="latency-dot" />;
          }
          const linePath = buildSmoothPath(segment);
          const areaPath = `${linePath} L ${segment[segment.length - 1].x.toFixed(1)} ${baseline.toFixed(1)} L ${segment[0].x.toFixed(1)} ${baseline.toFixed(1)} Z`;
          return (
            <g key={`segment-${index}`}>
              <path d={areaPath} fill={`url(#${gradientId})`} />
              <path d={linePath} className="latency-line" fill="none" />
            </g>
          );
        })}
        {failed.map((item) => (
          <circle key={`fail-${item.index}`} cx={item.x} cy={baseline} r={1.6} className="latency-fail" />
        ))}
        {latestIsOk && latestPlotted && (
          <circle cx={latestPlotted.x} cy={latestPlotted.y} r={1.7} className="latency-dot-last" />
        )}
      </svg>
    );
  }

  return (
    <div className="latency-chart-stage">
      <div
        className="latency-chart-plot"
        onPointerMove={handlePointer}
        onPointerDown={handlePointer}
        onPointerLeave={() => setActiveIndex(null)}
        onPointerCancel={() => setActiveIndex(null)}
      >
        <svg
          ref={svgRef}
          className="latency-chart-svg"
          viewBox={`0 0 ${width} ${height}`}
          role="img"
          aria-label={label}
        >
          <defs>
            <linearGradient id={gradientId} x1="0" y1={padTop} x2="0" y2={baseline} gradientUnits="userSpaceOnUse">
              <stop offset="0%" className="latency-area-stop-top" />
              <stop offset="68%" className="latency-area-stop-mid" />
              <stop offset="100%" className="latency-area-stop-end" />
            </linearGradient>
          </defs>
          <g className="latency-grid-group" aria-hidden="true">
            {gridTicks.map((tick, index) => {
              const y = yToCoord(tick);
              return (
                <line
                  key={`grid-${index}`}
                  x1={padLeft}
                  x2={width - padRight}
                  y1={y}
                  y2={y}
                  className={`latency-grid ${index === gridTicks.length - 1 ? "latency-grid-base" : ""}`}
                />
              );
            })}
          </g>
          {segments.map((segment, index) => {
            if (segment.length === 1) {
              const item = segment[0];
              return <circle key={`single-${index}`} cx={item.x} cy={item.y} r={2.4} className="latency-dot" />;
            }
            const linePath = buildSmoothPath(segment);
            const areaPath = `${linePath} L ${segment[segment.length - 1].x.toFixed(1)} ${baseline.toFixed(1)} L ${segment[0].x.toFixed(1)} ${baseline.toFixed(1)} Z`;
            return (
              <g key={`segment-${index}`}>
                <path d={areaPath} fill={`url(#${gradientId})`} />
                <path d={linePath} className="latency-line" fill="none" />
              </g>
            );
          })}
          {failed.map((item) => (
            <circle key={`fail-${item.index}`} cx={item.x} cy={baseline} r={2.5} className="latency-fail" />
          ))}
          {activePlot && (
            <line
              x1={activePlot.x}
              x2={activePlot.x}
              y1={padTop - 2}
              y2={baseline}
              className="latency-crosshair"
            />
          )}
          {latestIsOk && latestPlotted && (
            <g className="latency-latest-marker">
              <circle cx={latestPlotted.x} cy={latestPlotted.y} r={7} className="latency-halo" />
              <circle cx={latestPlotted.x} cy={latestPlotted.y} r={3.2} className="latency-dot-last" />
            </g>
          )}
          {activePlot && (
            <circle
              cx={activePlot.x}
              cy={activePlot.y}
              r={activeOk ? 4 : 3.2}
              className={activeOk ? "latency-dot-active" : "latency-fail-active"}
            />
          )}
        </svg>
        <div className="latency-y-axis" aria-hidden="true">
          {yTicks.map((tick) => (
            <span key={`y-${tick}`} style={{ top: `${(yToCoord(tick) / height) * 100}%` }}>
              {formatTick(tick)}
            </span>
          ))}
        </div>
        {activePlot && (
          <div
            className="latency-tooltip"
            role="status"
            style={{ left: `clamp(58px, ${activePct}%, calc(100% - 58px))` }}
          >
            <span className="latency-tooltip-time">{formatClock(activePlot.point.t, true)}</span>
            <strong className={activeOk ? "" : "is-fail"}>
              {activeOk ? `${activePlot.point.delay} ms` : "失败"}
            </strong>
          </div>
        )}
      </div>
      <div className="latency-x-axis" aria-hidden="true">
        {xTicks.map((value, index) => (
          <span key={`x-${index}`}>{formatClock(value, withSeconds)}</span>
        ))}
      </div>
    </div>
  );
}