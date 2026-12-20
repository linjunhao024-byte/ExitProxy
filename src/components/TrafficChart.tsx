import { useEffect, useId, useRef, useState, type PointerEvent } from "react";
import { formatRate } from "../utils";

export interface TrafficPoint {
  down: number;
  up: number;
  sampledAt: number;
}

interface TrafficChartProps {
  points: TrafficPoint[];
  windowSeconds: number;
}

interface PlotPoint {
  x: number;
  y: number;
  point: TrafficPoint;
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

function niceStep(value: number): number {
  const safe = Math.max(0.5, value);
  const magnitude = Math.pow(10, Math.floor(Math.log10(safe)));
  const norm = safe / magnitude;
  const nice = norm <= 1 ? 1 : norm <= 2 ? 2 : norm <= 2.5 ? 2.5 : norm <= 5 ? 5 : 10;
  return nice * magnitude;
}

function formatClock(unixSeconds: number): string {
  const date = new Date(unixSeconds * 1000);
  return date.toLocaleTimeString("zh-CN", {
    hour12: false,
    hour: "2-digit",
    minute: "2-digit",
    second: "2-digit",
  });
}

export default function TrafficChart({ points, windowSeconds }: TrafficChartProps) {
  const gradientId = `traffic-area-${useId().replace(/:/g, "")}`;
  const plotRef = useRef<HTMLDivElement>(null);
  const svgRef = useRef<SVGSVGElement>(null);
  const [chartWidth, setChartWidth] = useState(720);
  const [activeIndex, setActiveIndex] = useState<number | null>(null);

  useEffect(() => {
    const el = plotRef.current;
    if (!el) return;
    function syncWidth() {
      const next = Math.round(el?.getBoundingClientRect().width ?? 0);
      if (next > 0) setChartWidth(Math.max(260, next));
    }
    syncWidth();
    if (typeof ResizeObserver === "undefined") return;
    const observer = new ResizeObserver(syncWidth);
    observer.observe(el);
    return () => observer.disconnect();
  }, []);

  if (points.length < 2) return null;

  const width = chartWidth;
  const height = width < 420 ? 86 : 104;
  const padLeft = width < 420 ? 46 : 54;
  const padRight = 10;
  const padTop = 10;
  const padBottom = 8;
  const innerW = Math.max(1, width - padLeft - padRight);
  const innerH = Math.max(1, height - padTop - padBottom);
  const baseline = height - padBottom;

  const latestT = points[points.length - 1].sampledAt;
  const earliestT = points[0].sampledAt;
  const minSpan = Math.min(windowSeconds, 18);
  const domainEnd = latestT;
  const domainStart = Math.max(domainEnd - windowSeconds, Math.min(earliestT, domainEnd - minSpan));
  const domainSpan = Math.max(1, domainEnd - domainStart);

  const xOf = (t: number) =>
    padLeft + Math.min(1, Math.max(0, (t - domainStart) / domainSpan)) * innerW;

  const maxRate = Math.max(1, ...points.map((point) => Math.max(point.down, point.up)));
  const yStep = niceStep((maxRate * 1.08) / 2);
  const yMax = yStep * 2;
  const yTicks = [yMax, yStep, 0];
  const yOf = (value: number) =>
    padTop + (1 - Math.min(1, Math.max(0, value / yMax))) * innerH;

  const downPlotted: PlotPoint[] = points.map((point, index) => ({
    x: xOf(point.sampledAt),
    y: yOf(point.down),
    point,
    index,
  }));
  const upPlotted: PlotPoint[] = points.map((point, index) => ({
    x: xOf(point.sampledAt),
    y: yOf(point.up),
    point,
    index,
  }));

  const downLine = buildSmoothPath(downPlotted);
  const upLine = buildSmoothPath(upPlotted);
  const downArea = `${downLine} L ${downPlotted[downPlotted.length - 1].x.toFixed(1)} ${baseline.toFixed(1)} L ${downPlotted[0].x.toFixed(1)} ${baseline.toFixed(1)} Z`;
  const upArea = `${upLine} L ${upPlotted[upPlotted.length - 1].x.toFixed(1)} ${baseline.toFixed(1)} L ${upPlotted[0].x.toFixed(1)} ${baseline.toFixed(1)} Z`;

  const latestDown = downPlotted[downPlotted.length - 1];
  const latestUp = upPlotted[upPlotted.length - 1];
  const downloadPeak = Math.max(...points.map((point) => point.down));
  const uploadPeak = Math.max(...points.map((point) => point.up));
  const coveredSeconds = Math.max(0, latestT - points[0].sampledAt);
  const windowLabel = windowSeconds === 60 ? "60 秒" : "5 分钟";
  const label = `流量趋势：窗口 ${windowLabel}，已采集 ${Math.round(coveredSeconds)} 秒，下行峰值 ${formatRate(downloadPeak)}，上行峰值 ${formatRate(uploadPeak)}`;

  const activePlot =
    activeIndex !== null && activeIndex >= 0 && activeIndex < downPlotted.length
      ? { down: downPlotted[activeIndex], up: upPlotted[activeIndex] }
      : null;
  const activePct = activePlot ? Math.min(92, Math.max(8, (activePlot.down.x / width) * 100)) : 0;

  const xTicks = [domainStart, (domainStart + domainEnd) / 2, domainEnd];

  function handlePointer(event: PointerEvent<HTMLDivElement>) {
    const svg = svgRef.current;
    if (!svg) return;
    const rect = svg.getBoundingClientRect();
    if (rect.width <= 0) return;
    const ratio = Math.min(1, Math.max(0, (event.clientX - rect.left) / rect.width));
    const targetX = ratio * width;
    let nearest = 0;
    let best = Number.POSITIVE_INFINITY;
    for (let i = 0; i < downPlotted.length; i += 1) {
      const distance = Math.abs(downPlotted[i].x - targetX);
      if (distance < best) {
        best = distance;
        nearest = i;
      }
    }
    setActiveIndex(nearest);
  }

  return (
    <div className="traffic-chart-stage">
      <div
        className="traffic-chart-plot"
        ref={plotRef}
        onPointerMove={handlePointer}
        onPointerDown={handlePointer}
        onPointerLeave={() => setActiveIndex(null)}
        onPointerCancel={() => setActiveIndex(null)}
      >
        <svg
          ref={svgRef}
          className="traffic-chart-svg"
          viewBox={`0 0 ${width} ${height}`}
          role="img"
          aria-label={label}
        >
          <defs>
            <linearGradient id={`${gradientId}-down`} x1="0" y1={padTop} x2="0" y2={baseline} gradientUnits="userSpaceOnUse">
              <stop offset="0%" className="traffic-area-down-top" />
              <stop offset="68%" className="traffic-area-down-mid" />
              <stop offset="100%" className="traffic-area-down-end" />
            </linearGradient>
            <linearGradient id={`${gradientId}-up`} x1="0" y1={padTop} x2="0" y2={baseline} gradientUnits="userSpaceOnUse">
              <stop offset="0%" className="traffic-area-up-top" />
              <stop offset="68%" className="traffic-area-up-mid" />
              <stop offset="100%" className="traffic-area-up-end" />
            </linearGradient>
          </defs>
          <g aria-hidden="true">
            {yTicks.map((tick, index) => {
              const y = yOf(tick);
              return (
                <line
                  key={`grid-${index}`}
                  x1={padLeft}
                  x2={width - padRight}
                  y1={y}
                  y2={y}
                  className={`traffic-grid ${index === yTicks.length - 1 ? "traffic-grid-base" : ""}`}
                />
              );
            })}
          </g>
          <path d={upArea} fill={`url(#${gradientId}-up)`} aria-hidden="true" />
          <path d={downArea} fill={`url(#${gradientId}-down)`} aria-hidden="true" />
          <path d={upLine} className="traffic-line traffic-line-up" fill="none" aria-hidden="true" />
          <path d={downLine} className="traffic-line traffic-line-down" fill="none" aria-hidden="true" />
          {activePlot && (
            <line
              x1={activePlot.down.x}
              x2={activePlot.down.x}
              y1={padTop - 2}
              y2={baseline}
              className="traffic-crosshair"
              aria-hidden="true"
            />
          )}
          <circle cx={latestUp.x} cy={latestUp.y} r={3} className="traffic-dot traffic-dot-up" aria-hidden="true" />
          <circle cx={latestDown.x} cy={latestDown.y} r={3} className="traffic-dot traffic-dot-down" aria-hidden="true" />
          {activePlot && (
            <>
              <circle cx={activePlot.up.x} cy={activePlot.up.y} r={4} className="traffic-dot-active traffic-dot-active-up" />
              <circle cx={activePlot.down.x} cy={activePlot.down.y} r={4} className="traffic-dot-active traffic-dot-active-down" />
            </>
          )}
        </svg>
        <div className="traffic-y-axis" aria-hidden="true" style={{ width: padLeft - 4 }}>
          {yTicks.map((tick) => (
            <span key={`y-${tick}`} style={{ top: `${(yOf(tick) / height) * 100}%` }}>
              {formatRate(tick)}
            </span>
          ))}
        </div>
        {activePlot && (
          <div
            className="traffic-tooltip"
            role="status"
            style={{ left: `clamp(110px, ${activePct}%, calc(100% - 110px))` }}
          >
            <span className="traffic-tooltip-time">{formatClock(activePlot.down.point.sampledAt)}</span>
            <span className="traffic-tooltip-val is-down">↓ {formatRate(activePlot.down.point.down)}</span>
            <span className="traffic-tooltip-val is-up">↑ {formatRate(activePlot.up.point.up)}</span>
          </div>
        )}
      </div>
      <div
        className="traffic-x-axis"
        aria-hidden="true"
        style={{ marginLeft: padLeft, marginRight: padRight }}
      >
        {xTicks.map((value, index) => (
          <span key={`x-${index}`}>{formatClock(value)}</span>
        ))}
      </div>
    </div>
  );
}