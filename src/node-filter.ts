import type { DelayResult, NodeGroupInfo, NodeInfo, SortKey } from "./types";
import { getDelayView } from "./utils";

export const NODE_VIEWS_STORAGE_KEY = "v2rayn-node-views";
export const MAX_SAVED_NODE_VIEWS = 12;

export interface ParsedNodeQuery {
  terms: string[];
  delayMin: number | null;
  delayMax: number | null;
  protocol: string | null;
  group: string | null;
  favoriteOnly: boolean;
  port: number | null;
  address: string | null;
}

export interface NodeFilterState {
  query: string;
  protocol: string;
  favoritesOnly: boolean;
  sortBy: SortKey;
}

export interface SavedNodeView extends NodeFilterState {
  id: string;
  name: string;
  createdAt: number;
}

const EMPTY_QUERY: ParsedNodeQuery = {
  terms: [],
  delayMin: null,
  delayMax: null,
  protocol: null,
  group: null,
  favoriteOnly: false,
  port: null,
  address: null,
};

const SORT_LABELS: Record<SortKey, string> = {
  default: "",
  "delay-asc": "延迟↑",
  "delay-desc": "延迟↓",
  name: "名称",
  port: "端口",
};

function parseDelayBound(value: string): number | null {
  const parsed = Number(value);
  if (!Number.isFinite(parsed) || parsed < 0) return null;
  return Math.round(parsed);
}

export function parseNodeQuery(raw: string): ParsedNodeQuery {
  const result: ParsedNodeQuery = { ...EMPTY_QUERY, terms: [] };
  for (const token of raw.trim().split(/\s+/)) {
    if (!token) continue;
    const lower = token.toLowerCase();

    const delayMatch = /^(?:delay|latency)(<=|>=|<|>)(\d+)$/.exec(lower);
    if (delayMatch) {
      const bound = parseDelayBound(delayMatch[2]);
      if (bound !== null) {
        const op = delayMatch[1];
        if (op === "<" || op === "<=") {
          result.delayMax = op === "<" && bound > 0 ? bound - 1 : bound;
        } else {
          result.delayMin = op === ">" ? bound + 1 : bound;
        }
        continue;
      }
    }

    if (lower.startsWith("proto:") || lower.startsWith("protocol:")) {
      const value = lower.slice(lower.indexOf(":") + 1);
      if (value) {
        result.protocol = value;
        continue;
      }
    }

    if (lower.startsWith("group:")) {
      const value = token.slice(6).trim();
      if (value) {
        result.group = value.toLowerCase();
        continue;
      }
    }

    if (lower.startsWith("fav:")) {
      const value = lower.slice(4);
      if (["1", "true", "yes", "on"].includes(value)) {
        result.favoriteOnly = true;
        continue;
      }
    }

    if (lower === "is:fav" || lower === "is:favorite") {
      result.favoriteOnly = true;
      continue;
    }

    if (lower.startsWith("port:")) {
      const value = Number(lower.slice(5));
      if (Number.isInteger(value) && value >= 1 && value <= 65535) {
        result.port = value;
        continue;
      }
    }

    if (lower.startsWith("addr:") || lower.startsWith("host:")) {
      const value = token.slice(lower.indexOf(":") + 1).trim();
      if (value) {
        result.address = value.toLowerCase();
        continue;
      }
    }

    result.terms.push(lower);
  }
  return result;
}

function nodeGroupName(node: NodeInfo, groupNames: Map<string, string>): string {
  if (node.subid && groupNames.has(node.subid)) return groupNames.get(node.subid) ?? "";
  if (node.subid) return "历史订阅";
  return "未分组";
}

export function matchesNodeFilters(
  node: NodeInfo,
  query: ParsedNodeQuery,
  options: {
    favorites: Set<string>;
    protocol: string;
    favoritesOnly: boolean;
    measured: Record<string, DelayResult>;
    nodeGroups: NodeGroupInfo[];
  },
): boolean {
  if (options.favoritesOnly && !options.favorites.has(node.id)) return false;
  const protocol = options.protocol.toLowerCase();
  if (protocol !== "all" && node.protocol.toLowerCase() !== protocol) return false;
  if (query.favoriteOnly && !options.favorites.has(node.id)) return false;
  if (query.protocol && node.protocol.toLowerCase() !== query.protocol) return false;
  if (query.port !== null && node.port !== query.port) return false;
  if (query.address) {
    const haystack = `${node.address} ${node.sni} ${node.transportHost}`.toLowerCase();
    if (!haystack.includes(query.address)) return false;
  }
  if (query.group) {
    const groupNames = new Map(options.nodeGroups.map((group) => [group.id, group.name]));
    if (!nodeGroupName(node, groupNames).toLowerCase().includes(query.group)) return false;
  }
  if (query.delayMin !== null || query.delayMax !== null) {
    const view = getDelayView(node, options.measured[node.id]);
    if (!view.ok || view.delay <= 0) return false;
    if (query.delayMin !== null && view.delay < query.delayMin) return false;
    if (query.delayMax !== null && view.delay > query.delayMax) return false;
  }
  if (query.terms.length > 0) {
    const haystack = `${node.tag} ${node.address} ${node.protocol} ${node.sni} ${node.port}`.toLowerCase();
    if (!query.terms.every((term) => haystack.includes(term))) return false;
  }
  return true;
}

export function filterAndSortNodes(
  nodes: NodeInfo[],
  options: {
    query: string;
    protocol: string;
    favoritesOnly: boolean;
    favorites: Set<string>;
    measured: Record<string, DelayResult>;
    nodeGroups: NodeGroupInfo[];
    sortBy: SortKey;
  },
): NodeInfo[] {
  const parsed = parseNodeQuery(options.query);
  const list = nodes.filter((node) =>
    matchesNodeFilters(node, parsed, {
      favorites: options.favorites,
      protocol: options.protocol,
      favoritesOnly: options.favoritesOnly,
      measured: options.measured,
      nodeGroups: options.nodeGroups,
    }),
  );
  if (options.sortBy === "default") return list;
  return [...list].sort((a, b) => {
    if (options.sortBy === "name") return a.tag.localeCompare(b.tag);
    if (options.sortBy === "port") return a.port - b.port;
    const da = getDelayView(a, options.measured[a.id]);
    const db = getDelayView(b, options.measured[b.id]);
    const va = da.ok && da.delay > 0 ? da.delay : Number.MAX_SAFE_INTEGER;
    const vb = db.ok && db.delay > 0 ? db.delay : Number.MAX_SAFE_INTEGER;
    return options.sortBy === "delay-asc" ? va - vb : vb - va;
  });
}

export function savedViewSignature(state: NodeFilterState): string {
  return JSON.stringify([
    state.query.trim().toLowerCase(),
    state.protocol.toLowerCase(),
    state.favoritesOnly,
    state.sortBy,
  ]);
}

export function suggestSavedViewName(state: NodeFilterState): string {
  const parts: string[] = [];
  const query = state.query.trim();
  if (query) parts.push(query);
  if (state.favoritesOnly) parts.push("收藏");
  if (state.protocol !== "all") parts.push(state.protocol.toUpperCase());
  const sortLabel = SORT_LABELS[state.sortBy];
  if (sortLabel) parts.push(sortLabel);
  return (parts.join(" · ") || "当前视图").slice(0, 42);
}

export function parseSavedNodeViews(raw: string | null): SavedNodeView[] {
  if (!raw) return [];
  try {
    const parsed: unknown = JSON.parse(raw);
    if (!Array.isArray(parsed)) return [];
    const result: SavedNodeView[] = [];
    const seen = new Set<string>();
    for (const item of parsed) {
      if (!item || typeof item !== "object" || Array.isArray(item)) continue;
      const rec = item as Record<string, unknown>;
      if (typeof rec.id !== "string" || !rec.id.trim()) continue;
      if (typeof rec.query !== "string" || typeof rec.protocol !== "string") continue;
      if (typeof rec.favoritesOnly !== "boolean") continue;
      const sortBy = rec.sortBy;
      if (sortBy !== "default" && sortBy !== "delay-asc" && sortBy !== "delay-desc" && sortBy !== "name" && sortBy !== "port") {
        continue;
      }
      const state: NodeFilterState = {
        query: rec.query,
        protocol: rec.protocol,
        favoritesOnly: rec.favoritesOnly,
        sortBy,
      };
      const signature = savedViewSignature(state);
      if (seen.has(signature)) continue;
      seen.add(signature);
      const name = typeof rec.name === "string" && rec.name.trim() ? rec.name.trim().slice(0, 42) : suggestSavedViewName(state);
      result.push({
        id: rec.id,
        name,
        createdAt: typeof rec.createdAt === "number" && Number.isFinite(rec.createdAt) ? rec.createdAt : 0,
        ...state,
      });
      if (result.length >= MAX_SAVED_NODE_VIEWS) break;
    }
    return result;
  } catch {
    return [];
  }
}

export function loadSavedNodeViews(): SavedNodeView[] {
  try {
    return parseSavedNodeViews(localStorage.getItem(NODE_VIEWS_STORAGE_KEY));
  } catch {
    return [];
  }
}

export function saveSavedNodeViews(views: SavedNodeView[]): void {
  try {
    localStorage.setItem(NODE_VIEWS_STORAGE_KEY, JSON.stringify(views.slice(0, MAX_SAVED_NODE_VIEWS)));
  } catch {
    // ignore storage failures
  }
}

export function upsertSavedNodeView(views: SavedNodeView[], state: NodeFilterState, now = Date.now()): SavedNodeView[] {
  const signature = savedViewSignature(state);
  const existing = views.find((item) => savedViewSignature(item) === signature);
  if (existing) {
    return [existing, ...views.filter((item) => item.id !== existing.id)];
  }
  const next: SavedNodeView = {
    id: `view-${now}-${Math.random().toString(36).slice(2, 7)}`,
    name: suggestSavedViewName(state),
    createdAt: now,
    ...state,
  };
  return [next, ...views].slice(0, MAX_SAVED_NODE_VIEWS);
}