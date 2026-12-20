import type { NodeGroupInfo, NodeInfo } from "./types";

export interface NodeGroupSection {
  key: string;
  name: string;
  nodes: NodeInfo[];
}

export function buildNodeGroupSections(visibleNodes: NodeInfo[], groups: NodeGroupInfo[]): NodeGroupSection[] {
  if (!groups.length) return [];
  const nameById = new Map(groups.map((group) => [group.id, group.name]));
  const buckets = new Map<string, NodeGroupSection>();
  const pushNode = (key: string, name: string, node: NodeInfo) => {
    const existing = buckets.get(key);
    if (existing) existing.nodes.push(node);
    else buckets.set(key, { key, name, nodes: [node] });
  };
  for (const node of visibleNodes) {
    if (node.subid && nameById.has(node.subid)) {
      pushNode(node.subid, nameById.get(node.subid) ?? "未命名订阅", node);
    } else if (node.subid) {
      pushNode("__unknown__", "历史订阅", node);
    } else {
      pushNode("__ungrouped__", "未分组", node);
    }
  }
  const ordered: NodeGroupSection[] = [];
  const seen = new Set<string>();
  for (const group of groups) {
    if (seen.has(group.id)) continue;
    seen.add(group.id);
    const bucket = buckets.get(group.id);
    if (bucket) ordered.push(bucket);
  }
  const unknown = buckets.get("__unknown__");
  if (unknown) ordered.push(unknown);
  const ungrouped = buckets.get("__ungrouped__");
  if (ungrouped) ordered.push(ungrouped);
  return ordered;
}