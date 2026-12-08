# 预览正文固定 3 行

日期：2026-12-08
范围：`app/ui/preview.html`、`src/stream.rs`、`verify/preview-multiline-check.js`、`verify/preview-3line-check.js`

## 结果

- 正文从 1 行起步，2 行、3 行逐步长高；到 3 行后固定，旧行向上滚出去。
- 状态行“正在识别…”单独在正文下方，不占正文行数。
- 卡片高度固定，不随内容增长。
- 不显示滚动条。
- 1/2/7 行内容实测：卡片高度 74 → 82 → 104px；长文到 3 行后固定，`scrollTop=89`；`overlap=false`。

## 证据

- `result.json`：真实 Wry stage 断言结果。
- `two-lines.png`：两行内容。
- `many-lines.png`：多行内容，固定 3 行窗口。
- 独立 DOM 断言：`node verify/preview-3line-check.js`，`ok:true`，`pvH=120`。
- `cargo test --release` 通过；`verify/run-all.ps1` `RUN_ALL_PASS`。

## 备注

测试期间临时停过一次生产 Voicelet（全局单例），测试后已部署当前 release exe 并重启。
