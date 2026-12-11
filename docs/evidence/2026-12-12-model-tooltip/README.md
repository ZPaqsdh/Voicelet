# 2026-12-12 模型说明浮层

## 结论

模型列表新增“用途 / 强项 / 弱项”叠加浮层，原列表名称、快/准点、已下载按钮、行高和间距不变。

- 默认：逐词出现 + 小光标；模型行之间连续非线性移动，切换模型快速重放。
- 减少动效（应用设置）或系统 `prefers-reduced-motion`：静态直出，不创建 token、不显示光标、不做位移。
- 没有三点加载阶段。
- 只限本组件；预览听写 T56 未改。

## 证据

- `01-stream-mid.png`：1180×820 无头 Edge，悬停 SenseVoice，逐词中途（3/7 token，光标可见）。
- `02-reduce-motion.png`：同一页面，开启减少动效后悬停 Qwen，静态全文（0 token）。
- `03-real-stream.png`：隔离副本真实 exe（WebView2 1180×820），悬停 Qwen 的逐词中途。
- `04-real-stream-done.png`：同一真实 exe，逐词完成。
- `05-real-reduced.png`：真实 exe 开启减少动效，FireRed 静态全文（0 token，无光标）。
- `06-real-dark.png`：真实 exe 深色主题，Qwen 说明。
- `result.json`：`verify/model-tip-check.js` 的结果；关键值：
  - 模型行改前/改后一致：`x247/y463、y505、y547，w408/h42`；
  - 默认流式：`tok=7`，出现中途 `shown=3`，结束后 `shown=7`、`aria-busy=null`、光标熄灭；
  - 行间移动：名称切到 FireRed，浮层保持 `show=true`；
  - 减少动效：`static=true`、`tok=0`、`caret=false`；
  - 系统减少动效：同样静态；
  - 搜索过滤、键盘聚焦、Esc 关闭均通过。

## 复跑

```powershell
cd D:\AAA\APP\Voicelet
node verify/model-tip-check.js
```

脚本输出 `_tmp/model-tip/result.json`，本目录的 `result.json` 是本次登记副本。

## 边界

- 本证据同时包含无头 Edge 与隔离副本真实 exe 的 WebView2 截图；真实 exe 用于目检渲染与悬停，生产实例未在截图时被操作。
- 不涉及 Rust 配置、数据格式、预览听写或其他动效。
