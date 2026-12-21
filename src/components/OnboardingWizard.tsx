import { CheckCircle2, Cpu, FolderCog, ShieldCheck, X } from "lucide-react";

interface OnboardingWizardProps {
  onClose: () => void;
  onChooseFolder: () => void;
  onOpenStandalone: () => void;
}

export default function OnboardingWizard({ onClose, onChooseFolder, onOpenStandalone }: OnboardingWizardProps) {
  return (
    <div className="modal-overlay onboarding-overlay" role="presentation">
      <div className="modal-panel onboarding-panel" role="dialog" aria-modal="true" aria-labelledby="onboarding-title">
        <div className="modal-head">
          <div className="modal-title-wrap">
            <p className="eyebrow">First Run · 三步开始</p>
            <h2 className="modal-title" id="onboarding-title">
              <ShieldCheck size={22} aria-hidden="true" />
              欢迎使用 GateDock
            </h2>
            <p className="modal-sub">本地优先的代理节点、订阅与运行状态桌面控制台。先选择你想使用的工作方式，之后可随时在顶栏切换。</p>
          </div>
          <div className="core-head-actions">
            <button type="button" className="btn btn-ghost btn-sm btn-icon" onClick={onClose} title="跳过向导" aria-label="跳过首启向导">
              <X size={18} aria-hidden="true" />
            </button>
          </div>
        </div>

        <div className="modal-body onboarding-body">
          <ol className="onboarding-steps">
            <li>
              <span className="onboarding-step-num">1</span>
              <div>
                <strong>选择数据来源</strong>
                <p>主模式只读兼容 v2rayN 7.x 数据目录；独立内核模式不依赖 v2rayN，直接管理 sing-box / Mihomo / Xray。</p>
              </div>
            </li>
            <li>
              <span className="onboarding-step-num">2</span>
              <div>
                <strong>按需校验与启动</strong>
                <p>独立内核可先以隔离端口自检，确认配置有效后再决定是否正式接管；主模式所有写操作都会先自动备份。</p>
              </div>
            </li>
            <li>
              <span className="onboarding-step-num">3</span>
              <div>
                <strong>本地优先、可回滚</strong>
                <p>不杀进程、不静默提权、不发送遥测；历史统计与健康守护默认关闭。数据目录与备份都留在本机。</p>
              </div>
            </li>
          </ol>

          <div className="onboarding-choices">
            <section className="core-card">
              <div className="route-list-head">
                <strong>主模式 · 兼容 v2rayN</strong>
                <span>适合已安装 v2rayN 7.x 的 Windows 用户</span>
              </div>
              <p className="core-empty">读取 guiConfigs/guiNDB.db 与 guiNConfig.json，管理节点、路由、连接与诊断。</p>
              <div className="core-actions">
                <button type="button" className="btn btn-primary btn-sm" onClick={onChooseFolder}>
                  <FolderCog size={15} aria-hidden="true" />
                  选择 v2rayN 数据目录
                </button>
              </div>
            </section>

            <section className="core-card">
              <div className="route-list-head">
                <strong>独立内核 · 不依赖 v2rayN</strong>
                <span>跨平台路线与长期主推方向</span>
              </div>
              <p className="core-empty">支持 sing-box / Mihomo / Xray、Clash 订阅、策略组、规则提供者与官方内核来源校验。完整包已内置 sing-box 与 wintun.dll，首次打开自动启用；精简包可在线安装、离线导入或检查更新。</p>
              <div className="core-actions">
                <button type="button" className="btn btn-primary btn-sm" onClick={onOpenStandalone}>
                  <Cpu size={15} aria-hidden="true" />
                  打开独立内核
                </button>
              </div>
            </section>
          </div>

          <ul className="onboarding-facts">
            <li><CheckCircle2 size={14} aria-hidden="true" />不需要登录账号，不包含遥测或云端依赖</li>
            <li><CheckCircle2 size={14} aria-hidden="true" />界面右侧与底部提供完整文档、许可证与非官方关联声明</li>
            <li><CheckCircle2 size={14} aria-hidden="true" />可随时在“更多 → 配置目录”重新选择目录或跳过本向导</li>
          </ul>
        </div>

        <div className="modal-foot">
          <span className="foot-hint">开源项目 GateDock · GPL-3.0-only · 与 v2rayN 官方无关联</span>
          <button type="button" className="btn btn-secondary btn-sm" onClick={onClose}>
            跳过，直接进入
          </button>
        </div>
      </div>
    </div>
  );
}