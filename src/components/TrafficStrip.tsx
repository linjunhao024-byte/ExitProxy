import { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { ArrowDown, ArrowUp, BarChart3, FileText, Network } from "lucide-react";
import type { TrafficSnapshot } from "../types";
import { formatRate } from "../utils";
import TrafficChart, { type TrafficPoint } from "./TrafficChart";

interface TrafficStripProps {
  configPath: string;
  onOpenConnections: () => void;
  onOpenLogs: () => void;
}

const MAX_WINDOW_SECONDS = 300;
const MAX_SAMPLES = 106;
type WindowSeconds = 60 | 300;

export default function TrafficStrip({ configPath, onOpenConnections, onOpenLogs }: TrafficStripProps) {
  const [traffic, setTraffic] = useState<TrafficSnapshot | null>(null);
  const available = Boolean(traffic?.available);
  const [history, setHistory] = useState<TrafficPoint[]>([]);
  const [windowSeconds, setWindowSeconds] = useState<WindowSeconds>(60);

  useEffect(() => {
    setTraffic(null);
    setHistory([]);
    if (!configPath) return;
    let stopped = false;
    let busy = false;
    async function poll() {
      if (busy || document.visibilityState !== "visible") return;
      busy = true;
      try {
        // Lightweight polling: the backend skips serializing detailed connection rows here,
        // keeping this 3-second loop off the main App render path.
        const snapshot = await invoke<TrafficSnapshot>("get_traffic_snapshot", {
          configPath,
          includeConnections: false,
        });
        if (!stopped) setTraffic(snapshot);
      } catch (err) {
        if (!stopped) {
          setTraffic({
            available: false,
            apiPort: 0,
            upBps: 0,
            downBps: 0,
            totalConnections: 0,
            connections: [],
            sampledAt: Math.floor(Date.now() / 1000),
            error: String(err),
          });
        }
      } finally {
        busy = false;
      }
    }
    void poll();
    const timer = window.setInterval(() => void poll(), 3000);
    return () => {
      stopped = true;
      window.clearInterval(timer);
    };
  }, [configPath]);

  useEffect(() => {
    if (!traffic?.available) return;
    setHistory((prev) => {
      if (prev.length > 0 && prev[prev.length - 1].sampledAt === traffic.sampledAt) return prev;
      const next = [...prev, { down: traffic.downBps, up: traffic.upBps, sampledAt: traffic.sampledAt }];
      const cutoff = traffic.sampledAt - MAX_WINDOW_SECONDS;
      return next.filter((point) => point.sampledAt >= cutoff).slice(-MAX_SAMPLES);
    });
  }, [traffic]);

  const latestSampledAt = history.length > 0 ? history[history.length - 1].sampledAt : 0;
  const visibleHistory = latestSampledAt
    ? history.filter((point) => point.sampledAt >= latestSampledAt - windowSeconds)
    : [];
  const hasChart = visibleHistory.length >= 2;
  const downPeak = hasChart ? Math.max(...visibleHistory.map((point) => point.down)) : 0;
  const upPeak = hasChart ? Math.max(...visibleHistory.map((point) => point.up)) : 0;
  const windowLabel = windowSeconds === 60 ? "60 秒" : "5 分钟";

  return (
    <section
      id="traffic-section"
      className={`traffic-strip ${traffic && !available ? "is-offline" : ""}`}
      aria-label="实时流量"
    >
      <div className="traffic-top">
        <div className="traffic-head">
          <span className="traffic-title">
            <span className={`status-dot ${available ? "is-online" : "is-offline"}`} />
            实时流量
          </span>
          {available && traffic && (
            <span className="traffic-port mono" title="Clash API 监听端口">
              API :{traffic.apiPort}
            </span>
          )}
        </div>

        <div className="traffic-main">
          {available && traffic ? (
            <div className="traffic-metrics">
              <div className="traffic-metric">
                <ArrowDown size={15} aria-hidden="true" />
                <span>下行</span>
                <strong>{formatRate(traffic.downBps)}</strong>
              </div>
              <div className="traffic-metric">
                <ArrowUp size={15} aria-hidden="true" />
                <span>上行</span>
                <strong>{formatRate(traffic.upBps)}</strong>
              </div>
              <div className="traffic-metric">
                <Network size={15} aria-hidden="true" />
                <span>连接</span>
                <strong>{traffic.totalConnections} 条</strong>
              </div>
            </div>
          ) : (
            <p className={`traffic-empty ${traffic ? "is-error" : ""}`} title={traffic?.error ?? undefined}>
              {traffic ? `流量接口未连接${traffic.error ? `：${traffic.error}` : ""}` : "正在探测实时流量接口…"}
            </p>
          )}
        </div>

        <div className="traffic-actions">
          <button type="button" className="btn btn-secondary btn-sm" onClick={onOpenConnections}>
            <BarChart3 size={14} aria-hidden="true" />
            连接与排行
          </button>
          <button type="button" className="btn btn-secondary btn-sm" onClick={onOpenLogs}>
            <FileText size={14} aria-hidden="true" />
            实时日志
          </button>
        </div>
      </div>

      {(available || hasChart) && (
        <div className="traffic-chart">
          <div className="traffic-chart-head">
            <div className="traffic-chart-legend">
              <span className="chart-key chart-key-down">下行</span>
              <span className="chart-key chart-key-up">上行</span>
            </div>
            {hasChart && (
              <span className="traffic-chart-meta" title={`${windowLabel}窗口内峰值`}>
                峰值 ↓ {formatRate(downPeak)} · ↑ {formatRate(upPeak)}
              </span>
            )}
            {hasChart && (
              <div
                className="traffic-window-switch"
                role="group"
                aria-label="流量时间窗口"
                title="采样窗口；刚启动不足窗口时长时按已采集区间展示"
              >
                <button
                  type="button"
                  className={windowSeconds === 60 ? "is-active" : ""}
                  aria-pressed={windowSeconds === 60}
                  onClick={() => setWindowSeconds(60)}
                >
                  60 秒
                </button>
                <button
                  type="button"
                  className={windowSeconds === 300 ? "is-active" : ""}
                  aria-pressed={windowSeconds === 300}
                  onClick={() => setWindowSeconds(300)}
                >
                  5 分钟
                </button>
              </div>
            )}
          </div>

          {hasChart ? (
            <TrafficChart points={visibleHistory} windowSeconds={windowSeconds} />
          ) : (
            <div className="traffic-chart-empty" role="status">
              <BarChart3 size={16} aria-hidden="true" />
              <span>正在积累流量样本，约 3 秒后显示趋势图</span>
            </div>
          )}
        </div>
      )}
    </section>
  );
}