import { useEffect, useMemo, useRef, useState, type CSSProperties, type ReactNode } from "react";
import type { NodeInfo } from "../types";
import {
  VIRTUAL_GAP,
  VIRTUAL_MIN_CARD_WIDTH,
  VIRTUAL_NODE_THRESHOLD,
  VIRTUAL_ROW_ESTIMATE,
  computeGridColumns,
  sliceVirtualRowIndices,
} from "../node-prefs";

const OVERSCAN_PX = 420;

interface VirtualNodeGridProps {
  nodes: NodeInfo[];
  renderNode: (node: NodeInfo) => ReactNode;
}

export default function VirtualNodeGrid({ nodes, renderNode }: VirtualNodeGridProps) {
  if (nodes.length < VIRTUAL_NODE_THRESHOLD) {
    return <div className="node-grid">{nodes.map((node) => renderNode(node))}</div>;
  }
  return <VirtualGrid nodes={nodes} renderNode={renderNode} />;
}

function VirtualGrid({ nodes, renderNode }: VirtualNodeGridProps) {
  const containerRef = useRef<HTMLDivElement | null>(null);
  const [width, setWidth] = useState(0);
  const [viewport, setViewport] = useState(() => ({
    top: -OVERSCAN_PX,
    bottom: (typeof window === "undefined" ? 900 : window.innerHeight) + OVERSCAN_PX,
  }));
  const cols = useMemo(() => (width > 0 ? computeGridColumns(width, VIRTUAL_MIN_CARD_WIDTH, VIRTUAL_GAP) : 1), [width]);
  const rowCount = Math.max(1, Math.ceil(nodes.length / cols));
  const layoutKey = `${cols}:${rowCount}`;
  const layoutKeyRef = useRef("");
  const [rowHeights, setRowHeights] = useState<number[]>(() => Array.from({ length: rowCount }, () => VIRTUAL_ROW_ESTIMATE));

  useEffect(() => {
    if (layoutKeyRef.current === layoutKey) return;
    layoutKeyRef.current = layoutKey;
    setRowHeights(Array.from({ length: rowCount }, () => VIRTUAL_ROW_ESTIMATE));
  }, [layoutKey, rowCount]);

  useEffect(() => {
    const el = containerRef.current;
    if (!el) return;
    const updateWidth = () => {
      const next = el.getBoundingClientRect().width;
      setWidth((prev) => (Math.abs(prev - next) > 0.5 ? next : prev));
    };
    updateWidth();
    const observer = new ResizeObserver(updateWidth);
    observer.observe(el);
    return () => observer.disconnect();
  }, []);

  const offsets = useMemo(() => {
    const result: number[] = [0];
    for (let row = 0; row < rowCount; row += 1) {
      const height = rowHeights[row] ?? VIRTUAL_ROW_ESTIMATE;
      result.push(result[row] + height + VIRTUAL_GAP);
    }
    return result;
  }, [rowCount, rowHeights]);

  const totalHeight = rowCount > 0 ? Math.max(0, offsets[rowCount] - VIRTUAL_GAP) : 0;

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
  }, [layoutKey]);

  const range = useMemo(
    () => sliceVirtualRowIndices(offsets, viewport.top, viewport.bottom),
    [offsets, viewport.top, viewport.bottom],
  );

  const visibleRows = useMemo(() => {
    const rows: number[] = [];
    for (let row = range.start; row < range.end; row += 1) rows.push(row);
    return rows;
  }, [range.start, range.end]);

  useEffect(() => {
    const el = containerRef.current;
    if (!el) return;
    const measure = () => {
      const elements = Array.from(el.querySelectorAll<HTMLElement>(".virtual-node-row"));
      if (!elements.length) return;
      setRowHeights((prev) => {
        let changed = false;
        const next = [...prev];
        for (const item of elements) {
          const index = Number(item.dataset.rowIndex);
          if (!Number.isInteger(index) || index < 0 || index >= next.length) continue;
          const height = Math.round(item.getBoundingClientRect().height);
          if (height > 0 && Math.abs(next[index] - height) > 1) {
            next[index] = height;
            changed = true;
          }
        }
        return changed ? next : prev;
      });
    };
    measure();
    const observer = new ResizeObserver(measure);
    el.querySelectorAll(".virtual-node-row").forEach((item) => observer.observe(item));
    return () => observer.disconnect();
  }, [range.start, range.end, layoutKey]);

  const gridStyle: CSSProperties = {
    gridTemplateColumns: `repeat(${cols}, minmax(0, 1fr))`,
    columnGap: `var(--s-3)`,
  };

  return (
    <div
      ref={containerRef}
      className="virtual-node-grid"
      style={{ height: `${totalHeight}px` }}
      data-virtual-cols={cols}
      data-virtual-row-count={rowCount}
      data-virtual-total={nodes.length}
    >
      {visibleRows.map((row) => {
        const start = row * cols;
        const slice = nodes.slice(start, Math.min(nodes.length, start + cols));
        return (
          <div
            key={`${layoutKey}:${row}`}
            className="virtual-node-row"
            data-row-index={row}
            style={{ ...gridStyle, transform: `translate3d(0, ${offsets[row]}px, 0)` }}
          >
            {slice.map((node) => renderNode(node))}
          </div>
        );
      })}
    </div>
  );
}