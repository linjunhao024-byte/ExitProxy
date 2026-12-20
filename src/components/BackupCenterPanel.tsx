import { useEffect, useMemo, useRef, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { confirm } from "@tauri-apps/plugin-dialog";
import {
  AlertTriangle,
  CheckCircle2,
  Database,
  FileText,
  History,
  Loader2,
  RefreshCw,
  RotateCcw,
  ShieldCheck,
  XCircle,
} from "lucide-react";
import Modal from "./Modal";
import type {
  BackupCenterView,
  BackupDiff,
  BackupEntry,
  BackupRestoreResult,
} from "../types";
import { formatBytes, formatDateTime } from "../utils";

interface BackupCenterPanelProps {
  configPath: string;
  onClose: () => void;
  onToast: (message: string) => void;
  onRestored?: () => void;
}

type ScopeFilter = "all" | "main" | "standalone";

const KIND_LABEL: Record<string, string> = {
  database: "SQLite 数据库",
  config: "GUI 配置",
  store: "独立内核配置",
  takeover: "接管快照",
};

const MODE_LABEL: Record<string, string> = {
  json: "JSON 字段级差异",
  sqlite: "SQLite 表级差异",
  binary: "字节比较",
  snapshot: "接管快照预览",
};

const LINE_LABEL: Record<string, string> = {
  add: "新增",
  remove: "移除",
  change: "变更",
  info: "信息",
};

const TABLE_STATUS_LABEL: Record<string, string> = {
  same: "一致",
  changed: "有变化",
  added: "备份新增",
  removed: "备份移除",
};

function scopeLabel(scope: string): string {
  return scope === "main" ? "主模式" : "独立内核";
}

function kindLabel(kind: string): string {
  return KIND_LABEL[kind] ?? kind;
}

function profileLabel(profile: string): string {
  if (profile === "takeover") return "正式接管";
  if (profile === "isolated") return "隔离模式";
  return "未初始化";
}

function deltaText(delta: number): string {
  if (delta > 0) return `+${delta}`;
  return String(delta);
}

function tableStatusText(status: string, contentChanged: boolean): string {
  if (status === "changed" && contentChanged) return "内容变化";
  return TABLE_STATUS_LABEL[status] ?? status;
}

export default function BackupCenterPanel({
  configPath,
  onClose,
  onToast,
  onRestored,
}: BackupCenterPanelProps) {
  const [view, setView] = useState<BackupCenterView | null>(null);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<string | null>(null);
  const [scopeFilter, setScopeFilter] = useState<ScopeFilter>("all");
  const [selectedId, setSelectedId] = useState<string | null>(null);
  const [diff, setDiff] = useState<BackupDiff | null>(null);
  const [diffLoading, setDiffLoading] = useState(false);
  const [diffError, setDiffError] = useState<string | null>(null);
  const [restoringId, setRestoringId] = useState<string | null>(null);
  const mounted = useRef(true);
  const diffRequest = useRef(0);

  useEffect(() => {
    mounted.current = true;
    void loadData();
    return () => {
      mounted.current = false;
      diffRequest.current += 1;
    };
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);

  const entries = view?.entries ?? [];
  const filteredEntries = useMemo(
    () => (scopeFilter === "all" ? entries : entries.filter((entry) => entry.scope === scopeFilter)),
    [entries, scopeFilter],
  );
  const selectedEntry = useMemo(
    () => filteredEntries.find((entry) => entry.id === selectedId) ?? null,
    [filteredEntries, selectedId],
  );
  const mainCount = entries.filter((entry) => entry.scope === "main").length;
  const standaloneCount = entries.filter((entry) => entry.scope === "standalone").length;
  const databaseCount = entries.filter((entry) => entry.kind === "database").length;
  const storeCount = entries.filter((entry) => entry.kind === "store").length;

  async function loadDiff(entryId: string) {
    const request = ++diffRequest.current;
    setDiffLoading(true);
    setDiffError(null);
    setDiff(null);
    try {
      const next = await invoke<BackupDiff>("preview_backup_diff", { configPath, entryId });
      if (!mounted.current || request !== diffRequest.current) return;
      setDiff(next);
    } catch (err) {
      if (!mounted.current || request !== diffRequest.current) return;
      setDiffError(String(err));
    } finally {
      if (mounted.current && request === diffRequest.current) setDiffLoading(false);
    }
  }

  async function loadData(preferredId?: string | null) {
    setLoading(true);
    setError(null);
    try {
      const next = await invoke<BackupCenterView>("get_backup_center", { configPath });
      if (!mounted.current) return;
      setView(next);
      const candidate = preferredId && next.entries.some((entry) => entry.id === preferredId)
        ? preferredId
        : next.entries[0]?.id ?? null;
      const visible = next.entries.filter((entry) => scopeFilter === "all" || entry.scope === scopeFilter);
      const targetId = candidate && visible.some((entry) => entry.id === candidate)
        ? candidate
        : visible[0]?.id ?? null;
      setSelectedId(targetId);
      if (targetId) void loadDiff(targetId);
      else {
        diffRequest.current += 1;
        setDiff(null);
        setDiffError(null);
        setDiffLoading(false);
      }
    } catch (err) {
      if (mounted.current) setError(String(err));
    } finally {
      if (mounted.current) setLoading(false);
    }
  }

  function chooseEntry(entry: BackupEntry) {
    if (restoringId) return;
    setSelectedId(entry.id);
    void loadDiff(entry.id);
  }

  function changeFilter(next: ScopeFilter) {
    if (restoringId) return;
    setScopeFilter(next);
    const visible = next === "all" ? entries : entries.filter((entry) => entry.scope === next);
    const targetId = selectedId && visible.some((entry) => entry.id === selectedId)
      ? selectedId
      : visible[0]?.id ?? null;
    setSelectedId(targetId);
    if (targetId) void loadDiff(targetId);
    else {
      diffRequest.current += 1;
      setDiff(null);
      setDiffError(null);
      setDiffLoading(false);
    }
  }

  async function restoreSelected() {
    if (!selectedEntry || !selectedEntry.restorable || restoringId) return;
    const isMain = selectedEntry.scope === "main";
    const detail = selectedEntry.kind === "database"
      ? "将用该备份覆盖当前 guiNDB.db；若 v2rayN 正在运行，会先优雅关闭并在恢复后自动重启，当前数据库会先另存为安全备份。"
      : selectedEntry.kind === "config"
        ? "将用该备份覆盖当前 guiNConfig.json；若 v2rayN 正在运行，会先优雅关闭并在恢复后自动重启，当前配置会先另存为安全备份。"
        : "将用该备份覆盖当前独立内核配置 store.json（不会自动重启内核，正在运行时请在恢复后手动重启内核）；当前配置会先自动另存为备份。";
    const ok = await confirm(`${detail}\n\n确定恢复「${selectedEntry.fileName}」吗？`, {
      title: isMain ? "恢复主模式备份" : "恢复独立内核备份",
      kind: "warning",
      okLabel: "确认恢复",
      cancelLabel: "取消",
    });
    if (!ok) return;
    setRestoringId(selectedEntry.id);
    try {
      const result = await invoke<BackupRestoreResult>("restore_backup_entry", {
        configPath,
        entryId: selectedEntry.id,
      });
      onToast(result.message);
      onRestored?.();
      await loadData(selectedEntry.id);
    } catch (err) {
      onToast(`恢复备份失败：${err}`);
    } finally {
      if (mounted.current) setRestoringId(null);
    }
  }

  const subtitle = view
    ? `${view.entries.length} 个备份 · 主模式 ${mainCount} 个 · 独立内核 ${standaloneCount} 个 · 恢复前自动另存当前文件`
    : "统一查看主模式与独立内核的历史备份、差异并安全恢复";

  return (
    <Modal
      title="备份与恢复中心"
      eyebrow="Backup Center"
      icon={<History size={19} aria-hidden="true" />}
      size="xl"
      onClose={onClose}
      subtitle={subtitle}
      footer={
        <>
          <button
            type="button"
            className="btn btn-secondary btn-sm"
            onClick={() => void loadData(selectedId)}
            disabled={loading || Boolean(restoringId)}
          >
            {loading ? (
              <Loader2 size={14} className="btn-spin" aria-hidden="true" />
            ) : (
              <RefreshCw size={14} aria-hidden="true" />
            )}
            {loading ? "读取中…" : "刷新备份"}
          </button>
          <button type="button" className="btn btn-primary btn-sm" onClick={onClose}>
            关闭
          </button>
        </>
      }
    >
      {loading && !view ? (
        <div className="panel-empty">
          <Loader2 size={20} className="btn-spin" aria-hidden="true" />
          <span>正在扫描主模式与独立内核备份…</span>
        </div>
      ) : error && !view ? (
        <div className="panel-error" role="alert">
          <XCircle size={18} aria-hidden="true" />
          <span>{error}</span>
        </div>
      ) : view ? (
        <>
          <div className="backup-overview" role="group" aria-label="备份概览">
            <div className="backup-stat">
              <span>主模式备份</span>
              <strong>{mainCount}</strong>
              <small>{databaseCount} 个数据库 · {mainCount - databaseCount} 个 GUI 配置</small>
            </div>
            <div className="backup-stat">
              <span>独立内核备份</span>
              <strong>{standaloneCount}</strong>
              <small>{storeCount} 个配置备份 · {standaloneCount - storeCount} 个接管快照</small>
            </div>
            <div className={`backup-stat ${view.standaloneProfile === "takeover" ? "is-warn" : ""}`}>
              <span>独立配置档位</span>
              <strong>{profileLabel(view.standaloneProfile)}</strong>
              <small>
                {view.standaloneProfile === "takeover"
                  ? "接管模式禁止恢复 store 备份，请先回滚"
                  : "隔离模式可随时恢复独立配置备份"}
              </small>
            </div>
          </div>

          {view.standaloneProfile === "takeover" && (
            <div className="inline-note is-warn">
              <AlertTriangle size={16} aria-hidden="true" />
              <span>当前独立内核处于正式接管模式，store 备份暂不可恢复；请先在独立内核中执行「回滚接管」。</span>
            </div>
          )}

          {error && (
            <div className="panel-error" role="alert">
              <XCircle size={16} aria-hidden="true" />
              <span>{error}</span>
            </div>
          )}

          <div className="backup-toolbar">
            <div className="filter-chips" role="group" aria-label="按来源筛选备份">
              <button
                type="button"
                className={`filter-chip ${scopeFilter === "all" ? "is-active" : ""}`}
                aria-pressed={scopeFilter === "all"}
                onClick={() => changeFilter("all")}
              >
                全部
                <span className="chip-count">{entries.length}</span>
              </button>
              <button
                type="button"
                className={`filter-chip ${scopeFilter === "main" ? "is-active" : ""}`}
                aria-pressed={scopeFilter === "main"}
                onClick={() => changeFilter("main")}
              >
                主模式
                <span className="chip-count">{mainCount}</span>
              </button>
              <button
                type="button"
                className={`filter-chip ${scopeFilter === "standalone" ? "is-active" : ""}`}
                aria-pressed={scopeFilter === "standalone"}
                onClick={() => changeFilter("standalone")}
              >
                独立内核
                <span className="chip-count">{standaloneCount}</span>
              </button>
            </div>
            <span className="backup-toolbar-hint">点击左侧备份查看与当前文件的差异</span>
          </div>

          <div className="backup-layout">
            <div className="backup-list" role="list" aria-label="备份列表">
              {filteredEntries.length === 0 ? (
                <div className="backup-empty">
                  <ShieldCheck size={20} aria-hidden="true" />
                  <p>
                    {entries.length === 0
                      ? "还没有可用备份。修改路由规则、切换活动节点或保存独立配置后会自动生成备份。"
                      : "当前筛选条件下没有备份。"}
                  </p>
                </div>
              ) : (
                filteredEntries.map((entry) => {
                  const selected = entry.id === selectedId;
                  return (
                    <button
                      key={entry.id}
                      type="button"
                      role="listitem"
                      className={`backup-item ${selected ? "is-selected" : ""} ${entry.restorable ? "" : "is-locked"}`}
                      aria-pressed={selected}
                      onClick={() => chooseEntry(entry)}
                      disabled={Boolean(restoringId)}
                    >
                      <span className="backup-item-icon" aria-hidden="true">
                        {entry.kind === "database" ? (
                          <Database size={17} />
                        ) : entry.kind === "takeover" ? (
                          <ShieldCheck size={17} />
                        ) : (
                          <FileText size={17} />
                        )}
                      </span>
                      <span className="backup-item-copy">
                        <span className="backup-item-title">
                          <span className={`backup-scope is-${entry.scope}`}>{scopeLabel(entry.scope)}</span>
                          <strong>{entry.targetName}</strong>
                        </span>
                        <span className="backup-item-file">{entry.fileName}</span>
                        <span className="backup-item-meta">
                          <span>{formatDateTime(entry.modifiedAt)}</span>
                          <span>{formatBytes(entry.size)}</span>
                          <span>{kindLabel(entry.kind)}</span>
                          {!entry.restorable && <span className="backup-lock-tag">仅可查看</span>}
                        </span>
                      </span>
                    </button>
                  );
                })
              )}
            </div>

            <div className="backup-detail" aria-live="polite">
              {!selectedEntry ? (
                <div className="backup-detail-empty">
                  <History size={22} aria-hidden="true" />
                  <p>选择左侧备份查看差异与恢复选项。</p>
                </div>
              ) : diffLoading ? (
                <div className="backup-detail-empty">
                  <Loader2 size={20} className="btn-spin" aria-hidden="true" />
                  <p>正在比较备份与当前文件的差异…</p>
                </div>
              ) : diffError ? (
                <div className="panel-error" role="alert">
                  <XCircle size={16} aria-hidden="true" />
                  <span>{diffError}</span>
                </div>
              ) : diff ? (
                <>
                  <div className="backup-diff-head">
                    <div className="backup-diff-title">
                      <span className="backup-diff-file">{selectedEntry.targetName}</span>
                      <span className="mini-tag mini-tag-quiet">{MODE_LABEL[diff.mode] ?? diff.mode}</span>
                      {diff.identical ? (
                        <span className="backup-diff-state is-same">
                          <CheckCircle2 size={13} aria-hidden="true" />
                          内容一致
                        </span>
                      ) : (
                        <span className="backup-diff-state is-dirty">
                          <AlertTriangle size={13} aria-hidden="true" />
                          与当前不同
                        </span>
                      )}
                    </div>
                    <p className="backup-diff-summary">{diff.summary}</p>
                    <div className="backup-diff-meta">
                      <span>备份：{formatDateTime(diff.backupModifiedAt)} · {formatBytes(diff.backupSize)}</span>
                      <span>
                        当前：
                        {diff.currentExists
                          ? `${formatDateTime(diff.currentModifiedAt)} · ${formatBytes(diff.currentSize)}`
                          : "文件不存在"}
                      </span>
                    </div>
                    <div className="backup-detail-actions">
                      <button
                        type="button"
                        className="btn btn-primary btn-sm"
                        onClick={() => void restoreSelected()}
                        disabled={!selectedEntry.restorable || Boolean(restoringId) || Boolean(selectedEntry.restorable && diff.identical)}
                        title={
                          !selectedEntry.restorable
                            ? selectedEntry.unavailableReason ?? "当前不可恢复"
                            : diff.identical
                              ? "备份与当前文件一致，无需恢复"
                              : "恢复此备份（恢复前会自动备份当前文件）"
                        }
                      >
                        {restoringId === selectedEntry.id ? (
                          <Loader2 size={14} className="btn-spin" aria-hidden="true" />
                        ) : (
                          <RotateCcw size={14} aria-hidden="true" />
                        )}
                        {restoringId === selectedEntry.id ? "恢复中…" : "恢复此备份"}
                      </button>
                    </div>
                    {!selectedEntry.restorable && selectedEntry.unavailableReason && (
                      <div className="inline-note is-warn backup-unavailable">
                        <AlertTriangle size={15} aria-hidden="true" />
                        <span>{selectedEntry.unavailableReason}</span>
                      </div>
                    )}
                    {selectedEntry.restorable && diff.identical && (
                      <div className="inline-note backup-unavailable">
                        <CheckCircle2 size={15} aria-hidden="true" />
                        <span>备份内容与当前文件一致，无需恢复。</span>
                      </div>
                    )}
                  </div>

                  {diff.mode === "sqlite" ? (
                    <div className="backup-table-list" role="list" aria-label="SQLite 表差异">
                      {diff.tables.length === 0 ? (
                        <p className="backup-diff-note">备份数据库中没有用户表。</p>
                      ) : (
                        diff.tables.map((row) => (
                          <div
                            key={row.table}
                            role="listitem"
                            className={`backup-table-row is-${row.status}`}
                          >
                            <div className="backup-table-main">
                              <strong>{row.table}</strong>
                              <span className={`backup-table-status is-${row.status}`}>
                                {tableStatusText(row.status, row.contentChanged)}
                              </span>
                            </div>
                            <div className="backup-table-meta">
                              <span>当前 {row.currentRows} 行</span>
                              <span className="backup-table-arrow" aria-hidden="true">→</span>
                              <span>备份 {row.backupRows} 行</span>
                              {row.delta !== 0 && (
                                <span className={`backup-delta ${row.delta > 0 ? "is-plus" : "is-minus"}`}>
                                  {deltaText(row.delta)}
                                </span>
                              )}
                              {row.contentChanged && <span className="backup-row-hint">行数相同但内容不同</span>}
                            </div>
                          </div>
                        ))
                      )}
                    </div>
                  ) : diff.lines.length > 0 ? (
                    <ul className="backup-diff-lines" aria-label="差异列表">
                      {diff.lines.map((line, index) => (
                        <li key={`${line.kind}-${index}`} className={`backup-diff-line is-${line.kind}`}>
                          <span className="backup-line-kind">{LINE_LABEL[line.kind] ?? line.kind}</span>
                          <code>{line.text}</code>
                        </li>
                      ))}
                    </ul>
                  ) : (
                    <div className="backup-diff-note">
                      {diff.mode === "binary"
                        ? "该文件按字节比较，仅显示大小与是否一致。"
                        : diff.identical
                          ? "没有字段差异。"
                          : "暂无更多可展示的差异内容。"}
                    </div>
                  )}
                  {diff.truncated && (
                    <p className="backup-truncated">差异项较多，仅展示前 220 项。</p>
                  )}
                </>
              ) : null}
            </div>
          </div>

          <div className="backup-paths">
            <div>
              <span>主模式扫描目录</span>
              <code>{view.mainDir}</code>
            </div>
            <div>
              <span>独立内核扫描目录</span>
              <code>{view.standaloneDir}</code>
            </div>
          </div>
        </>
      ) : null}
    </Modal>
  );
}