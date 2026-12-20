import { useEffect, useRef, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import {
  Check,
  Copy,
  FileText,
  FolderOpen,
  Loader2,
  Pause,
  Play,
  RefreshCw,
  Search,
  X,
  XCircle,
} from "lucide-react";
import Modal from "./Modal";
import type { LogSnapshot } from "../types";
import { copyToClipboard, formatBytes, formatDateTime } from "../utils";

interface LogsPanelProps {
  configPath: string;
  onClose: () => void;
  onToast: (message: string) => void;
}

type LogLevel = "all" | "error" | "warn" | "info" | "debug";

const LEVEL_LABEL: Record<LogLevel, string> = {
  all: "全部",
  error: "ERROR",
  warn: "WARN",
  info: "INFO",
  debug: "DEBUG",
};

function detectLevel(line: string): Exclude<LogLevel, "all"> {
  const bracket = line.match(/\[(error|err|fatal|warn|warning|debug|trace|info)\]/i);
  if (bracket) {
    const tag = bracket[1].toLowerCase();
    if (tag === "error" || tag === "err" || tag === "fatal") return "error";
    if (tag === "warn" || tag === "warning") return "warn";
    if (tag === "debug" || tag === "trace") return "debug";
    return "info";
  }
  const lower = line.toLowerCase();
  if (/(error|fatal|failed|exception|失败)/.test(lower)) return "error";
  if (/(warn|警告)/.test(lower)) return "warn";
  if (/(debug|trace)/.test(lower)) return "debug";
  return "info";
}

export default function LogsPanel({ configPath, onClose, onToast }: LogsPanelProps) {
  const [snapshot, setSnapshot] = useState<LogSnapshot | null>(null);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<string | null>(null);
  const [copied, setCopied] = useState(false);
  const [query, setQuery] = useState("");
  const [levelFilter, setLevelFilter] = useState<LogLevel>("all");
  const [paused, setPaused] = useState(false);
  const [openingDir, setOpeningDir] = useState(false);
  const mounted = useRef(true);
  const busy = useRef(false);
  const logBoxRef = useRef<HTMLPreElement | null>(null);

  useEffect(() => {
    mounted.current = true;
    void load(false);
    const timer = window.setInterval(() => {
      if (document.visibilityState !== "visible") return;
      void load(true);
    }, 2000);
    return () => {
      mounted.current = false;
      window.clearInterval(timer);
    };
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [configPath]);

  useEffect(() => {
    if (paused) return;
    const el = logBoxRef.current;
    if (el && snapshot) {
      el.scrollTop = el.scrollHeight;
    }
  }, [snapshot?.fileName, snapshot?.size, snapshot?.lines.length, paused, levelFilter, query]);

  async function load(silent: boolean) {
    if (busy.current) return;
    busy.current = true;
    if (!silent) {
      setLoading(true);
      setError(null);
    }
    try {
      const data = await invoke<LogSnapshot>("get_recent_logs", { configPath, limit: 180 });
      if (mounted.current) {
        setSnapshot(data);
        setError(null);
      }
    } catch (err) {
      if (mounted.current && !silent) setError(String(err));
    } finally {
      busy.current = false;
      if (mounted.current && !silent) setLoading(false);
    }
  }

  const lines = snapshot?.lines ?? [];
  const levelCounts: Record<LogLevel, number> = { all: lines.length, error: 0, warn: 0, info: 0, debug: 0 };
  const lineLevels = lines.map((line) => {
    const level = detectLevel(line);
    levelCounts[level] += 1;
    return level;
  });
  const keyword = query.trim().toLowerCase();
  const filteredLines = lines.filter((line, index) => {
    if (levelFilter !== "all" && lineLevels[index] !== levelFilter) return false;
    if (keyword && !line.toLowerCase().includes(keyword)) return false;
    return true;
  });

  async function copyLogs() {
    if (!snapshot || filteredLines.length === 0) return;
    const ok = await copyToClipboard(filteredLines.join("\n"));
    setCopied(ok);
    window.setTimeout(() => setCopied(false), 1600);
    if (!ok) onToast("复制日志失败，请检查剪贴板权限");
  }

  async function openLogsDir() {
    if (openingDir) return;
    setOpeningDir(true);
    try {
      await invoke<string>("open_logs_dir", { configPath });
      onToast("已打开日志目录");
    } catch (err) {
      onToast(`打开日志目录失败：${err}`);
    } finally {
      if (mounted.current) setOpeningDir(false);
    }
  }

  const subtitle = snapshot?.fileName
    ? `${snapshot.fileName} · ${formatBytes(snapshot.size)} · 更新于 ${formatDateTime(snapshot.updatedAt)}`
    : "读取 v2rayN 最近一天的 GUI 日志";

  return (
    <Modal
      title="运行日志"
      eyebrow="Logs"
      icon={<FileText size={19} aria-hidden="true" />}
      size="xl"
      onClose={onClose}
      subtitle={subtitle}
      footer={
        <>
          <span className="foot-hint">
            每 2 秒自动刷新 · 显示末尾 180 行{paused ? " · 滚动已暂停" : ""}
          </span>
          <button
            type="button"
            className="btn btn-secondary btn-sm"
            onClick={() => void copyLogs()}
            disabled={!snapshot || filteredLines.length === 0}
          >
            {copied ? <Check size={14} aria-hidden="true" /> : <Copy size={14} aria-hidden="true" />}
            {copied ? "已复制" : "复制日志"}
          </button>
          <button type="button" className="btn btn-secondary btn-sm" onClick={() => void load(false)} disabled={loading}>
            <RefreshCw size={14} className={loading ? "btn-spin" : ""} aria-hidden="true" />
            立即刷新
          </button>
        </>
      }
    >
      {loading && !snapshot ? (
        <div className="panel-empty">
          <Loader2 size={20} className="btn-spin" aria-hidden="true" />
          <span>正在读取日志…</span>
        </div>
      ) : error ? (
        <div className="panel-error">
          <XCircle size={18} aria-hidden="true" />
          <span>{error}</span>
        </div>
      ) : snapshot && snapshot.lines.length > 0 ? (
        <>
          <div className="log-toolbar">
            <div className="log-toolbar-row">
              <div className="conn-search log-search">
                <Search size={15} aria-hidden="true" />
                <input
                  className="route-input"
                  type="text"
                  value={query}
                  onChange={(e) => setQuery(e.target.value)}
                  placeholder="搜索日志内容或域名…"
                  aria-label="搜索日志"
                />
                {query && (
                  <button
                    type="button"
                    className="btn btn-ghost btn-icon btn-xs"
                    onClick={() => setQuery("")}
                    aria-label="清除日志搜索"
                    title="清除搜索"
                  >
                    <X size={14} aria-hidden="true" />
                  </button>
                )}
              </div>
              <button
                type="button"
                className={`btn btn-secondary btn-sm ${paused ? "is-on" : ""}`}
                onClick={() => setPaused((prev) => !prev)}
                aria-pressed={paused}
                title={paused ? "恢复自动滚动到底部" : "暂停自动滚动，方便查看历史日志"}
              >
                {paused ? <Play size={14} aria-hidden="true" /> : <Pause size={14} aria-hidden="true" />}
                {paused ? "继续滚动" : "暂停滚动"}
              </button>
              <button
                type="button"
                className="btn btn-secondary btn-sm"
                onClick={() => void openLogsDir()}
                disabled={openingDir}
                title="在资源管理器中打开 guiLogs 目录"
              >
                <FolderOpen size={14} aria-hidden="true" />
                打开目录
              </button>
            </div>
            <div className="filter-chips" role="group" aria-label="日志级别筛选">
              {(Object.keys(LEVEL_LABEL) as LogLevel[]).map((level) => (
                <button
                  key={level}
                  type="button"
                  className={`filter-chip ${levelFilter === level ? "is-active" : ""}`}
                  onClick={() => setLevelFilter(level)}
                >
                  {LEVEL_LABEL[level]}
                  <span className="chip-count">{levelCounts[level]}</span>
                </button>
              ))}
            </div>
          </div>
          {filteredLines.length > 0 ? (
            <pre className="log-view" ref={logBoxRef} tabIndex={0}>
              {filteredLines.join("\n")}
            </pre>
          ) : (
            <div className="panel-empty">
              <Search size={20} aria-hidden="true" />
              <span>没有匹配当前筛选的日志</span>
              <button
                type="button"
                className="btn btn-secondary btn-sm"
                onClick={() => {
                  setQuery("");
                  setLevelFilter("all");
                }}
              >
                清除筛选
              </button>
            </div>
          )}
        </>
      ) : (
        <div className="panel-empty">
          <FileText size={20} aria-hidden="true" />
          <span>guiLogs 目录中暂时没有可显示的日志</span>
        </div>
      )}
    </Modal>
  );
}