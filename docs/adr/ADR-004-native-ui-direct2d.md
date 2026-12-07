### 主界面迁移到原生 Direct2D/DirectWrite（方案 A）

Status: accepted

Context: 当前界面层由 WebView2 加载本地 HTML/CSS/JS，后端是原生 Rust。WebView 方案交付快、视觉还原好，但透明窗口/非客户区/DWM/截图工具激活切换这些 Win32 边界问题反复出现（BUG-028/033/035/036/037），且用户明确要求评估"真实程序原生 UI"。对比四条路线：A Direct2D+DirectWrite+Win32 自绘（视觉可 1:1，5–7 周）；B Slint（3–4 周，部分细节打折）；C egui（2–3 周，风格会变）；D WinUI 3（模板/部署成本高）。用户选定 A，并要求出全方面定制方案与项目化执行。

Decision: 主界面、语音条、悬浮球、Toast/Modal 改为原生渲染：主窗用 `WS_EX_NOREDIRECTIONBITMAP` + DirectComposition/D2D 交换链（像素 alpha、几何圆角、自绘阴影），浮层用分层窗口 + D2D；文本用 DirectWrite + 微软雅黑，输入法走 Win32 `WM_IME_*`；不再加载任何 HTML/CSS/JS。迁移采用 `feat/native-ui` 分支 + `--ui=web|native` 开关，WebView 版保留为回退，直到原生版通过验收；先做 3–5 天 P0 Spike（窗口/透明/圆角/阴影/中文/IME/拖动），不通过则按故障协议出交接单，不硬写全量。详见 `docs/原生UI方案-v1.md` 与 `项目跟踪.md` M7。

Consequences: 好处=去掉 WebView2 运行时依赖、真像素 alpha 与自绘圆角/阴影（白方块/标题栏长条从根上消失）、内存与包体下降、UI 交互完全可控、符合"真实程序原生 UI"的产品定位。代价=5–7 周工作量；滚动/表格/热力图/输入法/无障碍都要自建；迁移期两套 UI 并存需共享后端、冻结 WebView 新功能；Direct2D 设备丢失/DPI/多屏需专门处理。缓解=P0 Spike 先验 IME/透明，组件库 + 页面分阶段，WebView 回退与双产物，证据与回归脚本按阶段留档。
