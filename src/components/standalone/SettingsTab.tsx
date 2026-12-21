import { AlertTriangle, Loader2, Save, ShieldCheck } from "lucide-react";
import type { StandaloneController } from "./useStandaloneController";
import RuntimeSourcesCard from "./RuntimeSourcesCard";

export default function SettingsTab({ c }: { c: StandaloneController }) {
  const view = c.view;
  if (!view) return null;
  const settings = c.settings;
  if (!settings) return null;
  const { busy, setSettings, restartElevated, saveSettings } = c;
  return (
    <>
            <form
              className="core-settings"
              onSubmit={(e) => {
                e.preventDefault();
                void saveSettings();
              }}
            >
              {view.profile === "takeover" && (
                <div className="inline-note is-warn">
                  <AlertTriangle size={16} aria-hidden="true" />
                  <span>正式接管模式下端口 / 内核 / TUN 已锁定。请先回到“概览”回滚到隔离模式后再修改设置。</span>
                </div>
              )}
              <fieldset className="core-fieldset" disabled={view.profile === "takeover" || Boolean(busy)}>
                <section className="core-card">
                  <div className="route-list-head">
                    <strong>内核与入站</strong>
                    <span>隔离模式端口不能使用 10808 / 10814</span>
                  </div>
                  <div className="route-edit-grid route-edit-grid-2">
                    <label className="route-field">
                      <span>内核</span>
                      <select className="route-input" value={settings.core} onChange={(e) => setSettings({ ...settings, core: e.target.value })}>
                        <option value="sing-box">sing-box（主内核，支持 TUN 与正式接管）</option>
                        <option value="xray">Xray（第二适配器，仅本地/系统代理）</option>
                        <option value="mihomo">Mihomo / Clash Meta（融合内核：策略组 / 规则提供者 / Clash API）</option>
                      </select>
                    </label>
                    <label className="route-field">
                      <span>最终出站（未命中规则时）</span>
                      <select className="route-input" value={settings.finalOutbound} onChange={(e) => setSettings({ ...settings, finalOutbound: e.target.value })}>
                        <option value="proxy">代理（proxy）</option>
                        <option value="direct">直连（direct）</option>
                      </select>
                    </label>
                    <label className="route-field">
                      <span>域名解析策略（Xray 使用）</span>
                      <select className="route-input" value={settings.domainStrategy} onChange={(e) => setSettings({ ...settings, domainStrategy: e.target.value })}>
                        <option value="AsIs">AsIs</option>
                        <option value="IPIfNonMatch">IPIfNonMatch</option>
                        <option value="IPOnDemand">IPOnDemand</option>
                      </select>
                    </label>
                    <label className="route-field">
                      <span>Clash API 端口（0=关闭）</span>
                      <input className="route-input" type="number" min={0} max={65535} value={settings.inbound.clashPort} onChange={(e) => setSettings({ ...settings, inbound: { ...settings.inbound, clashPort: Math.max(0, Number(e.target.value) || 0) } })} />
                    </label>
                    <label className="route-field">
                      <span>本地代理混合端口（HTTP/SOCKS）</span>
                      <input className="route-input" type="number" min={1} max={65535} value={settings.inbound.proxyPort} onChange={(e) => setSettings({ ...settings, inbound: { ...settings.inbound, proxyPort: Math.max(1, Number(e.target.value) || 1) } })} />
                    </label>
                    <label className="route-field route-field-check">
                      <input type="checkbox" checked={settings.inbound.allowLan} onChange={(e) => setSettings({ ...settings, inbound: { ...settings.inbound, allowLan: e.target.checked } })} />
                      <span>允许局域网设备连接（监听 0.0.0.0）</span>
                    </label>
                  </div>
                </section>

                <section className="core-card">
                  <div className="route-list-head">
                    <strong>DNS（sing-box / Xray / Mihomo）</strong>
                    <span>直连 / 远程 / Bootstrap</span>
                  </div>
                  <div className="route-edit-grid core-grid-3">
                    <label className="route-field">
                      <span>直连 DNS</span>
                      <input className="route-input" value={settings.dns.directDns} onChange={(e) => setSettings({ ...settings, dns: { ...settings.dns, directDns: e.target.value } })} placeholder="local（系统 DNS）或 119.29.29.29 / https://..." />
                    </label>
                    <label className="route-field">
                      <span>远程 DNS</span>
                      <input className="route-input" value={settings.dns.remoteDns} onChange={(e) => setSettings({ ...settings, dns: { ...settings.dns, remoteDns: e.target.value } })} placeholder="https://cloudflare-dns.com/dns-query" />
                    </label>
                    <label className="route-field">
                      <span>Bootstrap DNS</span>
                      <input className="route-input" value={settings.dns.bootstrapDns} onChange={(e) => setSettings({ ...settings, dns: { ...settings.dns, bootstrapDns: e.target.value } })} placeholder="local（系统 DNS）或 119.29.29.29" />
                    </label>
                  </div>
                  <div className="core-check-row">
                    <label className="route-field-check">
                      <input type="checkbox" checked={settings.dns.fakeIp} onChange={(e) => setSettings({ ...settings, dns: { ...settings.dns, fakeIp: e.target.checked } })} />
                      <span>启用 FakeIP（sing-box / Mihomo；Xray 适配会忽略）</span>
                    </label>
                  </div>
                </section>

                <section className="core-card">
                  <div className="route-list-head">
                    <strong>TUN（sing-box / Mihomo）</strong>
                    <span>默认关闭，避免与 v2rayN 的 singbox_tun 冲突；sing-box / Mihomo 支持 TUN 与正式接管，TUN 需要管理员权限</span>
                  </div>
                  <div className="core-check-row">
                    <label className="route-field-check">
                      <input type="checkbox" checked={settings.tun.enabled} onChange={(e) => setSettings({ ...settings, tun: { ...settings.tun, enabled: e.target.checked } })} />
                      <span>启用 TUN 入站</span>
                    </label>
                    <label className="route-field-check">
                      <input type="checkbox" checked={settings.tun.autoRoute} onChange={(e) => setSettings({ ...settings, tun: { ...settings.tun, autoRoute: e.target.checked } })} />
                      <span>自动路由（auto_route）</span>
                    </label>
                    <label className="route-field-check">
                      <input type="checkbox" checked={settings.tun.strictRoute} onChange={(e) => setSettings({ ...settings, tun: { ...settings.tun, strictRoute: e.target.checked } })} />
                      <span>严格路由（strict_route）</span>
                    </label>
                  </div>
                  <div className="route-edit-grid route-edit-grid-2">
                    <label className="route-field">
                      <span>Stack</span>
                      <select className="route-input" value={settings.tun.stack} onChange={(e) => setSettings({ ...settings, tun: { ...settings.tun, stack: e.target.value } })}>
                        <option value="gvisor">gvisor</option>
                        <option value="system">system</option>
                        <option value="mixed">mixed</option>
                      </select>
                    </label>
                    <label className="route-field">
                      <span>MTU</span>
                      <input className="route-input" type="number" min={1280} max={9000} value={settings.tun.mtu} onChange={(e) => setSettings({ ...settings, tun: { ...settings.tun, mtu: Math.min(9000, Math.max(1280, Number(e.target.value) || 9000)) } })} />
                    </label>
                    <label className="route-field">
                      <span>网卡名称</span>
                      <input className="route-input" value={settings.tun.interfaceName} onChange={(e) => setSettings({ ...settings, tun: { ...settings.tun, interfaceName: e.target.value } })} placeholder="v2ui_tun" />
                    </label>
                    <label className="route-field">
                      <span>IPv4 地址（CIDR）</span>
                      <input className="route-input" value={settings.tun.address} onChange={(e) => setSettings({ ...settings, tun: { ...settings.tun, address: e.target.value } })} placeholder="172.19.0.1/30" />
                    </label>
                  </div>
                  {settings.core === "xray" && settings.tun.enabled && (
                    <div className="inline-note is-warn">
                      <AlertTriangle size={16} aria-hidden="true" />
                      <span>Xray 适配器暂不支持 TUN：保存后校验会给出提示，启动内核会失败。需要 TUN 请切换到 sing-box 或 Mihomo。</span>
                    </div>
                  )}
                  {settings.tun.enabled && !view.isAdmin && settings.core !== "xray" && (
                    <div className="inline-note is-warn">
                      <AlertTriangle size={16} aria-hidden="true" />
                      <div className="core-note-line">
                        当前不是管理员权限，保存后启动内核会被预检拦截。TUN 启动后会自动创建虚拟网卡并接管路由。
                        <button type="button" className="btn btn-secondary btn-xs" onClick={() => void restartElevated()}>
                          <ShieldCheck size={13} aria-hidden="true" />
                          以管理员身份重启
                        </button>
                      </div>
                    </div>
                  )}
                  {settings.core === "mihomo" && settings.tun.enabled && (
                    <div className="inline-note">
                      <ShieldCheck size={16} aria-hidden="true" />
                      <span>Mihomo 会生成 TUN 段并支持正式接管（10808 / 系统代理回滚链）；启动前请确保程序以管理员身份运行。</span>
                    </div>
                  )}
                </section>
              </fieldset>
              <div className="core-settings-foot">
                <span className="foot-hint">{view.profile === "takeover" ? "请先回滚到隔离模式" : "保存后自动重新生成配置并校验；内核运行中时需重启内核生效"}</span>
                <button type="submit" className="btn btn-primary btn-sm" disabled={view.profile === "takeover" || Boolean(busy)}>
                  {busy === "保存设置" ? <Loader2 size={14} className="btn-spin" aria-hidden="true" /> : <Save size={15} aria-hidden="true" />}
                  保存设置
                </button>
              </div>
            </form>
            <RuntimeSourcesCard c={c} />
    </>
  );
}
