export type GuardTone = "ok" | "warn" | "err" | "idle" | "info";

export interface GuardPhaseMeta {
  label: string;
  tone: GuardTone;
  hint: string;
}

export function guardPhaseMeta(phase: string): GuardPhaseMeta {
  switch (phase) {
    case "healthy":
      return { label: "运行中 · 节点健康", tone: "ok", hint: "守护正在按设定间隔探测当前活动节点。" };
    case "degraded":
      return { label: "节点异常", tone: "err", hint: "当前活动节点探测失败，尚未达到切换条件或暂时无法切换。" };
    case "cooldown":
      return { label: "冷却中", tone: "warn", hint: "近期已经切换或尝试切换，冷却期内不会再次自动切换。" };
    case "switching":
      return { label: "正在切换", tone: "info", hint: "正在启动 v2rayN 并切换到备用节点。" };
    case "paused":
      return { label: "已暂停", tone: "warn", hint: "v2rayN 未运行，本轮不探测也不自动切换。" };
    case "maintenance":
      return { label: "维护窗口", tone: "warn", hint: "维护窗口内暂停自动探测与切换，可手动检测或直接结束维护。" };
    case "waiting":
      return { label: "等待首次检测", tone: "info", hint: "守护已开启，下一轮周期探测即将开始。" };
    case "disabled":
      return { label: "已关闭", tone: "idle", hint: "健康守护默认关闭；开启后才会周期探测与自动回退。" };
    default:
      return { label: "状态未知", tone: "idle", hint: "等待守护返回状态。" };
  }
}

export function guardEventMeta(kind: string): { label: string; tone: GuardTone } {
  switch (kind) {
    case "enable":
      return { label: "开启守护", tone: "info" };
    case "disable":
      return { label: "关闭守护", tone: "idle" };
    case "ok":
      return { label: "节点健康", tone: "ok" };
    case "recover":
      return { label: "连接恢复", tone: "ok" };
    case "fail":
      return { label: "探测失败", tone: "err" };
    case "manual_fail":
      return { label: "手动检测失败", tone: "err" };
    case "switch":
      return { label: "自动切换", tone: "ok" };
    case "switch_failed":
      return { label: "切换失败", tone: "err" };
    case "cooldown":
      return { label: "冷却跳过", tone: "warn" };
    case "no_candidate":
      return { label: "无可用备用", tone: "warn" };
    case "skip":
      return { label: "暂停检测", tone: "idle" };
    case "maintenance":
      return { label: "维护窗口", tone: "warn" };
    case "maintenance_end":
      return { label: "结束维护", tone: "info" };
    case "rollback":
      return { label: "手动回滚", tone: "ok" };
    case "rollback_failed":
      return { label: "回滚失败", tone: "err" };
    case "error":
      return { label: "守护异常", tone: "err" };
    default:
      return { label: kind || "记录", tone: "idle" };
  }
}

export function guardToneClass(tone: GuardTone): string {
  return `is-${tone}`;
}

export function formatGuardDuration(totalSeconds: number): string {
  const seconds = Math.max(0, Math.floor(Number.isFinite(totalSeconds) ? totalSeconds : 0));
  if (seconds < 60) return `${seconds} 秒`;
  const minutes = Math.floor(seconds / 60);
  const restSeconds = seconds % 60;
  if (minutes < 60) {
    return restSeconds > 0 ? `${minutes} 分 ${String(restSeconds).padStart(2, "0")} 秒` : `${minutes} 分钟`;
  }
  const hours = Math.floor(minutes / 60);
  const restMinutes = minutes % 60;
  return restMinutes > 0 ? `${hours} 小时 ${String(restMinutes).padStart(2, "0")} 分` : `${hours} 小时`;
}

export function formatGuardAgo(ts: number, now: number): string {
  if (!ts) return "—";
  const diff = Math.max(0, Math.floor(now - ts));
  if (diff < 5) return "刚刚";
  if (diff < 60) return `${diff} 秒前`;
  if (diff < 3600) return `${Math.floor(diff / 60)} 分钟前`;
  if (diff < 86400) return `${Math.floor(diff / 3600)} 小时前`;
  return `${Math.floor(diff / 86400)} 天前`;
}

export function guardAvailabilityPct(checksTotal: number, checksFailed: number): number | null {
  if (checksTotal <= 0) return null;
  const ok = Math.max(0, checksTotal - checksFailed);
  return Math.round((ok / checksTotal) * 1000) / 10;
}

export function validateGuardProbeUrl(raw: string): string | null {
  const value = raw.trim();
  if (!value) return "探测网址不能为空";
  try {
    const parsed = new URL(value);
    if (parsed.protocol !== "http:" && parsed.protocol !== "https:") {
      return "探测网址只支持 http:// 或 https://";
    }
    return null;
  } catch {
    return "探测网址格式无效";
  }
}

export function orderedBackupIds<T extends { id: string }>(nodes: T[], selected: Set<string>): string[] {
  return nodes.filter((node) => selected.has(node.id)).map((node) => node.id).slice(0, 8);
}

export function guardEventActor(event: { nodeName: string; targetName: string; message: string }): string {
  if (event.nodeName && event.targetName) return `${event.nodeName} → ${event.targetName}`;
  return event.nodeName || event.targetName || event.message.slice(0, 24);
}