# 预览正文固定 3 行

日期：2026-12-08
范围：`app/ui/preview.html`、`src/stream.rs`、`verify/preview-multiline-check.js`、`verify/preview-3line-check.js`

## 结果

- 正文固定 3 行（`scrollHeight` 超出时内部向上滚，旧行消失）。
- 状态行“正在识别…”单独在正文下方，不占正文行数。
- 卡片高度固定，不随内容增长。
- 不显示滚动条。
- 1/2/7 行内容实测：正文可视高度 67px，卡片高度 104px，长文 `scrollTop=89`；`overlap=false`。

## 证据

- `result.json`：真实 Wry stage 断言结果。
- `two-lines.png`：两行内容。
- `many-lines.png`：多行内容，固定 3 行窗口。
- 独立 DOM 断言：`node verify/preview-3line-check.js`，`ok:true`，`pvH=120`。
- `cargo test --release` 通过；`verify/run-all.ps1` `RUN_ALL_PASS`。

## 备注

测试期间临时停过一次生产 Voicelet（全局单例），测试后已部署当前 release exe 并重启。
