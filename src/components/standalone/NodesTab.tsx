import { Loader2, Pencil, Plus, RefreshCw, Save, Trash2, Zap } from "lucide-react";
import { freshNode, freshSub, formatTime } from "./helpers";
import type { StandaloneController } from "./useStandaloneController";

export default function NodesTab({ c }: { c: StandaloneController }) {
  const view = c.view;
  if (!view) return null;
  const { busy, nodeForm, setNodeForm, subForm, setSubForm, testingNodeId, measured, setActiveNode, saveNode, deleteNode, testNode, saveSubscription, deleteSubscription, updateSubscription, updateAllSubscriptions } = c;
  return (
    <>
            <>
              <section className="core-card">
                <div className="route-list-head">
                  <strong>订阅管理</strong>
                  <span>{view.subscriptions.length} 个订阅</span>
                  <div className="core-inline-actions">
                    <button type="button" className="btn btn-secondary btn-sm" onClick={() => void updateAllSubscriptions()} disabled={Boolean(busy) || !view.subscriptions.some((s) => s.enabled)}>
                      <RefreshCw size={14} aria-hidden="true" />
                      全部更新
                    </button>
                    <button type="button" className="btn btn-primary btn-sm" onClick={() => setSubForm(freshSub())} disabled={Boolean(busy)}>
                      <Plus size={14} aria-hidden="true" />
                      添加订阅
                    </button>
                  </div>
                </div>

                {subForm && (
                  <div className="route-edit core-edit-box">
                    <div className="route-edit-grid core-grid-3">
                      <label className="route-field">
                        <span>订阅名称</span>
                        <input className="route-input" value={subForm.remarks} onChange={(e) => setSubForm({ ...subForm, remarks: e.target.value })} placeholder="例如：机场订阅" />
                      </label>
                      <label className="route-field">
                        <span>自动更新间隔（小时，0=仅手动）</span>
                        <input className="route-input" type="number" min={0} value={subForm.autoUpdateIntervalHours} onChange={(e) => setSubForm({ ...subForm, autoUpdateIntervalHours: Math.max(0, Number(e.target.value) || 0) })} />
                      </label>
                      <label className="route-field">
                        <span>更新模式</span>
                        <select className="route-input" value={subForm.updateMode || "nodes"} onChange={(e) => setSubForm({ ...subForm, updateMode: e.target.value })}>
                          <option value="nodes">仅节点（分享链接 / 只取 proxies）</option>
                          <option value="full">完整 Clash YAML（节点+策略组+规则+规则提供者）</option>
                        </select>
                      </label>
                    </div>
                    <label className="route-field">
                      <span>订阅 URL</span>
                      <input className="route-input" value={subForm.url} onChange={(e) => setSubForm({ ...subForm, url: e.target.value })} placeholder="https://example.com/subscribe?token=..." />
                    </label>
                    <div className="core-check-row">
                      <label className="route-field-check">
                        <input type="checkbox" checked={subForm.enabled} onChange={(e) => setSubForm({ ...subForm, enabled: e.target.checked })} />
                        <span>启用订阅</span>
                      </label>
                      <label className="route-field-check">
                        <input type="checkbox" checked={subForm.viaProxy} onChange={(e) => setSubForm({ ...subForm, viaProxy: e.target.checked })} />
                        <span>通过本地代理拉取（不可用时自动直连）</span>
                      </label>
                    </div>
                    <div className="core-edit-actions">
                      <button type="button" className="btn btn-ghost btn-sm" onClick={() => setSubForm(null)}>
                        取消
                      </button>
                      <button type="button" className="btn btn-primary btn-sm" onClick={() => void saveSubscription()} disabled={Boolean(busy)}>
                        <Save size={14} aria-hidden="true" />
                        保存订阅
                      </button>
                    </div>
                  </div>
                )}

                {view.subscriptions.length === 0 ? (
                  <p className="core-empty">还没有订阅。可以添加机场订阅链接，保存后点击“更新”获取节点；也可以直接用分享链接在下方新增节点。</p>
                ) : (
                  <ul className="core-list">
                    {view.subscriptions.map((sub) => (
                      <li key={sub.id} className="core-list-item">
                        <div className="core-list-main">
                          <div className="core-list-title">
                            <strong>{sub.remarks || "未命名订阅"}</strong>
                            <span className={`mini-tag ${sub.enabled ? "core-tag-ok" : "mini-tag-quiet"}`}>{sub.enabled ? "启用" : "禁用"}</span>
                            <span className="mini-tag mini-tag-quiet">{sub.nodeCount} 个节点</span>
                            {sub.updateMode === "full" && <span className="mini-tag core-tag-ok">完整 Clash 订阅</span>}
                          </div>
                          <p className="core-list-url" title={sub.url}>{sub.url}</p>
                          <div className="core-list-meta">
                            <span>上次更新：{formatTime(sub.updatedAt)}</span>
                            {sub.autoUpdateIntervalHours > 0 && <span>自动更新：每 {sub.autoUpdateIntervalHours} 小时</span>}
                            {sub.lastError && <span className="core-text-bad">最近错误：{sub.lastError}</span>}
                          </div>
                        </div>
                        <div className="route-actions">
                          <button type="button" className="btn btn-secondary btn-xs" onClick={() => void updateSubscription(sub)} disabled={Boolean(busy) || !sub.enabled}>
                            更新
                          </button>
                          <button type="button" className="btn btn-ghost btn-icon btn-xs" onClick={() => setSubForm({ ...sub })} title="编辑订阅" aria-label="编辑订阅">
                            <Pencil size={14} aria-hidden="true" />
                          </button>
                          <button type="button" className="btn btn-ghost btn-icon btn-xs" onClick={() => void deleteSubscription(sub)} title="删除订阅" aria-label="删除订阅">
                            <Trash2 size={14} aria-hidden="true" />
                          </button>
                        </div>
                      </li>
                    ))}
                  </ul>
                )}
              </section>

              <section className="core-card">
                <div className="route-list-head">
                  <strong>节点列表</strong>
                  <span>{view.nodes.length} 个节点 · 当前：{view.activeNodeName || "未选择"}</span>
                  <div className="core-inline-actions">
                    <button type="button" className="btn btn-primary btn-sm" onClick={() => setNodeForm(freshNode())} disabled={Boolean(busy)}>
                      <Plus size={14} aria-hidden="true" />
                      添加节点
                    </button>
                  </div>
                </div>

                {nodeForm && (
                  <div className="route-edit core-edit-box">
                    <div className="route-edit-grid route-edit-grid-2">
                      <label className="route-field">
                        <span>备注</span>
                        <input className="route-input" value={nodeForm.remarks} onChange={(e) => setNodeForm({ ...nodeForm, remarks: e.target.value })} placeholder="节点名称" />
                      </label>
                      <label className="route-field">
                        <span>协议</span>
                        <select className="route-input" value={nodeForm.protocol} onChange={(e) => setNodeForm({ ...nodeForm, protocol: e.target.value })}>
                          <option value="vless">VLESS</option>
                          <option value="vmess">VMess</option>
                          <option value="trojan">Trojan</option>
                          <option value="shadowsocks">Shadowsocks</option>
                          <option value="hysteria2">Hysteria2</option>
                          <option value="tuic">TUIC v5</option>
                          <option value="anytls">AnyTLS</option>
                        </select>
                      </label>
                    </div>
                    <div className="route-edit-grid core-grid-3">
                      <label className="route-field">
                        <span>地址</span>
                        <input className="route-input" value={nodeForm.address} onChange={(e) => setNodeForm({ ...nodeForm, address: e.target.value })} placeholder="example.com 或 IP" />
                      </label>
                      <label className="route-field">
                        <span>端口</span>
                        <input className="route-input" type="number" min={1} max={65535} value={nodeForm.port} onChange={(e) => setNodeForm({ ...nodeForm, port: Number(e.target.value) || 0 })} />
                      </label>
                      <label className="route-field route-field-wide">
                        <span>{nodeForm.protocol === "tuic" ? "UUID" : nodeForm.protocol === "shadowsocks" || nodeForm.protocol === "hysteria2" || nodeForm.protocol === "anytls" ? "密码" : "UUID / 密码"}</span>
                        <input className="route-input" value={nodeForm.secret} onChange={(e) => setNodeForm({ ...nodeForm, secret: e.target.value })} placeholder="凭证" />
                      </label>
                    </div>
                    {nodeForm.protocol === "shadowsocks" ? (
                      <label className="route-field">
                        <span>加密方式</span>
                        <input className="route-input" value={nodeForm.ssMethod} onChange={(e) => setNodeForm({ ...nodeForm, ssMethod: e.target.value })} placeholder="aes-128-gcm / chacha20-ietf-poly1305" />
                      </label>
                    ) : nodeForm.protocol === "hysteria2" ? (
                      <>
                        <div className="route-edit-grid core-grid-3">
                          <label className="route-field">
                            <span>SNI</span>
                            <input className="route-input" value={nodeForm.sni} onChange={(e) => setNodeForm({ ...nodeForm, sni: e.target.value })} placeholder="hy2.example.com" />
                          </label>
                          <label className="route-field">
                            <span>混淆类型（obfs）</span>
                            <select className="route-input" value={nodeForm.obfsType} onChange={(e) => setNodeForm({ ...nodeForm, obfsType: e.target.value })}>
                              <option value="">不启用</option>
                              <option value="salamander">salamander</option>
                            </select>
                          </label>
                          <label className="route-field">
                            <span>混淆密码</span>
                            <input className="route-input" value={nodeForm.obfsPassword} onChange={(e) => setNodeForm({ ...nodeForm, obfsPassword: e.target.value })} placeholder="salamander 密码" />
                          </label>
                        </div>
                        <div className="route-edit-grid route-edit-grid-2">
                          <label className="route-field">
                            <span>ALPN（逗号分隔）</span>
                            <input className="route-input" value={nodeForm.alpn} onChange={(e) => setNodeForm({ ...nodeForm, alpn: e.target.value })} placeholder="h3" />
                          </label>
                          <label className="route-field-check">
                            <input type="checkbox" checked={nodeForm.allowInsecure} onChange={(e) => setNodeForm({ ...nodeForm, allowInsecure: e.target.checked })} />
                            <span>跳过 TLS 证书校验（AllowInsecure）</span>
                          </label>
                        </div>
                      </>
                    ) : nodeForm.protocol === "tuic" ? (
                      <>
                        <div className="route-edit-grid core-grid-3">
                          <label className="route-field">
                            <span>TUIC 密码</span>
                            <input className="route-input" value={nodeForm.tuicPassword} onChange={(e) => setNodeForm({ ...nodeForm, tuicPassword: e.target.value })} placeholder="TUIC v5 password" />
                          </label>
                          <label className="route-field">
                            <span>SNI</span>
                            <input className="route-input" value={nodeForm.sni} onChange={(e) => setNodeForm({ ...nodeForm, sni: e.target.value })} placeholder="tuic.example.com" />
                          </label>
                          <label className="route-field">
                            <span>ALPN（逗号分隔）</span>
                            <input className="route-input" value={nodeForm.alpn} onChange={(e) => setNodeForm({ ...nodeForm, alpn: e.target.value })} placeholder="h3" />
                          </label>
                        </div>
                        <div className="core-check-row">
                          <label className="route-field-check">
                            <input type="checkbox" checked={nodeForm.allowInsecure} onChange={(e) => setNodeForm({ ...nodeForm, allowInsecure: e.target.checked })} />
                            <span>跳过 TLS 证书校验（AllowInsecure）</span>
                          </label>
                        </div>
                      </>
                    ) : nodeForm.protocol === "anytls" ? (
                      <>
                        <div className="route-edit-grid core-grid-3">
                          <label className="route-field">
                            <span>SNI</span>
                            <input className="route-input" value={nodeForm.sni} onChange={(e) => setNodeForm({ ...nodeForm, sni: e.target.value })} placeholder="anytls.example.com" />
                          </label>
                          <label className="route-field">
                            <span>Fingerprint</span>
                            <input className="route-input" value={nodeForm.fingerprint} onChange={(e) => setNodeForm({ ...nodeForm, fingerprint: e.target.value })} placeholder="chrome" />
                          </label>
                          <label className="route-field">
                            <span>ALPN（逗号分隔）</span>
                            <input className="route-input" value={nodeForm.alpn} onChange={(e) => setNodeForm({ ...nodeForm, alpn: e.target.value })} placeholder="h2,http/1.1" />
                          </label>
                        </div>
                        <div className="core-check-row">
                          <label className="route-field-check">
                            <input type="checkbox" checked={nodeForm.allowInsecure} onChange={(e) => setNodeForm({ ...nodeForm, allowInsecure: e.target.checked })} />
                            <span>跳过 TLS 证书校验（AllowInsecure）</span>
                          </label>
                        </div>
                      </>
                    ) : (
                      <>
                        <div className="route-edit-grid core-grid-3">
                          <label className="route-field">
                            <span>传输方式</span>
                            <select className="route-input" value={nodeForm.network} onChange={(e) => setNodeForm({ ...nodeForm, network: e.target.value })}>
                              <option value="raw">raw / tcp</option>
                              <option value="ws">WebSocket</option>
                              <option value="grpc">gRPC</option>
                              <option value="httpupgrade">HTTPUpgrade</option>
                              <option value="http">HTTP</option>
                            </select>
                          </label>
                          <label className="route-field">
                            <span>传输安全</span>
                            <select className="route-input" value={nodeForm.security} onChange={(e) => setNodeForm({ ...nodeForm, security: e.target.value })}>
                              <option value="none">none</option>
                              <option value="tls">TLS</option>
                              <option value="reality">Reality</option>
                            </select>
                          </label>
                          <label className="route-field">
                            <span>SNI</span>
                            <input className="route-input" value={nodeForm.sni} onChange={(e) => setNodeForm({ ...nodeForm, sni: e.target.value })} placeholder="www.example.com" />
                          </label>
                        </div>
                        <div className="route-edit-grid core-grid-3">
                          <label className="route-field">
                            <span>Fingerprint</span>
                            <input className="route-input" value={nodeForm.fingerprint} onChange={(e) => setNodeForm({ ...nodeForm, fingerprint: e.target.value })} placeholder="chrome" />
                          </label>
                          {nodeForm.security === "reality" ? (
                            <>
                              <label className="route-field route-field-wide">
                                <span>Public Key</span>
                                <input className="route-input" value={nodeForm.publicKey} onChange={(e) => setNodeForm({ ...nodeForm, publicKey: e.target.value })} />
                              </label>
                              <label className="route-field">
                                <span>Short ID</span>
                                <input className="route-input" value={nodeForm.shortId} onChange={(e) => setNodeForm({ ...nodeForm, shortId: e.target.value })} />
                              </label>
                            </>
                          ) : (
                            <label className="route-field">
                              <span>ALPN（逗号分隔）</span>
                              <input className="route-input" value={nodeForm.alpn} onChange={(e) => setNodeForm({ ...nodeForm, alpn: e.target.value })} placeholder="h2,http/1.1" />
                            </label>
                          )}
                          {nodeForm.protocol === "vless" && (
                            <label className="route-field">
                              <span>Flow</span>
                              <input className="route-input" value={nodeForm.flow} onChange={(e) => setNodeForm({ ...nodeForm, flow: e.target.value })} placeholder="xtls-rprx-vision" />
                            </label>
                          )}
                          {nodeForm.protocol === "vmess" && (
                            <label className="route-field">
                              <span>VMess 加密</span>
                              <input className="route-input" value={nodeForm.vmessSecurity} onChange={(e) => setNodeForm({ ...nodeForm, vmessSecurity: e.target.value })} placeholder="auto" />
                            </label>
                          )}
                        </div>
                        {nodeForm.network !== "raw" && nodeForm.network !== "grpc" && (
                          <div className="route-edit-grid route-edit-grid-2">
                            <label className="route-field">
                              <span>Host</span>
                              <input className="route-input" value={nodeForm.transportHost} onChange={(e) => setNodeForm({ ...nodeForm, transportHost: e.target.value })} />
                            </label>
                            <label className="route-field">
                              <span>Path</span>
                              <input className="route-input" value={nodeForm.transportPath} onChange={(e) => setNodeForm({ ...nodeForm, transportPath: e.target.value })} placeholder="/" />
                            </label>
                          </div>
                        )}
                        {nodeForm.network === "grpc" && (
                          <label className="route-field">
                            <span>gRPC Service Name</span>
                            <input className="route-input" value={nodeForm.transportPath} onChange={(e) => setNodeForm({ ...nodeForm, transportPath: e.target.value })} />
                          </label>
                        )}
                        <div className="core-check-row">
                          <label className="route-field-check">
                            <input type="checkbox" checked={nodeForm.allowInsecure} onChange={(e) => setNodeForm({ ...nodeForm, allowInsecure: e.target.checked })} />
                            <span>跳过 TLS 证书校验（AllowInsecure）</span>
                          </label>
                        </div>
                      </>
                    )}
                    <div className="core-edit-actions">
                      <button type="button" className="btn btn-ghost btn-sm" onClick={() => setNodeForm(null)}>
                        取消
                      </button>
                      <button type="button" className="btn btn-primary btn-sm" onClick={() => void saveNode()} disabled={Boolean(busy)}>
                        <Save size={14} aria-hidden="true" />
                        保存节点
                      </button>
                    </div>
                  </div>
                )}

                {view.nodes.length === 0 ? (
                  <p className="core-empty">暂无节点。请从订阅更新，或点击“添加节点”手动填写。</p>
                ) : (
                  <ul className="core-list">
                    {view.nodes.map((node) => {
                      const active = node.id === view.activeNodeId;
                      const measuredNode = measured[node.id];
                      return (
                        <li key={node.id} className={`core-list-item ${active ? "is-active" : ""}`}>
                          <div className="core-list-main">
                            <div className="core-list-title">
                              <strong>{node.remarks || node.address}</strong>
                              {active && <span className="mini-tag core-tag-ok">当前节点</span>}
                              <span className="mini-tag mini-tag-quiet">{node.protocol.toUpperCase()}</span>
                              <span className="route-chip mono">{node.address}:{node.port}</span>
                              {measuredNode && (
                                <span className={`mini-tag ${measuredNode.ok ? "core-tag-ok" : "core-tag-bad"}`}>
                                  {measuredNode.ok ? `${measuredNode.delay} ms` : "测速失败"}
                                </span>
                              )}
                            </div>
                            <div className="core-list-meta">
                              <span>{node.network || "raw"} / {node.security || "none"}</span>
                              {node.sni && <span>SNI：{node.sni}</span>}
                              {node.subId && <span>订阅导入</span>}
                            </div>
                          </div>
                          <div className="route-actions">
                            <button type="button" className="btn btn-secondary btn-xs" onClick={() => void setActiveNode(node)} disabled={Boolean(busy) || active || view.profile === "takeover"}>
                              使用
                            </button>
                            <button type="button" className="btn btn-secondary btn-xs" onClick={() => void testNode(node)} disabled={Boolean(busy) || testingNodeId !== null}>
                              {testingNodeId === node.id ? <Loader2 size={13} className="btn-spin" aria-hidden="true" /> : <Zap size={13} aria-hidden="true" />}
                              测速
                            </button>
                            <button type="button" className="btn btn-ghost btn-icon btn-xs" onClick={() => setNodeForm({ ...node })} title="编辑节点" aria-label="编辑节点">
                              <Pencil size={14} aria-hidden="true" />
                            </button>
                            <button type="button" className="btn btn-ghost btn-icon btn-xs" onClick={() => void deleteNode(node)} title="删除节点" aria-label="删除节点">
                              <Trash2 size={14} aria-hidden="true" />
                            </button>
                          </div>
                        </li>
                      );
                    })}
                  </ul>
                )}
              </section>
            </>
    </>
  );
}
