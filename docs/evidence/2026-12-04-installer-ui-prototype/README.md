# 2026-12-04 安装器 UI 原型

> 原生 Rust（Direct2D/DirectComposition）单窗口七页；**只演示界面与交互，不执行真实安装**。
>
> 图标直接内嵌 `assets/icon/png/voicelet-256.png`（D2 话泡角色：双眼 + 微笑 + 声波），不是消息三点占位；标题栏 24px、欢迎页 64px，WIC 解码后 D2D 缩放绘制。

## 运行

```powershell
cargo build --release --bin voicelet-setup
target\release\voicelet-setup.exe
# 截图/单页预览：--page=welcome|license|location|options|env|progress|done
```

## 页面

| 文件 | 页面 | 内容 |
|---|---|---|
| `welcome.png` | 欢迎 | Voicelet 品牌、安装内容、在线/离线双形态说明 |
| `license.png` | 许可 | Apache-2.0 摘要、滚动区占位、接受勾选 |
| `location.png` | 位置 | 仅当前用户 / 全机安装、路径、浏览、磁盘空间 |
| `options.png` | 选项 | 桌面/开始菜单/自启动；WebView2 状态（启动方式在完成页选） |
| `env.png` | 环境检测 | Windows、WebView2、磁盘、输入设备、已安装版本（真实探测） |
| `progress.png` | 安装进度 | 百分比、进度条、阶段文字；明确标注原型演示 |
| `done.png` | 完成 | 汉字“完成”；底部左侧小“完成”、右侧大“完成并启动”（25/75） |

## 交互验证

- `interactive-allusers.png`：位置页切到“为所有用户安装”，路径变 `C:\Program Files\Voicelet`，出现 UAC/三根说明。
- `interactive-options.png`：勾选开机自启动，选项可独立切换；启动方式已移到完成页。
- `interactive-progress.png`：点“安装”进入进度演示，进度自动推进后到完成页。
- 完成页：小“完成”关闭；大“完成并启动”关闭并启动 `app\voicelet.exe`（原型验证过）。
- 许可页未勾选时“下一步”禁用；勾选后可进入位置页。
- 窗口支持拖动标题栏、最小化、关闭；`780×600`。

## 已拍板

- 安装范围：**两者都支持**；默认仅当前用户（`%LOCALAPPDATA%\Programs\Voicelet`），高级入口全机（Program Files，需要三根分离）。
- 形态：**在线 + 离线双形态**，共用一套 UI。
- UI：**原生 Rust 自绘**，不依赖 WebView2。
- 离线完整包：**不带模型**；内置 WebView2 安装器（真离线）。
- 本轮只做 UI 原型，不写安装/卸载/注册表/快捷方式逻辑。

## 下一步（未完成）

1. 三根分离：program root 只读、user root `%LOCALAPPDATA%\Voicelet`（config/data/logs/cache/models），便携模式保留。
2. 安装核心：payload、SHA-256、在线 update.json、WebView2 检测/安装、快捷方式/HKCU 或 HKLM 卸载项、UAC。
3. 卸载器与真实安装 E2E；全机安装实机 UAC 验收。
4. 在线/离线 setup 打包、版本清单、签名策略。

## 备注

- 环境数据为真实探测：Windows 10.0.19045 x64、WebView2 158.0.4370.45、磁盘约 60.8GB、2 个输入设备。
- 截图是屏幕捕获，窗口圆角/阴影受当前桌面环境影响。
- `--page` 只用于原型截图，不是产品安装参数。
