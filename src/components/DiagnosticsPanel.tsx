import { useEffect, useMemo, useRef, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import {
  Activity,
  AlertTriangle,
  Check,
  CheckCircle2,
  Copy,
  Download,
  Info,
  Loader2,
  RefreshCw,
  ShieldCheck,
  Wrench,
  XCircle,
} from "lucide-react";
import Modal from "./Modal";
import type { DiagnosticCheck, DiagnosticsReport, PanelKind } from "../types";
import { copyToClipboard, formatRefreshTime } from "../utils";

interface DiagnosticsPanelProps {
  configPath: string;
  onClose: () => void;
  onToast: (message: string) => void;
  onOpenPanel?: (panel: PanelKind) => void;
}

const CHECK_ACTION: Partial<Record<string, { label: string; panel: PanelKind }>> = {
  "proxy-port": { label: "检查活动连接", panel: "connections" },
  "system-proxy": { label: "检查活动连接", panel: "connections" },
  "clash-api": { label: "检查活动连接", panel: "connections" },
  routing: { label: "打开路由诊断", panel: "routing" },
  process: { label: "查看最近日志", panel: "logs" },
  core: { label: "查看最近日志", panel: "logs" },
  runtime: { label: "查看最近日志", panel: "logs" },
  tun: { label: "查看最近日志", panel: "logs" },
};

function sanitizeDiagnosticText(value: string): string {
  return value
    .replace(/([A-Za-z]:\\Users\\)([^\\\s]+)/gi, "$1<user>")
    .replace(/(\/home\/)([^/\s]+)/g, "$1<user>")
    .replace(/\b(?:\d{1,3}\.){3}\d{1,3}\b/g, "<ip>");
}

function sanitizedReport(report: DiagnosticsReport): string {
  return JSON.stringify(
    {
      schema: "exitproxy-diagnostics",
      generatedAt: report.generatedAt,
      summary: {
        ok: report.okCount,
        warn: report.warnCount,
        error: report.errorCount,
        info: report.infoCount,
      },
      checks: report.checks.map((check) => ({
        id: check.id,
        title: check.title,
        status: check.status,
        detail: sanitizeDiagnosticText(check.detail),
        hint: check.hint ? sanitizeDiagnosticText(check.hint) : "",
      })),
    },
    null,
    2,
  );
}

const STATUS_LABEL: Record<DiagnosticCheck["status"], string> = {
  ok: "通过",
  warn: "提醒",
  error: "异常",
  info: "信息",
};

function StatusIcon({ status }: { status: DiagnosticCheck["status"] }) {
  if (status === "ok") return <CheckCircle2 size={17} aria-hidden="true" />;
  if (status === "warn") return <AlertTriangle size={17} aria-hidden="true" />;
  if (status === "error") return <XCircle size={17} aria-hidden="true" />;
  return <Info size={17} aria-hidden="true" />;
}

function reportMarkdown(report: DiagnosticsReport): string {
  const generated = new Date(report.generatedAt * 1000).toLocaleString("zh-CN", { hour12: false });
  const lines = [
    "# ExitProxy 体检报告",
    "",
    `- 生成时间：${generated}`,
    `- 结果统计：通过 ${report.okCount} · 提醒 ${report.warnCount} · 异常 ${report.errorCount} · 信息 ${report.infoCount}`,
    "",
    "## 检查项",
    "",
  ];
  for (const check of report.checks) {
    lines.push(`### [${STATUS_LABEL[check.status]}] ${check.title}`);
    lines.push("");
    lines.push(check.detail);
    if (check.hint) {
      lines.push("");
      lines.push(`> 建议：${check.hint}`);
    }
    lines.push("");
  }
  return lines.join("\n");
}

export default function DiagnosticsPanel({ configPath, onClose, onToast, onOpenPanel }: DiagnosticsPanelProps) {
  const [report, setReport] = useState<DiagnosticsReport | null>(null);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<string | null>(null);
  const [copied, setCopied] = useState(false);
  const [packCopied, setPackCopied] = useState(false);
  const [exporting, setExporting] = useState<"md" | "json" | null>(null);
  const [exportedPath, setExportedPath] = useState<string | null>(null);
  const [filter, setFilter] = useState<"all" | "issues" | "ok">("all");
  const mounted = useRef(true);

  useEffect(() => {
    mounted.current = true;
    void load();
    return () => {
      mounted.current = false;
    };
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);

  async function load() {
    setLoading(true);
    setError(null);
    setExportedPath(null);
    try {
      const data = await invoke<DiagnosticsReport>("run_diagnostics", { configPath });
      if (mounted.current) setReport(data);
    } catch (err) {
      if (mounted.current) setError(String(err));
    } finally {
      if (mounted.current) setLoading(false);
    }
  }

  async function copyReport() {
    if (!report) return;
    const lines = [
      `ExitProxy 体检报告 ${new Date(report.generatedAt * 1000).toLocaleString("zh-CN", { hour12: false })}`,
      `通过 ${report.okCount} · 提醒 ${report.warnCount} · 异常 ${report.errorCount} · 信息 ${report.infoCount}`,
      "",
      ...report.checks.map((check) => {
        const hint = check.hint ? `\n    建议：${check.hint}` : "";
        return `[${STATUS_LABEL[check.status]}] ${check.title}：${check.detail}${hint}`;
      }),
    ];
    const ok = await copyToClipboard(lines.join("\n"));
    setCopied(ok);
    window.setTimeout(() => setCopied(false), 1600);
  }

  async function exportReport(format: "md" | "json") {
    if (!report || exporting) return;
    setExporting(format);
    try {
      const content = format === "json" ? JSON.stringify(report, null, 2) : reportMarkdown(report);
      const path = await invoke<string>("export_report_file", { format, content });
      if (mounted.current) setExportedPath(path);
      onToast(`已导出 ${format === "md" ? "Markdown" : "JSON"} 体检报告`);
    } catch (err) {
      onToast(`导出体检报告失败：${err}`);
    } finally {
      if (mounted.current) setExporting(null);
    }
  }

  async function copySanitizedPack() {
    if (!report) return;
    const ok = await copyToClipboard(sanitizedReport(report));
    setPackCopied(ok);
    window.setTimeout(() => setPackCopied(false), 1600);
    onToast(ok ? "已复制脱敏诊断包（隐藏用户名与 IP）" : "复制脱敏诊断包失败，请检查剪贴板权限");
  }

  const visibleChecks = useMemo(() => {
    const checks = report?.checks ?? [];
    if (filter === "issues") return checks.filter((check) => check.status === "error" || check.status === "warn");
    if (filter === "ok") return checks.filter((check) => check.status === "ok");
    return checks;
  }, [report, filter]);

  const priorityChecks = useMemo(() => {
    const checks = report?.checks ?? [];
    const weight: Record<DiagnosticCheck["status"], number> = { error: 0, warn: 1, info: 2, ok: 3 };
    return checks
      .filter((check) => check.status === "error" || check.status === "warn")
      .sort((a, b) => weight[a.status] - weight[b.status]);
  }, [report]);

  const totalChecks = report ? report.checks.length : 0;
  const passRate = report && totalChecks > 0 ? Math.round((report.okCount / totalChecks) * 100) : 0;
  const healthLabel = !report
    ? "检测中"
    : report.errorCount > 0
      ? "需要处理"
      : report.warnCount > 0
        ? "建议关注"
        : "运行良好";

  const summaryText = report
    ? report.errorCount > 0
      ? `发现 ${report.errorCount} 项异常`
      : report.warnCount > 0
        ? `发现 ${report.warnCount} 项提醒，可留意`
        : "未发现明显异常"
    : "正在检查…";

  return (
    <Modal
      title="一键体检"
      eyebrow="Diagnostics"
      icon={<Activity size={19} aria-hidden="true" />}
      size="lg"
      onClose={onClose}
      subtitle={report ? `最近检测 ${formatRefreshTime(report.generatedAt)} · ${summaryText}` : summaryText}
      footer={
        <>
          <button
            type="button"
            className="btn btn-secondary btn-sm"
            onClick={() => void exportReport("md")}
            disabled={!report || exporting !== null}
            title="导出 Markdown 格式体检报告到下载目录"
          >
            {exporting === "md" ? (
              <Loader2 size={14} className="btn-spin" aria-hidden="true" />
            ) : (
              <Download size={14} aria-hidden="true" />
            )}
            导出 MD
          </button>
          <button
            type="button"
            className="btn btn-secondary btn-sm"
            onClick={() => void exportReport("json")}
            disabled={!report || exporting !== null}
            title="导出 JSON 格式体检报告到下载目录"
          >
            {exporting === "json" ? (
              <Loader2 size={14} className="btn-spin" aria-hidden="true" />
            ) : (
              <Download size={14} aria-hidden="true" />
            )}
            导出 JSON
          </button>
          <button
            type="button"
            className="btn btn-secondary btn-sm"
            onClick={() => void copySanitizedPack()}
            disabled={!report}
            title="复制已脱敏的 JSON 诊断包（隐藏用户名与 IP），适合发给他人排查"
          >
            {packCopied ? <Check size={14} aria-hidden="true" /> : <Copy size={14} aria-hidden="true" />}
            {packCopied ? "已复制" : "复制脱敏包"}
          </button>
          <button type="button" className="btn btn-secondary btn-sm" onClick={() => void copyReport()} disabled={!report}>
            {copied ? <Check size={14} aria-hidden="true" /> : <Copy size={14} aria-hidden="true" />}
            {copied ? "已复制" : "复制报告"}
          </button>
          <button type="button" className="btn btn-primary btn-sm" onClick={() => void load()} disabled={loading}>
            {loading ? (
              <Loader2 size={14} className="btn-spin" aria-hidden="true" />
            ) : (
              <RefreshCw size={14} aria-hidden="true" />
            )}
            {loading ? "检测中…" : "重新检测"}
          </button>
        </>
      }
    >
      {loading && !report ? (
        <div className="panel-empty">
          <Loader2 size={20} className="btn-spin" aria-hidden="true" />
          <span>正在检查配置、核心、代理端口与路由…</span>
        </div>
      ) : error ? (
        <div className="panel-error">
          <XCircle size={18} aria-hidden="true" />
          <span>{error}</span>
        </div>
      ) : report ? (
        <>
          <div className={`diag-hero ${report.errorCount > 0 ? "is-error" : report.warnCount > 0 ? "is-warn" : "is-ok"}`}>
            <div className="diag-hero-main">
              <span className="diag-hero-icon" aria-hidden="true">
                {report.errorCount > 0 ? (
                  <XCircle size={22} />
                ) : report.warnCount > 0 ? (
                  <AlertTriangle size={22} />
                ) : (
                  <ShieldCheck size={22} />
                )}
              </span>
              <div>
                <strong className="diag-hero-title">{healthLabel}</strong>
                <p>
                  {report.errorCount > 0
                    ? "存在会阻断代理或配置读取的问题，请先按优先级处理。"
                    : report.warnCount > 0
                      ? "核心功能可用，但有值得关注的提醒项。"
                      : "所有检查项均通过，未发现明显异常。"}
                </p>
              </div>
            </div>
            <div className="diag-hero-stats" aria-live="polite">
              <span className="diag-count is-error">异常 {report.errorCount}</span>
              <span className="diag-count is-warn">提醒 {report.warnCount}</span>
              <span className="diag-count is-ok">通过 {report.okCount}</span>
              <span className="diag-count is-info">信息 {report.infoCount}</span>
              <span className="diag-pass-rate">通过率 {passRate}%</span>
            </div>
            <div className="diag-hero-bar" aria-hidden="true">
              <span className="is-ok" style={{ width: `${totalChecks > 0 ? (report.okCount / totalChecks) * 100 : 0}%` }} />
              <span className="is-warn" style={{ width: `${totalChecks > 0 ? (report.warnCount / totalChecks) * 100 : 0}%` }} />
              <span className="is-error" style={{ width: `${totalChecks > 0 ? (report.errorCount / totalChecks) * 100 : 0}%` }} />
            </div>
          </div>
          {priorityChecks.length > 0 && (
            <section className="diag-priority" aria-label="优先处理项">
              <header className="diag-priority-head">
                <strong>
                  <Wrench size={14} aria-hidden="true" />
                  优先处理
                </strong>
                <span>{priorityChecks.length} 项需要关注，按异常 → 提醒排序</span>
              </header>
              <ol className="diag-priority-list">
                {priorityChecks.map((check) => (
                  <li key={`priority-${check.id}`} className={`is-${check.status}`}>
                    <span className={`diag-priority-rank is-${check.status}`}>
                      {check.status === "error" ? "P0" : "P1"}
                    </span>
                    <div>
                      <strong>{check.title}</strong>
                      <p>{check.hint || check.detail}</p>
                    </div>
                  </li>
                ))}
              </ol>
            </section>
          )}
          <div className="diag-filter-bar" role="tablist" aria-label="体检结果筛选">
            <button
              type="button"
              role="tab"
              aria-selected={filter === "all"}
              className={filter === "all" ? "is-active" : ""}
              onClick={() => setFilter("all")}
            >
              全部 {report.checks.length}
            </button>
            <button
              type="button"
              role="tab"
              aria-selected={filter === "issues"}
              className={filter === "issues" ? "is-active" : ""}
              onClick={() => setFilter("issues")}
            >
              待处理 {report.errorCount + report.warnCount}
            </button>
            <button
              type="button"
              role="tab"
              aria-selected={filter === "ok"}
              className={filter === "ok" ? "is-active" : ""}
              onClick={() => setFilter("ok")}
            >
              已通过 {report.okCount}
            </button>
          </div>
          {exportedPath && (
            <div className="inline-note">
              <CheckCircle2 size={15} aria-hidden="true" />
              <span>
                报告已导出：<code>{exportedPath}</code>
              </span>
            </div>
          )}
          {visibleChecks.length === 0 ? (
            <p className="diag-empty-inline">当前筛选下没有检查项。</p>
          ) : (
            <ul className="diag-list">
              {visibleChecks.map((check) => {
                const action = CHECK_ACTION[check.id];
                return (
                  <li key={check.id} className={`diag-item is-${check.status}`}>
                    <span className="diag-icon" aria-hidden="true">
                      <StatusIcon status={check.status} />
                    </span>
                    <div className="diag-copy">
                      <div className="diag-head">
                        <strong>{check.title}</strong>
                        <span className={`diag-badge is-${check.status}`}>{STATUS_LABEL[check.status]}</span>
                        {(check.status === "error" || check.status === "warn") && (
                          <span className="diag-priority-chip">
                            {check.status === "error" ? "高优先级" : "中优先级"}
                          </span>
                        )}
                      </div>
                      <p>{check.detail}</p>
                      {check.hint && (
                        <div className="diag-hint-row">
                          <p className="diag-hint">{check.hint}</p>
                          {action && onOpenPanel && (
                            <button
                              type="button"
                              className="btn btn-secondary btn-xs diag-action-btn"
                              onClick={() => onOpenPanel(action.panel)}
                            >
                              {action.label}
                            </button>
                          )}
                        </div>
                      )}
                    </div>
                  </li>
                );
              })}
            </ul>
          )}
        </>
      ) : null}
    </Modal>
  );
}