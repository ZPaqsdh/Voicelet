# 对抗测试第 1 轮修复与复测（2026-11-23）

按 `F:/MiniVoco/对抗测试/MiniVoco-测试报告.html` 修复 16 项（14 confirmed + 用户批准的 C-07/B-03），并实现单实例（禁止多开）。UI 唯一真源 `app/ui/index.html`；单测 17/17。

## 修复映射

| ID | 修复 |
|---|---|
| A-01 | `HotkeyCfg.modifier_only` 加 `alias="modifierOnly"`；UI 落盘写 snake_case；`isModifierOnly` 兼容 reload；修 label `Ctrl + :V`。config 仍输出 `modifier_only:false`。 |
| A-02 | 统一 `beginHkRecord/hkCancel`；无 `e.code` 按键 toast 并复位录制器，不再卡住。 |
| A-04 | 导入改为一次解析、Set 去重、一次 save/renderHot + DocumentFragment；2000 行不再 O(n²)。 |
| A-05 | 热力图 364 天用本地日期 `ymdLocal`；后端 `now_cn` 改用 `GetLocalTime`，历史/统计同口径。 |
| B-01 | 重名判定改为 `{word,wrong}`：同 word 不同 wrong 追加别名行（热词 +1），完全重复保留候选并提示“已存在”，不再伪成功。 |
| B-02 | 按安装目录 root 命名互斥量；同 root 第二次启动激活已有主窗后退出；CLI 自测/隔离 root 不受影响。 |
| B-03 | curl 绑定 Job Object（KILL_ON_JOB_CLOSE）；保留 `.part` 并用 `--continue-at -` 续传；下载日志、失败保留断点、成功后清 stage。 |
| C-01 | 引导第 2 步按钮 `#ob-recbtn` 使用统一录制器；提交/离开/跳过均复位，离开后不再吞按键。 |
| C-02 | 日志弹窗记录 lastFocus、聚焦关闭键、Tab 循环、Esc 关闭并回 `#logbtn`；`#app/#tstack` inert。 |
| C-03 | 浅色 `--muted/--faint/--ok/--rec` 调深、深色 `--faint` 调整；`.mdl.done` 改用 token。 |
| C-04 | `.mpill` 显式 `color:var(--fg)`，`.mnm` 继承；深色不再黑字。 |
| C-06 | `.mdl` min-height 24、`#heatchev` 24×24；折叠删除面板按钮不再占布局。 |
| C-07 | Esc 顺序：日志弹窗 → 热键录制 → 模型下拉；关闭下拉后焦点回 `#mpill`。 |
| C-08 | tablist 支持 Arrow/Home/End，roving tabindex 与 aria-selected 同步。 |
| C-09 | 修 `.body`→`.appbody` 窄窗布局；520 断点 2×2 导航、行纵向、模型宽度、表格固定；320/450 无右侧越界。 |
| C-10 | `.tx` 5 行 clamp + title + “展开全文/收起”。 |

## 复测结果

- **A-01** CDP 录 Ctrl+Shift+V：`S.hotkey={mods:[ControlLeft,ShiftLeft],code:KeyV,label:"Ctrl + Shift + V",modifier_only:false}`；config 落盘 `modifier_only:false`；日志注册 `Ctrl+Shift+KeyV`；keybd_event 单按 V 无 trigger，组合键才 Start/Stop。
- **A-02/C-01** 引导第 2 步：提交 F11 后按钮 `btn ghost / 录制热键`，cap=F11；无 code 键后立即复位；跳过引导后 `hkRec=false`。
- **A-04** 2000 行文件导入：约 1.2s 完成，`#hw-count=共2000条`，随后 `Runtime.evaluate` 6ms。
- **A-05** 本地 2026-11-23 00:10 注入 date=2026-11-23 的 3 字记录：`#heattotal=近 52 周共输入 3 字`。
- **B-01** 别名场景：hotwords 1→2，新条目 `{word:你好,wrong:泥好,src:自动学习}`，候选 1→0；完全重复：hotwords 1、候选 1，提示已存在。
- **C-02** 打开日志：焦点在 `#logclose`；8 次 Tab 只在 logclose/logexport 循环；Esc 后焦点 `#logbtn`。
- **C-03/C-04** 自定义 contrastScan：浅/深 × 4 页均 0 项 <4.5；`.mnm` 深色 `rgb(250,250,250)` on `rgb(24,24,27)`。
- **C-06/C-10** `.mdl` 40–50×24，`#heatchev` 24×24；5000 字历史卡片高度 191.5px、`-webkit-line-clamp=5`、title 有值、有展开按钮。
- **C-07** 打开下拉 `mpick open/aria-expanded=true`，Esc 后 `mpick/aria-expanded=false/opacity 0/focus=mpill`。
- **C-08** 焦点 tab 上 ArrowDown/Down/Up/Home/End 分别切到 p-hist/p-hot/p-hist/p-set/p-about，aria-selected 始终 1 个。
- **C-09** CDP 320×640、450×300 四页 `scrollWidth=innerWidth` 且可交互元素 right 不越界；真实 MoveWindow 420×700 下 `#rerun-ob` right=383。
- **B-02** 同目录第二次启动后 Get-Process 仅 1 个 MiniVoco；隐藏到托盘后二次启动主窗重新可见；不同 root 副本可并行。
- **B-03** 本地 Range 限速夹具：下载到 196608 字节时杀主进程，进程退出后 part 停在 458752，curl 无残留且之后不再增长；重启 CLI 日志 `resume ... from 458752`，续传完成并清理 `.download-qwen`；`job=true`。
- **回归** `cargo test --release`：17/17；真实 SenseVoice 识别与球/条基线未改。

## 边界

- C-03 按实际可见元素扫描调到 0；若报告探针把禁用态/隐藏面板也纳入，需按报告口径再跑（本次已按可见正文 4.5 阈值）。
- B-03 的 Job Object 在宿主 Job 禁止嵌套时可能 assignment 失败，日志会记 `job=false`，此时只能保证正常退出清理。
- A-01 旧 exe 读取新 config 仍会忽略 camelCase 的旧兼容路径，交付版本已统一 snake_case；不支持回退旧 exe 后再读新配置。
- 多开：按用户要求禁止同 root 双开；不同 root 的测试副本仍可并行，不视为产品多开。


## 追加：模型下载 UI（2026-11-23）

用户反馈「模型下载没有任何 UI 和提示」，按确认的 Rare UI 风格 + 下载模态框 + 进度/取消/重试实现：

- 确认态：模型名、体积、目标路径、开始/取消；下载态：百分比、已下载/总量、速度、状态、取消；取消/失败：原因、重试、关闭；成功：校验路径、切换使用。
- 选择器/首启入口统一先确认；进度通过 `done/total` 上报，取消通过 `cancelDownload` + Job Object 处理，取消保留断点。
- 下载源提供 GitHub 官方 + gh-proxy.com + ghproxy.net 三个源；确认框可选源，下载中可换源，失败自动回退；按官方 release asset 的 sha256 校验代理包。
- CDP 实测：源选择下拉显示三源（`download-sources.png`）；进度 10% → 取消 → “下载已取消/已保留断点” → 重试续传成功 `S.downloaded.qwen=true`；截图 `download-confirm.png`、`download-modal.png`。
- 项目不是 React+Tailwind，不能直接引用 Rare UI 源码；按 Rare UI/shadcn 风格在现有手写 HTML/CSS 中自绘，视觉一致性未逐像素验证。
- `ui-brief.json`（source=user-confirmed, library=rare-ui）与 `DESIGN.md` 已生成，`check_brief --check-design` 通过；项目不是 React+Tailwind，Rare UI 只做风格自绘，不能直接引用源码。
- 静态 selftest 仍会报全页既有 label/44px/tooltip 规则（非下载模态框新增）；本次以报告 acceptance + 下载模态框实测为准，未把既有全页规则一并改掉。
