# Voicelet icon assets

主方向：D2 话泡角色（墨黑圆角方块 + 纸白话泡 + 双点眼 + 微笑 + 声波）。

## 源文件

**唯一规范**：所有尺寸、所有位置（exe/托盘/主窗/首启/安装器）都从同一套完整图形缩放，不再使用“简化稿”。

| 文件 | 用途 |
|---|---|
| `voicelet-icon.svg` | 唯一完整 app icon（墨黑圆角方块 + 白泡 + 双眼 + 微笑 + 两道声波） |
| `voicelet-glyph.svg` | 唯一透明底 glyph（同完整图形，用于顶栏/浮层/网页） |
| `voicelet.ico` | exe 资源 ID 1，多尺寸 16/20/24/32/40/48/64/128/256，全部由完整图形生成 |
| `png/voicelet-*.png` | 实际尺寸 PNG；16–64 直接按完整图形渲染，128/256 由 1024 母版等比缩放 |
| `tray/voicelet-*.png` | 托盘 16/20/24/32，与 app icon 同一完整图形 |
| `build-ico.js` | 由 `png/` 打包 ICO；PNG 变更后运行 `node build-ico.js` |
| `voicelet.rc` | embed-resource 的图标 + VERSIONINFO |
| `render.html` | 无头 Edge 精确尺寸渲染辅助页（开发用） |

`voicelet-icon-mid.svg`、`voicelet-icon-small.svg`、`voicelet-glyph-mid.svg`、`voicelet-glyph-small.svg` 是已废弃的旧简化稿，**不要再用**；保留只为历史对照。

## 生成

1. 修改 `voicelet-icon.svg` / `voicelet-glyph.svg` 完整主稿。
2. 用无头 Edge 按目标尺寸渲染 PNG（`--window-size=W,H --force-device-scale-factor=1 --default-background-color=00000000`，HTML 里内联完整 SVG 并设 `width/height`）；128/256 可用 1024 母版等比缩放。
3. `node build-ico.js` 重新打包 `voicelet.ico`。
4. `cargo build --release` 重新嵌入 exe 资源；安装器重新嵌入 PNG。
5. 同时替换主窗/首启 inline glyph 与安装器内嵌 PNG，确保所有可见位置同一图形。

## 规则

- **样式统一**：只允许改变尺寸，不允许换图形、删五官、删声波或改成“消息三点”。
- 16px 不另画简化版；用完整图形缩放，宁可小也不能变成另一个东西。
- 主窗/首启 `app/ui/index.html` 用 data URI 内嵌 64px 完整图标（WebView 是 `with_html` 注入，相对路径会加载失败）；改图标后同步更新这段 base64。
- 红色 `#dc2626` 只做录音态，静态图标不带红点。
- 品牌资产不自动适用代码许可证；商用/再分发前按 `TRADEMARK.md`/许可证决定处理。
