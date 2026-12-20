import { memo } from "react";
import { Loader2, Star, Zap } from "lucide-react";
import LatencyChart from "./LatencyChart";
import type { DelayPoint, DelayView, NodeInfo } from "../types";
import {
  delayClass,
  delayLabel,
  flowLabel,
  networkLabel,
  protocolLabel,
  securityLabel,
} from "../utils";

interface NodeCardProps {
  node: NodeInfo;
  active: boolean;
  delay: DelayView;
  history: DelayPoint[];
  testing: boolean;
  favorite: boolean;
  selected: boolean;
  onOpen: () => void;
  onTest: () => void;
  onToggleFavorite: () => void;
  onToggleSelect: () => void;
}

function sourceLabel(view: DelayView): string {
  if (view.source === "live") return "实测";
  if (view.source === "cached") return "缓存";
  if (view.source === "failed") return "测速失败";
  return "未测速";
}

function sourceTitle(view: DelayView): string | undefined {
  if (view.source === "live") return "刚刚通过独立核心实测的延迟";
  if (view.source === "cached") return "来自 v2rayN 延迟缓存";
  if (view.source === "failed") return view.error;
  return "尚无测速数据";
}

function NodeCard({
  node,
  active,
  delay,
  history,
  testing,
  favorite,
  selected,
  onOpen,
  onTest,
  onToggleFavorite,
  onToggleSelect,
}: NodeCardProps) {
  const tag = node.tag || "未命名节点";

  return (
    <article
      className={`node-card ${active ? "is-active" : ""} ${selected ? "is-selected" : ""} ${
        delay.source === "failed" ? "is-error" : ""
      }`}
    >
      <header className="node-head">
        <div className="node-head-left">
          <input
            type="checkbox"
            className="node-select-check"
            checked={selected}
            onChange={onToggleSelect}
            aria-label={selected ? `取消选择 ${tag}` : `选择 ${tag}`}
          />
          <span className={`protocol-badge proto-${node.protocol.toLowerCase()}`}>
            {protocolLabel(node.protocol)}
          </span>
        </div>
        <div className="node-head-right">
          <button
            type="button"
            className={`favorite-btn ${favorite ? "is-on" : ""}`}
            onClick={onToggleFavorite}
            aria-label={favorite ? `取消收藏 ${tag}` : `收藏 ${tag}`}
            aria-pressed={favorite}
            title={favorite ? "取消收藏" : "收藏节点"}
          >
            <Star size={14} fill={favorite ? "currentColor" : "none"} aria-hidden="true" />
          </button>
          {active && (
            <span className="active-chip">
              <span className="dot dot-ok" aria-hidden="true" />
              当前
            </span>
          )}
          <span className={`delay-pill ${delayClass(delay)}`} title={delay.error}>
            {delayLabel(delay)}
          </span>
        </div>
      </header>

      <div className="node-body">
        <h3 className="node-title">
          <button
            type="button"
            className="node-title-btn"
            onClick={onOpen}
            title={tag}
            aria-label={`查看节点 ${tag} 详情`}
          >
            {tag}
          </button>
        </h3>
        <p className="node-endpoint" title={`${node.address}:${node.port}`}>
          {node.address}:{node.port}
        </p>
      </div>

      <div className="node-tags">
        <span className="mini-tag">{networkLabel(node.network)}</span>
        <span className="mini-tag">{securityLabel(node.security)}</span>
        {node.flow && <span className="mini-tag">{flowLabel(node.flow)}</span>}
        {node.sni && (
          <span className="mini-tag mini-tag-quiet" title={`SNI: ${node.sni}`}>
            {node.sni}
          </span>
        )}
      </div>

      <footer className="node-footer">
        <span
          className={`delay-source ${delay.source === "failed" ? "is-error" : ""}`}
          title={sourceTitle(delay)}
        >
          {sourceLabel(delay)}
        </span>
        <div className="node-footer-right">
          {history.length >= 2 && (
            <span className="node-mini-chart">
              <LatencyChart points={history.slice(-16)} width={58} height={20} compact />
            </span>
          )}
          <button
            type="button"
            className="btn btn-ghost btn-xs"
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
            <span>{testing ? "测速中" : "测速"}</span>
          </button>
        </div>
      </footer>
    </article>
  );
}

function areNodeCardPropsEqual(prev: NodeCardProps, next: NodeCardProps): boolean {
  return (
    prev.node === next.node &&
    prev.active === next.active &&
    prev.delay.delay === next.delay.delay &&
    prev.delay.ok === next.delay.ok &&
    prev.delay.source === next.delay.source &&
    prev.delay.error === next.delay.error &&
    prev.history === next.history &&
    prev.testing === next.testing &&
    prev.favorite === next.favorite &&
    prev.selected === next.selected
  );
}

export default memo(NodeCard, areNodeCardPropsEqual);