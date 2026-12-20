import { useEffect, useMemo, useRef, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import {
  AlertTriangle,
  Check,
  ChevronDown,
  ChevronUp,
  Clock,
  Info,
  Loader2,
  Pause,
  RefreshCw,
  RotateCcw,
  Search,
  ShieldAlert,
  Trash2,
  X,
} from "lucide-react";
import Modal from "./Modal";
import type { GuardSettings, GuardView, NodeInfo } from "../types";
import { protocolLabel } from "../utils";
import {
  formatGuardAgo,
  formatGuardDuration,
  guardAvailabilityPct,
  guardEventActor,
  guardEventMeta,
  guardPhaseMeta,
  guardToneClass,
  validateGuardProbeUrl,
} from "../guard";

interface GuardPanelProps {
  configPath: string;
  nodes: NodeInfo[];
  activeNodeId: string;
  onClose: () => void;
  onToast: (message: string) => void;
  onChanged?: () => void;
}

interface GuardDraft {
  intervalSecs: number;
  failureThreshold: number;
  cooldownSecs: number;
  probeUrl: string;
  timeoutSecs: number;
  backupNodeIds: string[];
}

const MAX_BACKUPS = 8;
const MAX_RENDER_NODES = 150;

const INTERVAL_OPTIONS: [number, string][] = [
  [10, "10 秒"],
  [15, "15 秒"],
  [30, "30 秒"],
  [60, "1 分钟"],
  [120, "2 分钟"],
  [300, "5 分钟"],
  [600, "10 分钟"],
];

const THRESHOLD_OPTIONS: [number, string][] = [
  [1, "1 次"],
  [2, "2 次"],
  [3, "3 次"],
  [4, "4 次"],
  [5, "5 次"],
];

const COOLDOWN_OPTIONS: [number, string][] = [
  [60, "1 分钟"],
  [120, "2 分钟"],
  [300, "5 分钟"],
  [600, "10 分钟"],
  [1800, "30 分钟"],
  [3600, "1 小时"],
];

const TIMEOUT_OPTIONS: [number, string][] = [
  [3, "3 秒"],
  [5, "5 秒"],
  [8, "8 秒"],
  [12, "12 秒"],
  [20, "20 秒"],
];

function draftFromSettings(settings: GuardSettings): GuardDraft {
  return {
    intervalSecs: settings.intervalSecs,
    failureThreshold: settings.failureThreshold,
    cooldownSecs: settings.cooldownSecs,
    probeUrl: settings.probeUrl,
    timeoutSecs: settings.timeoutSecs,
    backupNodeIds: [...settings.backupNodeIds],
  };
}

function draftSignature(draft: GuardDraft): string {
  return JSON.stringify([
    draft.intervalSecs,
    draft.failureThreshold,
    draft.cooldownSecs,
    draft.probeUrl.trim(),
    draft.timeoutSecs,
    draft.backupNodeIds,
  ]);
}

function withCurrent(options: [number, string][], current: number): [number, string][] {
  if (options.some(([value]) => value === current)) return options;
  const extra: [number, string] = [current, `${current} 秒`];
  return [...options, extra].sort((a, b) => a[0] - b[0]);
}

function pad2(value: number): string {
  return String(value).padStart(2, "0");
}

function formatEventTime(ts: number): string {
  if (!ts) return "—";
  const date = new Date(ts * 1000);
  return `${pad2(date.getMonth() + 1)}-${pad2(date.getDate())} ${pad2(date.getHours())}:${pad2(date.getMinutes())}:${pad2(date.getSeconds())}`;
}

export default function GuardPanel({
  configPath,
  nodes,
  activeNodeId,
  onClose,
  onToast,
  onChanged,
}: GuardPanelProps) {
  const [view, setView] = useState<GuardView | null>(null);
  const [draft, setDraft] = useState<GuardDraft | null>(null);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<string | null>(null);
  const [saving, setSaving] = useState(false);
  const [checking, setChecking] = useState(false);
  const [clearing, setClearing] = useState(false);
  const [confirmClear, setConfirmClear] = useState(false);
  const [maintenanceBusy, setMaintenanceBusy] = useState(false);
  const [rollbackBusy, setRollbackBusy] = useState(false);
  const [confirmRollback, setConfirmRollback] = useState(false);
  const [nodeQuery, setNodeQuery] = useState("");
  const mounted = useRef(true);
  const busyRef = useRef(false);
  const dirtyRef = useRef(false);
  const draftRef = useRef<GuardDraft | null>(null);
  const confirmTimer = useRef<number | null>(null);
  const rollbackTimer = useRef<number | null>(null);

  const dirty = Boolean(view && draft && draftSignature(draft) !== draftSignature(draftFromSettings(view.settings)));
  dirtyRef.current = dirty;
  draftRef.current = draft;

  useEffect(() => {
    mounted.current = true;
    void loadInitial();
    const timer = window.setInterval(() => {
      if (document.visibilityState === "visible" && !busyRef.current) {
        void refreshView(false);
      }
    }, 4000);
    return () => {
      mounted.current = false;
      window.clearInterval(timer);
      if (confirmTimer.current !== null) window.clearTimeout(confirmTimer.current);
      if (rollbackTimer.current !== null) window.clearTimeout(rollbackTimer.current);
    };
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);

  useEffect(() => {
    if (!confirmClear) return;
    if (confirmTimer.current !== null) window.clearTimeout(confirmTimer.current);
    confirmTimer.current = window.setTimeout(() => setConfirmClear(false), 3500);
  }, [confirmClear]);

  useEffect(() => {
    if (!confirmRollback) return;
    if (rollbackTimer.current !== null) window.clearTimeout(rollbackTimer.current);
    rollbackTimer.current = window.setTimeout(() => setConfirmRollback(false), 4000);
  }, [confirmRollback]);

  async function loadInitial() {
    setLoading(true);
    setError(null);
    try {
      const next = await invoke<GuardView>("get_guard_view", { configPath });
      if (!mounted.current) return;
      setView(next);
      setDraft(draftFromSettings(next.settings));
      dirtyRef.current = false;
    } catch (err) {
      if (mounted.current) setError(String(err));
    } finally {
      if (mounted.current) setLoading(false);
    }
  }

  async function refreshView(syncDraft: boolean) {
    try {
      const next = await invoke<GuardView>("get_guard_view", { configPath });
      if (!mounted.current) return;
      setView(next);
      if ((syncDraft || !dirtyRef.current) && !busyRef.current) {
        setDraft(draftFromSettings(next.settings));
      }
      setError(null);
    } catch {
      // Keep the last view during silent polling failures.
    }
  }

  function applyView(next: GuardView, resetDraft: boolean) {
    setView(next);
    if (resetDraft) {
      setDraft(draftFromSettings(next.settings));
      dirtyRef.current = false;
    }
  }

  async function saveSettings(enabled: boolean, message: string) {
    const current = draftRef.current;
    if (!current || busyRef.current) return;
    const urlError = validateGuardProbeUrl(current.probeUrl);
    if (urlError) {
      onToast(urlError);
      return;
    }
    busyRef.current = true;
    setSaving(true);
    try {
      const next = await invoke<GuardView>("update_guard_settings", {
        enabled,
        intervalSecs: current.intervalSecs,
        failureThreshold: current.failureThreshold,
        cooldownSecs: current.cooldownSecs,
        probeUrl: current.probeUrl.trim(),
        timeoutSecs: current.timeoutSecs,
        backupNodeIds: current.backupNodeIds,
        configPath,
      });
      if (!mounted.current) return;
      applyView(next, true);
      onToast(message);
      onChanged?.();
    } catch (err) {
      if (mounted.current) onToast(`保存健康守护设置失败：${String(err)}`);
    } finally {
      busyRef.current = false;
      if (mounted.current) setSaving(false);
    }
  }

  async function handleToggle() {
    if (!view || saving || checking) return;
    const nextEnabled = !view.settings.enabled;
    const message = nextEnabled
      ? dirty
        ? "设置已保存，健康守护已开启"
        : "健康守护已开启：将按设定间隔探测当前活动节点"
      : "健康守护已关闭，已停止自动探测与切换";
    await saveSettings(nextEnabled, message);
  }

  async function handleCheckNow() {
    if (busyRef.current || saving || checking) return;
    busyRef.current = true;
    setChecking(true);
    try {
      const next = await invoke<GuardView>("guard_run_check_now", { configPath });
      if (!mounted.current) return;
      setView(next);
      if (!dirtyRef.current) setDraft(draftFromSettings(next.settings));
      onToast(`检测完成：${next.runtime.lastMessage || "已更新守护状态"}`);
      onChanged?.();
    } catch (err) {
      if (mounted.current) onToast(`立即检测失败：${String(err)}`);
    } finally {
      busyRef.current = false;
      if (mounted.current) setChecking(false);
    }
  }

  async function handleMaintenance(minutes: number) {
    if (busyRef.current || saving || checking || clearing || maintenanceBusy || rollbackBusy) return;
    busyRef.current = true;
    setMaintenanceBusy(true);
    try {
      const next = await invoke<GuardView>("guard_set_maintenance", { minutes, configPath });
      if (!mounted.current) return;
      applyView(next, !dirtyRef.current);
      onToast(
        minutes === 0
          ? "已结束维护窗口，恢复健康守护调度"
          : `已开启 ${minutes} 分钟维护窗口，期间暂停自动探测与切换`,
      );
      onChanged?.();
    } catch (err) {
      if (mounted.current) onToast(`设置维护窗口失败：${String(err)}`);
    } finally {
      busyRef.current = false;
      if (mounted.current) setMaintenanceBusy(false);
    }
  }

  async function handleRollback() {
    if (busyRef.current || saving || checking || clearing || maintenanceBusy || rollbackBusy) return;
    if (!confirmRollback) {
      setConfirmRollback(true);
      return;
    }
    setConfirmRollback(false);
    busyRef.current = true;
    setRollbackBusy(true);
    try {
      const next = await invoke<GuardView>("guard_rollback_last_switch", { configPath });
      if (!mounted.current) return;
      applyView(next, !dirtyRef.current);
      onToast(next.runtime.lastMessage || "已回滚到自动切换前的节点");
      onChanged?.();
    } catch (err) {
      if (mounted.current) onToast(`回滚失败：${String(err)}`);
    } finally {
      busyRef.current = false;
      if (mounted.current) setRollbackBusy(false);
    }
  }

  async function handleClearEvents() {
    if (busyRef.current || clearing || !view || view.events.length === 0) return;
    if (!confirmClear) {
      setConfirmClear(true);
      return;
    }
    busyRef.current = true;
    setClearing(true);
    try {
      const next = await invoke<GuardView>("guard_clear_events", { configPath });
      if (!mounted.current) return;
      applyView(next, !dirtyRef.current);
      setConfirmClear(false);
      onToast("已清空健康守护事件记录");
    } catch (err) {
      if (mounted.current) onToast(`清空守护记录失败：${String(err)}`);
    } finally {
      busyRef.current = false;
      if (mounted.current) setClearing(false);
    }
  }

  function patchDraft(patch: Partial<GuardDraft>) {
    setDraft((prev) => (prev ? { ...prev, ...patch } : prev));
  }

  function toggleBackupNode(node: NodeInfo) {
    if (!draft) return;
    if (node.id === activeNodeId) return;
    if (draft.backupNodeIds.includes(node.id)) {
      patchDraft({ backupNodeIds: draft.backupNodeIds.filter((id) => id !== node.id) });
      return;
    }
    if (draft.backupNodeIds.length >= MAX_BACKUPS) {
      onToast(`最多选择 ${MAX_BACKUPS} 个备用节点，请先移除其他节点`);
      return;
    }
    patchDraft({ backupNodeIds: [...draft.backupNodeIds, node.id] });
  }

  function moveBackupNode(index: number, delta: number) {
    if (!draft) return;
    const target = index + delta;
    if (target < 0 || target >= draft.backupNodeIds.length) return;
    const next = [...draft.backupNodeIds];
    const [moved] = next.splice(index, 1);
    next.splice(target, 0, moved);
    patchDraft({ backupNodeIds: next });
  }

  function removeBackupNode(id: string) {
    if (!draft) return;
    patchDraft({ backupNodeIds: draft.backupNodeIds.filter((item) => item !== id) });
  }

  const nodeById = useMemo(() => new Map(nodes.map((node) => [node.id, node])), [nodes]);
  const filteredNodes = useMemo(() => {
    const keyword = nodeQuery.trim().toLowerCase();
    if (!keyword) return nodes;
    return nodes.filter((node) =>
      `${node.tag} ${node.protocol} ${node.address}:${node.port}`.toLowerCase().includes(keyword),
    );
  }, [nodes, nodeQuery]);
  const renderNodes = filteredNodes.slice(0, MAX_RENDER_NODES);
  const hiddenNodeCount = Math.max(0, filteredNodes.length - renderNodes.length);

  const urlError = draft ? validateGuardProbeUrl(draft.probeUrl) : null;
  const phaseMeta = guardPhaseMeta(view?.phase ?? (view ? "waiting" : "disabled"));
  const savedEnabled = Boolean(view?.settings.enabled);
  const activeId = view?.activeNodeId || activeNodeId;
  const availability = view ? guardAvailabilityPct(view.runtime.checksTotal, view.runtime.checksFailed) : null;
  const cooldownText = view && view.cooldownRemainingSecs > 0 ? formatGuardDuration(view.cooldownRemainingSecs) : "";

  return (
    <Modal
      title="健康守护与自动回退"
      eyebrow="AUTO GUARD"
      icon={<ShieldAlert size={18} aria-hidden="true" />}
      size="xl"
      onClose={onClose}
      subtitle="可选能力，默认关闭：周期探测当前活动节点，连续失败后按顺序验证备用节点并自动切换，冷却期内不重复切换"
      footer={
        <>
          <span className="modal-foot-note guard-foot-note">
            {dirty ? "有未保存的更改" : "每 4 秒自动刷新 · 设置与事件仅保存在本机"}
          </span>
          <div className="modal-foot-actions">
            <button type="button" className="btn btn-secondary btn-sm" onClick={onClose}>
              关闭
            </button>
            <button
              type="button"
              className="btn btn-secondary btn-sm"
              onClick={() => void handleCheckNow()}
              disabled={!view || checking || saving || clearing}
              title="立即探测当前活动节点；若守护已开启且达到阈值，会执行自动回退"
            >
              {checking ? (
                <Loader2 size={14} className="btn-spin" aria-hidden="true" />
              ) : (
                <RefreshCw size={14} aria-hidden="true" />
              )}
              {checking ? "检测中…" : "立即检测"}
            </button>
            <button
              type="button"
              className="btn btn-primary btn-sm"
              onClick={() =>
                void saveSettings(
                  savedEnabled,
                  savedEnabled ? "健康守护设置已保存" : "健康守护设置已保存（当前仍为关闭）",
                )
              }
              disabled={!view || !draft || !dirty || saving || checking || Boolean(urlError)}
            >
              {saving ? <Loader2 size={14} className="btn-spin" aria-hidden="true" /> : <Check size={14} aria-hidden="true" />}
              保存设置
            </button>
          </div>
        </>
      }
    >
      {loading && !view ? (
        <div className="backup-state" role="status">
          <Loader2 size={18} className="btn-spin" aria-hidden="true" />
          <span>正在读取健康守护状态…</span>
        </div>
      ) : error && !view ? (
        <div className="backup-state is-error" role="alert">
          <AlertTriangle size={18} aria-hidden="true" />
          <div>
            <p>读取健康守护状态失败：{error}</p>
            <button type="button" className="btn btn-secondary btn-sm" onClick={() => void loadInitial()}>
              重试
            </button>
          </div>
        </div>
      ) : view && draft ? (
        <>
          <section className="history-settings guard-hero" aria-label="健康守护概览">
            <div className="history-settings-main">
              <div className="history-settings-head">
                <div className="history-settings-icon" aria-hidden="true">
                  <ShieldAlert size={18} />
                </div>
                <div className="history-settings-copy">
                  <div className="history-settings-title">
                    <h3>健康守护</h3>
                    <span className={`history-pill ${savedEnabled ? "is-on" : ""}`}>
                      {savedEnabled ? "已开启" : "默认关闭"}
                    </span>
                    <span className={`guard-phase-pill ${guardToneClass(phaseMeta.tone)}`}>
                      {phaseMeta.label}
                    </span>
                  </div>
                  <p>
                    {savedEnabled
                      ? `每 ${formatGuardDuration(view.settings.intervalSecs)} 探测当前活动节点，连续 ${view.settings.failureThreshold} 次失败后按顺序尝试备用节点；切换后冷却 ${formatGuardDuration(view.settings.cooldownSecs)}。`
                      : `当前未探测、不自动切换。开启后每 ${formatGuardDuration(draft.intervalSecs)} 探测一次，连续 ${draft.failureThreshold} 次失败后尝试切换，切换冷却 ${formatGuardDuration(draft.cooldownSecs)}。`}
                  </p>
                </div>
              </div>
              <div className="history-meta-grid">
                <div className="history-meta-item">
                  <span>当前活动节点</span>
                  <strong title={view.activeNodeName}>{view.activeNodeName || "未找到活动节点"}</strong>
                </div>
                <div className="history-meta-item">
                  <span>当前状态</span>
                  <strong className={`guard-tone-text ${guardToneClass(phaseMeta.tone)}`}>{phaseMeta.label}</strong>
                </div>
                <div className="history-meta-item">
                  <span>最近一次探测</span>
                  <strong>
                    {view.runtime.lastCheckedAt > 0
                      ? `${formatGuardAgo(view.runtime.lastCheckedAt, view.now)} · ${
                          view.runtime.lastResult === "healthy"
                            ? `${view.runtime.lastDelayMs} ms`
                            : view.runtime.lastResult === "maintenance"
                              ? "维护窗口内暂停"
                              : view.runtime.lastResult === "paused" || view.runtime.lastResult === "idle"
                                ? "未探测"
                                : "失败"
                        }`
                      : "尚无记录"}
                  </strong>
                </div>
                <div className="history-meta-item">
                  <span>累计切换 · 探测可用率</span>
                  <strong>
                    {view.runtime.switchesTotal} 次 · {availability === null ? "—" : `${availability.toFixed(1)}%`}
                  </strong>
                </div>
              </div>
              {view.warnings.length > 0 && (
                <div className="inline-note is-warn guard-note" role="status">
                  <AlertTriangle size={15} aria-hidden="true" />
                  <span>{view.warnings.join("；")}</span>
                </div>
              )}
              <div className="guard-ops" role="group" aria-label="维护窗口与手动回滚">
                <div className="guard-op-block">
                  <div className="guard-op-copy">
                    <strong>
                      <Clock size={13} aria-hidden="true" />
                      维护窗口
                    </strong>
                    <span>
                      {view.maintenanceRemainingSecs > 0
                        ? `自动探测与切换已暂停，剩余 ${formatGuardDuration(view.maintenanceRemainingSecs)}（仍可手动检测）`
                        : "需要改配置、调试或临时切节点时，可暂停自动探测与切换"}
                    </span>
                  </div>
                  <div className="guard-op-actions">
                    {view.maintenanceRemainingSecs > 0 ? (
                      <button
                        type="button"
                        className="btn btn-secondary btn-sm"
                        onClick={() => void handleMaintenance(0)}
                        disabled={maintenanceBusy || rollbackBusy || saving || checking || clearing}
                      >
                        {maintenanceBusy ? (
                          <Loader2 size={13} className="btn-spin" aria-hidden="true" />
                        ) : (
                          <Pause size={13} aria-hidden="true" />
                        )}
                        {maintenanceBusy ? "处理中…" : "结束维护"}
                      </button>
                    ) : (
                      <>
                        <button
                          type="button"
                          className="btn btn-secondary btn-sm"
                          onClick={() => void handleMaintenance(30)}
                          disabled={maintenanceBusy || rollbackBusy || saving || checking || clearing}
                        >
                          {maintenanceBusy ? (
                            <Loader2 size={13} className="btn-spin" aria-hidden="true" />
                          ) : (
                            <Pause size={13} aria-hidden="true" />
                          )}
                          暂停 30 分钟
                        </button>
                        <button
                          type="button"
                          className="btn btn-ghost btn-sm"
                          onClick={() => void handleMaintenance(120)}
                          disabled={maintenanceBusy || rollbackBusy || saving || checking || clearing}
                        >
                          暂停 2 小时
                        </button>
                      </>
                    )}
                  </div>
                </div>
                {(view.runtime.lastSwitchFromId || view.runtime.lastSwitchFrom) && (
                  <div className="guard-op-block">
                    <div className="guard-op-copy">
                      <strong>
                        <RotateCcw size={13} aria-hidden="true" />
                        上次自动切换
                      </strong>
                      <span title={`${view.runtime.lastSwitchFrom} → ${view.runtime.lastSwitchTo}`}>
                        {view.runtime.lastSwitchFrom || "未知节点"} → {view.runtime.lastSwitchTo || "未知节点"}
                        {view.runtime.lastSwitchFromId ? " · 可一键切回切换前的节点" : " · 已回滚或缺少回滚目标"}
                      </span>
                    </div>
                    {view.runtime.lastSwitchFromId && (
                      <div className="guard-op-actions">
                        <button
                          type="button"
                          className={`btn btn-sm ${confirmRollback ? "btn-danger" : "btn-secondary"}`}
                          onClick={() => void handleRollback()}
                          disabled={rollbackBusy || maintenanceBusy || saving || checking || clearing}
                          title="切回上次自动切换前的节点，并记录回滚事件"
                        >
                          {rollbackBusy ? (
                            <Loader2 size={13} className="btn-spin" aria-hidden="true" />
                          ) : (
                            <RotateCcw size={13} aria-hidden="true" />
                          )}
                          {rollbackBusy ? "回滚中…" : confirmRollback ? "再次点击确认回滚" : "回滚到切换前"}
                        </button>
                      </div>
                    )}
                  </div>
                )}
              </div>
              <p className="guard-last-message" title={view.runtime.lastMessage}>
                <Info size={13} aria-hidden="true" />
                <span>{view.runtime.lastMessage || phaseMeta.hint}</span>
              </p>
            </div>
            <div className="history-settings-side">
              <div className="history-control-row">
                <span>启用健康守护</span>
                <button
                  type="button"
                  role="switch"
                  aria-checked={savedEnabled}
                  aria-label="启用健康守护"
                  className={`history-switch ${savedEnabled ? "is-on" : ""}`}
                  onClick={() => void handleToggle()}
                  disabled={saving || checking || clearing}
                >
                  <span className="history-switch-knob" />
                </button>
              </div>
              <span className={`guard-side-runtime ${view.v2raynRunning ? "is-on" : "is-off"}`}>
                <span className="status-dot" />
                {view.v2raynRunning
                  ? `v2rayN 运行中 · 端口 ${view.proxyPort} ${view.proxyListening ? "监听中" : "未监听"}`
                  : "v2rayN 未运行 · 自动切换暂停"}
              </span>
              {cooldownText && <span className="guard-cooldown-chip">切换冷却剩余 {cooldownText}</span>}
              {view.maintenanceRemainingSecs > 0 && (
                <span className="guard-cooldown-chip is-maintenance">
                  维护窗口剩余 {formatGuardDuration(view.maintenanceRemainingSecs)}
                </span>
              )}
              <span className="guard-side-hint">关闭后不再探测与切换，已有事件记录与统计保留。</span>
            </div>
          </section>

          <section className="guard-card" aria-label="探测与回退规则">
            <header className="guard-section-head">
              <div>
                <h3>探测与回退规则</h3>
                <p>修改后点击底部「保存设置」生效；开关会立即保存当前草稿。</p>
              </div>
              {dirty && <span className="history-pill guard-dirty-pill">未保存</span>}
            </header>
            <div className="guard-config-grid">
              <label className="guard-field guard-field-url">
                <span>探测网址</span>
                <input
                  type="url"
                  className={`guard-input ${urlError && dirty ? "is-invalid" : ""}`}
                  value={draft.probeUrl}
                  onChange={(event) => patchDraft({ probeUrl: event.target.value })}
                  placeholder="https://www.gstatic.com/generate_204"
                  spellCheck={false}
                  aria-invalid={Boolean(urlError && dirty)}
                />
                <small className={urlError && dirty ? "guard-field-error" : ""}>
                  {urlError && dirty ? urlError : "建议使用返回 204 的轻量网址，需经当前节点可访问。"}
                </small>
              </label>
              <label className="guard-field">
                <span>检测间隔</span>
                <select
                  className="history-select guard-select"
                  value={draft.intervalSecs}
                  onChange={(event) => patchDraft({ intervalSecs: Number(event.target.value) })}
                >
                  {withCurrent(INTERVAL_OPTIONS, draft.intervalSecs).map(([value, label]) => (
                    <option key={value} value={value}>
                      {label}
                    </option>
                  ))}
                </select>
                <small>后台线程按此周期探测</small>
              </label>
              <label className="guard-field">
                <span>连续失败阈值</span>
                <select
                  className="history-select guard-select"
                  value={draft.failureThreshold}
                  onChange={(event) => patchDraft({ failureThreshold: Number(event.target.value) })}
                >
                  {withCurrent(THRESHOLD_OPTIONS, draft.failureThreshold).map(([value, label]) => (
                    <option key={value} value={value}>
                      {label}
                    </option>
                  ))}
                </select>
                <small>达到后开始验证备用节点</small>
              </label>
              <label className="guard-field">
                <span>切换冷却</span>
                <select
                  className="history-select guard-select"
                  value={draft.cooldownSecs}
                  onChange={(event) => patchDraft({ cooldownSecs: Number(event.target.value) })}
                >
                  {withCurrent(COOLDOWN_OPTIONS, draft.cooldownSecs).map(([value, label]) => (
                    <option key={value} value={value}>
                      {label}
                    </option>
                  ))}
                </select>
                <small>切换或尝试后静默时段</small>
              </label>
              <label className="guard-field">
                <span>单次超时</span>
                <select
                  className="history-select guard-select"
                  value={draft.timeoutSecs}
                  onChange={(event) => patchDraft({ timeoutSecs: Number(event.target.value) })}
                >
                  {withCurrent(TIMEOUT_OPTIONS, draft.timeoutSecs).map(([value, label]) => (
                    <option key={value} value={value}>
                      {label}
                    </option>
                  ))}
                </select>
                <small>单次网址探测最长时间</small>
              </label>
            </div>
          </section>

          <section className="guard-card" aria-label="备用节点">
            <header className="guard-section-head">
              <div>
                <h3>备用节点（按顺序尝试）</h3>
                <p>连续失败并进入可切换状态后，按下列顺序探测备用节点，命中首个健康节点即自动切换；当前活动节点会被跳过。</p>
              </div>
              <span className="history-pill">
                {draft.backupNodeIds.length} / {MAX_BACKUPS}
              </span>
            </header>
            <div className="guard-backup-grid">
              <div className="guard-node-picker">
                <label className="guard-search">
                  <Search size={14} aria-hidden="true" />
                  <input
                    type="search"
                    value={nodeQuery}
                    onChange={(event) => setNodeQuery(event.target.value)}
                    placeholder="筛选节点名称、协议或地址…"
                    aria-label="筛选可选备用节点"
                  />
                </label>
                {nodes.length === 0 ? (
                  <p className="guard-empty-inline">当前配置中没有节点，请先在 v2rayN 中添加或订阅节点。</p>
                ) : renderNodes.length === 0 ? (
                  <p className="guard-empty-inline">没有匹配「{nodeQuery.trim()}」的节点，请调整筛选词。</p>
                ) : (
                  <div className="guard-node-list" role="group" aria-label="可选节点">
                    {renderNodes.map((node) => {
                      const isActive = node.id === activeId;
                      const selected = draft.backupNodeIds.includes(node.id);
                      const full = !selected && draft.backupNodeIds.length >= MAX_BACKUPS;
                      return (
                        <button
                          key={node.id}
                          type="button"
                          role="checkbox"
                          aria-checked={selected}
                          className={`guard-node-option ${selected ? "is-selected" : ""} ${isActive ? "is-current" : ""}`}
                          onClick={() => toggleBackupNode(node)}
                          disabled={isActive || full}
                          title={
                            isActive
                              ? "当前活动节点无需设为备用"
                              : full
                                ? `最多选择 ${MAX_BACKUPS} 个备用节点`
                                : selected
                                  ? "点击移出备用列表"
                                  : "点击加入备用列表"
                          }
                        >
                          <span className="guard-check" aria-hidden="true">
                            {selected && <Check size={12} />}
                          </span>
                          <span className="guard-node-copy">
                            <strong>{node.tag}</strong>
                            <small>
                              {protocolLabel(node.protocol)} · {node.address}:{node.port}
                            </small>
                          </span>
                          {isActive && <span className="history-pill is-on">当前活动</span>}
                        </button>
                      );
                    })}
                  </div>
                )}
                {hiddenNodeCount > 0 && (
                  <p className="guard-empty-inline">还有 {hiddenNodeCount} 个节点未显示，请输入筛选词缩小范围。</p>
                )}
              </div>

              <div className="guard-selected">
                <div className="guard-selected-head">
                  <strong>回退顺序</strong>
                  <span>最多尝试 {MAX_BACKUPS} 个</span>
                </div>
                {draft.backupNodeIds.length === 0 ? (
                  <div className="guard-empty-box">
                    <p>尚未选择备用节点。</p>
                    <span>连续失败达到阈值时只会记录告警，不会自动切换；从左侧勾选节点即可加入回退顺序。</span>
                  </div>
                ) : (
                  <ol className="guard-selected-list">
                    {draft.backupNodeIds.map((id, index) => {
                      const node = nodeById.get(id);
                      const isActive = id === activeId;
                      return (
                        <li key={id} className={`guard-selected-row ${isActive ? "is-current" : ""}`}>
                          <span className="guard-order">{pad2(index + 1)}</span>
                          <span className="guard-node-copy">
                            <strong>{node?.tag ?? "已不在当前节点列表"}</strong>
                            <small>
                              {isActive
                                ? "当前活动节点 · 切换时会自动跳过"
                                : node
                                  ? `${protocolLabel(node.protocol)} · ${node.address}:${node.port}`
                                  : id}
                            </small>
                          </span>
                          <span className="guard-row-actions">
                            <button
                              type="button"
                              className="guard-icon-btn"
                              onClick={() => moveBackupNode(index, -1)}
                              disabled={index === 0}
                              aria-label={`上移 ${node?.tag ?? id}`}
                              title="上移"
                            >
                              <ChevronUp size={14} aria-hidden="true" />
                            </button>
                            <button
                              type="button"
                              className="guard-icon-btn"
                              onClick={() => moveBackupNode(index, 1)}
                              disabled={index === draft.backupNodeIds.length - 1}
                              aria-label={`下移 ${node?.tag ?? id}`}
                              title="下移"
                            >
                              <ChevronDown size={14} aria-hidden="true" />
                            </button>
                            <button
                              type="button"
                              className="guard-icon-btn is-danger"
                              onClick={() => removeBackupNode(id)}
                              aria-label={`移除 ${node?.tag ?? id}`}
                              title="移出备用列表"
                            >
                              <X size={14} aria-hidden="true" />
                            </button>
                          </span>
                        </li>
                      );
                    })}
                  </ol>
                )}
              </div>
            </div>
          </section>

          <section className="guard-card guard-events-card" aria-label="守护事件">
            <header className="guard-section-head">
              <div>
                <h3>守护事件</h3>
                <p>记录最近 {view.events.length} 条 / 最多保留 80 条；包含探测结果、恢复、自动切换与失败原因。</p>
              </div>
              <button
                type="button"
                className={`btn btn-secondary btn-sm history-clear-btn ${confirmClear ? "is-confirming" : ""}`}
                onClick={() => void handleClearEvents()}
                disabled={view.events.length === 0 || clearing}
                title="清空健康守护事件记录（不影响节点与守护设置）"
              >
                {clearing ? (
                  <Loader2 size={14} className="btn-spin" aria-hidden="true" />
                ) : (
                  <Trash2 size={14} aria-hidden="true" />
                )}
                {confirmClear ? "再次点击确认清空" : "清空记录"}
              </button>
            </header>
            {view.events.length === 0 ? (
              <div className="guard-empty-box">
                <p>暂无守护事件。</p>
                <span>开启守护或点击「立即检测」后，这里会记录每次探测结果与自动切换过程。</span>
              </div>
            ) : (
              <ul className="guard-event-list">
                {view.events.map((event) => {
                  const meta = guardEventMeta(event.kind);
                  const actor = guardEventActor(event);
                  return (
                    <li key={event.id} className="guard-event-row">
                      <time className="guard-event-time" dateTime={new Date(event.ts * 1000).toISOString()}>
                        {formatEventTime(event.ts)}
                      </time>
                      <span className={`guard-event-kind ${guardToneClass(meta.tone)}`}>{meta.label}</span>
                      <div className="guard-event-copy">
                        <p>{event.message}</p>
                        <small>
                          {actor}
                          {event.latencyMs > 0 ? ` · ${event.latencyMs} ms` : ""}
                        </small>
                      </div>
                    </li>
                  );
                })}
              </ul>
            )}
          </section>
        </>
      ) : null}
    </Modal>
  );
}