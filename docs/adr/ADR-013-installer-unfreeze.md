# ADR-013：安装器提前解冻与形态

- 日期：2026-12-04
- 状态：accepted
- 相关：[ADR-012](ADR-012-dev-version-before-release-engineering.md)、[延期安装器设计](../architecture/voicelet-shipping/installer-deferred-design.md)、[安装器 UI 原型证据](../evidence/2026-12-04-installer-ui-prototype/README.md)

## 背景

ADR-012 把安装器、三根分离、CI/签名等发布工程冻结到 M11/M12 之后。2026-12-04 用户明确要求先做自己的个性化安装器，参照 AstraForge 的方案：单文件、单窗口、在线/离线双形态、自绘 UI、payload + SHA256 + update.json。

已确认的选择：

- 安装范围两者都支持：默认仅当前用户，全机安装作为高级入口；全机要求三根分离。
- 形态：在线安装器 + 离线完整包，共用一套 UI。
- UI：原生 Rust 自绘，不依赖 WebView2。
- 离线包不带模型，但内置 WebView2 安装器（真离线）。

## 决策

1. **部分取代 ADR-012 的发布工程冻结**：安装器/三根分离可以提前开工；M11 Gate 4 人工签字、M12 全功能测试仍是 Beta/公开发布的门禁，不因本 ADR 取消。
2. 先做 UI 原型（已完成七页 Demo），再按三根分离 → 安装核心 → 卸载器/全机 UAC → 在线/离线打包的顺序实施。
3. 安装器保持单文件、单窗口、原生自绘；安装器本身不得依赖 WebView2。
4. 仅当前用户安装写 `%LOCALAPPDATA%\Programs\Voicelet`；全机安装写 `Program Files\Voicelet`，程序根只读，配置/日志/缓存/模型写入 `%LOCALAPPDATA%\Voicelet`。
5. 便携模式保留：存在 `portable.flag` 或程序根可写时维持单根；安装版通过 `install.json` 启用三根。
6. 离线完整包不带模型，首启按需下载 SenseVoice；离线包内置 WebView2 安装器。
7. 签名、CI、自动更新、三产物发布仍按发布工程后续阶段处理；本 ADR 只解冻安装器开发。

## 后果

**好处**

- 安装器体验可以提前定稿，不再等完整功能冻结后返工。
- 三根分离会迫使数据/模型路径一次理顺，反而降低 Program Files 安装风险。
- UI 原型可在不触碰系统的情况下先让用户验收视觉与流程。

**代价**

- M11/M12 未完成前仍不能把安装器当作正式发布物；需要严格区分“开发原型”和“可发布安装包”。
- 三根分离会改动 config/log/cache/models 路径，需要迁移与回归。
- 全机安装的 UAC、HKLM 卸载项、公共快捷方式、多用户数据目录需要额外实机验收。
- 安装器代码与主程序共用原生 UI 模块，后续要保持两边兼容。

## 未决

- 全机安装的默认路径最终 `Program Files` vs `Program Files (x86)`。
- 代码签名证书、CI Secrets、公开仓库 URL 与 update.json 最终地址。
- 英文安装器文案、许可证展示方式、卸载时数据保留策略的最终交互。
- 在线安装器的 WebView2 引导器下载源与离线包的 WebView2 版本固定策略。

## 2026-12-07 补充（不改变上文，后续 ADR 细化）

- 安装器/卸载器改为 Cargo workspace 内的独立项目，见 [ADR-014](ADR-014-workspace-split.md)。
- 三根分离、`install.json` 判据、安装版/便携版目录与迁移见 [ADR-015](ADR-015-three-root-install-json.md)。
- 发布矩阵定为 **3 个资产**：在线安装器、完整离线安装器、便携 ZIP；完整离线安装器内置 WebView2、**不带模型**，与上文第 6 条一致。
- 便携包默认不再放 `portable.flag`；以 `install.json` 缺失判定便携。
- 安装版程序根顶层只放 `Voicelet.exe` + `uninstall.exe` 两个 exe；安装器不复制自身。

