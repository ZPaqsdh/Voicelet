# ADR-015：三根分离与 install.json

- 日期：2026-12-07
- 状态：accepted
- 相关：[ADR-013](ADR-013-installer-unfreeze.md)、[ADR-014](ADR-014-workspace-split.md)、[安装器延期设计](../architecture/voicelet-shipping/installer-deferred-design.md)

## 背景

当前主程序只有单根：`preflight::resolve_root` 要求 exe 同级有 `runtime/`+`ui/`，`config.json`、`data/`、`models/` 也都放在 exe 根。便携模式没问题，但安装到 `C:\Program Files\Voicelet` 后程序根只读，配置、日志、WebView2 缓存和用户模型会写失败。安装器/卸载器必须先有明确的三根与安装标记，否则无法可靠安装、升级、卸载和多用户使用。

同时，便携版要保持“一个文件夹、一个 `Voicelet.exe`、拷走即用”的形态；安装版要支持当前用户/全机两种范围，且提权进程不能写某个用户的 AppData/HKCU。

## 决策

1. **三根**：
   - 程序根：安装版来自 `install.json.install_root`；便携版为 exe 目录。只读/按只读对待，必须含 `runtime/`、`ui/`。
   - 数据根：安装版 `%LOCALAPPDATA%\Voicelet`；便携版为 exe 目录。存 `config.json`、`data\`（history/last.wav/logs/cache）。
   - 模型根：安装版 `数据根\models`，允许 `settings.mdir` 覆盖；便携版 `程序根\models`。
2. **安装标记**：安装器在程序根写 `install.json`；主程序/卸载器读它。便携包默认**不放** `portable.flag`，以 `install.json` 缺失判定便携；需要强制便携时才加隐藏 flag。测试用 `VOICELET_PROGRAM_ROOT`/`VOICELET_DATA_ROOT` 覆盖。
3. **安装版程序根顶层只放 2 个 exe**：`Voicelet.exe`（启动器/运行程序）+ `uninstall.exe`（卸载器）；安装器 `Setup.exe` 一次性运行，不复制自身到程序根。便携版顶层只放 1 个 exe：`Voicelet.exe`。
4. **`install.json` 字段**：`schema_version, product, version, channel, scope, install_root, data_root, model_root, installer_kind, payload_sha256, webview2_mode, shortcuts{desktop,start_menu}, autostart, uninstall_key, installed_at`。安装器写，主程序/卸载器只读；升级时保留用户数据。
5. **WebView2 用户数据目录**固定 `data_root\data\cache\webview2`，创建失败直接报错，不回退 exe 旁或程序根。
6. **迁移**：安装版首启若 `data_root\config.json` 不存在且程序根有旧 `config.json`/`data`，复制（不删除）`config.json`、`.bak`、`history.jsonl`、`last.wav`、`logs`；写 `.migrated-from-program-root`。失败用默认配置并保留旧文件；便携模式不迁移。
7. **主程序改造**：`preflight::resolve_root` 改为 `voicelet_shared::paths::resolve(exe_root) -> Paths{program,data,model}`；程序根校验 runtime/ui，可写/磁盘检查改数据根/模型根；`--preflight-json` 增加 `data_root`/`model_root`。
8. **安装器/卸载器**：安装器按安装范围写程序根/快捷方式/Uninstall 键；全机提权进程只写程序根、公共快捷方式、HKLM，不写 AppData/HKCU；自启只写 HKCU Run，首次运行按当前用户创建。卸载器默认保留用户数据与自定义模型目录。

## 后果

**好处**

- 安装到 Program Files 不再因写配置/缓存失败。
- 便携版保持单根；安装版多用户各自数据，不互相污染。
- 卸载器能准确区分程序/数据/模型，默认不误删用户数据。
- WebView2 缓存不再落在 exe 旁，卸载/升级更干净。

**代价**

- `config.json`、`data/`、`models/` 路径变化，需要迁移与回归；旧证据中的单根路径会失效。
- `preflight`、`config`、`main`、`verify` 脚本都要改；Gate 4 的根/写盘项需要重跑。
- 安装版升级/卸载要处理运行中进程、文件占用、自删延迟。

## 未决

- 安装版默认路径是否最终定为 `%LOCALAPPDATA%\Programs\Voicelet`（当前安装器原型默认）与 `C:\Program Files\Voicelet`；本 ADR 不改变默认值，只定义三根。
- 数据根是否允许用户改到其他盘；当前只允许模型目录改。
- `install.json` 是否同时在数据根保留副本；P5 实现时定。

## 回滚

若三根分离造成不可接受的迁移风险，保留 `install.json` 缺失即便携的兼容路径，`app/` 继续按单根运行；ADR-015 标记 `superseded` 后再改路径，不直接改写本记录。
