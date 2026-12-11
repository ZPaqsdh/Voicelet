# ADR-023：本地词库对象化（取代 ADR-022）

- 日期：2026-12-11
- 状态：accepted；取代 [ADR-022](ADR-022-lexicon-packs.md)
- 相关：T67/T68、`packs/`

## 背景

ADR-022 的 v1 初版把 `.vpack` 条目直接平铺进 `config.hotwords`，只留 `src=词包:...` 标签。结果没有“包”对象、没有词数/启停/查看，分不清基础包和用户包；用户明确要求“本地词库独立页，词包与手动纠错词分开”。

## 决策

1. `config.packs` 保存包元数据：id/name/version/license/description/source/enabled/file/count/mode；**包内词条不再写 hotwords**。
2. 每包一个 `.vpack`：内置在 `program_root/packs`，下载/自定义在 `data_root/packs`；来源 builtin/user，内置 id `base-*` 保留。
3. 独立导航页“本地词库”：基础/自定义计数、包列表、启停、查看词条、删除（基础只可停用）、导入、打开官方仓库。
4. 匹配：手动词条先展开，再按配置顺序展开启用包；按 `(word,wrong)` 保留首次（手动优先）；录音开始生成快照，预览/定稿共用。
5. v1 加 `fuzzy`：`fuzzy=0` 只做 wrong 精确替换，`fuzzy=1` 参与拼音模糊；内置基础聊天/办公用 0，避免把“会意”纠成“会议”。
6. 每包 ≤500 条，启用总量 ≤2000 条；`mode=suggest` 继续拒绝，通用词典以后另立项。
7. Reset 保留包文件/元数据，只清设置、手动词条、历史、候选；内置包缺失会补回。

## 后果

- 包可以独立启停/删除/查看；用户手动词永远优先。
- 缺文件/坏包不阻塞启动；UI 显示 0 词，日志记录原因。
- 旧平铺 `src^词包:` 数据不自动还原；发布说明要求重新导入（P2 初版未发布）。
- 打包/安装/stage/integrity 全部带 `app/packs`。
- 证据：`docs/evidence/2026-12-11-local-lexicon/`。
