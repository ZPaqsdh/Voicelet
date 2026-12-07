# ADR-014：安装器/卸载器拆分与 Cargo workspace

- 日期：2026-12-07
- 状态：accepted
- 相关：[ADR-013](ADR-013-installer-unfreeze.md)、[ADR-015](ADR-015-three-root-install-json.md)、[安装器延期设计](../architecture/voicelet-shipping/installer-deferred-design.md)

## 背景

安装器目前只有原生 UI 原型：`src/bin/voicelet-setup.rs` 仅调用 `voicelet::ui::setup_window::run()`，安装逻辑、卸载器、快捷方式、Uninstall 注册表项都不存在。主程序是单包 `voicelet`，`src/main.rs` 4195 行，业务模块在 bin 内私有；`src/lib.rs` 只导出 `pub mod ui`。用户要求安装器和卸载器各自成为大项目内的独立项目，而不是继续塞在主程序包里。

现状约束：

- 安装器/卸载器必须不依赖 WebView2，不能反向依赖主程序的 asr/audio 等重型模块。
- 安装器和主程序都要用版本、路径、环境探测；不能复制两份。
- 原生 UI 绘制原语（`render/theme/text/draw`）被安装器和历史原生 UI 共用；`gallery_draw.rs` 里既有页面逻辑也有 setup 依赖的绘制原语。
- `app/` 是当前研发交付目录，P1 只能做零行为变化的结构迁移，不能顺手改安装行为。

## 决策

1. 根 `Cargo.toml` 保留主程序 `voicelet` package，同时成为 workspace 根；成员为：
   - `crates/voicelet-shared`：版本、三根路径、`install.json`、环境探测、数字/符号门禁等薄共享层；
   - `crates/voicelet-ui`：原生 UI 基础（render/theme/text/draw 原语）；
   - `crates/voicelet-install-core`：安装/卸载核心（载荷、下载、复制、快捷方式、注册表、回滚）；
   - `crates/voicelet-installer`：安装器 bin；
   - `crates/voicelet-uninstaller`：卸载器 bin。
2. 主程序不依赖安装器/卸载器；安装器/卸载器不依赖主程序私有模块；共享只经 `voicelet-shared`/`voicelet-ui`。
3. `src/ui/setup*.rs` 迁入 `voicelet-installer`；`render/theme/text` 迁入 `voicelet-ui`；`gallery_draw.rs:1141-1213` 的 `text/text_center/fill_rect/fill_round/line` 抽成 `voicelet-ui/src/draw.rs`，页面部分与 `gallery/settings/window/native bin` 迁入 `experiments/voicelet-native/`，`workspace.exclude`，不参与构建。
4. 安装器与卸载器各自独立 bin；安装器的在线/完整两种形态共用同一套 UI 和 `voicelet-install-core`，产物层区分，不复制代码。
5. 版本与 Windows 资源由 `build-support/winres.rs` 统一从 `CARGO_PKG_VERSION` 生成；安装器/卸载器不再硬编码版本，`OriginalFilename`/`ProductName` 按 bin 区分。
6. P1 只做结构迁移与空壳，不改变 `app/` 行为；安装核心、三根分离、卸载器实现按后续任务推进。

## 后果

**好处**

- 安装器/卸载器可以独立构建、测试、签名，不再和主程序 bin 的私有模块耦合。
- 共享 UI 和路径/版本只有一份，避免安装器与主程序漂移。
- 在线/完整安装器共用代码，后续加卸载器、UAC、快捷方式不会重复实现。
- 主程序仍留在根目录，避免搬 4195 行 `main.rs`，迁移风险最低。

**代价**

- 需要拆 `gallery_draw` 原语、调整 `src/lib.rs` 和 `src/bin/voicelet-native.rs`；`verify` 的 stage 路径要跟着改。
- 每个 bin 需要自己的 rc/build 资源，版本一致性要脚本校验。
- workspace 构建时间与磁盘占用略增；历史原生 UI 进入 `experiments/` 后不再默认编译。

## 未决

- 安装器完整形态是“单 exe 尾部追加 payload”还是“安装器 + 同目录 payload”，P5 用干净 VM 和签名结果拍板。
- 卸载器 UI 是复用七页风格还是三页精简风格，P5 定稿。
- `voicelet-shared` 是否最终吸收网络下载器；当前在线安装器先用 `voicelet-install-core` 自带下载器。

## 回滚

若 workspace 迁移导致主程序或 `verify` 无法稳定构建，保留 `app/` 交付副本，P1 单独提交可回退到单包；ADR-014 标记 `superseded` 后再改结构，不直接改写本记录。

## 2026-12-07 实现修正

P1 编译时触发 Rust 孤儿规则：`setup_draw.rs` 给 `voicelet-ui` 的 `Renderer` 实现绘制方法，安装器 crate 不能为外部类型实现方法。因此实际落点调整为：

- `setup.rs`、`setup_draw.rs`、`setup_window.rs` 留在 `crates/voicelet-ui/`（原生 UI 层），由 `voicelet-installer` bin 调用 `voicelet_ui::setup_window::run()`。
- `voicelet-installer` 仍是独立 crate/bin，安装核心在 `voicelet-install-core`；安装器不再依赖主程序私有模块。
- 这不改变“安装器/卸载器独立项目”的结论，只调整 UI 代码的归属层，避免违反 Rust 类型系统。
