# ADR-012：开发版与首启优先，发布工程延期

- 日期：2026-11-27
- 状态：accepted
- 相关：[`prototype-html/onboarding-v1.html`](../../prototype-html/onboarding-v1.html)、[首启样板证据](../evidence/2026-11-27-onboarding-prototype/summary.md)、[发布结构目标态](../architecture/voicelet-shipping/README.md)、[延期发布设计](../architecture/voicelet-shipping/installer-deferred-design.md)

## 背景

2026-11-26 的发布结构、安装器、三产物、默认路径与 C 盘策略讨论，发生在开发版和首启尚未完成之前：

- 生产仍是旧四步首启（模型→热键→设备→试说），可跳过；验收过的四页样板（欢迎→麦克风→模型→测试）没有落进 `app/ui/index.html`。
- 旧首启把“收到识别结果”当成通过，没有证明文字真的进入测试框；也没有 WebView2/目录/磁盘预检。
- Gate 4（真实语音上屏、托盘退出、任务栏/Alt+Tab 图标、125/150/200% DPI）未签字。
- 发布工程（安装器、三产物、三根分离、CI、签名、版本模块、第三方声明）全部未开始。

用户 2026-11-27 明确校正：先把软件本身做好、所有功能测通，再谈测试版和上架；最近讨论要记录到本地，按进度表逐步实施。

## 决策

1. 顺序冻结为五段：**开发版收口 → 全功能测试 → Beta → 公开发布 → 用户反馈/PR 修复循环**。进度只写 `项目跟踪.md` §三的推进表。
2. 开发版门禁（M11）通过前，不做安装器、不拆三根、不做 CI/签名/版本模块/自动更新/三产物实现。
3. v1 发布仍为 portable ZIP；安装器保持 P1。默认安装路径（`Program Files` vs `Program Files (x86)`）是未决项，不在开发版阶段定稿。
4. 首启按 `prototype-html/onboarding-v1.html` 返工：四页、无跳过、环境/麦克风/模型三道门禁；完成判据是文字真的进入测试框。
5. 不新建第二份路线图/进度源：ADR 记决策，`installer-deferred-design.md` 记延期设计输入，证据写 `docs/evidence/`。

## 后果

**好处**

- 先把真实可用的语音输入闭环做出来，避免在 UI/数据布局未稳定时做安装器返工。
- Beta 反馈能更早到达，发布物不用背未验收的功能。
- 记录与进度分家，后续不会把“讨论过”误当成“已计划/已实现”。

**代价**

- 暂时没有 setup.exe、代码签名、CI、自动更新；Beta 只能发未签名 portable，SmartScreen 会警告。
- 默认安装路径、三产物命名、模型许可、Beta 版本号仍悬着；发布前要再拍板。
- 若日后调整数据根，Beta 用户配置可能需要迁移。

## 未决

- 默认安装路径与安装范围（全机/当前用户）。
- 三产物命名与体积边界；版本模块的清单格式。
- Beta 版本号（建议 `0.3.0-beta.1`，由用户拍板）。
- SenseVoice/Qwen/FireRed 模型许可证与再分发声明。

## 回滚

若用户决定提前发布，新建 ADR 取代本条并互链 `superseded by`；`installer-deferred-design.md` 作为设计输入继续有效，不因回滚删除。
