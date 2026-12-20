import { useEffect, useRef, useState, type ReactNode } from "react";
import type { NodeInfo } from "../types";
import { VIRTUAL_NODE_THRESHOLD, VIRTUAL_TABLE_ROW_HEIGHT } from "../node-prefs";

const OVERSCAN_PX = 360;

interface VirtualNodeListProps {
  nodes: NodeInfo[];
  renderRow: (node: NodeInfo) => ReactNode;
}

export default function VirtualNodeList({ nodes, renderRow }: VirtualNodeListProps) {
  if (nodes.length < VIRTUAL_NODE_THRESHOLD) {
    return <div className="node-table">{nodes.map((node) => renderRow(node))}</div>;
  }
  return <VirtualTable nodes={nodes} renderRow={renderRow} />;
}

function VirtualTable({ nodes, renderRow }: VirtualNodeListProps) {
  const containerRef = useRef<HTMLDivElement | null>(null);
  const [viewport, setViewport] = useState(() => ({
    top: -OVERSCAN_PX,
    bottom: (typeof window === "undefined" ? 900 : window.innerHeight) + OVERSCAN_PX,
  }));
  const totalHeight = nodes.length * VIRTUAL_TABLE_ROW_HEIGHT;

  useEffect(() => {
    let raf = 0;
    const updateViewport = () => {
      const el = containerRef.current;
      if (!el) return;
      const rect = el.getBoundingClientRect();
      const top = -rect.top - OVERSCAN_PX;
      const bottom = window.innerHeight - rect.top + OVERSCAN_PX;
      setViewport((prev) =>
        Math.abs(prev.top - top) > 1 || Math.abs(prev.bottom - bottom) > 1 ? { top, bottom } : prev,
      );
    };
    const schedule = () => {
      if (raf) return;
      raf = window.requestAnimationFrame(() => {
        raf = 0;
        updateViewport();
      });
    };
    updateViewport();
    window.addEventListener("scroll", schedule, { passive: true });
    window.addEventListener("resize", schedule);
    return () => {
      if (raf) window.cancelAnimationFrame(raf);
      window.removeEventListener("scroll", schedule);
      window.removeEventListener("resize", schedule);
    };
  }, [nodes.length]);

  const startRow = Math.max(0, Math.floor(Math.max(0, viewport.top) / VIRTUAL_TABLE_ROW_HEIGHT));
  const endRow = Math.min(
    nodes.length,
    Math.ceil(Math.min(totalHeight, Math.max(0, viewport.bottom)) / VIRTUAL_TABLE_ROW_HEIGHT),
  );

  const rows = [];
  for (let index = startRow; index < endRow; index += 1) {
    const node = nodes[index];
    rows.push(
      <div
        key={node.id}
        className="virtual-node-list-row"
        data-row-index={index}
        style={{ transform: `translate3d(0, ${index * VIRTUAL_TABLE_ROW_HEIGHT}px, 0)` }}
      >
        {renderRow(node)}
      </div>,
    );
  }

  return (
    <div
      ref={containerRef}
      className="virtual-node-list node-table"
      style={{ height: `${totalHeight}px` }}
      data-virtual-rows={nodes.length}
      data-virtual-total={nodes.length}
    >
      {rows}
    </div>
  );
}