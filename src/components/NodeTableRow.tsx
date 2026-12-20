import { memo } from "react";
import { Loader2, Star, Zap } from "lucide-react";
import type { DelayView, NodeInfo } from "../types";
import { delayClass, delayLabel, protocolLabel } from "../utils";

interface NodeTableRowProps {
  node: NodeInfo;
  active: boolean;
  delay: DelayView;
  testing: boolean;
  favorite: boolean;
  selected: boolean;
  onOpen: () => void;
  onTest: () => void;
  onToggleFavorite: () => void;
  onToggleSelect: () => void;
}

export function NodeTableHeader() {
  return (
    <div className="node-table-head" role="row">
      <span role="columnheader" aria-label="选择" />
      <span role="columnheader">节点</span>
      <span role="columnheader" className="is-num">延迟</span>
      <span role="columnheader" className="col-active">状态</span>
      <span role="columnheader" className="col-favorite">收藏</span>
      <span role="columnheader" className="is-num">测速</span>
    </div>
  );
}

function NodeTableRow({
  node,
  active,
  delay,
  testing,
  favorite,
  selected,
  onOpen,
  onTest,
  onToggleFavorite,
  onToggleSelect,
}: NodeTableRowProps) {
  const tag = node.tag || "未命名节点";
  const rowClass = [
    "node-table-row",
    active ? "is-active" : "",
    selected ? "is-selected" : "",
    delay.source === "failed" ? "is-error" : "",
  ]
    .filter(Boolean)
    .join(" ");

  return (
    <div className={rowClass} role="row">
      <span className="node-table-cell is-check" role="cell">
        <input
          type="checkbox"
          className="node-select-check"
          checked={selected}
          onChange={onToggleSelect}
          aria-label={selected ? `取消选择 ${tag}` : `选择 ${tag}`}
        />
      </span>
      <div className="node-table-name-cell" role="cell">
        <span className="node-table-name-line">
          {active && <span className="dot dot-ok node-table-current-dot" title="当前节点" aria-hidden="true" />}
          <button type="button" className="node-table-name" onClick={onOpen} title={tag} aria-label={`查看节点 ${tag} 详情`}>
            {tag}
          </button>
        </span>
        <span className="node-table-sub">
          <span className={`protocol-badge proto-${node.protocol.toLowerCase()}`}>{protocolLabel(node.protocol)}</span>
          <span className="node-table-endpoint" title={`${node.address}:${node.port}`}>
            {node.address}:{node.port}
          </span>
        </span>
      </div>
      <span className="node-table-cell node-table-delay" role="cell">
        <span className={`delay-pill ${delayClass(delay)}`} title={delay.error}>
          {delayLabel(delay)}
        </span>
      </span>
      <span className="node-table-cell col-active" role="cell">
        {active ? (
          <span className="node-table-current" title="当前节点">
            <span className="dot dot-ok" aria-hidden="true" />
            当前
          </span>
        ) : (
          <span className="node-table-muted">—</span>
        )}
      </span>
      <span className="node-table-cell col-favorite" role="cell">
        <button
          type="button"
          className={`favorite-btn node-table-icon-btn ${favorite ? "is-on" : ""}`}
          onClick={onToggleFavorite}
          aria-label={favorite ? `取消收藏 ${tag}` : `收藏 ${tag}`}
          aria-pressed={favorite}
          title={favorite ? "取消收藏" : "收藏节点"}
        >
          <Star size={14} fill={favorite ? "currentColor" : "none"} aria-hidden="true" />
        </button>
      </span>
      <span className="node-table-cell node-table-action-cell" role="cell">
        <button
          type="button"
          className="btn btn-ghost btn-xs node-table-test"
          onClick={onTest}
          disabled={testing}
          aria-label={testing ? `正在测速 ${tag}` : `测速 ${tag}`}
          title="通过节点对应的独立测速核心实测延迟"
        >
          {testing ? (
            <Loader2 size={13} className="btn-spin" aria-hidden="true" />
          ) : (
            <Zap size={13} aria-hidden="true" />
          )}
          <span className="btn-label">测速</span>
        </button>
      </span>
    </div>
  );
}

function areNodeTableRowPropsEqual(prev: NodeTableRowProps, next: NodeTableRowProps): boolean {
  return (
    prev.node === next.node &&
    prev.active === next.active &&
    prev.delay.delay === next.delay.delay &&
    prev.delay.ok === next.delay.ok &&
    prev.delay.source === next.delay.source &&
    prev.delay.error === next.delay.error &&
    prev.testing === next.testing &&
    prev.favorite === next.favorite &&
    prev.selected === next.selected
  );
}

export default memo(NodeTableRow, areNodeTableRowPropsEqual);