# 单实例自证测试（2026-11-23）

不是口头说明：`verify/single-instance-check.ps1` 是可直接复跑的测试脚本，最终结果全 PASS，退出码 0。

## 复跑

```powershell
powershell -NoProfile -ExecutionPolicy Bypass -File F:\MiniVoco\verify\single-instance-check.ps1
```

加 `-Rapid` 会先退出当前实例，再同时启动两个做首次启动竞态测试；不加只做非破坏性验证。

## 最终结果（`report.json` / `report.txt`）

| 测试 | 结果 | 实测 |
|---|---|---|
| 启动前完整性检查 | PASS | app 目录 7 项全 PASS（见 app-integrity.txt） |
| 基线只有一个实例 | PASS | pids=27092 |
| 同路径第二次启动 | PASS | exit=0，仍只有 27092 |
| 第二次启动日志 | PASS | logHasSingle=1 |
| 测试副本完整性 | PASS | WebView2Loader.dll + ui + config 齐全才启动 |
| 不同目录副本 + `MINIVOCO_ALLOW_MULTI=1` | PASS | exit=0，仍只有 27092 |
| 副本日志 | PASS | logHasSingle=1 |
| 主窗隐藏到托盘后二次启动 | PASS | hidden=True，visibleAfter=True，仍只有一个 |
| 快速同时启动两个 | PASS | 最终只剩 27092 |

当前进程：

```text
ProcessId 27092
ExecutablePath F:\MiniVoco\app\minivoco.exe
CommandLine "F:\MiniVoco\app\minivoco.exe" --page=p-hot
```

日志：

```text
[02:54:20] [single] 已有实例（全局单例），激活主窗后退出，未创建窗口/钩子
[02:54:21] [single] 已有实例（全局单例），激活主窗后退出，未创建窗口/钩子
[03:34:46] [single] 全局单例已获取 pid=27092
[03:34:45] [single] 已有实例（全局单例），已激活主窗，未创建窗口/钩子
```

## 测试脚本自身的修正

第一版脚本的“不同目录副本”只复制了 exe + 空 `runtime`，缺少 `WebView2Loader.dll` / `ui` / `config.json`。这个残缺副本会卡在 Windows 加载器里，进程存在但没有执行到 `main`，被误报为“绕过单例”。这是测试夹具错误，不是产品放行多开。

第二版脚本复制完整运行文件后再测：

- 不同目录副本正常执行到 `main`，被全局互斥量拦下，exit=0；
- 日志写入副本自己的 `data/logs/minivoco.log`，包含 `[single]`；
- 所有测试 PASS。

## 实现边界

- 互斥量名 `Local\MiniVoco-singleton`，同一 Windows 登录会话唯一；第一个实例持有到进程结束。
- 没有 `MINIVOCO_ALLOW_MULTI` 测试后门，源码中已不存在该字符串。
- 第二道兜底：即使旧版本/副本不持有互斥量，只要已有 `MiniVoco` 主窗，新进程也只激活旧窗后退出。
- 第二个进程会在创建窗口/WebView/键盘钩子之前退出；任务管理器里可能有一瞬间的启动进程，但不会有第二个窗口或第二个钩子。
- 主窗 + 悬浮球是同一进程的两个窗口，不是多开。

## 构建

- `app/minivoco.exe` SHA-256 `5c3b3b25cd79f0e06af9a309409c243e0680534acce8cd31746d023c7b46ecaa`
- `app/ui/index.html` SHA-256 `dbd59fbdeb1e05238dd5f007d5d6e357f68b0c1c596c6716a787e4abd005b518`
- `cargo test --release` 21/21；`app-integrity-check.ps1` 退出码 0；`app-integrity.txt`
