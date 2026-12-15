# Voicelet · BUG 记录表（物理目录 MiniVoco）

> 更新：2026-12-14 ｜ 本表一条 = 一个 bug，不合并、不串案
> 历史条目中的 MiniVoco 是迁移前名称，保留原文；新条目用 Voicelet。

## 一、索引表

| 编号 | 标题（≤60 字符，说问题） | 严重度 | 状态 | 发现版本 | 可复现性 | 负责人 | 关联 |
|---|---|---|---|---|---|---|---|
| BUG-001 | 运行与识别时弹出命令行黑窗 | Major | CLOSED | 0.1.0-dev | always | AI | ADR-002 |
| BUG-002 | 首启引导纯白、整页脚本崩溃 | Blocker | CLOSED | 0.1.0-dev | always | AI | BUG-004 |
| BUG-003 | 已配置仍闪首启、主界面不显示 | Major | CLOSED | 0.1.0-dev | always | AI | BUG-002 |
| BUG-004 | 设计稿被原样当软件交付（套壳） | Blocker | CLOSED | 0.1.0-dev | always | AI | ADR-003 |
| BUG-005 | 设置/热词/历史等控件不互通（模拟） | Critical | CLOSED | 0.1.0-dev | always | AI | BUG-004 |
| BUG-006 | 热力图比例失调且放错页（关于页） | Normal | CLOSED | 原型 | always | AI | — |
| BUG-007 | Toast 悬停展开频繁闪烁 | Normal | CLOSED | 原型 | always | AI | — |
| BUG-008 | 首启引导做成设置页内演示动画 | Major | CLOSED | 原型 | always | AI | ADR-003 |
| BUG-009 | 设置里换输入设备不生效，仍用旧设备采集 | Major | CLOSED | 0.1.0-dev | always | AI | — |
| BUG-010 | 静音录音照样送识别，输出空文本/幻觉 | Major | CLOSED | 0.1.0-dev | always | AI | BUG-009 |
| BUG-011 | 语音条只在主窗口内，桌面无置顶浮条 | Critical | CLOSED | 0.1.0-dev | always | AI | ADR-003 |
| BUG-012 | 模型目录/下载路径显示错误，与真实根目录不符 | Major | CLOSED | 0.1.0-dev | always | AI | BUG-015 |
| BUG-013 | "已下载"状态写死，不校验模型文件是否存在 | Critical | CLOSED | 0.1.0-dev | always | AI | BUG-014 |
| BUG-014 | 模型下载功能未实现（只翻标志位+toast） | Blocker | CLOSED | 0.1.0-dev | always | AI | BUG-013 |
| BUG-015 | 模型加载无预检/无状态，每次识别重开进程 | Major | CLOSED（UX 门禁；常驻模型另立性能项） | 0.1.0-dev | always | AI | BUG-012 |
| BUG-016 | 计算设备只有 CPU，GPU(CUDA)/自动两档缺失 | Major | CONFIRMED | 0.1.0-dev | always | AI | ADR-001 |
| BUG-017 | LLM 润色整块未实现（UI 与后端都没有） | Major | CONFIRMED | 0.1.0-dev | always | AI | — |
| BUG-018 | 界面与定稿样板不符（导航/卡片无图标等 6 处） | Major | CONFIRMED | 0.1.0-dev | always | AI | ADR-003 |
| BUG-019 | 自定义模型路径不校验、不即时生效 | Major | CLOSED | 0.1.0-dev | always | AI | BUG-015 |
| BUG-020 | 热键失效：裸右Alt不触发 + 普通键被吞（RegisterHotKey） | Blocker | CLOSED | 0.1.0-dev | always | AI | — |
| BUG-021 | 无单实例保护，双开抢热键与 config.json | Major | CLOSED | 0.1.0-dev | always | AI | BUG-054 |
| BUG-022 | config.json 非原子写，解析失败静默回默认 | Major | CLOSED | 0.1.0-dev | always | AI | BUG-053 |
| BUG-023 | 页内语音条与桌面语音条重复显示 | Normal | CLOSED | 0.1.0-dev | always | AI | BUG-011 |
| BUG-024 | 热力图不铺满、内层再套一张卡、展开面板字形异常 | Normal | CLOSED | 0.1.0-dev | always | AI | BUG-006 |
| BUG-025 | 模型下拉行丢了「快/准」五项圆点评分 | Normal | CLOSED | 0.1.0-dev | always | AI | — |
| BUG-026 | 原型交互组件未实装（删除确认/滚轮/主题/点阵球/检索/提示堆叠） | Major | CLOSED | 0.1.0-dev | always | AI | ADR-003 |
| BUG-027 | 关于页「程序目录」永远空白 | Normal | CLOSED | 0.1.0-dev | always | AI | BUG-012 |
| BUG-028 | 圆角外露出白色方块（WebView 未透明） | Major | CLOSED | 0.1.0-dev | always | AI | — |
| BUG-029 | 拖动标题栏整个窗口卡死「未响应」 | Blocker | CLOSED | 0.1.0-dev | always | AI | — |
| BUG-030 | UI 日志导致 config.json 被反复整写 | Major | CLOSED | 0.1.0-dev | always | AI | — |
| BUG-031 | 关于页「内存占用」只算主进程，漏掉 WebView2 | Major | CLOSED | 0.1.0-dev | always | AI | — |
| BUG-032 | 导航左侧多出黑色竖线；麦克风按钮应在桌面而非软件内 | Major | CLOSED | 0.1.0-dev | always | AI | — |
| BUG-033 | 截图时窗口外浮现 1px 系统边框 | Normal | CLOSED | 0.1.0-dev | always | AI | — |
| BUG-034 | 导航选中态过淡、无动效 | Normal | CLOSED | 0.1.0-dev | always | AI | — |
| BUG-035 | 悬浮球建窗事件把主 WebView 缩成 72×72，启动只见白底 | Blocker | CLOSED | 0.1.0-dev | always | AI | BUG-032 |
| BUG-036 | 悬浮球外有正方形白框，录音时方框变红 | Normal | CLOSED | 0.1.0-dev | always | AI | BUG-032/035 |
| BUG-037 | 顶部系统标题栏长条反复出现（最小化/还原后复现） | Blocker | CLOSED | 0.1.0-dev | always | AI | BUG-033/035/036 |
| BUG-038 | 输入后光标闪烁相位不重置，刚输入时光标短暂消失 | Minor | CLOSED | B2 自测 | always | AI | B2 |
| BUG-039 | 文本变短后多行滚动不回弹，首行被卷出视野 | Normal | CLOSED | B2 自测 | always | AI | B2 |
| BUG-040 | 最大化仍留 24px 透明缝，外阴影过浓 | Normal | CLOSED | B2 用户审查 | always | AI | B2 |
| BUG-041 | WebView 主窗仍留 24px 透明缝，外阴影过浓 | Normal | CLOSED | WebView 用户审查 | always | AI | BUG-040/ADR-005 |
| BUG-042 | 满窗后标题栏拖不动、窗口按钮无悬停/按下反馈 | Major | CLOSED | WebView 用户审查 | always | AI | BUG-041/029 |
| BUG-043 | 热词只存 UI，正确词不参与实际纠错 | Major | CLOSED | WebView 用户审查 | always | AI | BUG-014 |
| BUG-044 | 使用热力图展开面板覆盖网格，看起来穿模/截断 | Normal | CLOSED | WebView 用户审查 | always | AI | BUG-024 |
| BUG-045 | 空闲时屏幕中部露出白色语音胶囊（0:00） | Major | CLOSED | WebView 用户审查 | always | AI | BUG-011/042 |
| BUG-046 | 下载链路未闭环：UI 状态用配置/默认为真、mdir 不刷新、GNU tar 把盘符当远端主机 | Blocker | CLOSED | WebView 用户审查 | always | AI | BUG-014 |
| BUG-047 | Qwen/FireRed 只有「未开放」，没有真实下载/识别链路 | Blocker | CLOSED | WebView 用户审查 | always | AI | BUG-046 |
| BUG-048 | 悬浮球录音红光被方形窗口/矩形 WebView 裁成方形 | Major | CLOSED | WebView 用户审查 | always | AI | BUG-036 |
| BUG-049 | 球/悬浮胶囊触发状态机：双热键源、无 busy、胶囊按钮死、延迟 Stop 反向开始 | Blocker | CLOSED | WebView 用户审查 | always | AI | BUG-048 |
| BUG-050 | 对抗测试第1轮 16 项（A-01/A-02/A-04/A-05/B-01/B-02/B-03/C-01~C-10） | Blocker | CLOSED | 对抗测试 | always | AI | BUG-049 |
| BUG-051 | 模型下载缺少确认 UI、进度/速度、取消与重试提示 | Major | CLOSED | 用户审查 | always | AI | BUG-050 |
| BUG-052 | 模型下载有速度但百分比不动，换源/卡死反复从头下 | Critical | CLOSED | 用户审查 | always | AI | BUG-051 |
| BUG-053 | 重启后热词/纠错候选丢失；配置覆盖写、无备份、坏条目拖垮整份保存 | Critical | CLOSED | 用户审查 | always | AI | BUG-022 |
| BUG-054 | 单实例只按安装目录隔离，不同副本仍可并行；要求全局唯一 | Major | CLOSED | 用户审查 | always | AI | BUG-021/050 |
| BUG-055 | 热词删除确认面板展开时把表格列/删除键挤移位 | Normal | CLOSED | 用户审查 | always | AI | BUG-026 |
| BUG-056 | 残缺测试副本缺 WebView2Loader.dll，启动弹系统错误 | Major | CLOSED | 用户审查 | always | AI | BUG-054 |
| BUG-057 | 拼音模糊只有同音，UI 声称近音；另有 3 组隐藏硬编码 | Major | CLOSED | 用户审查 | always | AI | BUG-026 |
| BUG-058 | 失败回退吞粘贴错误/重复整段；句尾处理删全文标点；重新上屏绕过设置 | Major | CLOSED | 用户审查 | always | AI | BUG-022 |
| BUG-059 | 悬浮球默认开启；关闭状态未按用户预期持久化 | Normal | CLOSED | 用户审查 | always | AI | BUG-032 |
| BUG-060 | 关于页缺少开机自启动 | Normal | CLOSED | 用户审查 | always | AI | BUG-027 |
| BUG-061 | 学习候选只扩一个汉字，提取“放时→上班时”而非完整词 | Normal | CLOSED | 用户审查 | always | AI | BUG-057 |
| BUG-062 | 模拟打字没有 Rare UI streaming-response 的逐词高斯模糊显影 | Normal | CLOSED | 用户审查 | always | AI | BUG-026 |
| BUG-063 | 英文输出没有首字母大写，缺少可关闭的 Title Case 开关 | Normal | CLOSED | 用户审查 | always | AI | BUG-058 |
| BUG-064 | 设置页输入电平条固定半格、含义不清；需要改为手动检测设备是否连接成功 | Normal | CLOSED | 用户审查 | always | AI | BUG-032 |
| BUG-065 | 语音条仍是文字 busy/ok 胶囊；停录不缩圆、勾晚于投递；透明 gutter 抢点击；启动抢焦点 | Major | CLOSED | 用户审查 | always | AI | BUG-011/023/049/062 |
| BUG-066 | 文字输出缺少语音条/预览框选择；两浮层同显；语音条与预览动效卡顿 | Major | CLOSED | 用户审查 | always | AI | BUG-065/062 |
| BUG-067 | 测试模式每轮建托盘，强杀后 Explorer 留下 37 个 MiniVoco ghost tray | Major | CLOSED | 用户审查 | always | AI | BUG-056/066 |
| BUG-068 | 语音条录音态卡顿：胶囊转圆过渡、波形不实时、松键残留、触发慢 | Major | CLOSED | 用户审查 | always | AI | BUG-065/066/067 |
| BUG-069 | 没说话却上屏「嗯」：底噪/敲击通过峰值门限被送 ASR，模型幻觉填充词 | Major | CLOSED | 用户审查 | always | AI | BUG-010/068 |
| BUG-070 | 英文全大写不转 Title、无自动断句/标点/换行、汉语数字不转阿拉伯 | Major | CLOSED | 用户审查 | always | AI | BUG-063/065/069 |
| BUG-071 | 自动标点与句尾标点重复；剪贴板模式下速度三档全部无效、体感无区别 | Major | CLOSED | 用户审查 | always | AI | BUG-070 |
| BUG-072 | live/流式预览模型下载不下来：一源一次、死代理、错误被覆盖 | Major | CLOSED | 用户审查 | always | AI | BUG-051/052 |
| BUG-073 | 长语音识别后一直转圈、无输出，像卡死 | Major | CLOSED | 用户审查 | 用户实机 11.15s；15.9s WAV 回归通过 | AI | BUG-069/072 |
| BUG-074 | 预览框录制标变成波形/闪烁，应为红色方块 | Normal | CLOSED | 用户审查 | always（预览 listening） | AI | BUG-066/073 |
| BUG-075 | 预览实时出字没有逗号/顿号，标点等到定稿才出现 | Major | CLOSED | 用户审查 | always（预览 partial） | AI | BUG-062/074 |
| BUG-076 | 首启可跳过，跳过即写 onboarded，门禁形同虚设 | Major | CLOSED | 0.2.0 | always | AI | T40 |
| BUG-077 | 首启未证明文字进入测试框，缺真实输出对话框 | Critical | CLOSED | 0.2.0 | always | AI | T39/T40 |
| BUG-078 | 首启文案称“进度自动保存”，实际关掉回第 1 步 | Minor | CLOSED | 0.2.0 | always | AI | T40 |
| BUG-079 | 缺 WebView2/系统/目录/磁盘预检，缺运行时会直接崩 | Major | CONFIRMED | 0.2.0 | 缺 WebView2 时 | AI | T36/T42 |
| BUG-080 | 热键无保留组合/冲突拒绝，可设 Win+*/Alt+Tab | Major | CLOSED | 0.2.0 | always | AI | T41 |
| BUG-081 | 首启全窗覆盖标题栏，窗口无法拖动 | Normal | CLOSED | 0.2.0 | always | AI | T40 |
| BUG-082 | 麦克风来源分段按钮样式不统一、选中态不清 | Normal | CLOSED | 0.2.0 | always | AI | T40 |
| BUG-083 | 流式预览框多行文字压住“正在听…”状态行 | Normal | CLOSED | 0.2.0 | always | AI | — |
| BUG-084 | 单字千/百/万/亿被误转阿拉伯数字（千问→1000问） | Major | CLOSED | 0.2.0-beta.1 | always | AI | beta2 |
| BUG-085 | 纯数字待确认只有预览文字，没有确认/复制/丢弃操作 | Major | WONTFIX | 0.2.0-beta.1 | always | AI | beta3 移除功能 |
| BUG-086 | 长句后短句预览已出字，离线 VAD 误判“没收到声音” | Major | CLOSED（预览兜底；根因待更多样本） | 0.2.0-beta.1 | 偶发 | AI | beta2 |
| BUG-087 | 右 Alt 在 Chrome/Edge 松键后焦点跳到“设置及更多”，预览粘贴落不到输入框 | Major | CLOSED | 0.2.0-beta.5 | 右 Alt + Chrome/Edge | 用户 2026-12-08 | BUG-088 |
| BUG-088 | UIA caret 只从顶层窗口取 TextPattern，Chrome/Edge 取不到光标，预览回退底部 | Major | CLOSED | 0.2.0-beta.5 | preview_pos=caret + Chrome/Edge | AI | BUG-087 |
| BUG-089 | 预览忙碌时拒绝第二段；第一段在按住 Alt 时粘贴落空丢失 | Major | CLOSED | 0.2.0-beta.5 | 右 Alt 连续说 + preview | 用户 2026-12-08 | BUG-087 |
| BUG-090 | 流式预览引擎预加载后后台常占 CPU（10%/实测 45%） | Major | CLOSED | 0.2.0-beta.5 | 预览开启 + 窗口隐藏 | 用户 2026-12-08 | BUG-089 |
| BUG-091 | 短句停录时 live final 已出 5–14 字，预览框仍停在 1–2 字或空白 | Major | CLOSED | 0.2.0-beta.5 | 短句 + preview | 用户 2026-12-08 | BUG-090 |
| BUG-092 | 预览窗有时只有“正在听…”，流式模型 0 字；离线定稿正常 | Major | CLOSED（X-ASR 后 2s 4/4、1s 8/9；剩 1/9 随机 0） | 0.2.1-beta.1 | 短句/英文/偶发 | 用户 2026-12-10 | BUG-091 |
| BUG-093 | WebView 未就绪时 arm 丢失，旧 hide 定时器覆盖新句，partial 全丢 | Major | CLOSED | 0.2.1-beta.1 | 冷启动首句/快速再按 | AI | BUG-091 |
| BUG-094 | 快速连说时新句开头音频被喂给旧流，短句预览/识别缺头 | Major | CLOSED | 0.2.1-beta.1 | 连续说 0–300ms | 用户 2026-12-08 | BUG-089 |
| BUG-095 | “两”被数字归一化转成 2（两个→2个，两点→2点） | Normal | CLOSED | 0.2.1-beta.2 | arabic_num=on | 用户 2026-12-10 | BUG-084 |
| BUG-096 | 单位与数字混淆：五两→52；百公里/百米/百克不转 | Major | CLOSED | 0.2.1-beta.2 | 数字+单位 | 用户 2026-12-10 | BUG-095 |
| BUG-097 | 英文每个词都 Title Case，不是句首大写 | Normal | CLOSED | 0.2.1-beta.2 | 英文输入 | 用户 2026-12-10 | BUG-070 |
| BUG-098 | 长停顿被自动换行，用户只是停下来想下一句 | Normal | CLOSED | 0.2.1-beta.2 | 口述多句 | 用户 2026-12-10 | BUG-097 |
| BUG-099 | Qwen 长音频最终只出 Language./截断 | Major | CLOSED | 0.2.1-beta.2 | 音频 >30s | AI | ADR-025/T70 |
| BUG-100 | 设置切换触发模式不重注册热键，需重启才生效 | Major | CLOSED | 0.2.1-beta.2 | always | AI | BUG-020 |
| BUG-101 | 传送链路注入 Esc 误关其他软件（Chromium 补丁外溢） | Major | CLOSED | 0.2.1-beta.2 | 热键=Alt+非 Chromium 前台 | AI | BUG-087/ADR-026 |
| BUG-102 | 纯修饰键热键抬起事件丢失：录音不结束、预览停在“正在听…”且零日志 | Blocker | FIXED（待实机验收） | 0.2.1-beta.2+ | 偶发（按住期间按过其他键） | AI | BUG-020/101；证据 docs/evidence/2026-12-15-hotkey-safety/ |
| BUG-103 | 热键修饰键残留，上屏注入变 Alt+Enter / Ctrl+W，误关窗口或标签 | Critical | FIXED（待实机验收） | 0.2.1-beta.2+ | 部分窗口 | 用户 2026-12-14 | BUG-101/ADR-027；证据 docs/evidence/2026-12-15-hotkey-safety/ |
| BUG-104 | 偶尔吞字：流式预览 12 字，最终只上屏 4 字（人声门禁裁短音频） | Major | FIXED（待人工复验） | 0.2.2-beta.2+ | 低电平/底噪偏高时 偶发 | 用户 2026-12-15 | BUG-103/T78；证据 docs/evidence/2026-12-15-swallow-fix/ |

> 严重度参考：Blocker=完全不可用；Critical=主功能坏无绕行；Major=主功能坏有绕行；Normal=一般；Minor=体验/文案。

## 二、记录区

### BUG-001 · 运行与识别时弹出命令行黑窗

**Overview**：debug 构建带控制台子系统，启动即有黑窗；识别子进程（sherpa-onnx-offline.exe）也弹窗。

| 项 | 值 |
|---|---|
| 组件 | main.rs / asr.rs |
| 版本-构建 | 0.1.0-dev（debug） |
| 运行环境 | Win10 19045 · Rust GNU |
| 可复现性 | always |

**Steps to Reproduce**：1. 双击 debug exe；2. 按住热键说话触发识别。
**Actual Results**：出现命令行窗口。
**Expected Results**：纯 GUI，无黑窗。
**证据**：docs/evidence/2026-11-21-console/（用户反馈截图）。
**分析**：事实=debug 默认 console 子系统、子进程未加 CREATE_NO_WINDOW。
**处置**：状态 CLOSED；根因=构建子系统+子进程标志；修复=release（windows_subsystem=windows）+ asr.rs creation_flags(CREATE_NO_WINDOW)；验证=release 截屏无黑窗。

### BUG-002 · 首启引导纯白、整页脚本崩溃

**Overview**：派生脚本 cut 替换 seed 时吞掉 `let S=seed();` 声明，严格模式下 ReferenceError，整页 JS 崩溃，引导纯白。

| 项 | 值 |
|---|---|
| 组件 | verify/build-prod.js |
| 版本-构建 | 0.1.0-dev |
| 运行环境 | WebView2 |
| 可复现性 | always |

**Steps to Reproduce**：1. 运行 build-prod.js 生成 UI；2. 打开。
**Actual Results**：引导卡片空白、控制台 ReferenceError。
**Expected Results**：引导四步正常渲染。
**证据**：docs/evidence/2026-11-21-onboard/。
**分析**：事实=cut 结束标记 `let S=seed();` 被吞；补回声明后零报错。
**处置**：CLOSED；根因=构建脚本吞声明；修复=build-prod.js 补 `let S=seed();`；验证=无头零报错+截屏。

### BUG-003 · 已配置仍闪首启、主界面不显示

**Overview**：HTML 默认引导显示/主界面隐藏，__realConfig 对已配置不主动切换，导致已配置仍见空引导。

| 项 | 值 |
|---|---|
| 组件 | verify/build-app.js |
| 版本-构建 | 0.1.0-dev |
| 运行环境 | WebView2 |
| 可复现性 | always |

**Steps to Reproduce**：1. 推送 onboarded=true 配置；2. 观察。
**Actual Results**：引导仍显示、主界面隐藏。
**Expected Results**：已配置直接进主界面。
**证据**：docs/evidence/2026-11-21-onboard/。
**分析**：事实=默认 class 反了；改 app 默认可见、onboard 默认 hidden 后正常。
**处置**：CLOSED；根因=默认可见性反置；修复=build-app.js markup；验证=cdp-main 截屏主界面正常。

### BUG-004 · 设计稿被原样当软件交付（套壳）

**Overview**：把定稿设计稿 HTML 原样塞进 WebView 当软件，带原型验证页/横幅/脚注/模拟数据，非真实软件。

| 项 | 值 |
|---|---|
| 组件 | 整体架构 |
| 版本-构建 | 0.1.0-dev 早期 |
| 运行环境 | WebView2 |
| 可复现性 | always |

**Steps to Reproduce**：1. 打开早期交付 exe。
**Actual Results**：界面=设计稿（含原型脚手架）。
**Expected Results**：独立应用界面，模板仅作视觉规范。
**证据**：docs/evidence/2026-11-21-shell/（用户批评）。
**分析**：事实=直接加载 prototype-html；用户明确"模板是呈现方式不是直接塞进去"。
**处置**：CLOSED；根因=架构误用设计稿为本体；修复=ADR-003 独立 ui/index.html（build-app.js 提取 CSS 作规范）；验证=满窗四页截屏。

### BUG-005 · 设置/热词/历史等控件不互通（模拟）

**Overview**：早期 UI 控件走页面内模拟函数，不接真实后端，改动不落盘、录音/上屏为假。

| 项 | 值 |
|---|---|
| 组件 | UI↔后端 IPC |
| 版本-构建 | 0.1.0-dev 早期 |
| 运行环境 | WebView2 |
| 可复现性 | always |

**Steps to Reproduce**：1. 改设置/加热词；2. 重启。
**Actual Results**：不持久化、录音上屏为模拟。
**Expected Results**：全部接真实后端并落盘 config.json。
**证据**：docs/evidence/2026-11-21-shell/。
**分析**：事实=页面内部函数未接 IPC；重写 real_override/新 UI 原生接 IPC 后真实。
**处置**：CLOSED；根因=模拟层未替换；修复=新 UI 全控件接 IPC + 后端落盘；验证=selftest+截屏+config.json 落盘。

### BUG-006 · 热力图比例失调且放错页

**Overview**：原型热力图格子 100% 拉伸比例失调，且放在关于页而非历史页。
**处置**：CLOSED；根因=grid 1fr 拉伸+位置错；修复=11px 固定格+移历史页+真实聚合；验证=94 断言+截屏。

### BUG-007 · Toast 悬停展开频繁闪烁

**Overview**：展开间距小于条目高度，鼠标落缝反复 enter/leave 导致塌缩展开抖动。
**处置**：CLOSED；根因=死区抖动；修复=自适应间距+pointerenter/leave+140ms 宽限+悬停暂停消失；验证=94 断言。

### BUG-008 · 首启引导做成设置页内演示动画

**Overview**：把"首启引导"做成设置页里自动播放的演示动画，非真实首次运行流程。
**处置**：CLOSED；根因=语义误用；修复=ADR-003 独立全窗首启向导（四步真配置）；验证=截屏+无头。

### BUG-009 · 设置里换输入设备不生效

**Overview**：Recorder 只在首次录音时创建，之后一直复用；改设置里的输入设备不会重建采集流，必须重启程序。

| 项 | 值 |
|---|---|
| 组件 | main.rs（StartRec / LevelTest） |
| 版本-构建 | 0.1.0-dev |
| 运行环境 | Win10 19045 · CABLE Output / USB 麦克风 |
| 可复现性 | always |

**Steps to Reproduce**：1. 设置里把输入设备从 CABLE Output 换成 USB 麦克风；2. 直接按住热键录音。
**Actual Results**：仍是旧设备在采集（电平表也不变）。
**Expected Results**：换设备后下一次录音立即用新设备。
**证据**：`config.json` settings.dev 已改，`data/last.wav` 仍来自旧设备。
**分析**：事实=`Recorder::new` 仅在 `rec` 为 None 时执行；`SaveConfig` 不清空。
**处置**：CLOSED；根因=采集流复用未随配置失效；修复=Recorder 记录 pref，StartRec/LevelTest 发现 pref 变化即重建；验证=实机换设备后电平表随新设备变化。

### BUG-010 · 静音录音照样送识别

**Overview**：只判断样本数 <1600，不判断电平。整段数字静音也照跑识别，SenseVoice 对空音输出空串或"我/嗯"，界面仍提示"识别完成"，用户看不出声路断了。

| 项 | 值 |
|---|---|
| 组件 | main.rs（process_utterance） |
| 版本-构建 | 0.1.0-dev |
| 运行环境 | Win10 19045 |
| 可复现性 | always |

**Steps to Reproduce**：1. 输入设备选 CABLE Output；2. SayAll 未往 CABLE 送声时按住热键 10 秒；3. 松开。
**Actual Results**：历史新增一条 10.33s、文本"我"的记录；`data/last.wav` 峰值 0。
**Expected Results**：直接判空并提示"没收到声音"。
**证据**：`data/last.wav` 全零（峰值 0/RMS 0）；VocoType 同刻日志 `max=-200.0dB`；18 条历史中 12 条空文本。
**分析**：事实=无电平门槛；噪声/静音被当有效语音。
**处置**：CLOSED；根因=缺少静音门限；修复=重采样后算峰值，<0.003（约 -50dBFS）直接返回"没收到声音 · 检查输入设备"，不进 ASR、不写历史；验证=实机静音录音得到提示且无幻觉文本。

### BUG-011 · 语音条只在主窗口内

**Overview**：录音状态条是主窗口里的一个 div，主窗一收进托盘就完全看不到；也没有桌面置顶浮条，用户无法确认是否真在录音。

| 项 | 值 |
|---|---|
| 组件 | bar.rs（新增）/ ui/index.html |
| 版本-构建 | 0.1.0-dev |
| 运行环境 | Win10 19045 · 2560×1440 |
| 可复现性 | always |

**Steps to Reproduce**：1. 关闭主窗口（收起托盘）；2. 按住热键说话。
**Actual Results**：桌面没有任何录音提示。
**Expected Results**：桌面底部居中、任务栏之上出现置顶语音条，显示真实电平波形与状态。
**证据**：`docs/evidence/2026-11-21-bar/`（浮条截图 + 窗口样式）。参考 VocoType 1.6.1 的 `floating_ball` 独立窗口做法（Tauri alwaysOnTop/skipTaskbar/transparent）。
**分析**：事实=状态条绑在主窗 DOM；无独立窗口。
**处置**：CLOSED；根因=形态错误（页面内元素≠桌面浮层）；修复=新增 `src/bar.rs` 独立置顶窗口（WS_EX_NOACTIVATE|WS_EX_TOOLWINDOW、屏幕外预热后移入），电平由 cpal RMS 实时推送。
**返工**：首版做成 480×76 深色胶囊，与定稿 voice-note 不符；已重做为 **150×30 voice-note**（按钮22/柱宽1.5/时间9.5px，录音态红底、柱高实时驱动、从右往左流逝），窗口 158×38 留 4px 阴影位。证据 `docs/evidence/2026-11-21-bar/03-bar-150x30-live.png`。

### BUG-012 · 模型目录/下载路径显示错误

**Overview**：设置页「下载至」硬编码 `F:\MiniVoco`，但程序真实根目录是 `F:\MiniVoco\app`（exe 同级有 runtime/），模型实际在 `app\models`；「模型目录」输入框取 `settings.mdir`（默认空串）→ 显示空白，用户看不到生效路径。

| 项 | 值 |
|---|---|
| 组件 | app/ui/index.html:510 / :667，src/main.rs:392-393 |
| 版本-构建 | 0.1.0-dev |
| 运行环境 | Win10 19045 |
| 可复现性 | always |

**Steps to Reproduce**：打开设置页，看「识别引擎」卡片里的「下载至」和「模型目录」。
**Actual Results**：下载至显示 `F:\MiniVoco`（少一级 app）；模型目录空白。
**Expected Results**：两者都显示实际生效目录 `F:\MiniVoco\app\models`；自定义后显示自定义值。
**证据**：`docs/evidence/2026-11-21-ui-audit/01-current-settings.png`、`03-model-chain.txt`。
**分析**：两层原因：① HTML 写死 `F://MiniVoco`；② `refreshChips()` 每次渲染都执行 `$('#dl-dest').textContent = S.settings.mdir`，mdir 为空时把路径清成空白——即使后端推了正确路径也会被覆盖。
**处置**：CLOSED；修复=新增后端 `push_model()`（`asr::check` 扫目录得出真实路径与 model/tokens 是否存在）→ 前端 `__realModel` 填入 `#dl-dest`、`#mdir`（`data-default-dir` 保存默认值，输入等于默认值时仍按空串存，保持"跟软件根目录走"）；`refreshChips` 改为回退到默认路径；启动时前端主动发 `getModel`，不依赖推送时序；顺带 `Asr::locate` 补 tokens.txt 校验。
**验证**：`MODELJSON {"dir":"F://MiniVoco//app//models","ok":true}`；截图 `docs/evidence/2026-11-21-ui-audit/04-model-path-fixed.png`。

### BUG-013 · "已下载"状态写死

**Overview**：`Config.downloaded.sensevoice` 默认就是 `true`（config.rs:116），UI 的 `#mpstate` 初始也写死「已下载」（index.html:501）。删掉/换掉模型文件，界面照样显示已下载；首启第 1 步读同一个标志，直接显示「已就绪」，永远不会真的下载。

| 项 | 值 |
|---|---|
| 组件 | src/config.rs、app/ui/index.html:501/:745 |
| 版本-构建 | 0.1.0-dev |
| 可复现性 | always |

**Steps to Reproduce**：把 `models` 目录改名后再打开程序。
**Actual Results**：设置页与首启仍显示「已下载/已就绪」。
**Expected Results**：按磁盘实际文件（model.int8.onnx + tokens.txt）判定。
**证据**：`03-model-chain.txt`。
**分析**：事实=状态来自配置布尔值，不来自文件系统。
**处置**：OPEN。

### BUG-014 · 模型下载功能未实现

**Overview**：`downloadEngine` 只发 `{cmd:'download'}`，后端 `Cmd::Download` 把 `downloaded.sensevoice` 置 true 再弹「已就绪」，**没有下载地址、没有 HTTP 请求、没有进度、不落盘**。全项目 grep `http` 命中 0。首启第 1 步因此形同虚设。

| 项 | 值 |
|---|---|
| 组件 | src/main.rs Cmd::Download、app/ui/index.html:702 |
| 版本-构建 | 0.1.0-dev |
| 可复现性 | always |

**Steps to Reproduce**：空模型目录启动 → 首启第 1 步 → 点下载。
**Actual Results**：瞬间提示已就绪，磁盘没有新增文件；下一步识别失败。
**Expected Results**：真实下载（模型站地址+校验+进度+解压到目标目录）。
**证据**：代码 + `03-model-chain.txt`；`src/` 内 0 个 http(s) 地址。
**处置**：OPEN（需先定模型源：官方 sherpa-onnx release / ModelScope）。

### BUG-015 · 模型加载无预检、无状态，每次识别重开进程

**Overview**：启动不校验模型；`Asr::locate` 在每次识别时才执行，只查 `model.int8.onnx` 不查 `tokens.txt`；每次识别新起 `sherpa-onnx-offline.exe` 重新加载 237MB 模型（实测 1.4–2.2s）。缺模型/路径错只在用户说完话后弹 toast。

| 项 | 值 |
|---|---|
| 组件 | src/asr.rs:16-55、src/main.rs process_utterance |
| 版本-构建 | 0.1.0-dev |
| 可复现性 | always |

**Steps to Reproduce**：1. 把 mdir 指向空目录；2. 按住热键说话。
**Actual Results**：说完才报「未找到 SenseVoice 模型」，且录制内容丢失。
**Expected Results**：启动即校验并显示「模型加载中/就绪/缺失」，缺失时禁用录音并给修复入口。
**证据**：`--selftest` 实测 2169ms；`src/asr.rs` 无 tokens 校验。
**处置**：`StartRec` 开麦前调用 `asr::check`，模型/必需文件缺失则清状态、提示、写日志并直接返回；前端 `syncRecReady` 在模型未就绪时禁用录音按钮，`startRec` 也加守卫。录音入口不再等到说完才报错。每次识别仍按 ADR-002 使用 CLI 子进程，常驻模型另立性能项，不属本条 UX 门禁。

**验证**：`verify/model-gate-check.js` 未下载 FireRed 时按钮 disabled、`startRec` 被拒绝且历史不变；切到已下载 SenseVoice 后按钮恢复、录音态进入 `rec`。证据 `docs/evidence/2026-11-27-m11-bugfix/BUG-015/`。

### BUG-016 · 计算设备只有 CPU

**Overview**：原型是 `CPU / GPU (CUDA) / 自动` 三分段；当前只有 CPU，另两档变成一行灰字「GPU(CUDA) 后续版本开放」。CUDA 推理与失败自动降级均未实现。

**处置**：OPEN（M6）；证据 `01-current-settings.png` vs `02-prototype-settings.png`。

### BUG-017 · LLM 润色整块未实现

**Overview**：原型「热词与纠错」页有「可选：识别结果二次纠错润色（默认关）」整块（服务商/API 地址/API Key/模型）；当前 UI 完全没有这块，`settings.llm` 是死开关，后端无任何 LLM 调用。

**处置**：OPEN（M6）。

### BUG-018 · 界面与定稿样板不符

**Overview**：CSS 令牌与样板一致，但结构与细节缺了 6 处：
1. 左侧导航项**没有图标**（原型每项 24px SVG：设置/历史/热词/关于）——index.html:466-469。
2. 卡片标题**没有图标**（原型 h3 前有键盘/波形/芯片/文字图标）——index.html:477/488/497/517。
3. 窗口用**系统标题栏**（截图顶部白色标题栏+最小化/最大化/关闭）；原型是无边框自绘窗口，侧栏顶到窗口边。
4. 右侧是**系统原生宽滚动条**；原型是细滚动条（项目内 `scrollbar` 样式 0 处）。
5. 「下载至」注释缺图标与后半句「改路径后下载与加载都跟随新路径」。
6. 计算设备少两档（见 BUG-016）。

**证据**：`docs/evidence/2026-11-21-ui-audit/01-current-settings.png` 与 `02-prototype-settings.png` 对照。
**处置**：导航图标、卡片图标、自绘无边框标题栏、细滚动条、下载至注释已在后续 UI 中补齐；仅剩计算设备 GPU/自动档，随 BUG-016/M6。证据 `docs/evidence/2026-11-27-m11-bugfix/BUG-018/`。

### BUG-019 · 自定义模型路径不校验、不即时生效

**Overview**：改「模型目录」只把字符串存进 config，不校验目录内是否有 `model.int8.onnx` + `tokens.txt`，也不重建/预检；下一次识别才用新路径，填错只会在说话后失败。

**处置**：浏览与手输统一走 `download::validate_dir`；新增 `ValidateModelDir` 命令，UI 手输目录不再先保存，校验失败 toast 并恢复已生效路径，成功才写 `mdir/engine`。识别每次重读 config，因此下一次识别即用新路径，无需重启。

**验证**：`verify/model-dir-check.js` 非法目录 → config 不变、输入恢复、提示缺文件；合法目录 → config `mdir/engine` 更新、`__modelReady.sensevoice=true`；随后 `--bar-wav-test` 用新目录识别 88 字完成。证据 `docs/evidence/2026-11-27-m11-bugfix/BUG-019/`。

### BUG-020 · 热键失效：裸右Alt不触发 + 普通键被吞

**Overview**：两件事同一个根因——热键走 `RegisterHotKey`：
1. **裸右Alt永远不触发**。`RegisterHotKey` 对 `VK_RMENU` 单独注册会返回成功，但按键时**不产生 WM_HOTKEY**（实测 F9 能收到、AltRight 收不到）。所以把热键设成右Alt后，热键等于没设。
2. 配成 `Delete`/`H` 这类普通键时该键被系统级吞掉，任何软件里都按不动。

用户现象：「窗口开着能点按钮出字，关掉/切后台就完全没用」——因为唯一入口是页面按钮，热键从来没生效。

| 项 | 值 |
|---|---|
| 组件 | src/main.rs 热键注册（global-hotkey 0.10 → RegisterHotKey） |
| 版本-构建 | 0.1.0-dev |
| 运行环境 | Win10 19045 |
| 可复现性 | always |

**实验**：独立窗口注册 `RegisterHotKey(hwnd, id, 0, VK_RMENU)` → 注入右Alt → WM_HOTKEY = 0；同法注册 F9 → WM_HOTKEY = 1。日志实锤：18:43 前所有录音都来自页面/托盘按钮，热键从未触发。
**Expected Results**：右Alt按住说话，主窗关闭/后台也生效，且不吞普通键。
**处置**：CLOSED；根因=RegisterHotKey 不支持纯修饰键做按住热键；修复=改用 `WH_KEYBOARD_LL` 低级键盘钩子（`kbd_proc`，按住/切换两种模式，不拦截按键、一律 CallNextHookEx），配置改为 `hotkey_vk`（code→VK + 修饰位）；验证=注入右Alt → 日志出现「录音无声/识别完成」；主窗 WM_CLOSE 收进托盘后再按右Alt，18:44:25 仍触发识别。
**已知冲突**：VocoType 也用右Alt（同为 LL 钩子），两个同时跑会同时触发，测 MiniVoco 时先退出 VocoType 或换键。
**证据**：`docs/evidence/2026-11-21-voicetype-probe/02-facts.txt`、`app/data/logs/minivoco.log`。

### BUG-021 · 无单实例保护

**Overview**：没有互斥量。双开 = 两个托盘、两次热键注册（第二个静默失败）、两个进程同时整写 `config.json`，互相覆盖。

**处置**：CLOSED；见 BUG-054。会话级全局互斥量，第二次启动创建窗口/WebView/钩子前退出并激活已有主窗；测试豁免已移除，不同目录副本/旧环境变量也不能启动第二个 GUI。

### BUG-022 · config.json 非原子写，解析失败静默回默认

**Overview**：`fs::write` 直接覆盖，`Config::load` 解析失败时静默返回默认值。写到一半崩溃/断电 = 设置、热词、历史全丢且无提示；每次写日志都会整写一次 config，命中概率不低。

**处置**：CLOSED；见 BUG-053。`Config::save` 改 tmp + fsync + `.bak` + rename 原子写；`load_with_report` 主配置损坏回退 `.bak` 并写日志/补回主文件；`Cmd::Log` 仍只追加日志文件，不整写 config。

### BUG-023 · 页内语音条与桌面语音条重复显示

**Overview**：主窗左下角原本有一个 170×32 的页内语音条（原型里的悬浮胶囊），桌面又有一条置顶语音条，同一状态两处显示；用户明确要求语音条只在桌面出现。

**处置**：CLOSED；修复=`app/ui/index.html` 与 `verify/build-app.js` 同时加 `.floatpill{display:none!important}`（保留 DOM 以免打断已有 JS 引用）；验证=主界面截图无页内浮条，桌面浮条正常。

### BUG-024 · 热力图不铺满、内层再套一张卡

**Overview**：识别历史页的热力图是 12 周 × 11px 固定格，只占卡片左侧约 1/3；`.heat` 自己又带边框/阴影/白底，套在 `.group` 卡片里形成"卡中卡"，看着像一层浮在另一层上；展开箭头用的是字符 `⌄`，旋转 180° 后被字体替换成彩色怪异字形。

**处置**：CLOSED；
1. 铺满：格子改为 52 列 × 7 行、`minmax(0,1fr)` + `aspect-ratio:1`，横向撑满卡片（12 周要铺满同一张卡，格子得 80px 宽、7 行就是 600px 高，不现实；52 周正好 ~18px 格子）；
2. 图层：去掉 `.heat` 的边框/白底/阴影，只保留外层 `.group` 一张卡；
3. 展开面板：`overflow` 放开，改用 `visibility` 控制收起，避免裁切与叠层残影；
4. 箭头换成内联 SVG，悬停提示补 `title` 防裁切。
**证据**：`docs/evidence/2026-11-21-ui-audit/05-heatmap-fixed.png`。

### BUG-025 · 模型下拉行丢了「快/准」评分

**Overview**：原型 model-picker 每行右侧有「快●●●●● / 准●●●○○」五项圆点评分（speed/intel 1–5），当前 UI 的 `.mrt` 样式还在，但 `mpRender` 只输出模型名，评分整块没渲染。

**处置**：CLOSED；按原型数据恢复：SenseVoice 快5/准3、Qwen3 快3/准4、FireRed 快2/准5；补 `.mrt .dots` 样式与 `dots()` 函数。
**返工**：首版评分列宽随内容浮动，三行不对齐；已下载行右侧缺少占位，与「下载」按钮错位。二次修复：评分列固定 140px（两列各 64）、右侧动作槽固定 56px，已下载行显示绿色「已下载」标签占位；下拉宽度 330→420，保证模型名不被省略号截断。证据 `docs/evidence/2026-11-21-ui-audit/07-model-ratings-aligned.png`。

### BUG-026 · 原型交互组件未实装

**Overview**：原型里的六处交互在真实界面里没有落地：消息提示互相覆盖（不是堆叠）、删除热词一键直删无确认、清空历史用系统 confirm、统计数字直接跳变、暗色主题按钮存在但 `html.dark` 无令牌、点阵球缺失、搜索只过滤历史没有多源汇总。

**处置**：CLOSED；
1. `toast()` 重写为最多 3 条向上堆叠（`layoutToasts` 按高度累加偏移）；
2. 热词删除改行内「删除/取消」3.2s 超时还原；清空历史改按钮两步确认；
3. `roll()` 520ms ease-out 滚轮，接四个统计值；
4. 补 `html.dark` 全套令牌 + `.btn` hover 暗色修正，`applyTheme` 后重绘点阵球；
5. `#orb` 5×5 canvas，idle 静态、rec/busy 波动、颜色取主题令牌；
6. `renderSearch()` 汇总热词/学习/历史三源，输出「已检索 N 处本地来源」+ 三张命中卡片 + 前 6 条命中。
**验证**：暗色主题与点阵球已截图确认（`docs/evidence/2026-11-21-ui-audit/08-dark-orb.png`）；其余四项为代码级实现，待实机点按确认。

### BUG-027 · 关于页「程序目录」永远空白

**Overview**：关于页「程序目录」始终显示"读取中…"或空白，而模型目录/配置文件/日志文件都正常。同一对象、同一循环，只有 `root` 没写进去。

**根因**（两层，和 BUG-012 同源）：
1. 路径推送的键列表写成了 `['exe','models','config','logs']`，漏了 `root`；而页面上的元素 id 是 `about-root`（`exe` 键写了个不存在的元素）。
2. `refreshChips()` 里还有一句 `$('#about-root').textContent = S.settings.mdir`，每次渲染都用空 mdir 覆盖。

**处置**：CLOSED；键列表改为 `['root','models','config','logs']`，删掉 `refreshChips` 的覆盖语句；顺带把重复的「程序位置 / 软件目录」两行合并为「程序目录」一行（显示 `F:\MiniVoco\app`）。
**证据**：`docs/evidence/2026-11-21-ui-audit/13-about-program-dir.png`。

### BUG-028 · 圆角外露出白色方块

**Overview**：软件本体做了 12px 圆角，但圆角外的 24px 区域显示成一块白色方块，把圆角和投影全盖住。

**根因**：圆角要透出桌面，必须**两层都透明**——winit 窗口 `with_transparent(true)` 和 wry `WebViewBuilder::with_transparent(true)`。当时只设了窗口，WebView2 控制器自己画了一层不透明白底，正好铺满整个窗口客户区。

**处置**：CLOSED；主 WebView 补 `.with_transparent(true)`；body 也设 `background:transparent`（原本已设）。
**验证**：左上角放大可见圆角弧线与桌面透出（`docs/evidence/2026-11-21-ui-audit/16-transparent-corner.png`）。

### BUG-029 · 拖动标题栏卡死

**Overview**：自绘标题栏按下拖动后，窗口标题变成「MiniVoco（未响应）」，界面完全卡住，只能强杀。

**根因**：`Window::drag_window()` 内部发 `WM_NCLBUTTONDOWN(HTCAPTION)`，Windows 随即进入**模态移动循环**（系统自己接管鼠标、直到松开）。这个循环跑在我们的事件线程上，消息泵被占住，WebView2 的合成消息得不到处理，超过 5 秒系统就判定无响应。窗口没设透明之前系统标题栏是原生的、由 DWM 处理移动，所以没暴露；改成自绘标题栏后才踩到。

**处置**：CLOSED；废弃 `drag_window`，改为
1. 前端 `pointerdown` 记下 `screenX/screenY`，发 `winDragStart`；
2. `pointermove` 把累计位移发 `winMove(dx,dy)`；
3. 后端按"按下时的窗口位置 + 位移"调 `SetWindowPos(SWP_NOSIZE|SWP_NOZORDER|SWP_NOACTIVATE)`，全程不阻塞消息泵；
4. `pointerup/cancel` 发 `winDragEnd` 清状态。
**验证**：模拟从标题栏拖 100×50，窗口由 (100,60) → (200,110)，`SendMessageTimeout(WM_NULL)` 返回正常（不卡）。

### BUG-030 · UI 日志导致 config.json 被反复整写

**Overview**：每次页面调用 `log()`（识别、切页、保存设置都会触发）都会走 `Cmd::Log`，把整份 config.json 重新序列化写盘。config 里还带 history（最多 100 条）与 logs（最多 200 条），单次写入可达数百 KB，连续操作时磁盘 IO 被成倍放大，且写盘期间持有 config 锁，会阻塞其他读写。

**处置**：CLOSED；`Cmd::Log` 改为只追加 `data/logs/minivoco.log`，`config.logs` 保留为内存滚动窗口（上限 200），不再随每条日志落盘。
**顺带**：清理 7 处死代码（`push_paths`、`Cmd::InjectReal`、`audio::keep_alive`、`audio::current_device_name`、`config::is_modifier_code`、`correct::diff_candidate`、`output::send_unicode`）与 3 处未读字段（`App.tray`、`DragState.start_cursor`、`Change.to/layer`），编译告警 13 → 0；`push_model` 不再每次把整份 JSON 打进日志。

### BUG-031 · 「内存占用」只算主进程，漏掉 WebView2

**Overview**：关于页显示「内存占用 21MB」，看起来漂亮但不真实。WebView2 的渲染/GPU/网络进程是独立进程，占了绝大部分内存，原实现只调 `GetProcessMemoryInfo(GetCurrentProcess())`，等于只统计了壳。

**实测对比**（同一时刻，系统 tasklist 交叉核对）：
| 统计口径 | 数值 |
|---|---|
| 只算主进程（旧实现） | 26MB |
| 主进程 + 8 个子孙进程（新实现） | 490–495MB |

**处置**：CLOSED；改为 `CreateToolhelp32Snapshot` 枚举进程树，按 parent PID 广度优先收集全部子孙进程，逐个 `GetProcessMemoryInfo` 求和；显示改为「内存占用 495MB · 8 进程」；`about_to_wait` 每 2 秒推送一次；徽章可点击立即重测。
**验证**：连续两次采样得到 490MB → 495MB，确认在刷新而非静态值。

### BUG-032 · 导航左侧黑线 + 麦克风按钮位置错误

**Overview**：两处形态问题：
1. 左侧导航「通用设置」旁多出一条 3px 黑色竖线——是上轮加的滑动指示条 `.navind`，与设计稿不符且视觉突兀；
2. 白色方形麦克风按钮位于主窗右下角，用户要求它是**桌面上常驻的悬浮点阵球**，而不是软件内的控件。

**处置**：CLOSED；
1. 删除 `.navind` 的样式、元素与刷新函数；
2. 新增 `src/orb.rs`：独立置顶窗口 + WebView 渲染 56px 圆球 + 5×5 点阵；常驻桌面右下角、置顶、可拖动；**左键开始/停止录音、右键原生菜单**；录音态点阵按真实电平绽放，识别中/出错换色；设置页新增「悬浮状态球」开关；
   - **实现弯路**：首版用 GDI 分层窗口（`WS_EX_LAYERED` + `UpdateLayeredWindow`），像素透明成功，但窗口收不到任何鼠标消息（`WindowFromPoint` 命中、独立线程自带消息循环、`SendMessage` 直投都试过，`WM_LBUTTONDOWN` 仍不到），点击拖拽全废。改用 WebView 后 pointer 事件正常。
3. 删除主窗内 `#tray` 整块（含菜单与 JS 绑定）。
**验证**：拖拽实测球体移动 55×56（x 被屏幕右缘截断）、左键开关录音（日志 01:44:52 输出 25 字）、右键弹出系统菜单（窗口类 `#32768`）；主窗右下角已无按钮。

### BUG-033 · 截图时窗口外浮现 1px 系统边框

**Overview**：截图里软件外侧多出一圈细边，不像 CSS 阴影，像系统画的框。

**根因**：Win11 会给每个顶层窗口画 1px 描边（`DWMWA_BORDER_COLOR` 默认为系统强调色/灰）。窗口设了透明 + 自绘圆角后，这圈描边没有消失，叠在 CSS 圆角外沿。

**处置**：CLOSED，分两步：
1. `DWMWA_BORDER_COLOR = DWMWA_COLOR_NONE(0xFFFFFFFE)`、`DWMWA_WINDOW_CORNER_PREFERENCE = DONOTROUND`（圆角交给 CSS）；
2. **关键一步**：剥离窗口样式位 `WS_CAPTION | WS_THICKFRAME | WS_SYSMENU | WS_MAXIMIZEBOX | WS_MINIMIZEBOX`，再 `SetWindowPos(SWP_FRAMECHANGED)` 让系统重算非客户区。只做第 1 步时，样式位还在，系统仍按"有边框窗口"处理，透明窗口左上角会补画标题栏残影（实测 `WS_CAPTION=True`，窗口仍是 1220×900 无额外 NC 区，但视觉上能看到标题残影）。

**两次踩坑记录**：
- 曾把 `DWMWA_NCRENDERING_POLICY` 设成 `DISABLED`，结果 `WS_CAPTION` 让系统标题栏整条回来，该属性不能动；
- 只删 DWM 描边不删样式位，标题栏残影仍在。
**验证**：`GetWindowLongPtrW(GWL_STYLE)` 返回 `0x16000000`（CAPTION/THICKFRAME 均为 False），左上角截图无标题栏残影（`docs/evidence/2026-11-21-ui-audit/19-caption-stripped.png`）。

### BUG-034 · 导航选中态过淡、无动效

**Overview**：左侧导航选中项只是浅灰底 + 加粗，和未选中项区分度低，且切换时没有任何动效。

**处置**：CLOSED；
- 选中：底色加深 + `inset` 顶部高光 + 底部 1px 阴影，图标放大 1.08 并转为主色；
- 左侧 3px 主色条，`height 0→22px` 用 `cubic-bezier(.34,1.3,.64,1)` 弹入；
- 未选中项悬停有 60% 淡化底色；按下 `scale(.985)`；
- 暗色主题单独一套选中底色（`#232328`），避免浅色高光在深色上脏。

### BUG-035 · 启动界面全白：主 WebView 被悬浮球建窗事件缩成 72×72

**Overview**：BUG-032 把悬浮球改为独立 winit 窗口后，启动只看到窗口白底 + 左上角一小块（Logo 黑点），用户反馈「连界面都没了」。

**取证**（运行中进程，Win32 实测）：
- 主窗 `client = 1180×820`；
- 子窗口 `WRY_WEBVIEW = 72×72`（正好等于悬浮球窗口尺寸），位置贴在主窗左上 (0,0)；
- 该 WebView 内 `Chrome_WidgetWin_1` 标题 = `MiniVoco`，WebView2 渲染/GPU/网络进程齐全 → 页面本身加载成功，只是视口被裁成 72×72；
- `GWL_STYLE = 0x16000000`，无 `WS_CAPTION / WS_THICKFRAME`。

**根因**：
1. `window_event` 只按 `bar_id` 过滤了语音条，没有过滤悬浮球窗口；
2. 悬浮球以 72×72 建窗时，winit 派发 `WindowEvent::Resized(72×72)`（orb 的 `WindowId`），该事件落入主窗处理器并执行 `webview.set_bounds(72×72)`；
3. wry 0.57.3 的 `build_as_child` 只在非 child WebView 上安装父窗子类（源码 `if !is_child { attach_parent_subclass }`），后续窗口变化不会自动同步尺寸 → WebView 永远停在 72×72；
4. 主 WebView 初始 bounds 走 wry 默认 200×200，也未显式铺满（第二隐患）。
   同一路由缺陷还会让 orb 的 `CloseRequested` 隐藏主窗。

**处置**：CLOSED；
- `window_event` 改为按 `Window::id()` 路由：只处理主窗事件；语音条只处理自己的关闭；悬浮球等窗口一律忽略；
- `build_main` 为 WebView 显式 `with_bounds(窗口 client 逻辑尺寸)`，不再依赖默认值；
- `Resized` 增加 0×0（最小化）护栏；
- 主窗改为 `with_visible(false)` 建窗，剥完样式位 + WebView 就绪后再首次显示——否则 DWM 会在透明边距上缓存一条系统标题栏残影（本次实测复现，hide/show 后才消失）；
- 悬浮球右键「隐藏」时同步把设置页开关置为关，避免 UI 状态漂移。

**回归回路**：新增 `verify/ui-size-check.ps1`，断言主 WebView 子窗尺寸 == 主窗 client 尺寸。
- 修复前：`FAIL | client=1180x820 | WRY_WEBVIEW 72x72`
- 修复后：`PASS | client=1180x820 | webview=1180x820`

**验证**：启动 / 最大化 2560×1400 / 还原 1180×820 均 PASS；拖动悬浮球 80×44 后主 WebView 仍 PASS；右键隐藏悬浮球 → 主窗仍可见且 PASS；设置页开关重新打开 → 悬浮球恢复；实机截图完整 UI、透明边距透出桌面、顶部无标题栏残影。

### BUG-036 · 悬浮球外的正方形白框/阴影（录音时变红）

**Overview**：悬浮球本体是圆形，但外面有一层淡淡的方形外框；录音变红时方框也跟着发红。

**取证**：
- 悬浮球窗口 72×72，但 `GWL_STYLE = 0x16CB0000`，仍带 `WS_CAPTION | WS_SYSMENU | WS_MINIMIZEBOX | WS_MAXIMIZEBOX`；`GWL_EXSTYLE = 0x08040198`，带 `WS_EX_WINDOWEDGE`；
- 放大截图：56px 黑圆背后是一整块**不透明白色 72×72 方形**，边界清晰；
- 主窗对照：`GWL_STYLE = 0x16000000`，透明边距可透出桌面。

**根因**：
1. orb 从未调用主窗那套 `strip_window_styles` / `strip_dwm_frame`，以带框状态显示；DWM 按有框窗口合成，WebView 透明区底下是窗口白底 → 圆形球外出现白方块，1px 框架边被红色辉光染红；
2. 带框建窗时系统按标题栏最小宽度把窗口撑到 **170×72**（再被挤回屏幕内），默认位置也跟着偏；
3. winit 在 `show()` 时会把 `WS_OVERLAPPEDWINDOW` / EX 样式**重新套回来**（主窗实测也会从 `0x16000000` 回到 `0x16CF0000`），只在建窗时剥一次不够。

**处置**：CLOSED；
- `strip_window_styles` / `strip_dwm_frame` 提为 `pub(crate)`，并补清 `WS_EX_WINDOWEDGE | WS_EX_CLIENTEDGE`；
- orb 改为隐藏建窗 → 剥样式 → 装 WebView → 按配置显示；`set_visible(true)` 每次显示后再剥一次、补 `NOACTIVATE | TOOLWINDOW`、强制物理 72×72 并回写最后位置；
- 主窗新增 `restyle_window`：首次显示、托盘打开、最大化后各补剥一次，防止 winit 复位。

**回归回路**：`verify/orb-frame-check.ps1`
- 修复前：`FAIL | size=170x72 style=0x16CB0000 ex=0x08040198`
- 修复后：`PASS | size=72x72 style=0x16000000 ex=0x08040098`

**验证**：空闲态桌面放大截图无白方块；点球录音红态为红圆 + 红色圆形辉光、无方框；拖到桌面另一处再拖回（72×72 跟随）；设置页关/开悬浮球 → 回到右下角 72×72 且样式干净；主窗 `verify/ui-size-check.ps1` 仍 PASS。

### BUG-037 · 顶部系统标题栏长条反复出现（最小化/还原后复现）

**Overview**：主窗顶部反复出现一条 22px 的浅色 "MiniVoco" 长条（悬浮球顶部也曾出现 "MiniVoco ..."）；按下自绘最小化按钮再还原后必现。用户多次反馈「又出来了」。

**取证**：
- 长条出现时 `GWL_STYLE = 0x16000000`（无 CAPTION/THICKFRAME），`GetClientRect` 仍是 1180×820；
- `PrintWindow` **看不到**长条，但 `GetWindowDC` BitBlt **能看到** → 是窗口的非客户区绘制，不是网页内容；
- 把主窗 `ShowWindow(SW_HIDE)` 后长条消失 → 长条挂在窗口上，不是独立浮层；
- 执行一次 raw `hide → show` 后长条消失，直到下一次最小化/还原；
- 真实鼠标点击自绘「最小化」→ `IsIconic=True` → 还原后长条必现；
- **用户补充的真实触发路径**：按 `PrintScreen` / `Alt+PrintScreen` 调出 Greenshot（配置 `RegionHotkey=PrintScreen`、`WindowHotkey=Alt+PrintScreen`）→ 截图 overlay 抢焦点/激活切换 → 顶部 `MiniVoco` 长条出现并保持；旧版可稳定复现。

**根因**：
1. winit 的 `WindowState::to_window_styles()` 对顶层窗口**永远**写入 `WS_CAPTION | WS_BORDER | WS_SYSMENU`；`decorations(false)` 是靠 `WM_NCCALCSIZE` 把客户区撑满实现的，样式位仍在；
2. 我们事后 `SetWindowLong` 剥掉样式位，但每次 `show/minimize/maximize` winit 会重新套回样式，Windows/DWM 在切换瞬间重画一条非客户区标题栏，残留在窗口 DC 顶部；
3. `DWMWA_NCRENDERING_POLICY` 关闭 + 事后重画都治不彻底，因为 NC 绘制在 show/还原时会被重新触发。

**处置**：CLOSED，四层一起上（主窗/悬浮球/语音条都装）：
1. **`WM_STYLECHANGING` 子类守卫**：在 winit `SetWindowLong` 真正生效前改写 `styleNew`，剥掉 `WS_CAPTION/WS_THICKFRAME/WS_SYSMENU/WS_MAX/MINBOX` 和 `WS_EX_WINDOWEDGE/CLIENTEDGE`；悬浮球额外强制 `NOACTIVATE|TOOLWINDOW`。样式永远不会变回"有框"。
2. **NC 绘制消息拦截**：子类直接返回 `WM_NCPAINT / WM_NCUAHDRAWCAPTION / WM_NCUAHDRAWFRAME = 0`，`WM_NCACTIVATE = 1`，非客户区一律不画。
3. **`DWMWA_NCRENDERING_POLICY = DISABLED`（官方值 2）**：样式位已由守卫永久剥离，关闭 NC 渲染不会像 BUG-033 那样把标题栏带回来（windows crate 的 `DWMNCRP_*` 常量值与官方相反，代码里用裸值 2 并注明）。
4. **首帧清理**：主窗/悬浮球在 winit 首次 show 之后立刻做一次 raw `hide → show`（一帧），丢掉 DWM 已经合成的带框首帧。

**回归回路**：`verify/frameless-guard-check.ps1` 模拟 winit 套回完整 `WS_OVERLAPPEDWINDOW + EX 边框`：
- 无守卫：`style` 变成 `0x16CF0000` / 悬浮球 `0x16CB0000`；
- 有守卫：主窗保持 `0x16000000`、悬浮球保持 `0x06000000`，且 `NOACTIVATE|TOOLWINDOW` 仍在 → `PASS`。

**验证**：
- 冷启动截图顶部无长条；
- 真实鼠标点自绘「最小化」→ `IsIconic=True` → 还原 → 顶部仍无长条；
- **截图键触发实测**：`PrintScreen` 区域选择（悬停主窗）→ `Esc`；`Alt+PrintScreen` 窗口捕获 → 关闭 Picker；两次之后顶部均无长条，`PrintWindow` / `GetWindowDC` 也干净；
- 设置页打开悬浮球：球在右下角 72×72，上方无 "MiniVoco ..." 长条；再关掉恢复原设置；
- `verify/ui-size-check.ps1`、`verify/orb-frame-check.ps1` 均 PASS。
  备注：Greenshot 自己的坐标提示/高亮/Picker 是截图工具 overlay，不是软件本体。

### BUG-038 · 输入后光标闪烁相位不重置，刚输入时光标短暂消失

**Overview**：B2 首次自测截图里中文已输入，但单行输入框看不到光标；同一页面另一张截图又能看到，表现随时机变化。

**取证**：
- `01-single-chinese.png`（首版）：`WM_GETTEXT` 为 `你好，MiniVoco 原生输入。`，状态行「单行 17 字 / 光标 17」，但图上无光标；
- `02-multiline.png`：同一版本、同一次运行，多行框光标可见；
- 光标由 `WM_TIMER` 每 530ms 翻转 `caret_on` 后整帧重绘，截图恰好落在关闭相位。

**根因**：`reset_blink` 只把 `caret_on=true`，没有重启计时器；输入/移动后下一次 `WM_TIMER` 可能立刻到达，把刚打开的光标又关掉。属于光标闪烁相位问题，不是布局或 D2D 丢了光标。

**处置**：CLOSED；
- `reset_blink` 在窗口有焦点时 `KillTimer` + `SetTimer` 重新开始 530ms 周期；输入、移动、鼠标定位、IME 组合/提交后都走该函数；
- 未改变光标颜色/宽度/位置逻辑。

**回归回路**：`verify/native-ui/b2-check.ps1` 的 `01-single-chinese.png` 必须能截到末尾光标；回归全 PASS（2026-11-22，B2 最终 42 项）。

**验证**：修复后重跑 B2 全套，`01-single-chinese.png` 光标可见；`02-multiline.png`、`07-ime-result.png` 光标/文本正常；窗口结构、剪贴板、IME、DPI 断言未回退。

### BUG-039 · 文本变短后多行滚动不回弹，首行被卷出视野

**Overview**：B2 加测「窗口缩到 900×700 + 替换短文本」时，多行框只剩第二行，第一行被留在视野上方；明明框里有足够高度容纳两行。

**取证**：
- 操作：先把多行框写成 12 行并滚到末尾（此时 `scroll_y>0`），再把窗口缩到 900×700、把多行文本替换成 2 行，光标在末尾；
- 结果：`WM_COPYDATA` 设置文本后状态为 `multi=39 字 / 光标 39`，但截图只见第二行；状态 JSON 的 `multi_scroll_y` 仍是旧的大值（修复前不会归零）；
- 同一帧里 caret 的 `cy=24`（第二行顶部），说明不是文本丢失，是滚动偏移未收敛。

**根因**：`draw_field` 只做「让光标行可见」：当旧 `scroll_y` 大于新内容高度时，`cy - scroll_y < 0` 只把 `scroll_y` 拉到 `cy`，光标行贴顶，前面的行被裁掉；没有按内容高度/宽度做上限 clamp。单行横向滚动同理会保留旧偏移。

**处置**：CLOSED；
- 用 `IDWriteTextLayout::GetMetrics` 取内容高/宽；
- 先 `scroll = clamp(0, max(0, content - viewport))`，再做光标可见性调整，最后再 clamp；
- 多行看 `tm.height`，单行看 `tm.widthIncludingTrailingWhitespace`；不改变光标/选区/IME 逻辑。

**回归回路**：`verify/native-ui/b2-check.ps1` 新增三项：
- `short text resets multi scroll`：替换成 2 行后 `multi_scroll_y == 0`；
- `long multi scrolls vertically`：12 行末尾 `scroll_y > 0`（本次 66）；
- `long single scrolls horizontally`：96 字末尾 `scroll_x > 0`（本次 375.7）。
旧实现会在第一项失败。最终 42/42 PASS（2026-11-22）。

**验证**：`11-resize.png` 现在完整显示两行；`04/05` 长文本滚动仍正常；42 项断言全 PASS。样本进程内存 43MB。

### BUG-040 · 最大化仍留 24px 透明缝，外阴影过浓

**Overview**：用户审查 B2 时指出「这个全屏它不是全屏，而且要给我空一段出来」「外阴影太浓，稍微淡一点」。点最大化后卡片四周仍留 24px 透明边距，边缘能透出桌面；正常窗口的外阴影偏黑。

**取证**：
- 修复前 `bug-040-before-maximized.png`：窗口 2560×1400，但卡片从 24px 处开始，四周一圈透出桌面，看起来不是全屏；
- 修复前 `bug-040-before-shadow.png`：窗口四周阴影由 10 层 0.01–0.10 黑色叠加，视觉浓度偏高；
- 代码：`theme::layout` 固定用 `MARGIN=24`；`begin_frame` 无条件画 10 层阴影与 12px 圆角，不区分最大化。

**处置**：CLOSED；
- 新增 `theme::layout_with_margin(w,h,margin)`；窗口 `IsZoomed` 时 margin=0，卡片铺满工作区，圆角/描边归零，不画外阴影；
- 正常窗口阴影改为 8 层 0.004–0.025（原 10 层 0.01–0.10），扩散 10px（原 13px），明显变淡；
- 多行输入框高度取消 240px 上限（改为随窗口高度伸展），最大化时不再留大片空白；
- 命中测试/鼠标布局/画廊布局共用同一 margin，最大化时编辑框/按钮坐标不漂移。

**回归回路**：`verify/native-ui/b2-check.ps1` 最大化后采样四角像素：
- 修复前四角为桌面色；修复后 `corners=250,250,250 ×4` → `PASS | maximized full-bleed corners`；
- 最终 42/42 PASS（2026-11-22）；`08-maximized.png` 为修复后全屏，多行框随高度伸展，`bug-040-before-*` 保留对照；正常态 `00-startup.png` 阴影变淡。

### BUG-041 · WebView 主窗仍留 24px 透明缝，外阴影过浓

**Overview**：用户决定停止原生复刻、继续用 WebView 版后，原版主窗仍继承 `body padding:24px` + `.app calc(100vh-48px)` + 12px 圆角 + 外阴影，窗口四周透出桌面、最大化也留一圈缝，且阴影偏浓。

**取证**：
- 修复前 `bug-041-before.png`：窗口 1180×820，卡片从 24px 处开始，四周透出桌面，最大化和普通窗口都一样。
- 源码 `app/ui/index.html` 的“真实应用布局”块把 `build-app.js` 原本的 `body{padding:0}` 覆盖成了 `padding:24px`，并加回 `border-radius:12px`/`box-shadow`。
- 用户原话：「这个全屏它不是全屏，而且要给我空一段出来」「外阴影太浓，稍微淡一点」。

**处置**：CLOSED；
- `body{padding:0}`；`.app{height:100vh;border-radius:0;box-shadow:none}`；暗色同步取消；
- `verify/build-app.js` 的 override 同步，后续重建不会把边距/阴影加回来；
- 未改窗口/WebView 尺寸逻辑，主窗仍 1180×820、最大化铺满屏幕。

**验证**：
- 修复后 `01-normal.png`：1180×820 满窗，无 24px 透明边/阴影；
- `02-maximized.png`：2560×1440，内容四边贴满（Windows 任务栏仍按系统规则覆盖在最上层）；
- 设置页数据/交互正常；无新增 WebView/控制台问题。证据：`docs/evidence/2026-11-22-webview-fullwindow/`。

### BUG-042 · 满窗后标题栏拖不动、窗口按钮无悬停/按下反馈

**Overview**：BUG-041 改为满窗后，用户反馈「现在又拖不动了」「缩小关闭窗口打开窗口那个没有反馈，不应该有个状态反馈吗？」标题栏无法拖动，右上角最小化/最大化/关闭也没有明显的悬停/按下反馈。

**取证**：
- `.titlebar` 仍保留 `-webkit-app-region:drag`，与 JS 指针拖动（BUG-029 的修法）冲突；满窗后标题栏贴到窗口顶边，WebView2 的 app-region 抢占指针事件，JS `pointerdown/pointermove` 收不到。
- `.wb` 只有很淡的 `:hover`（accent #f4f4f5），无按下态、无 tooltip、关闭键无红色警示；最大化时按钮仍是“最大化”方块。
- 自定义拖动在最大化状态下直接 SetWindowPos 不会还原窗口，表现像“拖不动”。

**处置**：CLOSED；
- 移除标题栏 `-webkit-app-region:drag`，统一走 JS 指针拖动 + `winDragStart/winMove/winDragEnd`；标题栏 `cursor:move`；
- `.wb:hover` 改为 #e4e4e7、`:active` 缩放 + #d4d4d8、关闭键 hover 红底 #fee2e2/#dc2626，补 focus-visible 与 `title` tooltip；
- 最大化时开始拖动：`drag_begin` 先 `ShowWindow(SW_RESTORE)` 再按位移移动，和系统标题栏行为一致；
- `verify/build-app.js` 同步，重建不再回退。

**验证**（2026-11-22 真实鼠标注入）：
- 普通窗口标题栏拖动：`(400,200) → (574,287)`，截图 `02-after-drag.png`；
- 最大化 2560×1440 后从标题栏拖：窗口还原为 1180×820 并移动到 `(710,355)`；
- 最大化按钮可切换 1180×820 ↔ 2560×1440；悬停截图 `01-hover-max.png` 可见灰色 hover + “最大化” tooltip；
- 应用 pid 23124 留审查；证据 `docs/evidence/2026-11-22-webview-chrome-fix/`。

### BUG-043 · 热词只存 UI，正确词不参与实际纠错

**Overview**：用户反馈「热词与纠错我感觉也是白设」：界面能加词，但只填正确词时，识别结果没有任何变化；此前 `correct::apply` 只做“易错写法”精确替换 + 3 条硬编码模糊表。

**取证**：`src/correct.rs` 只遍历 `h.wrong`；`h.word` 单独存在时无匹配；SenseVoice 运行时 `sherpa-onnx-offline` 只支持 greedy_search，官方明确拒绝 SenseVoice + hotwords-file（`Only greedy_search is supported`），因此不能靠解码期热词。

**处置**：CLOSED；
- 引入 `pinyin` crate，加 **同音/近音窗口匹配**：热词正确词转无调拼音，对识别文本做等长中文窗口拼音比较，命中且写法不同即替换；`易错写法` 仍优先精确替换；`fuzzy` 开关控制模糊层；英文/数字热词跳过模糊。
- 热词页提示：“正确词会自动做同音/近音后处理；填易错写法优先精确替换。SenseVoice 不支持解码期热词。”
- 学习候选采纳、热词导入/导出、历史修正计数沿用既有链路。

**验证**：
- 单元测试 5/5：精确替换、正确词不误伤、同音模糊开/关、英文不模糊；
- 真实 ASR 端到端：`zh.wav` 原始 `放时间早上九点至下午五点`，热词 `上班时间|放时间` 后输出 `上班时间早上九点至下午五点`，`changes=1`，层「词库」；证据 `docs/evidence/2026-11-22-real-model-hotword/`。
- SenseVoice 不支持解码期热词已写入 UI 提示，不误导。

### BUG-044 · 使用热力图展开面板覆盖网格，看起来穿模/截断

**Overview**：用户截图反馈「使用热力图这图片都有问题啊穿模了都」。展开热力图统计时，日期条面板绝对定位在网格上方，遮住底部格子，视觉上像网格被截断/穿模。

**根因**：`.heat .hpanel{position:absolute;left:0;right:0;bottom:0;transform:translateY(101%)}`，展开时 `translateY(0)` 仍覆盖网格；面板不占布局高度，后续搜索/历史列表也没有被推开。

**处置**：CLOSED；
- 面板改为普通文档流：关闭 `display:none`，展开 `display:block`；去掉 absolute/transform/visibility；
- 面板在网格下方，加 `margin-top:8px`、上边框、底部圆角；展开后把搜索/历史列表整体向下推，不再覆盖网格；
- `verify/build-app.js` override 同步。

**验证**：`history-heatmap.png`（收起）与 `history-heatmap-open.png`（展开）：52×7 网格完整，日期条在网格下方，搜索/历史列表被正常下推；无重叠。

### BUG-045 · 空闲时屏幕中部露出白色语音胶囊（0:00）

**Overview**：用户截图红框标出桌面中部一个白色胶囊（麦克风 + 0:00）。它不是录音浮条该出现的位置，主界面打开时也不应存在。

**取证**：进程窗口枚举发现 `MiniVoco Status` 虽然逻辑 `visible=false`，但窗口仍是 **WS_VISIBLE**，位置 -10000,-10000；外部窗口枚举/测试脚本用 `MainWindowHandle` 或窗口移动可把它移动到屏幕中部，于是空闲状态下露出来。

**根因**：`bar.rs` 用“移到屏幕外”代替隐藏，隐藏时没有 `ShowWindow(SW_HIDE)`；窗口一直可被系统枚举和移动。

**处置**：CLOSED；
- 空闲/收起：`ShowWindow(SW_HIDE)` + 移到 -10000；
- 显示：先算底部居中位置、置顶，再 `ShowWindow(SW_SHOWNOACTIVATE)`；
- 创建后保持隐藏，不再用“屏幕外可见窗口”预热。

**验证**：重启后窗口枚举 `MiniVoco Status vis=False`（`windows.txt`），桌面中部无白色胶囊；主窗/悬浮球正常。证据 `docs/evidence/2026-11-22-bar-hidden/`。

### BUG-046 · 下载链路未闭环（UI 假状态 / mdir 不刷新 / tar 路径错误）

**Overview**：用户反馈「我让你把下载模型这套链路做好你在干什么」。此前只证明了 `--download-model` 能把 SenseVoice 下到临时目录，实际 UI 链路仍是假的：状态不跟磁盘、换目录不刷新、解压路径在真机失败。

**取证**：
- 前端 `__realModel` 里写的是 `window.__mv && __mv.S...`，但页面从未定义 `window.__mv`，所以「已下载」永远来自 `config.downloaded`（默认 true），模型文件不存在也显示已下载；首启第 1 步同样用这个假标志，会直接放行。
- `mdir` 的 `onchange` 只 `save()`，没有重新 `getModel`；换目录后状态/下载按钮不更新。
- `download.rs` 用 GNU tar `-xf F:\... -C F:\...`，GNU tar 把 `F:` 当远端主机，报 `Cannot connect to F: resolve failed`（退出码 128）；此前真实下载 100% 后正是卡在这里（现已改为原生解压）。
- 下载处理只检查 `has_model`，没有要求 `tokens.txt`；重复点击没有互斥；失败后配置可能仍为 true。

**处置**：CLOSED；
- `__realModel` 直接写 `S.downloaded.sensevoice=!!m.ok`，并在打开模型选择器/首启时重渲染；后端 `push_model` 同时按磁盘状态纠正并保存 `config.downloaded`，删除对不存在的 `__mv` 的依赖。
- `mdir` 输入变化/浏览目录后发 `getModel`；`asr::check` 支持模型目录本身也含 `model.int8.onnx`。
- 解压改为 Rust `bzip2` + `tar` crate 原生完成，不依赖 Git GNU tar / 7-Zip，也不回退到会卡死的 Windows bsdtar。
- 下载前要求 `has_model && has_tokens`；`DOWNLOAD_ACTIVE` 原子锁防重复；失败时 `DownloadDone` 按实际磁盘重置 `downloaded`，不写假 true。
- 首启第 1 步接真实进度/完成状态；下载完成才解锁「下一步」。
- 模型行由嵌套 `button` 改为 `div[role=button]`，避免下载按钮点击冒泡/非法嵌套。

**验证**：`docs/evidence/2026-11-22-download-chain/`：
- 配置写死 true + 空 mdir：界面显示「未下载」，下载后显示「已下载/就绪」，`ui-missing-2.png` → `ui-progress-slow.png`（10%）→ `ui-progress-done2.png`；
- 首启空 mdir：`onboard-missing.png`（下一步禁用）→ 下载完成 `onboard-downloaded.png`（已就绪、可下一步）；
- 404：红色 toast + 保持未下载 + `config.downloaded.sensevoice=false`，`ui-fail.png`；
- 真实默认模型：`final-real-model.png`；真实公网 165,783,878 字节下载与识别证据见 `../2026-11-22-real-model-hotword/`；
- `cargo test --release` 8/8；`--selftest-hotword` 真实模型 `放时间→上班时间`。

### BUG-047 · Qwen/FireRed 未接真实链路

**Overview**：用户追问「为什么其他模型那个千万和其他那个为什么是未开放啊把这个链路给做起来呀」。此前只有 SenseVoice 有真实下载，Qwen3-ASR/FireRedASR 在模型选择器里被标「未开放」，等于产品展示了三个引擎但只有一半可用。

**取证**：
- `download.rs` 只有 `install_sensevoice`；`Asr::locate` 只认 `model.int8.onnx`，没有 Qwen 的 conv_frontend/encoder/decoder/tokenizer，也没有 FireRed CTC 参数。
- 前端 `ENGINES` 写的是 Qwen3-ASR-1.7B / FireRedASR-AED-L，但官方 GitHub release 一键包只有 Qwen3-ASR-0.6B 和 FireRedASR2-CTC（1.7B/AED-L 是 ModelScope 多文件，未提供 tar）。
- SenseVoice 和 FireRed 的必需文件都叫 `model.int8.onnx + tokens.txt`，只靠文件名会把 SenseVoice 目录误认成 FireRed 模型。

**处置**：CLOSED；
- 下载层改为 `ModelSpec` 清单：三个引擎各自的 URL、字节数、必需文件、目录名标记；通用 `install(engine, dir)` 下载/原生解压/校验；FireRed 用 `fire-red-asr` 标记，SenseVoice 用 `sense-voice`，避免同文件名误认。
- 识别层 `Asr` 按引擎构造官方参数：Qwen `--qwen3-asr-conv-frontend/encoder/decoder/tokenizer` + max-new-tokens；FireRed `--fire-red-asr-ctc` + `--tokens`；SenseVoice 保持原参数。
- `push_model` 一次返回三引擎的 ready/dirs；UI 三行都显示真实「下载/已下载」，已下载可切换，首启按当前引擎下载。
- UI 型号改为实际可下载版本：Qwen3-ASR-0.6B（878MB 下载）、FireRedASR2-CTC（520MB 下载），并标注安装体积。

**验证**：`docs/evidence/2026-11-22-all-engines/`：
- 三个引擎夹具全部走 CLI 下载→原生解压→必需文件校验成功；12/12 单元测试（新增 Qwen tokenizer / FireRed 区分 / 参数构造）。
- UI 三行同时「已下载」并可切换：`all-engines-ready.png` / `engine-qwen.png` / `engine-firered.png`；
- UI 从空目录分别下载 Qwen、FireRed 成功，配置三个 downloaded 标志正确：`ui-qwen-firered-downloaded.png`、`ui-firered-downloaded.png`；
- 最终干净配置下三行都显示「下载」而非「未开放」：`all-engines-available.png`。

**边界**：Qwen/FireRed 的真实模型推理未在本轮跑完（878MB / 520MB，公网下载未在合理时间内完成）；已按官方文档参数和运行时 `--help` 校验，并用假模型验证目录识别/参数拼装。SenseVoice 真实识别仍通过 `--selftest-hotword`。

### BUG-048 · 悬浮球方形红光

**Overview**：用户反馈「悬浮窗口是正方形的，红红光溢出来那个也是正方形的，要搞圆形」。

**根因**：
- 56px 球放在 72×72 窗口里，四周只有 8px；`.wrap` 的 `box-shadow: 0 6px 22px rgba(220,38,38,.38)` 扩散范围约 28px，超出窗口后被矩形 WebView/窗口边界裁断，圆形光晕出现方形硬边。
- 窗口本身没有 Window Region，仍是 72×72 矩形；透明合成异常或 DPI 缩放时会露出方底。

**处置**：CLOSED；
- 光晕改为窗口内的圆形 `.halo` radial-gradient，84% 半径前衰减到 0，不再碰窗口四边；去掉外部 box-shadow。
- `fit_orb` 用 `CreateEllipticRgn(0,0,w,h)` + `SetWindowRgn` 把窗口裁成椭圆；创建/显示/定位后都重新应用。
- 错误态红光 1.8 秒自动回 idle，避免一直红着。

**验证**：`docs/evidence/2026-11-22-orb-round/`：
- `GetWindowRgn` 返回 `COMPLEXREGION`，box `0,0,71,71`；
- 空闲/录音截图圆球 + 圆形红晕，无方形边：`orb-idle-final2.png`、`orb-rec-final.png`；
- 拖动/点击仍可用。

### BUG-049 · 球/悬浮胶囊触发状态机

**Overview**：用户反馈「球的触发有大问题逻辑有问题，悬浮胶囊的触发状态也有问题」。

**取证**：
- 全局键盘钩子与主 WebView 的 `keydown/keyup` 都发 StartRec/StopRec，页面还先改自己的 `runtime.state`；两条状态源会分叉。
- `StopRec` 后只把 `rec_active=false`，识别线程运行期间再按球/热键可以起第二段；上一段结果回来会把新胶囊/球覆盖成 ok/idle。
- 胶囊的 `.pp` 按钮没有 IPC，点击不会停止；隐藏只靠 `about_to_wait` tick。
- 球/胶囊发 Toggle，停止点击延迟到识别结束后会反过来开始新录音。
- 当前热键是纯左 Alt，Alt+Tab/菜单也会触发。

**处置**：CLOSED；
- 删除页面侧热键 Start/Stop，全局钩子唯一触发源；页面只阻止默认行为。
- 新增 `rec_busy`：StopRec 立刻进入 busy，识别完成才释放；busy 期间 StartRec 拒绝。
- 球的 `orbClick` 携带 `stop` 意图；胶囊改 `barStop` 只发 StopRec；延迟 Stop 不会反向开始。
- 胶囊隐藏加独立定时器 + 显示代次，旧定时器不会藏新胶囊。
- 纯修饰键按下后 220ms 内出现其它键则 Cancel；快速 Alt+Tab 在 keyup 直接 Cancel；Ctrl/Shift/Win 组合不触发。
- 球拖动不触发点击；错误态自动回 idle。

**验证**：`docs/evidence/2026-11-22-trigger-audit/`：
- `trigger-log.txt`：Alt+Tab Cancel、busy reject、球 Start/Stop、胶囊 barStop；
- 胶囊录音截图 `bar-rec-final.png`，结果后窗口 `vis=False`；
- 拖动只移动不录音；12/12 单测通过。

### BUG-050 · 对抗测试第 1 轮 16 项

**Overview**：`对抗测试/MiniVoco-测试报告.html` 判定 BLOCK：2 条 P1（组合热键降级、学习候选伪成功）、9 条 P2、3 条 P3；另 2 条待定 C-07/B-03 经用户确认一并修。用户同时明确：**不需要多开，禁止同时打开两个以上实例**。

**处置**：CLOSED；逐项见 `docs/evidence/2026-11-23-adversarial-fix/README.md`。要点：
- A-01 `HotkeyCfg.modifier_only` 加 `alias="modifierOnly"`，UI 写 snake_case，修 label；config 仍为 `modifier_only:false`。
- A-02/C-01 统一热键录制器 `beginHkRecord/hkCancel`，无 code/提交/离开引导均复位。
- A-04 热词导入一次解析、去重、一次 save/renderHot；2000 条约 1.2s。
- A-05 热力图本地日期 + 后端 `GetLocalTime`。
- B-01 重名候选按 `{word,wrong}` 别名追加；完全重复保留候选并提示已存在。
- B-02 root 互斥量单实例，二开激活已有主窗后退出。
- B-03 curl Job Object + `.part` 续传 + 下载日志。
- C-02 日志弹窗焦点陷阱/归还；C-03/C-04 对比度；C-06 命中区；C-07 下拉 Esc；C-08 导航方向键；C-09 320/420 重排；C-10 5 行折叠+展开。

**验证**：CDP 逐项 acceptance（含 A-01 config/单 V、A-04 2000 行、A-05 假时钟、C-02 8×Tab、C-09 320/450/420、C-10 5000 字）、原生单实例/隐藏唤回、下载强杀/续传；`cargo test --release` 17/17。

### BUG-051 · 模型下载缺少 UI 和提示

**Overview**：用户反馈模型下载没有任何 UI 和提示，要求按 Rare UI 风格补下载模态框，支持进度、取消、重试。

**处置**：CLOSED；
- 新增 `#dlmodal`：确认态显示模型名、体积、目标路径；下载态显示百分比、已下载/总量、速度、状态；取消态、失败原因、重试；成功态显示校验结果并可切换模型。
- 模型选择器/首启下载入口统一先弹确认，不再点击即静默下载；关闭选择器后模态框仍可见。
- 后端进度补 `done/total`；新增 `cancelDownload` 取消信号，curl 由 Job Object 绑定；取消保留 `.part`，重试续传。
- 下载源提供 GitHub 官方 + gh-proxy.com + ghproxy.net 三个源；确认框可选源，下载中可换源，失败自动回退；代理包按官方 sha256 校验，拒绝 HTML/篡改内容。
- 焦点陷阱、Escape 关闭（下载中不允许）、`aria-live`、reduced-motion 沿用现有主题；Rare UI 风格在现有手写 HTML/CSS 中自绘（项目非 React+Tailwind，未直接引用源码）。

**验证**：`docs/evidence/2026-11-23-adversarial-fix/download-confirm.png`（确认体积/路径）、`download-modal.png`（完成态）；CDP 实测进度 10%→取消→“已取消/重试” →重试成功 `S.downloaded.qwen=true`；`cargo test --release` 17/17。

### BUG-052 · 下载有速度但百分比不动，换源/卡死反复从头下

**Overview**：用户反馈“下载它有码率，但不动；是代码有问题吗？仔细搞搞”。表现为模态框里有速度，百分比/进度条长期不变；偶发换源后进度大幅倒退。

**根因**：
- 后端进度按“整数百分比或文案变化”去重：Qwen 878MB 的 1% ≈ 8.8MB，在 0%→1% 的几十秒里 `pct=0`、文案不变，前端收不到事件，字节/速度一起冻结。
- 源不支持 Range（curl 33/36）时旧逻辑直接删 `.part` 并从头下；生产日志实测断点从 24,260,608 字节掉到 1,400,832 字节。
- 缺少卡死判定；curl 连接挂起时 UI 永远停在最后一个速度值。
- curl 自带 `--retry` 会截断输出文件，重试时进度倒退且掩盖真实源状态。

**处置**：CLOSED；
- `pct` 改 `f64` 两位小数；有新增字节每 250ms 推一次，换源/文案变化立即推，最终 100% 强制推；UI `<1%` 显示两位小数。
- 6 秒无事件速度栏显示“等待数据…”；`--speed-limit 1024 --speed-time 30` + 程序 40 秒无增长兜底 kill。
- 删除 curl `--retry`；同源只要本次有新增就带 `--continue-at -` 续传（上限 64 次），无新增直接换源；33/36 保留 `.part` 跳过该源，28 直接换源。
- 错误态新增“从头下载”，二次确认后只清 `.download-<engine>`；下载长度、bzip2 头双重校验，HTML 错误页不污染断点。
- 自动换源时 UI 立即显示“切换下载源：镜像…”；下载前文案保持“连接下载源…”，有数据后才显示“下载…”。

**验证**：`docs/evidence/2026-11-23-download-fixed/`：
- 慢速夹具 `0.00%→0.11%`、字节 0→928KB、速度持续刷新（`progress-decimals.png`）；
- 真实 Qwen 15 秒 `0.07%→0.58%`、620KB→4.8MB，取消保留 5,058,560 字节（`real-progress.png`）；
- 连续 6 次连接中断仍从 311296 累加到 1,808,402 并安装成功（`after-drop-resume.log`、`success.png`）；
- 无 Range 源 + 500KB 断点：报错保留 500,000 字节，“从头下载”清空后成功（`no-range-error.png`、`restart-done.png`）；
- 卡死夹具：9 秒“等待数据…”，30 秒停止换源并保留断点（`stall-watchdog.png`、`after-stall.log`）；
- `cargo test --release` 17/17。

### BUG-053 · 重启后热词/纠错候选丢失

**Overview**：用户反馈“热词和纠错一重启就没了”。检查日志发现 `00:39` 有 9 次热词添加（GitHub/Skill/病娇/章节/Agent/袭击/异能），当前 `app/config.json` 却是 `hotwords=0`、`candidates=0`，mtime `00:56`。

**根因**：
- 直接原因：`00:44–00:56` 做对抗/下载测试时把生产配置换成了空模板，之后每次重启加载的都是空配置；这是测试清理覆盖，不是用户操作。
- 代码脆弱点：`Config::save` 直接覆盖写、无 `.bak`；`Config::load` 解析失败静默回默认；`Cmd::SaveConfig` 失败无日志；历史/候选任一条缺字段导致整份 Config 反序列化失败；前端 `send` 异常被吞。

**处置**：CLOSED；
- `Config::save` 改 tmp + fsync + `.bak` + rename 原子写；`load_with_report` 主配置损坏回退 `.bak` 并补回主文件。
- `Hotword.word`、`HistEntry` 全字段、`Candidate.wrong/right` 补 `serde(default)`；新增 `Config::normalize()` 逐条剔除空/坏条目并去重。
- `Cmd::SaveConfig` 解析/写盘失败写 `[config] ...失败` 日志并 toast，失败时恢复内存旧配置；下载状态/历史保存也记录错误。
- 前端 `save()` 改为最小合法 payload（字段强制字符串、历史补默认值），`cfgReady` 门闩防启动空 S 覆盖，`send` 失败 console + toast。
- 从日志恢复 7 个唯一热词，`wrong=''`；原配置备份在证据目录。错误写法映射日志中没有，无法恢复。

**验证**：`docs/evidence/2026-11-23-config-singleton/`：
- 添加 2 热词 + 1 候选后 `config.json` 更新；重启后 `S.hotwords=2`、`S.candidates=1`、界面“共2条”；
- 注入缺字段历史仍能保存热词；非法 saveConfig 只记日志、旧热词不变；
- 主配置写成非法 JSON 后从 `.bak` 恢复 2 热词 + 1 候选并补回主文件；
- 生产恢复后热词页显示 7 条；`cargo test --release` 21/21。

### BUG-054 · 单实例从按目录升级为会话全局

**Overview**：用户要求“这个程序只能留一个，再次打开不能出现第二个”。原实现已有互斥量，但按安装目录 root 命名，不同目录副本/测试实例可并行；本轮测试副本与生产同时运行，看起来像多开。

**处置**：CLOSED；
- 默认互斥名改为会话级 `Local\MiniVoco-singleton`，不再哈希安装目录；第二次启动在创建窗口/WebView/键盘钩子之前发现已存在，激活已有主窗（含托盘隐藏）后退出。
- 不设测试豁免：`MINIVOCO_ALLOW_MULTI` 已移除；测试前必须退出正式实例，不能靠环境变量并行。
- 激活使用 `FindWindowW(None,"MiniVoco")` + `ShowWindowAsync(SW_RESTORE/SW_SHOW)` + `AllowSetForegroundWindow` + `SetForegroundWindow`；隐藏主窗可被重新显示。

**验证**：`docs/evidence/2026-11-23-single-instance-verify/`（可复跑 `verify/single-instance-check.ps1`，7/7 PASS，退出码 0）与 `docs/evidence/2026-11-23-config-singleton/single-instance.txt`：
- 生产实例运行中二次启动 `exit=0`，进程仍只有一个，日志“已有实例（全局单例），激活主窗后退出…”；
- 不同 root 副本同样被全局互斥量拦下；
- 主窗隐藏到托盘（`vis=False`）后二次启动，`FindWindow` 找到并恢复 `vis=True`；
- 快速连续启动两次最终只剩一个 GUI 进程；
- 设置旧的 `MINIVOCO_ALLOW_MULTI=1` 也会被全局单例拦下；不同目录副本同样退出。

### BUG-055 · 热词删除确认面板展开时移位

**Overview**：用户提供截图：点击热词行垃圾桶后，确认/取消图标把删除按钮和表格列挤移位。

**根因**：`.delb` 是 `inline-flex`，`.dpanel` 是普通流内元素，展开时宽度 0→62px，`.delb` 从 32px 变宽；热词表 `table-layout:auto` 重新分配列宽，导致“操作”表头、删除键和整行内容移动。不是动画抖动，是真实布局重排。

**处置**：CLOSED；
- 确认面板改为绝对定位到删除键左侧（`right:calc(100% + 6px)`），`.delb` 固定 30px 高、宽度不再变化；面板自带宽 65px 的边框/阴影，关闭态 `opacity:0 + visibility:hidden + pointer-events:none`。
- 按钮始终在 DOM，但父级 `visibility:hidden` 时不可聚焦；加 `aria-expanded`/`aria-controls`、`role=group`。
- 打开另一行会先收起上一行；再次点删除键可收起；确认/取消/3.2 秒超时同步 aria 状态。

**验证**：`docs/evidence/2026-11-23-delete-popover/`：
- CDP 1180×820 展开前后 `th.x/td.x/btn.x/delb.x/delb.w/table.w` 完全一致；只有面板自身 x 905.41→901.41（4px 入场动画）；
- 320×700 面板 `x=159.5/right=224.5`，`scrollWidth=320`，无横向溢出；
- `fixed-open.png`、`fixed-320.png`；S7 静态无本次新增 finding（全局 19 项既有 failed 仍在）。

### BUG-056 · 残缺测试副本缺 WebView2Loader.dll 弹系统错误

**Overview**：用户截图 `minivoco.exe - 系统错误：由于找不到 WebView2Loader.dll，无法继续执行代码。重新安装程序可能会解决此问题。`

**根因**：正式 `app` 目录 DLL 完整，程序正常；报错来自本轮单实例排查时创建的 `_tmp/min-test`、`_tmp/min-test2` 残缺副本（只有 exe，没有 DLL/UI/config）。本项目 GNU 工具链把 `WebView2Loader.dll` 作为静态导入，缺 DLL 时 Windows 加载器在 `main` 之前弹错，单实例互斥量还没机会执行。不是多开绕过，不是正式程序损坏。

**处置**：CLOSED；
- 删除 `_tmp/min-test`、`_tmp/min-test2`、`_tmp/root-test`、`_tmp/single-instance-check`；`_tmp` 下不再有 `minivoco.exe`。
- 新增 `verify/app-integrity-check.ps1`：检查主程序、WebView2Loader.dll、ui/index.html、识别 CLI、onnxruntime、config JSON；缺失退出 1。
- `verify/single-instance-check.ps1` 启动任何副本前先跑完整性检查；测试副本缺 DLL/UI/config 直接 FAIL，不启动。
- README 明确：只能启动 `app/minivoco.exe`；移动程序必须复制整个 app 目录，不能只复制 exe。
- 不改变运行架构；单 exe 自包含需静态链接/启动器，另立计划。

**验证**：`docs/evidence/2026-11-23-app-integrity/`：
- `app-integrity.txt` 全 PASS，退出码 0；
- `temp-copies-before.txt` 列出 4 个残留副本，`temp-copies-after.txt` 为空；
- 单实例复测 8 项 PASS，最终 PID 32832；
- `cargo test --release` 21/21（代码未改，仅脚本/文档/清理）。

### BUG-057 · 拼音模糊只有同音，UI 声称近音

**Overview**：用户问“拼音模糊匹配是否有效”。实测原实现只做整词拼音序列完全相同，未启用多音字，也不支持近音；另在 `correct.rs` 藏了 `前文→千问 / 克里珀→Klipper / 塞奥→SayAll` 三组全局硬编码，不在词库 UI 中。

**处置**：CLOSED；
- 显式启用 pinyin `heteronym`；用 `to_pinyin_multi()` 取多读音。
- 改为逐字代价：同音 0；常见声母/韵母近似或整音节编辑距离 1 为 1；其他拒绝。2/3 字总代价 ≤1，4 字以上 ≤2。
- 删除三组隐藏硬编码，纠错只由用户热词决定。
- UI 改为“同音/近音、多音字自动纠正（仅汉字热词）”。

**验证**：`cargo test` 拼音 10 项：同音、近音（克里珀/克里普）、多音字（长大/常大）、负例、英文跳过、fuzzy 关闭、词库优先。证据 `docs/evidence/2026-11-23-feature-audit/cargo-test.txt`。

### BUG-058 · 失败回退吞错误/重复；句尾处理删全文标点；重新上屏绕过设置

**Overview**：用户问文字输出的失败回退与句尾处理是否有效。原实现：直输失败后回退粘贴失败被吞；中途失败会把完整文本再贴一遍；`Cmd::Output` 重新上屏完全绕过这些设置；关闭句尾处理实际删整个文本里的 `。，！？、`。

**处置**：CLOSED；
- `type_text_animated` 返回 `Result<(), usize>`，失败立即停止并记录已成功输入的字数。
- 新增 `deliver_text` 策略：type 失败且 fallback 时只粘贴未输入的后缀；fallback 关闭返回错误；粘贴/Ctrl+V 失败不再吞；`Cmd::Output` 也走同一策略。
- `strip_trailing_punc` 只删末尾连续中英文标点；识别主路径改用它。
- UI 标签改“句尾标点”，说明“关闭只去掉句末标点”。

**验证**：`cargo test` 的 6 项输出策略/标点测试：只删句尾、type 成功不粘贴、部分输入只贴后缀、fallback 关闭报错、粘贴失败报错、clip 模式。

### BUG-059 · 悬浮球默认开启/状态持久化

**Overview**：用户要求悬浮球默认关闭，关闭后重启仍关闭。原 `Settings::default().orb=true`，UI 也默认勾选。

**处置**：CLOSED；
- Rust 默认 `orb=false`；UI 初始 `orb:false`、去掉 `checked`，绑定按真实布尔值（缺失为 false）。
- `build_orb` 继续按 config 显示；`Cmd::OrbHide`/设置开关保存。
- 生产旧配置的 `orb:true` 改为 false（旧默认，不是显式开启），变更前备份。

**验证**：测试副本：默认 Orb `IsWindowVisible=False`；开启后 True；重启仍 True；关闭后 False；重启仍 False。证据 `docs/evidence/2026-11-23-feature-audit/orb-visibility.txt`。

### BUG-060 · 关于页缺少开机自启动

**Overview**：用户要求在关于页增加开机自启动。

**处置**：CLOSED；
- 新增 `src/autostart.rs`，通过 `reg.exe + CREATE_NO_WINDOW` 写/查/删 `HKCU\Software\Microsoft\Windows\CurrentVersion\Run` 的 `MiniVoco` 值，值为 `"<exe>" --autostart`。
- `--autostart`：主窗隐藏建好、静默到托盘；悬浮球按自身开关；第二实例若是 autostart 只静默退出，不抢焦点。
- 关于页新增“开机自启动 · 登录后静默到托盘”开关；查询/设置失败 toast + 回滚。
- 单测使用临时值名，不碰真实值；集成测试备份/恢复真实值。

**验证**：`cargo test` 注册表 roundtrip PASS；UI 开关写值 `"F:\MiniVoco\_tmp
eature-test\minivoco.exe" --autostart`，关闭后值删除；`--autostart` 启动主窗 `vis=False`，第二 autostart 静默退出，普通二次启动激活主窗。证据 `autostart-value.txt`、`about-autostart.png`、`test.log`。

### BUG-061 · 学习候选只扩一个汉字

**Overview**：学习闭环真实存在，但原 `diffCandidate` 只扩一个上下文汉字；“放时间→上班时间”被提取成“放时→上班时”，FUTURE 替换不完整。用户问学习闭环是否真实有效，需要修到可用。

**处置**：CLOSED；
- `diffCandidate` 改为左侧取一个相同汉字上下文、右侧最多取两个相同汉字上下文，候选成为“放时间→上班时间”。
- 仍只从识别历史页手动修正生成，不做模型训练；采纳后才写入热词。
- UI 历史页补“只使用本页修改，不上传、不训练模型”。

**验证**：CDP 注入历史“放时间早上九点”→编辑“上班时间早上九点”→候选 `放时间→上班时间`→采纳→热词 `{word:上班时间,wrong:放时间,src:自动学习}`→重启仍在；Rust 精确替换测试通过。证据 `learning-loop.png`、`learning-persisted.png`、`test-config.json`。

### BUG-062 · 模拟打字没有 Rare UI 流式显影

**Overview**：用户对比 `prototype-html/RareUI组件选型预览.html` 的 `streaming-response`，指出当前只有状态栏“上屏中 N/M”，没有逐词 blur(4px)→清晰、光标跟随。外部微信/Word 的 SendInput 文字无法由 MiniVoco 控制渲染。

**处置**：CLOSED；
- 主窗识别历史顶部新增“最近一次识别”流式卡；桌面新增 `MiniVoco Stream` 浮层（语音条上方、任务栏上方、置顶、不抢焦点、不进 Alt+Tab）。
- 复用 `.srbox` 视觉真值：blur(4px)+translateY(4px)+0.35s spring、2px 光标 1.05s、中文 1–3 字/标点/英文整词切分、reduced-motion 全显。
- 跟实际 SendInput 进度同步（每个字符回报），不拖慢外部上屏；fallback/完成后补齐剩余词；主卡复制/重播，浮层 5 秒自动隐藏。
- 识别主路径、历史“重新上屏”、`--type-test` 均接流式事件；外部应用文字不改渲染。

**验证**：`docs/evidence/2026-11-23-streaming-response/`：
- 主卡 5 个词、首词 `blur(4px)`/opacity0，progress 4/8 只显影 2 词，caret 跟随“试”，500ms 后 set 词 blur(0)；320px `scrollWidth=320`；
- 浮层 type-test：t=1s `Stream vis=True` 且前台仍是 `MiniVoco`（不抢焦点），t=8.1s 自动隐藏，最终仅一个进程；
- `cargo test` 35/35；`app-integrity-check`/`single-instance-check` PASS；S7 仍为既有 22 confirmed/19 failed，`.srbox/.sw/.scaret` 无新增 finding。

### BUG-063 · 英文首字母大写

**Overview**：用户要求英文单词首字母大写。口径确认：**每个英文单词** Title Case；跳过 URL/邮箱/代码/路径/数字/下划线/连字符和已有大小写混用词；中文不动；默认开启。

**处置**：CLOSED；
- `correct::capitalize_english_words`：全小写 ASCII 词首字母转大写，其余保持；上下文跳过 URL/邮箱/代码等，不误改 `GitHub/iPhone/API`。
- `Settings.en_cap` 默认 true（旧 config 缺字段也 true）；设置-文字输出新增“英文首字母”开关。
- 识别主路径顺序：热词/拼音纠错 → 英文大写 → 句尾标点 → 流式/直输/剪贴板/历史；历史重新上屏同样按当前开关。
- 中文/标点/空白不变。

**验证**：`docs/evidence/2026-11-23-english-capitalization/`：
- 38/38 单测；`hello world→Hello World`、`GitHub iPhone API` 不变、URL/邮箱/`foo_bar/file.txt/v1.2` 不变、`你好 hello，world。→你好 Hello，World。`；
- 旧 config 缺 `en_cap` 启动时 UI 默认勾选；关闭后 config/重启仍 false；320px 行宽 254、无横向溢出；
- `app-integrity`/`single-instance` PASS，PID 11124；S7 仍为既有 22 confirmed/19 failed，`sw-encap` 有 aria-label，无新增 finding。

### BUG-064 · 设置页输入检测改为手动连接测试

**Overview**：设置页常驻“输入电平”条数字初始 `0%`，但 CSS `.meter i` 把宽度写死 `42%`，看起来像“0% 却卡在一半”。用户确认不需要进度条/音量条/自动监测，只要一个**手动按钮**：点击检测所选麦克风是否连接成功，用按钮状态显示结果。

**处置**：CLOSED；
- 删除 `#meter/#levelbar/#levelnum/#levelbtn`、`.meter` CSS、`levelTest` 命令与 `__realLevel` 的 DOM 写入；不再显示音量百分比。
- 新增 `#miccheck` 状态按钮：初始“点击检测”，点击后“检测中…”，成功绿色“设备已连接”，失败红色“设备未连接”；`aria-live=polite`，文字与颜色双通道。
- **只在点击时检测**：不随设置页打开/切页/窗口恢复自动占用麦克风；切页或换设备只复位为“点击检测”。
- 后端 `Cmd::MicTest` → `audio::Recorder::probe(dev)`：按所选设备**严格**打开输入流、启动后立即释放；设备不存在时返回“未找到输入设备”，不会回退默认麦克风。非录音状态先释放旧流；录音且同一设备时直接判连通，不打断录音。
- 检测成功/失败写日志 `[mic] 设备检测成功/失败：<设备>`。

**验证**：`docs/evidence/2026-11-23-mic-status/`：
- `cargo test` 40/40；`node --check` PASS；
- CDP：初始/1.2 秒后/切页返回均为“点击检测”；点击→“检测中…”→绿色“设备已连接”；把设备改成 `__no_such_mic__` 后点击→红色“设备未连接”；换设备复位；
- `test.log` 启动后无 `[mic]` 条目，只有两次手动点击；证明未自动检测；
- 320px `scrollWidth=320`，按钮宽 254、高 28，无横向溢出；绿/红对比度 4.79/5.91；
- 测试只改测试副本配置，生产 `app/config.json` 未动；`app-integrity`/`single-instance` 回归结果见证据目录。

### BUG-065 · 语音条状态流落地（胶囊→圆 spinner→勾/X）及点击/焦点修复

**Overview**：用户定稿语音条要像 Face ID：录音胶囊 → 停录缩成 30×30 圆 → 识别和实际打字期间转圈 → 最后一个字投递完成打勾 → 停留后消失；错误为红色圆 + 白 X；不要 busy/ok 文字胶囊。浏览器样板通过后要求 1:1 做进软件，并强调“输入的时候转圈，输入完打勾，处理和文字同步”。

**根因**：
1. 旧 `BAR_HTML` 的 `.vn` 用 `inset:4px` 且无显式宽高，形态被窗口固定，无法从 150×30 连续缩成 30×30；busy/ok 是文字 + 图标，不符合新流程。
2. 成功信号在 `process_utterance` 返回后才由 StopRec worker 发送；返回前还要保存历史/配置，勾会比最后一个字晚一截，不是真实投递完成点。
3. 158×38 窗口左右各约 64px 透明区。给宿主和所有 WebView2 子窗口统一切 `WS_EX_TRANSPARENT` 做穿透时，**WebView2 会整页停止绘制**（截图全透明）；不切又会让透明区吃掉桌面点击。另试过 1/255 透明度的原生点击层，真实鼠标/`SendInput` 不命中（`PostMessage` 能进 WndProc，但真实输入不进）。
4. **建窗抢焦点**：隔离副本里启动 `--bar-wav-test` 后，前台在 0.34s 变成 `MiniVoco Status`、0.44s 变成 `MiniVoco Stream`（即使 `with_active(false)` + `WS_EX_NOACTIVATE`）。文字按前台窗口直输，结果打进浮层而不是 Notepad；直到 9 秒后才回到 Notepad。普通启动的悬浮窗同样具备抢焦点风险；修复后普通启动会还原主窗。

**处置**：CLOSED；
- **bar.rs 重写**：`.vn` 显式 width/height 居中，rec 150×30、结果态 30×30；spinner 16px/2.4/1s linear；勾 `M20 6 9 17l-5-5` + `pathLength=1` 180ms 绘制；错误实心 `#dc2626` + 白 X `M6 6 18 18M18 6 6 18`；`hold_ms` 集中为 ok 1000、没收到 2000、设备 2600、没听清 2800；退出 180ms fade+scale .92；17 根实时柱、24px 条带、9.5px 计时；无静态柱/无文字；reduced-motion 规则保留。
- **勾跟随投递**：`process_utterance` 在 `StreamEnd` 且 `deliver_text` 成功后立即发 `Bar ok`，之后才保存历史/配置；worker 不再补发 ok；`Cmd::Bar` 去掉 `hide_ms`，停留只由 `hold_ms` 决定。
- **点击穿透**：最终不用 `WS_EX_TRANSPARENT`。非录音态用 `SetWindowRgn` 把窗口裁成中间 40×40（含阴影），其余区域不属于窗口，点击直接落到桌面/下层；morph 200ms 后再裁，避免剪掉动画。录音态 region 恢复 158×38；用 `WH_MOUSE_LL` 鼠标钩子只在录音态安装，命中语音条窗口时发 `barStop`/`StopRec` 并吞掉按下，松手/状态切换即卸载，避免常驻全局鼠标开销。
- **启动焦点还原**：`resumed` 建窗前记录真实前台；建完 main/bar/orb/stream 后，如果前台被自家窗口抢占：普通启动还原主窗；自启动/自检还原建窗前窗口；若前台已属于其他应用则不碰。解决文字投递到浮层的问题。
- **测试入口**：`--bar-test`（单状态，`MINIVOCO_BAR_TEST_STATE/MSG/DELAY_MS/SECS`）、`--bar-flow-test`（rec→busy→ok→err→hide）、`--bar-wav-test=<wav>`（无主窗真实 ASR + 投递自检）；新增 `verify/bar-states-shot.ps1`、`verify/bar-click-through-check.ps1`、`verify/bar-sync-wav.ps1`、`verify/bar-live-rec.ps1`。

**验证**：`docs/evidence/2026-11-23-voice-bar-prod/`：
- `cargo test --release` 42/42；生产 exe SHA-256 `d2e30645f966dffa2b060fed0219145701d90aa9c71e0e921ec92cf629257570`。
- 四态截图 158×38 窗口 / 150×30 胶囊 / 30×30 圆；17 根实时柱 + 计时；busy spinner；绿勾；红圆白 X。
- 真实 WAV 端到端录屏 + 抽帧：5.0s 0 字 spinner → 5.1s 3 字 spinner → 5.2s 8 字 spinner → 5.3s 9 字勾出现 → 5.4s 勾画完；Notepad 实际文字 `三二一五六七八九十`。
- 点击：gutter 20/20 穿透到探针，前台不动；录音中心点击 `barStop`/`trigger StopRec`；region busy 39×39、rec 158×38；exstyle NOACTIVATE/TOOLWINDOW/TOPMOST 保持。
- 焦点：启动前 Notepad → 建窗瞬间 bar → 0.45s 还原 Notepad → 实际输入标题 `*`；Alt 录音前后前台均 Notepad；普通启动主窗前台。
- 错误停留：2171 / 2790 / 2974ms（目标 2180 / 2780 / 2980）。
- 生产部署：`app/minivoco.exe` 替换为 `fc4a…b1e9`（后续 BUG-067 更新为 `b837…dfc9`），`app/ui/index.html` 未改；`app-integrity-check` INTEGRITY_OK，`single-instance-check` 7/7 PASS；主窗 1180×820 正常。
- 未验证：150% DPI、生产 reduced-motion 系统设置、Win10 任务栏按钮 UIA 枚举；Alt+Tab 目视无 `MiniVoco Status`。文字预览/语音条互斥按用户要求继续暂缓（未改 stream.rs/ui/config）。
- 已知风险：`process_utterance` panic 时没有 spinner 看门狗兜底（计划暂缓 120s 超时），可能停在 busy；正常失败路径已覆盖。

### BUG-066 · “文字输出”缺少语音条/文字预览框双开关；两浮层同显；动效卡顿

**Overview**：用户指出“第一个问题相关设置应该在文字输出分类里”，要求语音条与文字预览框二选一，并说两个不能同时存在；同时反馈语音条和文字预览“两处都卡”，认为只做了动画、没有实际接入。上一轮按用户“留着单独讨论”的指示暂缓了互斥，这一轮补齐。

**根因**：
1. `Settings` 只有 `out`（type/clip），没有桌面浮层模式；UI“文字输出”只有输出方式/速度/回退/标点/英文开关，没有语音条/预览选择。
2. 浮层显示没有按模式门控：`StartRec/StopRec` 无条件弹 Bar，`process_utterance` 无条件发 StreamStart；Bar busy 与 Stream 同时出现在任务栏上方；预览在 `out=type` 时也会出现，违反“预览仅剪贴板”。
3. 语音条 `draw()` 每帧调用 `fit()`，`fit()` 每次重设 `canvas.width/height`（清空/重建 backing store），计时文本每帧写 DOM；隐藏后仍可能保留动画/电平调用。
4. 文字流式卡所有 `.sw` 默认 `filter:blur(4px)`，完成后只把 blur 设 0，filter 层仍存在；每个进度字符 `querySelectorAll('.sw')` + `scrollTop=scrollHeight`，主窗与桌面流式窗同时动画时叠加合成负担。
5. 预览错误没有桌面反馈：预览模式没有 Bar，错误只在主窗 toast；托盘模式下用户看不到。

**处置**：CLOSED；
- **配置**：`Settings.desktop_bar`（默认 true）/`desktop_preview`（默认 false），`DesktopMode{None,Bar,Preview}`；`normalize()` 预览优先、强制 `desktop_bar=false` + `out=clip`；加载/保存时纠正并写回，UI 接收 `__realOverlay` 纠正。
- **设置 UI**：文字输出内两个开关 `#sw-desktop-bar`/`#sw-desktop-preview`；打开一个自动关另一个；预览开时自动切剪贴板、禁用直输和速度；两个都关合法（无桌面浮层）。旧 config 缺字段按语音条开处理。
- **命令层互斥**：新增 `App::overlay_mode/show_bar/show_preview_text/show_preview_error/finish_preview/hide_disallowed_overlays`。Bar 模式 Stream 永不显示；Preview 模式 Bar 永不显示；None 都隐藏；StartRec/StopRec/CancelRec 先清上一轮 Stream；SaveConfig/Reset 立即隐藏被禁用的浮层；主窗“最近一次识别”卡不受影响。
- **预览语义**：录音/ASR 不显示；文本开始输出时显示 Stream 卡，剪贴板原子粘贴后展示全文（不做假逐字），完成 5s 隐藏；错误复用同一 Stream 窗口显示红色错误卡。新增 `--overlay-test=bar|preview|none` 测试入口。
- **性能**：Bar 的 `fit` 仅在尺寸/DPR 变化时重设，draw 限 30fps、计时按秒更新、隐藏暂停、电平仅可见时推、缩圆 region 300ms；Stream/主窗卡 filter 只存在于动画中的 token，缓存 spans，进度 rAF 合并，去掉每字 query/scroll；Rust 进度 33ms 合并并强制末帧。
- **参数**：语音条视觉/点击/焦点不变；预览只 clip；两个都关合法。

**验证**：`docs/evidence/2026-11-23-desktop-overlay-modes/`：
- 47/47 单测；生产 exe `fc4a4255…b1e9`，UI `39c287a7…cf55`；生产 integrity/single-instance 7/7。
- UI 1180/320：默认 bar 开/preview 关；开 preview → bar 关、out=clip、直输/速度禁用；开 bar → preview 关；两个都关合法；实际 WebView2 保存写盘，重启保持。
- 配置纠正：`preview=true + bar=true + out=type` → `false/true/clip`，日志和磁盘一致。
- 真实 WAV：bar 模式 bar=69/stream=0/both=0，Notepad 收到 21 字；preview 模式 bar=0/stream=103/both=0，预览可见 3.744–8.679s，Notepad 收到 21 字；none 模式两者 0，Notepad 收到 21 字。
- 实际配置预览 + 历史重新上屏：bar=0/stream=85/both=0；实际配置 none：0/0/0；实际配置 bar + Alt 热键：bar=57/stream=0/both=0。
- 预览错误卡：bar=0/stream=103/both=0，显示 5.0s；截图红边/红点/“没听清 · 再说一遍”。
- Bar 四态/点击穿透回归：20/20 gutter 穿透、录音中心点击停止、焦点不变。
- 性能：bar fit 470→0、draw 470→79；主窗卡 querySw 131→0、filterMax 50→10、filterEnd 50→0。
- 限制：150% DPI、生产 reduced-motion、Win10 任务栏 UIA 未单独验证；预览不做假逐字；预览模式录音阶段无桌面提示；panic 无 spinner 看门狗。

### BUG-067 · 测试模式每轮创建托盘，强杀后留下 37 个 ghost tray 图标

**Overview**：用户截图显示 Windows 隐藏图标溢出区里有一大堆 MiniVoco 麦克风图标，质问“为什么后台会有这么多这个程序”。只读检查实际只有 **1 个** minivoco 进程（生产），但 `NotifyIconOverflowWindow\ToolbarWindow32` 有 **37 个按钮**（正常通知区 9 个）。不是 37 个后台程序，是 ghost tray。

**根因**：
- `src/main.rs` 的 `install_hotkey_hook`（约 2468）与 `build_tray()`（约 2477）无条件执行；所有测试入口（`--bar-test/--bar-flow-test/--bar-wav-test/--type-test`）每次启动都创建一个托盘图标。
- 测试脚本用 `Stop-Process -Force`/`Kill()` 结束测试进程，进程没有机会执行 tray-icon 的 `NIM_DELETE`；Explorer 保留 ghost 图标。几十次测试后累计到 37 个。
- 部分测试脚本还会 `Get-Process minivoco | Stop-Process -Force`，可能误杀生产实例；测试副本没有独立进程名，排查时容易误判为“多开”。

**处置**：CLOSED；
- `test_mode = bar_test || type_test || overlay_test.is_some()`：测试模式跳过托盘与全局键盘钩子/热键，日志 `[test] test_mode=true，跳过托盘与全局键盘钩子/热键`；测试仍可显示/操作 Bar/Stream。
- 新增 `--no-tray`：需要真实热键的普通窗口测试（`bar-live-rec`）保留全局钩子，只跳过托盘。
- 生产正常启动/`--autostart` 不变，托盘仍 1 个。
- 测试脚本改为只处理指定测试副本；发现生产/其他实例直接报错，不再误杀。`single-instance-check.ps1` 新增 `-NoTray`，测试副本用 `--no-tray`。
- 新增 `verify/tray-hygiene-check.ps1`：只读统计进程/窗口、正常通知区/溢出区按钮数，供测试前后对比。
- 一次性清理：用户授权后停生产 → 重启 Explorer → 启动生产；ghost 全部消失。未按 `msedgewebview2` 名字批量杀，避免误伤 SayAll。

**验证**：`docs/evidence/2026-11-23-tray-hygiene/`：
- 清理前：1 个 minivoco 进程、生产 1 个 `tray_icon_app`、正常 9 / 溢出 **37**。
- 测试模式 `--bar-test`：测试进程窗口仅 Bar/Stream/Orb，**tray_icon_app=0**，日志含 `[test]`；溢出不因测试净增。
- 重启 Explorer 后：1 个进程、`tray_icon_app=1`、正常 9 / 溢出 **8**。2026-11-24 用 `verify/tray-buttons.ps1` 读取每个按钮的 tooltip + 拥有者 HWND/PID，发现溢出区仍有 1 个 `pid=0` 的 MiniVoco ghost（另外 1 个为 live pid 21328）；用 `TB_DELETEBUTTON` 删除该按钮后溢出 9→8，只保留 1 个 live tray，未再重启 Explorer。说明“单实例回归后再查 9”并非 1 个 MiniVoco 图标，而是 1 live + 1 旧 ghost。
- `app-integrity` INTEGRITY_OK；`single-instance-check -NoTray` 7/7 PASS；生产 exe `b8374b87…dfc9`，UI `39c287a7…cf55`。
- `cargo test --release` 47/47。

**边界**：Explorer 重启会关闭已打开的文件资源管理器窗口（用户已同意）；溢出区仍保留第三方图标；不清理第三方/不删除测试副本；生产配置/历史未被清理脚本改写。


### BUG-068 · 语音条录音态体验重构：即时触发、实时波形、顺滑缩圆、松键立即停

**Overview**：用户 2026-11-23 附截图反馈：从语音条转圆圈时中间卡顿、过渡不流畅；说话时音频图谱不实时、很卡；松键换成圆圈后，红色波形还留在里面继续动，像还在录音；开始触发/波形迟迟不出现；处理也慢。用户明确同意把过渡改为“固定尺寸胶囊淡出/缩放 + 圆形淡入/缩放”，不再用 width/height 每帧布局；确认“触发慢”主要是开始触发/波形迟迟不出现。

**根因**：
1. `.vn` 用 `transition:width/height .2s` 做 150×30→30×30，触发布局/压缩抖动；`.cap` 只有 120ms opacity 淡出，`__st()` 先改 class 再 `stop()`，所以缩圆过程中红柱仍在。
2. 电平链路慢且自堵：`audio::level()` 取最后 1600 samples（约 33ms），事件循环固定 50ms 推一次，前端 30fps + `cur += (target-cur)*.5`；每个 tick 对所有窗口（含隐藏 orb/主窗）`evaluate_script`，WebView2 消息反过来唤醒事件循环，形成“eval→消息→再 eval”风暴。基线采样：录音期间真正执行的电平回调 **0 个**，松键后 399–403ms 一次性执行 200 个队列回调。
3. `StartRec` 先 `Recorder::new/start` 再显示语音条；`StopRec` 先复制 `r.stop()` 样本再切 busy。
4. ASR 速度本身未被 UI 修复影响。

**处置**：CLOSED；
- `src/bar.rs`：固定尺寸两层 `.capsule`（150×30，glow/cap/17 柱/计时）与 `.disc`（30×30，spinner/勾/X）；非 rec 先 `stop()`、清 canvas、`.cap` 同步 `visibility:hidden`，再切 class；过渡只动 opacity/transform（胶囊 0.94→1/140ms，圆 0.72→1/160ms），reduced-motion 直接切换；draw 60fps 上限，快速起振/较慢回落。
- `src/audio.rs`：`recent_level()` 只取最近约 10ms（按采样率换算），并加“旧信号响、最近 10ms 静音→0”的单测。
- `src/main.rs`：StartRec 去重后先显示语音条再初始化声卡；StopRec 先切 busy/隐藏文字窗/收 orb，再锁 rec 取样本；录音中 33ms tick；电平用 `level_next` 限 30Hz，只推可见 WebView，语音条可见时不再驱动主窗点阵。
- 测试工具：`verify/bar-ux-check.ps1/js`（隔离副本 + CDP 页面内采样 + ready/go 握手）、`bar-key-sender.ps1 -HoldMs`、`tone-out.cs`/`tone-to-cable.ps1`（winmm 播 880Hz 到 VB-Cable，真实播放→CABLE Output 录音闭环）。

**验证**：`docs/evidence/2026-11-23-bar-ux/`：
- 基线 b837 → 最终 aa4e：recLatency **118.3 → 22.5ms**（真实音频轮 18.2ms）；stopLatency **411.1 → 6.6ms**（真实音频轮 4.7ms）；capHiddenLatency **89.6 → 0ms**；busy+80ms `.cap` 从 `visible/0.114` 变为 `visibility:hidden`；录音中电平回调 **0 → 10/78 次**，30Hz（p50 33.1ms，真实轮 max gap 33.9ms）；合成阶跃到可见 **10.1ms**；draw **60.0fps**（p50 16.6 / p95 16.8ms）；停后 canvas 增量 ≤1。
- 真实音频：880Hz 1s 经 VB-Cable 进入录音，首个电平 112.7ms（含 waveOut 启动），maxLevel/maxCur=1，声音结束后 233.4ms 回落；`frames/tone-waveform-sheet.png` 16 帧可见静音→满幅→回落。
- 过渡：`after/frames/transition-sheet.png` 16 帧，胶囊淡出、圆淡入，无红柱在圆内。
- 回归：`cargo test --release` 48/48；四态截图；点击穿透 7/7；真实 WAV Notepad 标题 `*` + 剪贴板 12 字；preview 106/0、none 0/0、错误卡 5.0s；生产 integrity OK；单实例 7/7；托盘 1 live、溢出 8（删除 1 个 `pid=0` ghost）。
- 生产部署：`app/minivoco.exe` = `aa4ef857…6bed`，UI 未改 `39c287a7…cf55`；旧 exe 备份 `app/backup/minivoco-b8374b87.exe`；生产重启后主窗正常、单 tray。后续 BUG-069 将生产更新为 `1adbeb2f…5b4c04`。
- 限制：ASR 1.5–1.6s（SenseVoice）/Qwen 4–5s 未提速；合成测试 max gap 529ms 是测试主动屏蔽 480ms 造成；tone 延迟含虚拟声卡启动；150% DPI/reduced-motion 未重测。


### BUG-069 · 没说话却上屏「嗯」：录音人声门禁

**Overview**：用户反馈按住热键后什么都没说，MiniVoco 却上屏一个「嗯」。生产历史 `2026-11-24 00:41:02/07/34`（1.12s / 1.9s / 0.6s）三条 text 均为 `U+55EF`「嗯」，日志对应 `识别完成 1264/1287/1333ms 输出1字`，说明不是显示错误，而是短噪声被真实送进了 SenseVoice。

**根因**：
1. `process_utterance` 只有 `peak < 0.003` 的静音门限。USB 电容麦底噪、键盘/桌面敲击峰值轻易超过 0.003，被当成“有声音”。
2. 没有噪声底/浊音/语音样判断，没有最短人声时长；最短 samples 门槛只有 1600（约 33ms）。
3. SenseVoice 对无语音/短噪声会输出「嗯」等填充词；原实现完全被动接受。
4. 首尾静音和敲击瞬态没有裁剪，一起送进模型。

**处置**：CLOSED；
- 新增 `src/vad.rs`：降到约 8k，30ms 帧/10ms hop；帧 RMS、过零率、60–400Hz 归一化自相关；噪声底=帧 RMS 15 分位，阈值 `max(floor*1.8,0.0025)`；浊音帧 `RMS>阈值 && ZCR<0.22 && corr>0.45`；`voiced_ms>=160` 才放行。
- `process_utterance`：重采样后先跑门禁；不通过写 `[gate] … accepted=false` 并报「没收到声音 · 说话时间太短」，**不调用 ASR、不写历史、不上屏**；通过后按首/末浊音帧 ±200ms 裁剪，用裁剪音频写 `last.wav` 并送 ASR，历史时长用裁剪后长度。
- 窄兜底 `filler_only()`：文本只由「嗯/呃/啊/哦/唔/诶/哎/唉/呀」和标点组成，且 `voiced_ms<400`，报「没听清 · 再说一遍」，不写历史。真实“嗯，好的”等含其它字不受影响。
- 新增只读自检（在 `acquire_singleton` 之前，不建窗/托盘/钩子）：`--gate-selftest`、`--gate-test=<wav>`、`--gate-out=<file>`；GUI 子系统 stdout 不可见时用文件输出。
- 新增 `verify/gate-synth.py`、`verify/voice-gate-check.ps1`：生成全零/白噪/点击/100Hz 嗡声，断言拒绝；`zh.wav`/生产 `last.wav` 断言通过。

**验证**：`docs/evidence/2026-11-24-silent-hallucination/`：
- `cargo test --release` **53/53**（新增 5 个 vad 测试）。
- gate-selftest PASS：白噪 0ms、点击 10ms、嗡声 0ms、调幅浊音 1220ms。
- 全零/白噪 0.6–4.2s、点击串 0.6–4.2s、100Hz 嗡声 4s 全部 `accepted=false`（voiced 0–20ms）；`zh.wav` accepted voiced 3120ms；生产 `last.wav` accepted voiced 1360ms（trim 1600..38080）。
- 隔离副本 `--bar-wav-test`：`white-1.2s.wav` → `[gate] … accepted=false` + `[bar-wav-test] 失败 没收到声音 · 说话时间太短`，测试副本历史 13→13；`zh.wav` → `[gate] … accepted=true voiced=3120ms` + `识别完成 1401ms 输出12字`，历史 13→14。
- 生产 `app-integrity` INTEGRITY_OK；`single-instance-check -NoTray` 7/7 PASS（pids 33156）；托盘 1 个 live MiniVoco、无 ghost，溢出 8。
- 生产部署：`app/minivoco.exe` = `1adbeb2f…5b4c04`，UI 未改 `39c287a7…cf55`；旧 exe 备份 `app/backup/minivoco-aa4ef857.exe`；重启后主窗正常。后续 BUG-070 将生产更新为 `dab9a533…b0d1`、UI `185b6d30…cdf4`。
- 强杀旧生产留下的 1 个 ghost tray 已用 `verify/tray-buttons.ps1` + `TB_DELETEBUTTON` 精准删除，未重启 Explorer。

**边界**：麦克风真实拾到背景电视/真人说话仍会识别（真实语音，不是幻觉）；极轻/耳语可能低于 160ms 浊音门槛；窄兜底会抑制“单独一个很短的嗯”；生产历史已有的 3 条「嗯」未删（用户数据，需确认）；证据目录不复制用户 `last.wav`。


### BUG-070 · 文字后处理：英文 Title Case、自动断句/标点/换行、汉语数字转阿拉伯

**Overview**：用户反馈“英文首字母大写根本没起作用，全是大写；标点符号、空格、断行、逗号、自动打标点都没用；阿拉伯数字和汉语数字的问题要落实”。用户进一步明确：**不要语音口令**，说出的“逗号/句号”不应被替换成符号；要的是按停顿/语义的自动断句和标点。

**根因**：
1. `capitalize_english_words()` 对 `has_upper=true` 的词直接跳过；SenseVoice 的英文输出本来就是全大写（`en.wav`：`THE TRIVBAL CHIEF...`），所以首字母大写永远不生效。
2. SenseVoice 原始输出没有标点（`zh.wav`：`开放时间早上九点至下午五点`）；UI 只有“句尾标点”（仅剥末尾），没有自动断句/标点；`type_text_animated()` 对 `
` 也发 Unicode LF，很多应用不换行；历史 `.tx` 缺少 `white-space:pre-wrap`。
3. `--sense-voice-use-itn=1` 既不转数字也不加标点，实测还会丢字（`zh.wav` 少了“开”）。
4. 没有本地汉语数字转换；用户测试的 `一二三四五/五六七八九十十一…/十九五七三二一` 都原样输出中文。
5. 上一版计划曾考虑语音口令，但用户明确拒绝；最终删除口令映射，只保留自动。

**处置**：CLOSED；
- `src/correct.rs`：全大写词转 Title Case（HELLO→Hello、DON'T→Don't、I→I），常用缩写白名单保留（API/CPU/URL/PDF/JSON/SQL/USB/UI/UX/ID/IP/ASR/TTS/OCR/SDK/CLI/GUI/IDE/OS/PC/LLM 等）；混合大小写/URL/邮箱/代码继续跳过。
- `src/asr.rs`：新增 `Recognition { text, tokens, ts, ms }` 与 `recognize_full()`；SenseVoice 改 `--sense-voice-use-itn=0`，由本地负责标点/数字。
- `src/textnorm.rs`（新增）：自动标点（token 时间差 + 中位数阈值：逗号 max(.50,1.6m)、句号 max(1.10,3.0m)、换行 max(1.60,5.0m)；跳过数字内部/量词/功能词）+ 语义标点（问候语、句首连接词、句中连词、时间/电话/地址标签冒号、问句/陈述句末）+ 数字转换 + 空格规范化。**无语音口令**。
- 数字：位值数、口语尾数（一百二→120、一万二→12000）、计数串（五…十…十四→5…10…14）、混合（十九五七三二一→1957321）、日期/时间/小数/百分比/电话/负号/序数；60+ 成语/固定词保护；单字数字仅量词/时间/序数/句末上下文转换。
- `src/output.rs`：`
`→VK_RETURN、`	`→VK_TAB；`app/ui/index.html` 历史 `.tx` 加 pre-wrap。
- `src/config.rs` 新增 `auto_punc`、`arabic_num`（默认 true）；`app/ui/index.html` 文字输出新增两个开关；SenseVoice 文案去掉“自带标点”。
- 新增只读 `--textnorm-selftest`、`--textnorm-test=<wav>`（在单例之前，不建窗/托盘）。

**验证**：`docs/evidence/2026-11-24-text-normalization/`：
- `cargo test --release` **69/69**；`TEXTNORM_SELFTEST PASS`。
- `zh.wav`：raw `开饭时间早上九点至下午五点` → `开饭时间：早上9点至下午5点。`（模型把“开放”听成“开饭”，识别问题不在本轮）。
- `en.wav`：raw 全大写 → `The Trival Chiefhin Called For The Boy And Presented Him With Fifty Pieces Of Cood.`（模型误识别保留，Case/句号生效）。
- 用户 `last.wav` 数字串 `五六七八九十十一十二十三十四` → `567891011121314`（纯数字不加句号）。
- TTS → 隔离副本 → Notepad 实打：natural `你好，世界，今天天气不错，我们出去玩吧。`；numbers `2026年11月24日，早上9点至下午5点，50%。`；newline 两行 `第1行内容` / `第2行内容。`（真实 VK_RETURN）。说“你好逗号世界句号”只输出 `你好，逗号世界句号。`，不执行口令。
- UI：两开关默认 true，关闭写盘 false，再开 true；320px `scrollWidth=320`。
- 生产：exe `dab9…b0d1`，UI `185b…cdf4`；integrity OK；single-instance 7/7（pids 33228）；托盘 1 live、无 ghost、溢出 8；备份 1adb/39c2 在 `app/backup/2026-11-24-textnorm/`。

**边界**：自动标点是本地启发式，不是标点模型，可能漏/多标，设置可关；不修 ASR 声学误识别；数字极端口语/生僻成语可能误转，可关；单行输入框的 VK_RETURN 可能表现为提交；生产历史旧记录不自动改写；用户明确不要语音口令。

### BUG-071 · 自动标点合并 + 打字速度档位拉开

**Overview**：用户反馈两点：①「自动标点符号和尾句断句，它完全是一个功能」，但 UI 里是「自动标点」+「句尾标点」两个开关；②「打字速度都比较快，几乎没区别」。用户同时明确：文字预览框/流式的整体呈现后续单独设计，本轮不动。

**根因**：
1. `auto_punc` 已负责补句中逗号和句末标点，`punc` 又只做“删除末尾标点”；`punc=false` 会把 `auto_punc` 刚补的句号删掉，两个开关语义重叠，用户以为被拆成两个功能。
2. 生产配置 `out="clip"`、`desktop_preview=false`。`deliver_text` 在剪贴板模式直接 `paste_fn`，**根本不调用 `type_text_animated`**；UI 只在预览开启时禁用速度，纯剪贴板下速度可选但完全无效。
3. 三档实际只有 8/18/40ms/字；Windows 默认定时器粒度约 15.6ms，`thread::sleep` 会把 fast/normal 进一步抹平，所以体感都很快。
4. 预览/流式速度是另一套固定动画（240/90/16–60ms），与“打字速度”设置解耦；用户看到的可能是这套动画。该部分按用户要求留给后续单独设计。

**处置**：CLOSED；
- `src/textnorm.rs`：`Opts` 删除 `keep_trailing_punc`；删除 `strip_trailing_keep_newline` 与末尾标点删除分支。`auto_punc=false` 现在不添加、也不删除原始识别标点；`auto_punc=true` 继续同时控制句中逗号、句末标点和断行。删除 `output::strip_trailing_punc` 及单测。
- `src/config.rs`：`punc` 保留为旧配置兼容字段，标注“已废弃、不再生效”，显式默认 true；`auto_punc` 注释改为“自动标点/断句”。
- `src/main.rs`：两处 `textnorm::Opts` 去掉 `keep_trailing_punc`；`process_utterance` 用 `Instant` 统计 `deliver_text` 用时并写正常运营日志：`上屏 N字 mode=… speed=… 用时…ms`（不记录文本）。
- `src/output.rs`：新增 `SpeedProfile { per_char_ms, sentence_pause_ms, clause_pause_ms }` 与 `speed_profile()`：fast 12/120/40、normal 45/240/90、slow 140/360/140（约 80/22/7 字/秒）；保留 0.80–1.20 确定性抖动；按累计 deadline 等待，使用 `CreateWaitableTimerExW(CREATE_WAITABLE_TIMER_HIGH_RESOLUTION)` 高精度等待，创建失败回退 `sleep`。删除 `speed_delay`，更新三处调用点。
- `app/ui/index.html`：删除「句尾标点」行与绑定；「自动标点」改名「自动标点/断句」，说明“开：补逗号、句末标点和断行；关：保留识别原文，不添加也不删除标点”；速度选项标注约字/秒；速度行下加说明“仅模拟打字（直输）生效；剪贴板粘贴为一次性上屏”；`syncDesktopOverlayUi()` 在 `out=clip` 或预览开启时禁用速度并显示原因，切回直输立即恢复；补 `select:disabled` 样式。原生设置面板 `src/ui/*` 非生产主路径，本轮不动，留待 UI 重做。
- 不做：文字预览框/流式整体视觉与布局重绘、UI 组件库重做；`streamReplay` 固定动画不动。

**验证**：`docs/evidence/2026-11-24-punctuation-speed/`：
- `cargo test` / `cargo test --release` 均 **72/72**；`TEXTNORM_SELFTEST PASS`（含 `no-strip-when-off`、`no-add-when-off`）。
- 隔离副本 `zh.wav`：`auto_punc=true, punc=false` 仍输出 `开饭时间：早上9点至下午5点。`（旧 punc 不再删标点）；`auto_punc=false` 输出 `开饭时间早上9点至下午5点`（不新增句号）。
- Notepad 三档实测（同一 20 字 TTS）：fast **470ms**、normal **1396ms**、slow **3556ms**；三档文本逐字一致 `你好，世界，今天天气不错，我们出去玩吧。`；normal/fast=2.97、slow/normal=2.55。日志 `上屏 20字 mode=type speed=… 用时…ms`。
- 隔离副本 UI CDP：`#sw-punc` 不存在；`#sw-autopunc` 标签含“断句”；速度选项含“字/秒”；`out=clip` 时 `#speed.disabled=true` 且标签含“剪贴板”，切回 `type` 恢复；`speed=slow` 落盘；320px `scrollWidth=320`。
- 生产只读 CDP：同一组断言通过；截图 `prod-settings-final.png`（速度下拉置灰）。生产 exe `87bacdb2…d2a3`、UI `9b403757…a1bf`；integrity OK；单实例 7/7（pid 26972）；托盘 1 live、无 ghost（重启产生的 1 个 pid=0 ghost 已用 `verify/tray-delete-ghost.ps1` 删除）。
- 备份：`app/backup/2026-11-24-punctuation-speed/`（BUG-070 旧 exe `dab9a533…b0d1`、本轮首次构建 `51288e0d…8d37`、旧 UI `185b6d30…cdf4`、未改 config）。

**边界**：自动标点仍是本地启发式，不是标点模型；旧配置 `punc=false` 不再生效，UI 已移除；剪贴板/预览按设计不逐字，速度不生效，已明确禁用；原生设置面板仍显示旧「句尾处理」，非生产主路径，后续 UI 重做统一处理；速度数值是主观项，真机可再调；预览/流式的整体呈现与 UI 库重做不在本轮。

### BUG-072 · live/流式预览模型下载不下来

**Overview**：设置页“下载预览模型”长时间卡住/失败；日志三源全部 curl 7（死代理 127.0.0.1:59371），已下 22,670,720 字节断点未续传，最终 UI 只显示“未下载”。

**根因**：
1. `Cmd::PreviewDownload` 每个源只调用一次 `install_preview`，不沿用通用下载的同源续传/换源/64 次重试；
2. `curl.exe` 继承系统 `HTTP(S)_PROXY`，失效的本地代理让 GitHub 与两个镜像全部无法连接；
3. 失败后 `__previewDownloadDone` 立即 `getPreviewModel`，把详细错误覆盖为“未下载”；
4. 进度只在百分比变化时推送，换源/续传时 pct 不变，UI 无反馈；
5. `[hidden]` 被 `.mini`/`.note` 的 `display:flex` 覆盖，模型已下载后按钮和空进度条仍显示（截图首轮复现）。

**修复**：
- `src/download.rs`：`spec("preview")` 可用；curl 增加 `--noproxy "*"` 直连并记日志；断点/校验布局不变。
- `src/main.rs`：新增 `install_model_with_resume`；预览分支与 `--download-model` 共用，同源续传最多 64 次、无新增才换源、NORANGE/STALL 换源、错误前缀清理；进度按 msg/250ms 推送；CLI 成为真实回归入口。
- `app/ui/index.html`：失败不再覆盖错误，提示再次点击从断点继续；增加全局 `[hidden]{display:none!important}`。

**验证**：
- `cargo test` **77/77**；release 构建成功。
- 隔离副本从 22,670,720 字节续传：`resume ... 22670720`、`proxy=direct`、下载至 458,187,351、`sha256 ok`，解压安装四件套；日志 `docs/evidence/2026-11-25-final-float-preview-download/download/download-test.log`。
- 断流故障注入：本地 Range 服务器首包 4,194,304 字节后断连，curl 18；helper 记录“本次新增 4096 KB，继续从断点重试（第 2 次）”，第二次请求 `Range: bytes=4194304-`，最终 458,187,351 完成并安装。日志 `retry-fault-injection.log`、`retry-server-requests.log`。
- 生产模型目录已安装同一四件套，四个必需文件 SHA 与测试副本一致；原始包 SHA256 `2b7c63322b32e5e0f2526043a1103366119ca58dd615cd7105a37c01db9553d7`。
- UI（隔离副本 CDP）：预览模型显示“已下载（仅用于预览）”，下载按钮/空进度条均 `display:none`；截图与 JSON 在证据 `ui/`。
- 生产：exe `0b4152c7…de890`、UI `3acdab93…e7dd`、config `2fd71162…bf3bc`（`preview_anim=float`）；PID 30992，Responding=true。
- 备份：`app/backup/2026-11-25-float-preview/`（旧 exe `2e8037c6…5bbe`、旧 config、部署前 UI 重建件、部署后 UI）。

**边界**：真实下载命中 GitHub 官方一次完成，未单独注入“第一源断流后自动换源”的网络故障；换源分支复用已在通用下载验证过的逻辑。预览下载仍无手动取消/手动选源 UI，自动换源与重试已实装。模型安装后预览开关仍默认关闭。

### BUG-073 · 长语音识别后一直转圈、无输出

**Overview**：用户按住左 Alt 说较长一段话，松键后桌面语音条一直 busy 转圈，没有文字上屏/错误提示；再次按热键只得到 `StartRec rejected (busy)`，像卡死。最初要求只记录，随后批准修复。

**Steps to Reproduce**：
1. 按住左 Alt 说约 11 秒；
2. 松开热键；
3. 观察语音条一直转圈，无输出；再次按左 Alt，日志为 `StartRec rejected (busy)`。

**Actual Results**：
- `[00:26:03] trigger StopRec`；
- `[00:26:03] [gate] active=11150ms voiced=9610ms accepted=true`；
- 此后没有 `识别完成` / `上屏` / 错误 / `RecBusyDone`；
- 91 秒后仍 busy，StartRec 连续被拒绝。
- 对照 4.57s 语音正常：`[00:25:39] 识别完成 1563ms ... 输出29字`。

**Expected Results**：长语音在可接受时间内输出；或超时结束 busy、给出可读错误并允许再次录音。

**证据**：`docs/evidence/2026-11-25-long-audio-hang/`（README、log-excerpt，日志行 945-976）。

**根因（已确认）**：
- `textnorm::semantic_punct`（`src/textnorm.rs:386-394`）插入中文逗号 `"，"` 后，把搜索位置设为 `abs + c.len() + 1`；中文逗号是 **3 字节**，`+1` 落到 UTF-8 字符中间。
- 长文本里出现“但是”等连词并插入逗号后，下一轮 `out[search..]` 直接 panic：`start byte index 139 is not a char boundary`。
- worker 线程 panic 后不会返回、不会发送 `RecBusyDone`；`rec_busy` 永远为 true，所以语音条一直转圈，StartRec 被 busy 拒绝。
- 当时 `last.wav` 15.9s 手动跑同一 ASR 0.35s 就能出字，说明不是“长音频 ASR 必挂”；panic 才是确定性原因。

**修复**：
- `src/textnorm.rs`：搜索位置改为 `abs + c.len() + "，".len()`；新增 UTF-8 边界单测。
- 兜底：ASR 子进程 30s 硬超时 + kill；剪贴板写入 3s 超时；整段 worker 45s 看门狗；超时清 busy、报错、允许再次录音，并丢弃晚到结果；预览开启时同步 `PreviewError`。
- 日志补 `[asr] start/done`、`[out] start`、`[utterance] error`、`[watchdog]`。

**验证**：
- 同一个 15.9s `last.wav` 修复前 panic，修复后输出 1505ms / 52 字：`…现在已经有了，但是还是不够精确。`；见 `docs/evidence/2026-11-26-long-audio-timeout/`。
- 短 `zh.wav` 仍输出 `开饭时间：早上9点至下午5点。`。
- `cargo test` **80/80**；ASR 超时 helper 单测（200ms 杀进程）通过；`cargo fmt --check` 0。
- 生产 exe `4fd9cb87…65a1`，PID 29648，Responding=true；旧 exe `0b4152c7…de890` 已备份。

**边界**：未再次用真实热键录 >10s 语音走完整 UI；用当时遗留的 15.9s WAV 复现并验证同一 `semantic_punct` 路径。剪贴板锁死/45s 看门狗未做系统级故障注入。

### BUG-074 · 预览框录制标变成波形/闪烁，应为红色方块

**Overview**：用户在预览框看到录制标一直在闪/变成声波，期望是原型里的红色方块。当前生产 `app/ui/preview.html` 仍是旧 `.rail > .dot + .bars` 波形实现，没有把 v2 原型的 `.rec-shape` 方块移植过来；`data-voice=1` 时显示四根电平柱，所以像声波。

**处置（代码/UI 已改，2026-11-27 生产 UI 复验）**：
- `app/ui/preview.html`：删除 `.dot/.bars/.spin` 与电平柱，改为 `.rec-shape/.rec-ring`：
  - armed 7px 呼吸圆点；
  - listening 11px 红色圆角方块 `r=3px` + `recpulse`；
  - correcting 琥珀方块；finalizing 旋转环；sending 绿勾；done/error 勾/叉。
- `prototype-html/preview-stream-lab.html` 同步；`data-src-sha` 更新为 `ca319554…`。
- v1 捕获增加断言：`w=11 / r=3px / bars=0 / recpulse`。
- 生产运行中的旧 PID 需重启加载新 `app/ui/preview.html`；未强杀。

**验证**：
- v1 Lab `checks.json` **52/52、47 张截图、console 0 错误**；[listening 方块截图](docs/evidence/2026-11-26-preview-square-recording/lab/card/listening.png)。
- 代码/UI 中无 `.dot/.bars` 波形；无纸飞机。
- 生产待重启后复验。
- 2026-11-27 生产 UI 复验：`verify/preview-prod-check.js` 在当前 `app/voicelet.exe` + `app/ui` 的隔离副本上，`Voicelet Preview` 处于 listening 时 `.rec-shape` 实测 11×11px、radius 3px、无 `.bars/.dot`、动画 `recpulse`；截图 `docs/evidence/2026-11-27-m11-bugfix/BUG-074/listening-marker.png`。

### BUG-075 · 预览实时出字没有逗号/顿号

**Overview**：用户看到预览框实时文字没有逗号/顿号，只有停录后的离线定稿才有标点。现链路 `live_asr.rs` 只把结果 JSON 的 text 发给 `PreviewPartial`，丢掉了同源的 tokens/timestamps；`format_preview` 仍是“不加标点”。

**修复**：
- `src/live_asr.rs`：`PartialResult { text, tokens, timestamps }`；worker 传给 `PreviewPartial`；`finish`/最终链路不变。
- `src/main.rs`：`PreviewPartial` 携带 tokens/ts；按 `auto_punc` 调 `format_preview_live`。
- `src/textnorm.rs`：新增 `format_preview_live`，用现有 `auto_punctuate`（token 时间差）+ `semantic_punct` + 原有数字/热词/大小写整理；不调用 `ensure_final_punct`，句末标点等定稿。
- 无 token/拼接失败时走 text fallback，不 panic；`auto_punc=false` 不加标点。

**验证**：
- 真实 `--live-asr-test` 的 partial JSON 已含 tokens/timestamps（`docs/evidence/2026-11-26-preview-punctuation/live-tts.json`）。
- `cargo test` **84/84**，包含真实流式 token 的“你好，世界…”逗号断言、auto_punc 关闭、错位 fallback。
- 真实样本实际格式化输出：`你好，世界，今天天气不错，我们出去玩吧`（partial 阶段，无末尾句号）；见 `docs/evidence/2026-11-26-preview-punctuation/formatted-live-preview.txt`。
- 生产运行中的旧进程需重启加载新 exe；重启后同时应用无纸飞机/方块录制标。
- 2026-11-27 生产 UI 复验：`verify/preview-prod-check.js` 在当前 `app/voicelet.exe` + `app/ui` 的隔离副本上，向 `Voicelet Preview` 注入真实 live 标点样本，listening 态显示 `你好，世界，今天天气不错，我们出去玩吧`；截图 `docs/evidence/2026-11-27-m11-bugfix/BUG-074/live-punct.png`，JSON 同目录 `live-punct.json`。
- 同轮 `cargo test --release live_preview_` 3/3 通过；`--live-asr-test` 用真实 WAV 复跑，partial JSON 含 tokens/timestamps（`docs/evidence/2026-11-27-m11-bugfix/BUG-075/live-asr.txt`）。真人长听写并入 Gate 4。

### BUG-076 · 首启可跳过，跳过即写 onboarded

**Overview**：生产首启 `app/ui/index.html:792` 有“跳过引导”，`:1258` 直接 `obClose(false)`；`:1246` 无论 `done` 真假都写 `S.onboarded=true`。用户点一次跳过，以后不再弹首启，门禁形同虚设。

**影响**：首次使用可能没模型/没设备/没热键就进主界面，随后录音失败。

**处置（已实装 T40）**：删除跳过按钮与 `obClose(false)` 写 `onboarded` 的分支；保留“退出 Voicelet”作为真实退出，不写完成；只有四步门禁通过才 `onboarded=true`。

**验证**：`verify/onboarding-prod-check.js` 7/7；DOM 无 `#ob-skip`，未过测试时 `#ob-next` 禁用。

### BUG-077 · 首启未证明文字进入测试框

**Overview**：旧首启第 4 步只显示“识别成功，文字已上屏”，没有测试结果对话框；`OB.tried` 由 `__realResult` 触发（`app/ui/index.html:976`、`:1253`）。Rust 在 `deliver_text` 后推送 `__realResult`（`src/main.rs:3955-3995`、`:4044`），能说明投递链路跑过，但不能证明文字真的出现在用户面前、更不能证明落在测试框。

**影响**：识别成功但输出失败/焦点丢失时，首启仍可能被当成通过。

**处置（已实装 T39/T40）**：首启测试页加结果对话框；`deliver_text` 返回 `Delivery{mode,chars}`，只有 `chars>0` 且文字进入测试框才 `test='success'`；只在 `OB.open && 测试页 && testActive` 时记录。

**验证**：真实 CABLE `zh.wav` 识别 15 字并进入测试框；证据 `docs/evidence/2026-11-27-onboarding-v1/06-real-cable-pass.png`、`real-cable.log`；UI 失败/通过门禁 7/7。

### BUG-078 · “进度自动保存”未实现

**Overview**：首启文案写“进度自动保存”（`app/ui/index.html:788`），但 `OB.idx` 只在内存；config 没有步骤字段。关掉重开会回第 1 步。

**处置（已实装 T40）**：v1 删除该文案；步骤 0–2 由预检/设备/模型重新推导，下载状态本身持久化。

**验证**：新首启文案已无“进度自动保存”。

### BUG-079 · 缺 WebView2/环境预检，缺运行时会直接崩

**Overview**：全仓库无 WebView2/Windows 版本/目录可写/磁盘检查；主 WebView 创建在 `src/main.rs:2072-2073` 直接 `.unwrap()`。缺 WebView2 时不是提示，而是崩溃；`src/brand.rs:27` 还硬编码 `F:\MiniVoco` 回退。

**处置（已实装 T36/T42）**：新建 `src/preflight.rs`，在创建窗口前检查 WebView2/runtime/ui/目录/磁盘；失败用原生 MessageBox 说明并退出；`resolve_root` 要求 `runtime/`+`ui/`，删除 F: 回退；WebView2 UDF 指到 `data/cache/webview2`。

**验证**：正常 staging `ok=true`；无 runtime/ui 时 `--preflight-json` 退出 2，未回退 F 盘。2026-11-27 补 `webview2_check` 纯函数单测：`None` → fail、`Some` → pass；缺 runtime/ui 的临时根 `--preflight-json` 实测 exit 2、fails=root,runtime,writable。WebView2 缺失场景仍需干净 VM 复测；证据 `docs/evidence/2026-11-27-m11-bugfix/BUG-079/`。

### BUG-080 · 热键无保留组合/冲突拒绝

**Overview**：设置页录制 `beginHkRecord`（`app/ui/index.html:1049-1082`）录到什么就存什么；没有拒绝 Win+*、Alt+Tab/Esc/F4、Ctrl+Esc、Shift+F10 等系统保留组合，也没有 VocoType 冲突提示。`docs/开发目标.md:13` 要求冲突拒绝。

**处置（已实装 T41，2026-11-27 补后端兜底）**：统一 `validateHotkey()`，设置页与首启共用；保留组合拒绝，VocoType 运行中给警告（不硬拦）。后端新增 `config::hotkey_block_reason`，`SaveConfig` 与 `normalize` 双层拒绝 Win、Esc、Alt/Ctrl+Tab、Alt+F4、Shift+F10、Alt/Ctrl/Shift+Space、Ctrl+Alt+Delete、裸多修饰键。

**验证**：`verify/hotkey-reserved-check.js` 11/11 保留组合 block、3/3 合法组合 allow；`commitHotkey` 被拒后配置不变；绕过前端直接 save Win 组合被后端拒绝，config 保持 AltLeft；证据 `docs/evidence/2026-11-27-m11-bugfix/BUG-080/`。OS 级 Win/Alt+Tab 无法注入，由 UI+后端双层拒绝覆盖。

### BUG-081 · 首启全窗覆盖标题栏，窗口无法拖动

**Overview**：首启 `.onboard` 是 `position:fixed;inset:0` 的全窗覆盖层，把主窗唯一可拖动的 `#titlebar` 盖住了；覆盖层自身没有拖动区，用户无法移动窗口。

**处置（已实装 T40）**：首启顶部 `.ob2-top` 绑定 `winDragStart` / `winMove` / `winDragEnd`，与主窗标题栏同一套窗口移动命令；按钮区域排除，避免误拖。

**验证**：实测窗口从 `(320,208)` 拖到 `(420,308)`，位移 100×100；见 `docs/evidence/2026-11-27-onboarding-v1/drag-check.txt`。

### BUG-082 · 麦克风来源分段按钮样式不统一、选中态不清

**Overview**：首启麦克风页用裸 `<button>` 拼分段控件，未命中 `.seg` 的 `label/span` 样式；两个按钮都带系统边框、选中态只剩默认按钮外观，且没有“这是选什么”的标题。

**处置（已实装 T40）**：改为“麦克风来源”下的两张说明卡：
- SayAll 无线麦：遥控器 → SayAll → VB-Cable → CABLE Output；
- 系统麦克风：直接使用电脑/USB 麦克风；
- 选中卡主色边框 + 右侧勾；默认按预检的 SayAll+CABLE 状态选择。

**验证**：`onboarding-prod-check.js` 7/7；新样式截图 `docs/evidence/2026-11-27-onboarding-v1/02-mic.png`。

### BUG-083 · 流式预览框多行文字压住“正在听…”状态行

**Overview**：预览框 `.card` 的栅格第一行固定为 `var(--preview-line)`（一行高度），但 `.txt` 允许最多 6 行。文字换到第二行后溢出自己的轨道，直接画在第二行轨道 `.meta` 的“正在听…”上；用户实拍两行数字压住状态行。

**根因**：`app/ui/preview.html` 的 `grid-template-rows: var(--preview-line) auto` 把文字行锁死为一行，状态行位置不随文字增长下移。

**处置**：改为 `grid-template-rows: minmax(var(--preview-line), auto) auto`。单行仍保持一行高度；多行由 `auto` 跟内容长高，`.meta` 正常下移；超过 6 行仍在 `.txt` 内滚动。

**验证**：同一 Chromium 内核（Edge headless，520×330）矩形断言：旧 CSS 两行/六行 `overlap=true`，新 CSS 一行/两行/六行 `overlap=false`；六行 `scrollH 160 > clientH 134`，内部滚动正常。`verify/preview-prod-check.js` 已加入两行/六行不重叠断言。证据 `docs/evidence/2026-12-07-preview-multiline-overlap/`（含用户实拍、前后截图、`metrics.json`）。修复时生产实例仍在运行，重启 Voicelet 后加载新 `preview.html`；真实 exe 最终目检待重启补做。

### BUG-084 · 单字千/百/万/亿被误转阿拉伯数字

**Overview**：用户说“千问”时输出“1000问”；“百度”“千米”“千克”“十字”“百姓”“万能”同样会被拆成数字+汉字。

**根因**：`arabic_numbers()` 把单字 `十/百/千/万/亿` 视为独立数字，`parse_place()` 对无系数单位按 1 处理；没有判断它是不是词的一部分。

**处置**：新增 `standalone_unit_allowed()`：单字单位只有在“第”“百分之”后，或后面跟年/月/日/天/岁/点/时/分/秒/个/次/元/块/人/位/名/件/台/套/本/页/楼/层/斤/周/期时才转换；`千问/百度/千米/千克/十字/百姓/万能` 保持原样。

**验证**：`cargo test -p voicelet textnorm::tests::number_context` 通过；新增 11 个断言。证据 `docs/evidence/2026-12-08-beta2/number-unit.txt`。

### BUG-085 · 纯数字待确认没有可操作反馈

**Overview**：识别“300”被正确 Hold，但预览框只显示“300 · 纯数字 · 待确认 · 未上屏”，没有确认/复制/丢弃按钮；用户在主窗历史页之外无法操作。

**根因**：`preview.html __pvHold()` 只渲染文字和 meta；可操作的 `heldbar` 只在主窗历史页，预览窗没有 IPC 动作。

**处置（beta 2）**：预览框 hold 态新增“确认上屏/复制/丢弃”三个按钮，通过 `pvConfirm/pvCopy/pvDiscard` 转到后端；新增 `Cmd::DiscardHeld`，确认/丢弃后推送配置刷新主窗。

**处置（beta 3，最终）**：用户认为整套“纯数字待确认”没必要、太复杂；已移除门禁、设置项、预览按钮、主窗待确认横幅和历史标记。纯数字/符号/过短内容直接按识别结果上屏；本条目按 WONTFIX 关闭（功能取消，不再需要确认反馈）。

**验证**：Edge headless 真实 DOM 点击，3 个按钮可见、分别发出 `pvConfirm/pvCopy/pvDiscard`，meta 正确显示“已确认，正在上屏…/已复制/已丢弃”；证据 `docs/evidence/2026-12-08-beta2/preview-hold.json`。

### BUG-086 · 长句后短句被 VAD 误判“没收到声音”

**Overview**：长句输出后接短句，流式预览已经出字，但离线 VAD 报 `active=0ms/voiced=0ms`，预览被“没收到声音 · 说话时间太短”覆盖。

**根因**：`process_utterance()` 只要 `gate.accepted=false` 就直接报错，没有利用预览已经识别出的文本；VAD 阈值/录音尾段仍可能有独立问题。

**处置**：新增 `vad::preview_rescue()`：预览文本 >=2 个非空白字符且 peak >=0.005 时，保留整段 16k 音频继续走离线 ASR，并在日志写 `[gate] preview rescue`；空音频/纯噪声仍拒绝。

**验证**：`cargo test -p voicelet vad::tests::preview_rescue_only_for_real_text_and_peak` 通过；日志样本见 `docs/evidence/2026-12-08-beta2/vad-rescue.txt`。根因尚未完全坐实，后续继续补 samples/tap 对比日志。

### BUG-087 · 右 Alt 松键后焦点跳到“设置及更多”，预览粘贴落空

**Overview**：用户反馈右 Alt 说完松键后，Chrome/Edge 的“设置及更多”图标像被 Tab 选中一样亮起，预览文字没有进入输入框。

**根因**：Chromium 把裸 Alt 当菜单键，松键后焦点移到 `BrowserAppMenuButton`；预览粘贴时 Ctrl+V 发给了浏览器 UI。另有 `paste_to_control` 对 Chrome 顶层窗口发 `WM_PASTE`，Chrome 返回成功但没插入，导致不再回退 Ctrl+V。

**处置**：`output.rs` 只对标准 Edit/RichEdit/Scintilla 发 WM_PASTE，其余走 Ctrl+V；Alt-only 热键在 StopRec 松键时和粘贴前都补发 Alt 抬起 + Esc（40ms），关闭 Chromium 菜单并把焦点还给网页。`main.rs` 预览粘贴和停止录音都识别 Alt-only 热键。

**验证**：记事本与 Edge 文本框两路真机通过；Edge 粘贴后焦点回到 `ControlType.Edit`，取值为 `PREFIX_ABCDE + 识别文本`；日志 `paste target/fg=Edge ok=true`。证据 `docs/evidence/2026-12-08-preview-caret/`。

### BUG-088 · UIA caret 从顶层窗口取不到 Chrome/Edge 光标

**Overview**：`preview_pos=caret` 时，Chrome/Edge 预览回退到底部，无法跟随输入框光标。

**根因**：`caret.rs` 的 UIA 回退只对顶层窗口元素取 `TextPattern`；Chrome/Edge 顶层 `Chrome_WidgetWin_1` 不提供 TextPattern，Web 输入框在其子树里，所以拿不到 selection rect。

**处置**：UIA 改为优先 `GetFocusedElement`，先试自身 TextPattern，再在焦点元素子树找 Edit/Document 的 TextPattern；顶层窗口只作最后回退，避免焦点在浏览器菜单时误取地址栏。

**验证**：Edge 文本框 UIA caret 正常，预览位于 `textarea(418,384,526,146)` 上方 `(245,286)-(765,376)`；记事本 Win32 caret 中心差 0.5px。证据 `docs/evidence/2026-12-08-preview-caret/`。

### BUG-089 · 连续说话时第二段接不上，第一段结果丢失

**Overview**：第一段松键后还在识别，用户马上按右 Alt 说第二段；第二段被 `rec_busy` 拒绝没有录，第一段结果又在用户按住 Alt 时粘贴，落不进对话框。

**根因**：忙碌时 StartRec/ToggleRec/球点击直接拒绝；预览只有一个 `preview_seq`，第二段重臂会清空并递增 seq，第一段离线结果因 seq 不匹配被丢弃；粘贴时 Alt 仍按下，Ctrl+V 被浏览器菜单/焦点吃掉。

**处置**：预览模式允许 rec_busy 时开始下一段；新增单 ASR worker 队列，音频带 seq 串行识别；旧 seq 结果进入 `pending_pastes`，等当前录音停止且 Alt 松开后按序粘贴；StartRec 重臂前先扣住已显示未粘贴的上一段；队列期间 Bar/orb 状态不覆盖当前录音。

**验证**：中文两段连续（第二段在第一段停录约 120ms 后开始）无 `StartRec rejected`；第一段 `[queue] hold seq=1`、第二段停录 `[queue] paste seq=1`；第二段流式预览 3→28 字；目标顺序第一段索引 11、第二段 23，历史 2 条。证据 `docs/evidence/2026-12-08-continuous-queue/`。

### BUG-090 · 流式预览引擎预加载后后台常占 CPU

**Overview**：用户看到 Voicelet 后台常占 CPU，怀疑是模型预启动。实测所有窗口隐藏时 voicelet + WebView2 合计 >100%；隔离后确认主因是开机预加载的流式预览引擎，ONNX Runtime 线程即使不录音也自旋。

**根因**：为让第一次按热键立刻出预览，启动时预加载了 Zipformer 流式引擎；ORT 线程池空闲仍自旋。另 Wry 只隐藏窗口、WebView2 controller 仍可见，隐藏页动画也继续跑。

**处置**：保留预加载以满足“首字无感、不空白、热键 <1 秒”的硬规则；主窗/预览/语音条/悬浮球隐藏时同步 `webview.set_visible(false)`；预览隐藏下发 `reduce_motion`；主窗隐藏加 `win-paused` 暂停 CSS；悬浮球隐藏不 tick；窗口隐藏/空闲用 EcoQoS 降频，StartRec/ShowWindow 立即恢复全速。

**验证**：隐藏状态总 CPU 45%→0.6%（引擎仍加载，无冷启动）；降频状态右 Alt StartRec 延迟 294ms；预览框立即出现。证据 `docs/evidence/2026-12-08-hidden-webview-cpu/`、`docs/evidence/2026-12-08-eco-qos/`。

### BUG-091 · 短句停录时 live final 已出但预览框不显示

**Overview**：说快/短句时预览框只有 1–2 个字或“正在听”，停录后要等离线定稿才出完整文字；日志里 live finished 已经有 5–14 字。

**根因**：`Cmd::PreviewFinished` 只把 live final 写进 `last_preview`，没有推回预览窗；预览窗在 finalizing 状态只更新 meta，所以草稿文字停在 partial。

**处置**：preview.html 新增 `__pvDraft`，仅 finalizing 时渲染 live final 为“快速结果 · 正在校对…”；`StreamOverlay::draft` 下发；`PreviewFinished` 在离线定稿未到前推送草稿并写 `[preview] draft` 日志；离线定稿仍用交叉淡入替换，晚到草稿不覆盖。

**验证**：`verify/preview-draft-check.js` ok=true（1 字→12 字草稿→14 字定稿，迟到草稿不覆盖）；cargo 107+3+6；run-all PASS。证据 `docs/evidence/2026-12-08-preview-draft/`。极短（约 1 秒）live final=0 仍只能等离线定稿，需换流式模型才能彻底解决。

### BUG-092 · 预览窗只有“正在听…”，流式模型 0 字

**Overview**：0.2.1-beta.1 预览窗有时整段录音只显示“正在听…”，没有预览文字；同一次录音的离线定稿却有 15–22 字。

**复现**：1 秒中文/英文 WAV 经 CABLE 播放触发右 Alt；日志出现 `accepted=true preview=0字`，随后离线定稿非空。旧日志 7 次同类样本（18:46:37 seq=54、17:23:25 seq=20、01:43:54 seq=53 等）。

**根因**：预览专用 `streaming-zipformer-small-bilingual` 对短句/英文经常不吐 token；worker 只在 partial 非空时发送，窗口没有字可显示。另三条应用侧竞态见 BUG-093/094；录音中 EcoQoS 重新开启会雪上加霜。

**处置**：预览模型换 X-ASR 160ms 中英流式 int8（134,370,008 字节；Apache-2.0）；`find_preview_model` 优先新模型、旧 Zipformer 保留回退；设置页对旧模型显示“可下载新版”。`Cmd::PreviewFinished` 在 live final 非空但无 partial 时先回填 partial、再推草稿；日志加 `first_ms` 与 `partial=hit/miss`。不伪造 partial，不改离线定稿链路。

**验证**：spike 实测 1 秒中文/英文首 partial 1020/820ms、2 秒 1021/822ms，RTF 0.106–0.117；应用 E2E 2 秒中英文 4/4 有字，1 秒样本 8/9 有字（剩 1 条随机 0）；旧小模型基线 1 秒 3/9，531MB 大模型 1 秒 8/9 但 2 秒英文 0/2。证据 `docs/evidence/2026-12-10-preview-reliability/`。剩余 1/9 属 1 秒截断/模型波动，继续观察。

### BUG-093 · WebView arm 丢失与旧 hide 定时器覆盖

**Overview**：冷启动/快速再按时，预览窗可能已弹出但仍停在 HTML 默认“正在听…”，后续 partial 全部不渲染。

**根因**：`show_preview_arm` 直接 eval `__pvArm`，WebView 未 ready 时静默失败；`__pvHide` 的 180ms 定时器会把紧接着的新 `__pvArm` 覆盖回 `hidden`；`__pvPartial` 只认 `armed/listening`。

**处置**：`__pvArm`/`__pvPartial`/`__pvDraft` 统一取消旧 hide 定时器；`__pvPartial` 在 hidden 时自动恢复 armed；`StreamOverlay` 保存最近 arm/partial/draft/final，`Cmd::PreviewReady` 时 `replay_after_ready()` 补发。

**验证**：`verify/preview-arm-race-check.js` ok=true（hide→50ms→arm→partial 仍显示“你好”；hide→立即 arm 260ms 后不回到 hidden；hidden 时收到 partial 自动恢复；录音阶段草稿可见）。证据同上。

### BUG-094 · 快速连说时新句开头被旧流吃掉

**Overview**：停录后 0–300ms 内再按热键，第二段开头若干音频被喂给旧 stream；短句 0 partial，或首字延迟。

**根因**：音频 tap 为 `sync_channel(64)+try_send`，worker 先 drain 全部音频、后处理 Start/Stop；新 chunk 无 seq，无法区分新旧。

**处置**：`AudioChunk{seq,samples}`；`Recorder::set_tap(...,seq)` 与容量 1024，丢弃计数；worker 先处理 Start/Stop 再喂音频，只接受当前 seq；Start 时丢弃旧 seq，Stop 只 drain 当前 seq。

**验证**：`verify/continuous-queue-check.ps1` ok=true（两段 `queue hold/paste` 各 2、`StartRec rejected busy`=0、`first partial`/`draft` 均出现；第二段在首段 ASR 未完成时已出 1 字预览）。证据同上。

### BUG-095 · “两”被转成 2

**Overview**：说“两个/两次/两点”时，数字归一化把单字“两”转成 `2`，用户要求保留中文词。

**根因**：`is_cn_digit('两')` 返回 2，`single_digit_allowed` 对其放行；时间路径 `convert_no_point(&['两'])` 也会转成 2。

**处置**：`single_digit_allowed` 对单字“两”直接返回 false；`convert_no_point` 遇单字 `['两']` 返回 None，时间路径保留“两点”。`两百三十/两万` 仍按数量转 230/20000。

**验证**：`cargo test --release textnorm::tests` 14/14；`两个→两个`、`两次→两次`、`两点→两点`、`两百三十→230`、`两万→20000`。证据 `docs/evidence/2026-12-10-liang-word/`。

### BUG-096 · 单位与数字混在一起

**Overview**：`五两` 被转成 `52`（把“两”当数字 2）；`百公里`、`百米`、`百克` 又因为单字单位白名单过窄不转数字。

**根因**：数字扫描把 `两` 一律当数字；`standalone_unit_allowed` 只覆盖少量单位开头；单个“万/亿”在 `parse_place` 里算成 0。

**处置**：数字扫描遇到“数字后面的两”就断开，只转前面的数字；新增固定单位词判断（千米/千克/千瓦/千卡/千帕等不拆）；补齐公里/米/克/升/瓦/安/伏/欧/赫/帕/焦/卡/牛/平/立/英/摄/华/厘/毫/微等单位开头；修正单个万/亿的解析。单位只保留中文，不做符号替换或真实换算。

**验证**：`五两→5两`、`十两→10两`、`百公里→100公里`、`百米→100米`、`百克→100克`、`万公里→10000公里`、`千米/千克/千瓦→原样`；`cargo test --release` 108 全过。证据 `docs/evidence/2026-12-10-text-rules/`。

### BUG-097 · 英文每个词都 Title Case

**Overview**：`hello world → Hello World`，所有英文词都首字母大写，不符合句首规则；`HELLO MAER ARE YOU → Hello Maer Are You`。

**根因**：`capitalize_english_words` 对每个全小写词都首字母大写，没有句首状态。

**处置**：改为句首/换行/句末标点后的第一个词大写；缩写白名单始终大写；混合大小写专名保持；`I/I'm/I've/I'll/I'd` 始终大写；URL/邮箱/代码跳过；URL 内的 `.` 不再误判为句末。

**验证**：`hello world→Hello world`、`hello. world→Hello. World`、`USE THE API AND PDF→Use the API and PDF`、`i am here→I am here`、`HELLO hello→Hello hello`、URL 例子保留小写 `or mail`；`cargo test --release` 108 全过。证据同上。

### BUG-098 · 长停顿被自动换行

**Overview**：口述时停下来想下一句，输出被强行换行，且换行处没有句号；用户认为“停顿不等于换行”。

**根因**：`auto_punctuate` 按停顿长度分三档，最长档直接插入 `
`，没有语义判断。

**处置**：取消停顿换行；长停顿只补 `。`，中停顿补 `，`，换行只保留原文已有换行。设置页改名“自动标点”，文案明确“不自动换行”。

**验证**：单测 `long_pause_adds_period_not_newline`：长停顿输入得到 `第1行内容。第2行内容。`，不含 `
`；`cargo test --release` 108 全过。证据 `docs/evidence/2026-12-10-text-rules/`。

### BUG-099 · 长音频最终只出 `Language.` / 截断

**Overview**：用户说长句（38.76s、59.71s）时，预览窗已有 166/170 字完整文字；最终上屏却变成 `Language.`（9 字）。20s 以内同引擎正常；Qwen3-ASR 合成音频 20s 正常、35s 截断、50s 只出 `language`；SenseVoice/FireRed 50s 正常。

**根因**：Qwen3-ASR 约 30 秒输入上限；`process_utterance` 没有“最终文本退化 / 明显短于预览”的守卫，也没有长音频分块或预览兜底；`preview_text` 只用于门禁救援和 diff 高亮。

**处置**：新增 `asr::degenerate` / `long_audio_degenerate`；引擎 Qwen 且音频 ≥28s、预览可用时直接保留预览全文；无预览时按 `ModelSpec` 能力表分块（Qwen 15/20s；SenseVoice/FireRed 40/48s），在停顿处切块、`stitch` 拼接；移除“请拆短再试”文案。头部/历史仍显示所选引擎，日志记 `[asr] skip/fallback`。

**验证**：`cargo test --release` 129 全过；真实 exe `--long-asr-test`：20/35/50/113.5s Qwen 均 `degenerate=false`，20/35/50s 全文；50s/113.5s 无 `Language.`（分块边界标点仍有少量可继续优化）。用户 38/59s 日志见 `docs/evidence/2026-12-12-long-audio/`。

### BUG-100 · 设置切换触发模式不重注册热键

**Overview**：设置页把“按住说话”改成“按一次开/再按关”，保存后仍是按一下开始、松开立即结束；日志里 `StartRec` 与 `StopRec` 相隔约 1 秒。配置本身已写成 `toggle`，重启软件后才正常。

**根因**：`SaveConfig` 只在热键字符串变化时发送 `ReregisterHotkey`；`HK_HOLD` 只在 `apply_hotkey()` 时更新，所以单改 `settings.mode` 不会重装钩子，进程一直沿用启动时读到的 `hold`。

**处置**：抽出 `hotkey_binding_changed()`：热键字符串或模式任一变化都要求重注册；`SaveConfig` 按此判断发送 `ReregisterHotkey`。新增单测 `mode_change_requires_hotkey_reapply`。

**验证**：`cargo test --release` 132 全过；重启后在真实全局钩子上注入两次右 Alt 轻点，日志 `01:27:14 StartRec`、`01:27:16 StopRec`，第一次松开不停止、第二次按下才停止。证据 `docs/evidence/2026-12-14-toggle-mode/`。

### BUG-101 · 传送链路注入 Esc 误关其他软件

**Overview**：热键为 Alt 时，停止录音（`StopRec`）与预览粘贴都会调用 `output::dismiss_alt_menu()` 注入 **Alt 抬起 + Esc**（BUG-087 为关 Chromium Alt 菜单而加）。Esc 在非 Chromium 软件里是“关闭窗口/退出菜单/退出全屏”，因此“发送消息时偶尔把某些软件关掉”。

**根因**：低层键盘钩子从不吞掉热键按键（Alt 落到前台软件，Chromium 才开菜单），补救手段又选了最危险的键 Esc。

**处置**：①`kbd_proc` 在触发瞬间及热键持有期间吞掉热键按键（`LRESULT(1)` 不上抛），Alt 根本到不了前台软件，Chromium 不再开菜单；②删除 `dismiss_alt_menu()`、`paste_to_control_ex`/`paste_text_ex` 的 `dismiss_menu` 参数与 Alt 抬起注入；③配合流式主识别（ADR-026），上屏只剩 Ctrl+V 整段粘贴 + 逐字回退两条注入。

**验证**：`cargo test --release` 135 全过；`run-all.ps1` RUN_ALL_PASS；生产实例重启后热键触发/取消日志正常，无 Esc 相关调用。真实软件“不再被关”需用户在实际前台应用里验证，证据 `docs/evidence/2026-12-14-quick-stream/`。

---

### BUG-102 · 纯修饰键热键抬起事件丢失，录音不结束、预览停在“正在听…”

**Overview**：用户按住右 Alt 说话约 20 字后松手，预览框停在“正在听…”，不上屏、不报错、无提示，必须再按一次热键加别的键才恢复（那一按把它判成取消）。

**现场证据**（`app/data/logs/voicelet.log`）：

```text
[21:18:49] trigger StartRec
[21:18:50] [preview] first partial seq=32 1字 first_ms=984
      …… 78 秒：无 StopRec、无定稿、无 partial 心跳、无报错 ……
[21:20:08] trigger CancelRec (modifier-only + other key)
```

`seq=32` 从头到尾没有 `finished`/`draft`/`paste`/`error`，被 `CancelRec` 静默收尾。

**根因**：①`kbd_proc` 的抬起分支只有在 `HK_DOWN` 仍为 true 时才发命令，抬起事件一旦没进钩子（Alt 被吞后系统键状态机、焦点切换、钩子被系统按 LowLevelHooksTimeout 静默摘除），`HK_DOWN` 不会再被清，录音永挂；②`CancelRec` 只在 `rec_active` 为 true 时干活，其余情况一行日志都不留，症状无法归因；③取消路径不给预览页发状态复位，预览框会保留“正在听…”。

**处置**：①`about_to_wait` 每 tick（录音中 33ms）用 `GetAsyncKeyState` 校验物理键状态，录音满 800ms 后连续 15 次（约 500ms）读到已松开即补发 `StopRec` 并写 `[hotkey] 抬起事件丢失（物理键已松开 495ms），补发 StopRec`；②**自检门禁**：按下第 2 个 tick 若异步键状态已显示松开，说明本环境读不到该键（注入/部分虚拟键盘/远程桌面），永久置 `WATCHDOG_OK=false` 并写 `[hotkey] 松开补偿已禁用…`，录音退回只靠钩子抬起事件收尾，绝不误停；③补偿只对“热键启动的按住录音”生效（`REC_FROM_HOTKEY`，球/托盘启动不参与）；③`StopRec`/`CancelRec` 统一清 `HK_DOWN`/`REC_FROM_HOTKEY`/`HK_RELEASE_TICKS`，防止下一次按下被判定为重复按下；④`CancelRec` 无论状态都留痕（`active=true→已收尾` / `active=false→忽略`），并新增 `stream::cancel()`：预览框先显示“已取消”600ms 再收起，不再突然消失；⑤钩子加 `[hotkey] DOWN/UP` 原始事件日志（独立线程写盘，回调只 send，不碰 IO）。

**验证**：cargo fmt / check 全绿；`cargo test --release` 134 通过、1 失败（`autostart` 注册表往返测试，沙箱禁止 `reg.exe`，非代码问题）；**真机 E2E 通过**（CABLE 注入 WAV + 右 Alt 注入）：`[hotkey] DOWN` → 录音 7.77s 全程 `heartbeat` → `[hotkey] UP was_down=true` → `trigger StopRec` → 17 字上屏，`stop→paste 75ms`，`[preview] done ok=true`，**补偿没有误停**；同一轮 20 秒音频 `audio=20270ms chars=75` 整段上屏 `stop→paste 68ms`。

---

### BUG-103 · 热键修饰键残留导致上屏注入变 Alt+Enter / Ctrl+W

**Overview**：用户反馈“在某些窗口发送时窗口直接关掉了”。T71 只删掉了 Esc 注入（BUG-101），仍保留 `Ctrl↓V↓V↑Ctrl↑` 整段粘贴与 `VK_RETURN`/`VK_TAB` 逐字注入。

**根因**：低层钩子吞掉热键（默认右 Alt）的按下/抬起只阻止**消息传递**，目标窗口的修饰键状态仍可能认为 Alt/Ctrl 处于按下。此时注入 `VK_RETURN` 会被解析成 **Alt+Enter**、注入 `V` 变成 **Ctrl+W / Ctrl+F4**；在浏览器、资源管理器里这几个组合就是关标签、关窗口。

**处置**：新增 `output::release_modifiers()`——在 `paste_text` 注入前后、`type_text_animated` 开始前，把 Ctrl/Shift/Alt/Win/Menu 的“按下”状态逐个清掉（只清 `GetAsyncKeyState` 显示已松开的，用户真按着的不动）。

**已知限制（如实记录）**：UIA 客户端侧**没有** `InsertText`（`IUIAutomationTextRange` 只有 GetText/Select/Move/ScrollIntoView 等，InsertText 是 provider 侧接口），`IValueProvider::SetValue` 只能整体重写、无法在光标处插入，Chromium/Electron/Office 对 `WM_SETTEXT`/`EM_REPLACESEL`/`WM_PASTE` 均不认。**因此“完全不注入键盘”在 Windows 上无法对 Chromium 系做到**；当前方案是把误触组合键的根因（修饰键残留）拔掉，注入仍保留剪贴板 Ctrl+V 一条主路、逐字一条兜底。

**验证**：cargo check/fmt 全绿；134 单测通过；真实“不再关窗口”需用户在各前台应用实机验证。

### BUG-104 · 偶尔吞字：流式预览 12 字，最终只上屏 4 字

**Overview**：用户反馈“偶尔会出现吞字”。2026-12-15 18:47:50 一段约 4 秒语音，流式预览已出 12 字，最终只上屏 4 字。

**根因**：`vad::Gate::trim` 只按自相关“浊音帧”首尾各 ±200ms 裁音频；底噪偏高/电平偏低时只框到 140ms，4 秒音频被裁成 660ms，短促旁路又放行了它；离线 Qwen 只拿到 660ms 仅出 4 字，并被当作合法定稿覆盖了 12 字预览。

**处置**：`process_utterance` 增加 `should_trim_offline`——流式预览已出 ≥2 字不裁；无预览时只有长录音（>12s）且 `voiced_ms >= 1000` 才裁；另加 `offline_result_too_short`，离线结果比预览少 3 字及以上时拒绝覆盖并回退（日志 `rejected-short`）。新增单测覆盖 seq=9 场景与长录音门槛。

**验证**：`cargo test --release` 140 通过；`verify/run-all.ps1` RUN_ALL_PASS；修复后 19:08 seq=7（voiced=220ms → audio=5060ms，final 19 字 > 预览 17 字、committed 19 字）与 19:23–19:29 多条正常；证据 `docs/evidence/2026-12-15-swallow-fix/`。

## 三、已修复记录
> 根因/修复/验证详见上文各条「处置」；证据统一存 `docs/evidence/2026-11-21-*/`。此处不重复列表，避免编号重号。

- BUG-001/002/003/004/005/008：0.1.0-dev 修复，AI 自测（截屏/无头/selftest）验证，2026-11-21。
- BUG-006/007：原型期修复，AI 94 断言验证，2026-11-20。
- BUG-009/010/011：0.1.0-dev 修复，AI release 构建 + `--bar-test` 截图 + 实机电平验证，2026-11-21。
- BUG-020/023：0.1.0-dev 修复，AI 注入按键 + 关窗后热键复测 + 截图验证，2026-11-21。
