# 预览框流式文字 · Rare UI 原版组件接入说明

## 来源与许可

- 上游：Rare UI — https://rareui.com （MIT + Commons Clause + Attribution）
- 固定版本：`4cf2ea397288d78da96fa8b9e2d7f10a46c22bfd`（见 `../rare-ui/SOURCE.json`）
- 原组件（未改，作为对照真源）：
  - `../rare-ui/components/ui/streaming-response.tsx`
  - `../rare-ui/lib/utils.ts`
  - LICENSE / ATTRIBUTION 同在 `../rare-ui/`
- 本目录 `vendor/` 是原组件的逐行副本，只对 `streaming-response.tsx` 打了下列必要补丁（`vendor/lib/utils.ts` 原样）。
  原版调用方式不传新属性时行为不变；补丁差异见 `patches/streaming-response.patch`。

## 必要修改（补丁点）

1. **纯文本逐字模式（`plain`、`live`、`instant`）**
   - 原版按 `\S+` 分词并解析 Markdown（`*`、`` ` ``、`[]()`、`#`、列表），中文整句会被当作一个“词”，且语音文本里的符号会被当标记吃掉。
   - 补丁新增 `renderPlain()`：按 Unicode 码位原样输出，每字一个稳定 key（`p<下标>`）复用原版 `Word` 的显影动画（`blur(5px)→0`、`opacity 0→1`、同帧 16ms 错峰、上限 60ms，原参数原样）。
   - `live`：`text` 即所见，跳过原版按 `speed` 的逐词排队（预览框文本本身已是流式源，不能再排队）；`done`/`stopped` 语义保留。
   - `instant`：草稿瞬时定格，新挂载字不播入场动画（挂载时记一次 `animateOnMount`，之后状态切换不重播旧字）。

2. **末尾最新字分层（`tail`、`hot`、`weak`）**
   - 按“字母/数字/汉字（`\p{L}\p{N}`，标点空白不算）从后往前数”加类：最新 `tail.blur` 个字 `.pv-tail-blur`（高斯模糊，渐进目标 1.4px；**可见字数 >5 才启用**，`BLUR_MIN_VISIBLE_CHARS=5`；最后一次改字 500ms 后清 blur `BLUR_SETTLE_MS=500`）、最新 `tail.jitter` 个字 `.pv-tail-jit` + 内层 `.pv-jit`（轻抖）、最新 `tail.bold` 个字 `.pv-tail-bold`（描边视觉加粗，不改字宽/不重排）；离开窗口即移除类恢复常规。
   - 预览框传 `tail` = `{ blur: 2, jitter: 3, bold: 5 }`。空白（空格/换行）不参与分层。
   - `Word` 在末尾模糊窗口内时，入场 `filter` 动画终点为 `blur(1.4px)`（与 `.pv-tail-blur` 一致）；窗口外的字仍为原版 `blur(0px)`。
   - `hot`/`weak`：按码位范围给 `.pv-hot`（纠错常亮）/`.pv-weak`（弱纠错虚线下划线），样式在 `src/style.css` 沿用原预览自绘的高亮样式。

3. **减少动效（`reduced`、`showCaret`）**
   - `reduced` 兼容预览框“关于 → 减小动效”（`html.reduce-motion`）：退回静态直出——不播入场、不模糊、不抖，保留末尾加粗层级；系统 `prefers-reduced-motion` 仍由原版 `useReducedMotion()` 处理。
   - `showCaret` 控制结尾圆点光标（原版 `Caret` 原样复用，加 `pv-caret` 类供应用内 reduce-motion 停脉动）。

4. **其他原版代码保持**
   - `Word` 的显影参数、`Caret` 滑动逻辑、`parseBlocks`/`parseInline`/`CodeBlock`/反馈按钮等原路径全部保留（预览框传 `actions={false}` 关闭底部操作条）。
   - 预览框终稿（纠正高亮、换行、发送动画 `.sw`）不走本组件，保持原有 DOM 渲染。

## 打包与接入

- 技术栈：React 19 + Tailwind CSS v4（只引 theme/utilities，**不引 preflight**，避免重置 preview.html 既有自绘）+ Motion（原组件依赖，Tree-shaken）。
- 入口：`src/main.tsx` 暴露 `window.PVStream.mount(el)`；`src/style.css` 编译组件工具类 + `.pv-*` 预览专属样式（非 layer，压过工具类）。
- 构建：在本目录执行 `npm run build`
  → `vite build` 产出 `dist/pv-stream.bundle.{js,css}`（IIFE，`process.env.NODE_ENV` 构建期定死为 production）
  → `scripts/inline-into-preview.mjs` 把 JS/CSS 内联进 `app/ui/preview.html` 的 `<!-- PV-STREAM:START -->…<!-- PV-STREAM:END -->` 标记区。
- 为什么内联：预览窗由 Rust 读盘后 `wry WebViewBuilder::with_html` 注入，不能依赖相对路径外部资源。
- `node_modules/`、`dist/` 为可再生件，已在 `.gitignore`。

## 组件在预览页里的位置

- `app/ui/preview.html` 的 `#txt` 内：`.pv-host`（Rare UI `StreamingResponse` 的 React 宿主，流式/草稿阶段）+ `.pv-legacy`（终稿原有 `.sw` 节点，终稿阶段隐藏宿主）。
- 预览状态机调 `streamCtl.set({text, hot, weak, status, instant, showCaret, reduced})`；`flushSync` 渲染保证 `#txt.textContent` 同步等于当前文本（高度测量与既有接口不变）。
