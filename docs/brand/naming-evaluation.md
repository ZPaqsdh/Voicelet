# 命名候选与撞名初筛（Gate 1）

日期：2026-11-26  
范围：英文短造词 + 功能副标题；声音/说/听语义；非动物、非墨/笔/写；面向全球开源。  
结论：**Voicelet** 为首选候选；**Oracy**、**Talkling** 为备选。  
注意：本文是**公开信息初筛**，不是商标法律意见；正式发布前仍需做 USPTO/EUIPO/CNIPA 检索和域名注册确认。

---

## 1. 方法

1. 词根池：vox/voce/voc、son/sono、phon、aud/audio、loqu/locu、dic/dict、clam、speak/spok、say、tell、hear、whisper、echo、talk、phone。
2. 变形：截短、双词根融合、后缀 `-o/-a/-i/-ly/-y/-er/-ora/-elle/-io`、元音移位。
3. 硬过滤：4–8 字母、2–3 音节、英语母语者能复述/拼写、非动物、非 ink/pen/scrib/type/write、非 Windows 保留名、ASCII。
4. 初筛渠道：公开搜索（产品/应用商店/Product Hunt/HN）、GitHub 用户与仓库、npm、PyPI、`.io` RDAP；`.com/.app/.dev` 的 RDAP 在本机网络下多次返回 000，**未完成可用性核验**；crates.io API 返回 403，**未核验**；商标库**未做正式检索**。
5. 评分是先盲评语义/记忆/拼写/跨语言，再看检索结果；分数是判断，不是测量。

---

## 2. 15 个候选总表

| # | 候选 | 音节 | 语义 | 初筛结论 | 风险 | 总分/100 |
|---|---|---|---|---|---|---|
| 1 | **Voicelet** | 2 | voice + -let，小声音 | 无同名听写产品；GitHub 用户名空闲；npm/PyPI 无包；Oracle 旧邮件语音功能同名 | 黄绿 | **87** |
| 2 | **Oracy** | 3 | 口语表达/倾听能力 | 无同名听写产品；GitHub 用户被占，有 21 个仓库；教育术语 | 黄 | **84** |
| 3 | **Talkling** | 2 | talk + -ling，小谈话 | 无同名听写产品；GitHub 用户被占，9 个仓库多为 talklingo；像 talking 的错拼 | 黄 | **82** |
| 4 | Vocca | 2 | voice/vocabulary | GitHub 用户被占；有词汇学习 App；与 vocal 近似 | 黄 | 74 |
| 5 | Voxen | 2 | vox + -en | Vox 家族拥挤；`voxen.com/.app` 已注册；GitHub 用户被占 | 黄 | 70 |
| 6 | Voxly | 2 | vox + -ly | PyPI 已有 voxly；SaaS 式命名，差异化弱 | 黄 | 68 |
| 7 | Vocora | 3 | voice + aura | 与医疗通信品牌 Vocera 只差一字母，法务风险高 | 黄红 | 66 |
| 8 | Voicette | 2 | voice + -ette，小声音 | 无同名产品；GitHub 用户名空闲；但像化妆品/女装品牌，工具感弱 | 黄 | 64 |
| 9 | Loqui | 2 | 拉丁语“说” | PyPI 已有 loqui；语言学习类产品常见 | 黄 | 62 |
| 10 | Spokn | 1 | spoken 去 e | App Store 有 Spokn 语音记账/团队语音；通信类同名 | 红 | 50 |
| 11 | Talklet | 2 | talk + -let | Product Hunt 有 Talklet 对话平台 | 红 | 48 |
| 12 | Sonant | 2 | 浊音/有声 | App Store 有 Sonant 音频会议 | 红 | 46 |
| 13 | Dictly | 2 | dictation + -ly | Product Hunt/Show HN 有 Dictly 本地听写 | 红 | 42 |
| 14 | Saylet | 2 | say + -let | Google Play 有 “Speech to text - Saylet” | 红 | 40 |
| 15 | Voiceling | 2 | voice + -ling | 有 Voiceling AI 翻译配音产品 | 红 | 38 |

---

## 3. 前三名详细评分

| 维度（权重） | Voicelet | Oracy | Talkling |
|---|---:|---:|---:|
| 语义契合（15） | 13 | 15 | 13 |
| 发音与记忆（15） | 13 | 11 | 14 |
| 拼写与口播一致（10） | 14 | 12 | 12 |
| 跨语言安全（10） | 9 | 9 | 9 |
| 差异化与可搜索性（10） | 6 | 8 | 6 |
| 数字资产（15） | 12 | 8 | 8 |
| 商标风险（10） | 6 | 7 | 8 |
| 延展性（5） | 5 | 5 | 4 |
| 开源社区气质（5） | 5 | 4 | 4 |
| UI/图标适配（5） | 4 | 5 | 4 |
| **总分** | **87** | **84** | **82** |

### 3.1 Voicelet（推荐）

- 读法：`VOICE-let`；8 字母；2 音节；听一次能拼。
- 语义：a little voice；声音 + 小词尾，直接但不至于像说明书。
- 副标题：`Voicelet — Local voice typing for Windows`。
- 标语：`Say it. It's written.` / `说完，字就到了。`
- 证据：
  - Oracle 旧版 Portal Server 有 “Voicelet” 邮件语音功能（企业旧功能，不是听写产品）。
  - GitHub `@voicelet` 返回 404（用户名空闲）；搜索到 Voicelet 语音消息 bot、语音日记等小项目，无同名桌面听写。
  - npm、PyPI 均无 `voicelet` 包；`voicelet.io` RDAP 404（大概率未注册）；`.com/.app/.dev` 未完成核验。
  - 未做正式商标检索。
- 图标适配：可以做一只**有表情的复古 ribbon 麦克风**——16px 是麦克风剪影，32px 出现眼睛和红色 on-air 灯，256px 出现网罩/声波围巾；不是通用线条麦克风。
- 风险：voice 前缀常见；Oracle 旧功能同名；需法务确认。适合作为**首选工作名**，不是最终法律结论。

### 3.2 Oracy（备选，语义最强）

- 读法：`OR-uh-see`；5 字母；3 音节。
- 语义：口语表达与倾听能力（oracy，与 literacy/numeracy 并列）；完全踩中“用嘴说”，且不是墨/写。
- 副标题：`Oracy — Local voice typing for Windows`。
- 证据：
  - 教育领域已有 oracy 术语和课程；GitHub `@oracy` 被占，21 个仓库，其中有 “Durable voice notes”。
  - 无同名桌面听写产品；未做正式商标检索。
- 图标适配：耳朵轮廓 + 进入的声波，或“话泡 + 声波”一体；16px 耳形剪影，32px 声波，256px 内部耳廓线。
- 风险：教育行业已有品牌/机构使用；3 音节略长；作为工具名可能被误解为教育产品。

### 3.3 Talkling（备选，最亲和）

- 读法：`TALK-ling`；8 字母；2 音节。
- 语义：a little talk；小谈话，亲和、有角色感。
- 副标题：`Talkling — Local voice typing for Windows`。
- 证据：
  - 公开搜索无同名听写产品；GitHub `@talkling` 被占，9 个仓库多为 `talklingo` 语言学习项目；npm/PyPI 无包。
  - 风险：容易看成 `talking` 的错拼；搜索时会被 “talking” 淹没。
- 图标适配：话泡 + 小脸 + 声波尾巴；16px 话泡剪影，32px 眼睛，256px 声波。
- 风险：拼写/搜索侵蚀；品牌气质偏可爱，可能不够工具。

---

## 4. 关键证据链接

- Oracle Voicelet（旧邮件语音功能）：https://docs.oracle.com/cd/E19583-01/819-5663/adaad/index.html
- Voicelet GitHub 用户（404）：https://github.com/voicelet
- Voicelet GitHub 搜索：https://github.com/search?q=voicelet&type=repositories
- Oracy GitHub 用户：https://github.com/oracy
- Oracy “Durable voice notes”：https://github.com/pentaxis93/oracy
- Talkling GitHub 搜索：https://github.com/search?q=talkling&type=repositories
- Spokn 语音记账：https://apps.apple.com/app/id6754170743
- Talklet（Product Hunt 2025-12-22）：https://www.toutiao.com/a7586607752206746118/
- Sonant 音频会议：https://apps.apple.com/cn/app/sonant-audio-conference-call/id1518714520
- Dictly 本地听写：https://mergeek.com/latest/9YgQDWGo2b2WPoRX
- Saylet 语音转文字：Google Play “Speech to text - Saylet”（搜索可见）
- Voiceling AI 翻译配音：http://aishenqi.net/tooltag/aiyinyinjiaohu

---

## 5. Gate 1 建议

1. **首选 Voicelet**：语义直、拼写稳、GitHub 用户名空闲、npm/PyPI 无包；图标可以做成有性格的麦克风，不需要动物或墨。
2. **备选 Oracy**：如果更看重“说/听”语义和教育市场的联想，选它；但 3 音节和行业占用要接受。
3. **备选 Talkling**：如果更看重亲和、角色感和话泡图标，选它；但要接受“像 talking 错拼”的搜索风险。

未选定前不进入 Gate 2，不改代码。

---

## 6. 追加：用户要求“不要和任何已有项目重名”后的现实校验

用户明确要求：不能和已有项目重名。按这个标准继续扫，结论是：

- 4–6 字母的可读组合，几乎不存在“全空”。本轮扫了 50 个 5 字母组合（ovika/avika/ovix/avix/ovux/…/uvita），GitHub 仓库数最少也有 1 个，多数在 10–1800 个；没有一个同时满足 0 仓库 + npm/PyPI 空。
- 7 字母纯造词也很快撞上真实品牌：
  - `Voxelo`：曼彻斯特 AI/3D 初创，2026 年已融资。
  - `Sonelo`：墨尔本建筑事务所 Sonelo Architects。
  - `Ovelune`：精确搜索命中《刀剑神域》角色与 `Velune` App，虽非同名产品，但已不是“全空”。
  - `Auralo`：澳门时装品牌 AURALO ARTE。
  - `Voiclet`：0 GitHub 仓库，但 `voiclet.com` 是客服语音公司，App Store 有 `voicletmobile`。
- 要让精确搜索、GitHub、npm、PyPI、商标全部为零，只能起 8–10 字母的随机串（类似 `Xqzvyn`），代价是难读、难拼、难传播，和“面向全球市场”冲突。

因此，“不重名”需要拆成可执行的标准：

1. **同类产品不重名**：没有听写/语音输入/转写/TTS/语音助手产品使用该名。
2. **不造成市场混淆**：没有同行业、同目标市场的活跃品牌/公司/商标。
3. **允许无关行业同名**：例如建筑事务所、时装品牌、0 星 GitHub 仓库，不应一票否决。
4. **正式商标检索**：USPTO/EUIPO/CNIPA 类 9/42，发布前完成；本文只是初筛。
5. **数字资产**：GitHub org/主域名尽量拿到；拿不到时用 `get<name>` / `<name>-app` 作为仓库名，但品牌名不变。

按这个标准，Voicelet 的“Oracle 旧邮件语音功能”不是听写同类产品，可以进入法务复核；如果用户仍不接受，应在“同类产品不重名”标准下换名，而不是要求全宇宙零同名。

**当前阻塞**：需要用户确认采用上述哪条标准；未确认前不再出名字。

---

## 7. 用户确认的判定口径（2026-11-26）

用户已确认：**同类产品不重名**。执行口径：

- 没有听写/语音输入/转写/TTS/语音助手产品使用该名。
- 没有同行业、同目标市场的活跃品牌/商标造成混淆。
- 允许无关行业同名、0 星 GitHub 仓库同名；不要求“全宇宙零同名”。
- 正式商标检索（USPTO/EUIPO/CNIPA 类 9/42）在发布前完成；本文仍是初筛。

按此口径：

- **Voicelet** 是当前唯一同时满足“无同类听写产品 + GitHub 用户名空闲 + npm/PyPI 无包 + 可读可拼”的候选。Oracle 的 Voicelet 是旧版企业邮件语音功能，不是听写产品，进入法务复核而不是直接淘汰。
- **Oracy** 有 GitHub “Durable voice notes” 项目，属于邻近语音产品，暂不作为首选。
- **Talkling** 有 talklingo 语言学习项目，且与 talking 易混，暂不作为首选。

结论：**以 Voicelet 作为当前工作名**；图标方向不绑死名字，后续若法务否决可换字标。
