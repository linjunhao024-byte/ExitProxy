import type { SortKey } from "./types";

export const NODE_PREFS_STORAGE_KEY = "v2rayn-node-prefs";
export const URL_BATCH_PREFS_STORAGE_KEY = "v2rayn-url-batch-prefs";

export const SORT_KEYS: readonly SortKey[] = ["default", "delay-asc", "delay-desc", "name", "port"];
export const DELAY_CONCURRENCY_OPTIONS = [1, 2, 3, 4, 5, 6, 8] as const;
export const URL_BATCH_CONCURRENCY_OPTIONS = [1, 2, 3, 4, 5, 6, 8] as const;
export const URL_BATCH_TIMEOUT_OPTIONS = [5, 10, 15, 20, 30] as const;
export const URL_BATCH_RETRY_OPTIONS = [0, 1, 2, 3] as const;

export interface NodeViewPrefs {
  grouped: boolean;
  sortBy: SortKey;
  collapsedGroups: string[];
  delayConcurrency: number;
  layout: NodeLayout;
}

export type NodeLayout = "cards" | "compact";

export interface UrlBatchPrefs {
  concurrency: number;
  timeoutSec: number;
  retries: number;
}

export const DEFAULT_NODE_PREFS: NodeViewPrefs = {
  grouped: true,
  sortBy: "default",
  collapsedGroups: [],
  delayConcurrency: 3,
  layout: "cards",
};

export const DEFAULT_URL_BATCH_PREFS: UrlBatchPrefs = {
  concurrency: 3,
  timeoutSec: 10,
  retries: 0,
};

export const VIRTUAL_MIN_CARD_WIDTH = 268;
export const VIRTUAL_GAP = 12;
export const VIRTUAL_ROW_ESTIMATE = 180;
export const VIRTUAL_NODE_THRESHOLD = 120;
export const VIRTUAL_TABLE_ROW_HEIGHT = 44;

export function isSortKey(value: unknown): value is SortKey {
  return typeof value === "string" && (SORT_KEYS as readonly string[]).includes(value);
}

export function isNodeLayout(value: unknown): value is NodeLayout {
  return value === "cards" || value === "compact";
}

export function clampDelayConcurrency(value: unknown): number {
  const num = typeof value === "number" && Number.isFinite(value) ? Math.round(value) : 3;
  return Math.min(8, Math.max(1, num));
}

export function parseNodePrefs(raw: string | null): NodeViewPrefs {
  if (!raw) return { ...DEFAULT_NODE_PREFS };
  try {
    const parsed: unknown = JSON.parse(raw);
    if (!parsed || typeof parsed !== "object" || Array.isArray(parsed)) {
      return { ...DEFAULT_NODE_PREFS };
    }
    const rec = parsed as Record<string, unknown>;
    const collapsedGroups: string[] = [];
    const seen = new Set<string>();
    if (Array.isArray(rec.collapsedGroups)) {
      for (const item of rec.collapsedGroups) {
        if (typeof item !== "string") continue;
        const key = item.trim();
        if (!key || seen.has(key)) continue;
        seen.add(key);
        collapsedGroups.push(key);
        if (collapsedGroups.length >= 300) break;
      }
    }
    return {
      grouped: typeof rec.grouped === "boolean" ? rec.grouped : DEFAULT_NODE_PREFS.grouped,
      sortBy: isSortKey(rec.sortBy) ? rec.sortBy : DEFAULT_NODE_PREFS.sortBy,
      collapsedGroups,
      delayConcurrency: clampDelayConcurrency(rec.delayConcurrency),
      layout: isNodeLayout(rec.layout) ? rec.layout : DEFAULT_NODE_PREFS.layout,
    };
  } catch {
    return { ...DEFAULT_NODE_PREFS };
  }
}

export function loadNodePrefs(): NodeViewPrefs {
  try {
    return parseNodePrefs(localStorage.getItem(NODE_PREFS_STORAGE_KEY));
  } catch {
    return { ...DEFAULT_NODE_PREFS };
  }
}

export function saveNodePrefs(prefs: NodeViewPrefs): void {
  try {
    localStorage.setItem(NODE_PREFS_STORAGE_KEY, JSON.stringify(prefs));
  } catch {
    // ignore storage failures
  }
}

export function parseUrlBatchPrefs(raw: string | null): UrlBatchPrefs {
  if (!raw) return { ...DEFAULT_URL_BATCH_PREFS };
  try {
    const parsed: unknown = JSON.parse(raw);
    if (!parsed || typeof parsed !== "object" || Array.isArray(parsed)) {
      return { ...DEFAULT_URL_BATCH_PREFS };
    }
    const rec = parsed as Record<string, unknown>;
    const concurrency =
      typeof rec.concurrency === "number" && Number.isFinite(rec.concurrency)
        ? Math.min(8, Math.max(1, Math.round(rec.concurrency)))
        : DEFAULT_URL_BATCH_PREFS.concurrency;
    const timeoutSec =
      typeof rec.timeoutSec === "number" && Number.isFinite(rec.timeoutSec)
        ? Math.min(30, Math.max(3, Math.round(rec.timeoutSec)))
        : DEFAULT_URL_BATCH_PREFS.timeoutSec;
    const retries =
      typeof rec.retries === "number" && Number.isFinite(rec.retries)
        ? Math.min(3, Math.max(0, Math.round(rec.retries)))
        : DEFAULT_URL_BATCH_PREFS.retries;
    return { concurrency, timeoutSec, retries };
  } catch {
    return { ...DEFAULT_URL_BATCH_PREFS };
  }
}

export function loadUrlBatchPrefs(): UrlBatchPrefs {
  try {
    return parseUrlBatchPrefs(localStorage.getItem(URL_BATCH_PREFS_STORAGE_KEY));
  } catch {
    return { ...DEFAULT_URL_BATCH_PREFS };
  }
}

export function saveUrlBatchPrefs(prefs: UrlBatchPrefs): void {
  try {
    localStorage.setItem(URL_BATCH_PREFS_STORAGE_KEY, JSON.stringify(prefs));
  } catch {
    // ignore storage failures
  }
}

/** Matches CSS `repeat(auto-fill, minmax(268px, 1fr))` column count. */
export function computeGridColumns(width: number, minColumnWidth = VIRTUAL_MIN_CARD_WIDTH, gap = VIRTUAL_GAP): number {
  if (!Number.isFinite(width) || width <= 0) return 1;
  return Math.max(1, Math.floor((width + gap) / (minColumnWidth + gap)));
}

export function sliceVirtualRowIndices(
  offsets: number[],
  viewportTop: number,
  viewportBottom: number,
): { start: number; end: number } {
  const rowCount = Math.max(0, offsets.length - 1);
  if (!rowCount) return { start: 0, end: 0 };
  let start = 0;
  while (start < rowCount && offsets[start + 1] < viewportTop) start += 1;
  let end = rowCount;
  while (end > start && offsets[end - 1] > viewportBottom) end -= 1;
  return { start, end };
}