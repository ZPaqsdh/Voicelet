# P8 发布前 Gate 4 签字清单（2026-12-07）

> 本清单只记录“必须真人/真机确认”的项；自动项见 `verify/run-all.ps1 -Gui` 与 `packaging/verify-release.ps1`。全部勾选并签字后，P8 才可发公开 Release。

## A. 主程序实机

- [ ] 托盘菜单“退出 Voicelet”真实点击，进程退出，无 ghost tray。
- [ ] 任务栏图标、Alt+Tab 图标为完整 D 2 话泡角色（不简化、不空框）。自动项已验图标句柄/APPWINDOW/非 TOOLWINDOW（`window-icon-check.ps1`），图形仍人工看。
- [ ] 125% / 150% / 200% DPI 下主窗、语音条、预览框不重叠/不裁切。
- [ ] 任选目标软件（记事本/微信/Word）真实热键说话，文字进入光标处。
- [ ] 真实 SayAll 遥控器 → CABLE 链路：首启/设置检测、录音、识别、上屏。
- [ ] 纯数字/纯符号说一句，出现“待确认”而不是自动上屏；确认后能上屏。
- [ ] 关掉预览模型后开预览：开关禁用、录音被拒、有下载引导。

## B. 安装/卸载实机

- [ ] 当前用户安装：双击在线安装器，完成安装，快捷方式/开始菜单/卸载项正确。
- [ ] 当前用户安装：完整安装器单文件 SFX 断网安装成功（机器可无网）。
- [ ] 全机安装：选“全机安装”出现 UAC；允许后装到 `C:\Program Files\Voicelet`。
- [ ] 全机安装：UAC 取消后回到仅当前用户或明确失败，不循环弹 UAC。
- [ ] 全机卸载：请求管理员权限；卸载后程序/公共快捷方式/卸载项清理。
- [ ] 卸载保留数据：`%LOCALAPPDATA%\Voicelet` 保留。
- [ ] 卸载删数据：`%LOCALAPPDATA%\Voicelet` 删除；自定义模型目录不误删。
- [ ] 安装后启动的是新 exe，关于页版本与文件版本一致（当前 0.2.0）。

## C. 干净 VM / 无 WebView2

- [ ] 干净 Windows 10 1809+/11 x64 VM，无 WebView2 Runtime。
- [ ] 完整安装器内置 WebView2 安装器能装上，随后应用启动正常。
- [ ] 在线安装器在无 WebView2 时能拉引导器或明确提示改用完整包。
- [ ] 干净 VM 上便携 ZIP 解压即用（系统有 WebView2 时）。

## D. 签名与 Release

- [ ] `WINDOWS_CERT_BASE64` / `WINDOWS_CERT_PASSWORD` 已配置到 CI Secrets。
- [ ] CI 先签 `voicelet.exe`/`uninstall.exe`，再打包，再签安装器。
- [ ] `Get-AuthenticodeSignature` 对三个资产均返回 Valid（见 `packaging/check-signatures.ps1`）。
- [ ] 真实仓库 `OWNER/REPO` 替换 manifest，在线安装器能从 GitHub Release 下载并校验 SHA256。
- [ ] Release notes 按“安装版（在线/完整）/便携版”展示；完整包标注不含模型。
- [ ] Draft Release 人工检查后再 publish；不自动发布。

## 签字

- 验收人：__________
- 日期：__________
- 结论：通过 / 有条件通过（列条件）/ 退回
- 遗留问题已进 `BUG记录表.md`：是 / 否
