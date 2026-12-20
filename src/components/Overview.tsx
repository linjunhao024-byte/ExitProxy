import { useState } from "react";
import { ArrowLeftRight, ChevronDown, Loader2, Power, Zap } from "lucide-react";
import type { Dashboard, DelayView, NodeInfo } from "../types";
import {
  delayClass,
  delayLabel,
  delaySourceLabel,
  networkLabel,
  protocolLabel,
  securityLabel,
  sysProxyLabel,
} from "../utils";

interface OverviewProps {
  dashboard: Dashboard;
  activeNode: NodeInfo | null;
  activeDelay: DelayView;
  fastest: { node: NodeInfo; delay: number } | null;
  testedCount: number;
  protocolCount: number;
  testingActive: boolean;
  onTestActive: () => void;
  onSwitchEntry: () => void;
  onLaunchV2rayN: () => void;
}

export default function Overview({
  dashboard,
  activeNode,
  activeDelay,
  fastest,
  testedCount,
  protocolCount,
  testingActive,
  onTestActive,
  onSwitchEntry,
  onLaunchV2rayN,
}: OverviewProps) {
  const [statsOpen, setStatsOpen] = useState(false);
  const tunText = dashboard.tunConfigured
    ? dashboard.tunActive
      ? "已开启"
      : "配置开 / 未检测"
    : "未启用";

  const coverage = dashboard.nodes.length > 0 ? Math.round((testedCount / dashboard.nodes.length) * 100) : 0;
  const pendingCount = Math.max(0, dashboard.nodes.length - testedCount);

  return (
    <section className="overview-grid" aria-label="运行概览">
      <article className={`hero-card ${dashboard.proxyListening ? "" : "is-offline"}`}>
        <div className="hero-head">
          <span className="eyebrow">当前活动节点</span>
          <span className={`status-pill ${dashboard.proxyListening ? "is-ok" : "is-err"}`}>
            <span className="dot" />
            {dashboard.proxyListening ? "代理监听中" : "代理未监听"}
          </span>
        </div>

        {dashboard.activeName && activeNode ? (
          <>
            <div className="hero-main">
              <div className="hero-copy">
                <h2 className="hero-title">{dashboard.activeName}</h2>
                <p className="hero-endpoint">{dashboard.activeEndpoint}</p>
                <div className="hero-chips">
                  <span className="tag">{protocolLabel(activeNode.protocol)}</span>
                  <span className="tag">{networkLabel(activeNode.network)}</span>
                  <span className="tag">{securityLabel(activeNode.security)}</span>
                  {activeNode.flow && <span className="tag">{activeNode.flow === "xtls-rprx-vision" ? "Vision" : activeNode.flow}</span>}
                  {dashboard.routingName && <span className="tag tag-quiet">{dashboard.routingName}</span>}
                </div>
              </div>
              <div className="hero-latency">
                <span className="hero-latency-label">{activeDelay.source === "live" ? "实测延迟" : "延迟"}</span>
                <span className={`hero-latency-value ${delayClass(activeDelay)}`}>
                  {activeDelay.ok ? (
                    <>
                      {activeDelay.delay}
                      <small>ms</small>
                    </>
                  ) : (
                    delayLabel(activeDelay)
                  )}
                </span>
                <span className="hero-latency-source">{delaySourceLabel(activeDelay)}</span>
              </div>
            </div>

            <div className="hero-foot">
              <div className="hero-actions">
                <button
                  type="button"
                  className="btn btn-secondary btn-sm"
                  onClick={onSwitchEntry}
                  title="打开快捷面板搜索并切换节点"
                >
                  <ArrowLeftRight size={15} aria-hidden="true" />
                  切换节点
                </button>
                <button
                  type="button"
                  className="btn btn-secondary btn-sm"
                  onClick={onTestActive}
                  disabled={testingActive}
                >
                  {testingActive ? (
                    <Loader2 size={15} className="btn-spin" aria-hidden="true" />
                  ) : (
                    <Zap size={15} aria-hidden="true" />
                  )}
                  {testingActive ? "测速中…" : "测速当前"}
                </button>
                {!dashboard.v2raynRunning && (
                  <button type="button" className="btn btn-secondary btn-sm" onClick={onLaunchV2rayN}>
                    <Power size={15} aria-hidden="true" />
                    启动 v2rayN
                  </button>
                )}
              </div>
              {!dashboard.runtimeMatches && (
                <span className="hero-warning">运行配置尚未同步，重启 v2rayN 服务后生效</span>
              )}
            </div>
          </>
        ) : (
          <div className="hero-empty">
            <h2>尚未选择活动节点</h2>
            <p>在 v2rayN 里选中一个节点并启动服务后，这里会显示当前连接信息。</p>
            <button type="button" className="btn btn-primary btn-sm" onClick={onSwitchEntry}>
              <ArrowLeftRight size={15} aria-hidden="true" />
              打开快捷切换
            </button>
          </div>
        )}

        <p className="hero-note">只读读取 v2rayN 配置，不会修改你的代理设置</p>
      </article>

      <button
        type="button"
        className="overview-stats-toggle"
        onClick={() => setStatsOpen((prev) => !prev)}
        aria-expanded={statsOpen}
        aria-controls="overview-stats"
      >
        <span>统计与运行环境（4 项）</span>
        <ChevronDown size={16} className={statsOpen ? "is-rotated" : ""} aria-hidden="true" />
      </button>

      <div id="overview-stats" className={`overview-side ${statsOpen ? "is-open" : ""}`}>
        <article className="stat-card">
          <span className="stat-label">节点总数</span>
          <div className="stat-number">
            {dashboard.nodes.length}
            <span className="stat-unit">个</span>
          </div>
          <span className="stat-detail">
            {protocolCount} 种协议 · {pendingCount > 0 ? `${pendingCount} 个待测速` : "已全部测速"}
          </span>
        </article>

        <article className="stat-card">
          <span className="stat-label">最低延迟</span>
          <div className="stat-number">
            {fastest ? (
              <>
                {fastest.delay}
                <span className="stat-unit">ms</span>
              </>
            ) : (
              "—"
            )}
          </div>
          <span className="stat-detail truncate" title={fastest?.node.tag}>
            {fastest ? fastest.node.tag : "尚无可用测速数据"}
          </span>
        </article>

        <article className="stat-card">
          <span className="stat-label">测速覆盖</span>
          <div className="stat-number">
            {testedCount}
            <span className="stat-unit">/ {dashboard.nodes.length}</span>
          </div>
          <span className="stat-detail">
            {dashboard.nodes.length > 0 ? `已有测速数据 ${coverage}%` : "等待节点数据"}
          </span>
        </article>

        <article className="stat-card stat-card-env">
          <span className="stat-label">运行环境</span>
          <div className="env-list">
            <div className="env-row">
              <span className={`dot ${dashboard.proxyListening ? "dot-ok" : "dot-err"}`} />
              <span className="env-name">本地代理</span>
              <strong className="env-value">:{dashboard.proxyPort}</strong>
            </div>
            <div className="env-row">
              <span
                className={`dot ${
                  dashboard.tunConfigured ? (dashboard.tunActive ? "dot-ok" : "dot-warn") : "dot-idle"
                }`}
              />
              <span className="env-name">TUN</span>
              <strong className="env-value">{tunText}</strong>
            </div>
            <div className="env-row">
              <span className="dot dot-idle" />
              <span className="env-name">系统代理</span>
              <strong className="env-value">{sysProxyLabel(dashboard.sysProxyType)}</strong>
            </div>
          </div>
        </article>
      </div>
    </section>
  );
}