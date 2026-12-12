# ZB 依赖判定流水线（交接文档）

> 这份文档写给接手的人：判定目标是什么、为什么这么设计、数据在哪、脚本怎么跑、哪些坑已经踩过。
> 自包含，不需要翻聊天记录。

---

## 0. 一句话

从 77,282 个创意工坊模组里，用「本地规则 + 本地模型 + 少量 LLM」筛出 **1,531 个需要 ZombieBuddy(ZB) / Project Viewpoint(VP) 的模组**，总成本 **¥6.75**。
全量喂 LLM 大约要 ¥120+，这套流程省了约 95%。

---

## 1. 背景与目标

`pz-launcher` 需要区分「哪些创意工坊模组依赖 ZB/VP」，用于分类和启动器提示。

难点：
- 全库 77,282 条，描述总字符约 9,260 万；
- 关键词能命中的只有约 3,000 条；
- 大量「隐性依赖」作者根本没写（写了依赖的反而意味着流量不低，不写才是常态）；
- 之前的旧流程用 Steam `QueryFiles` 的 **256 字截断描述** 做关键词筛选，**会漏**。

旧流程（接手前）：
- A 旧候选（256 字命中）1,373 条 → 全部送过 AI → 579 进 text 层 / 795 丢弃
- B 新候选（完整描述命中）2,693 条
- C 只有完整描述才命中 1,324 条 → **从未送过 AI**

本次要解决的就是 C 和「A 里被 256 字误判成 no 的那部分」。

---

## 2. 核心结论（先看这个）

| 指标 | 数值 |
|---|---|
| 全库模组 | 77,282 |
| 完整描述命中关键词（候选） | **2,694**（与旧口径的 2,693 吻合） |
| 256 字命中（旧口径） | 1,320 |
| 只有完整描述才命中 | 1,375 |
| 旧 256 字判 no → 完整描述翻成 yes | **19/36 ≈ 53%** |
| 送 LLM 精判 | 3,711 |
| 两轮 LLM 一致率 | 91.4% |
| **最终 yes** | **1,531**（1,504 两轮一致 + 27 证据明确） |
| 最终 unsure | 168 |
| 最终 no | 75,583（其中 7.3 万是本地模型兜底） |

**结论：旧流程的 795 个 no 里，按 53% 翻案率估算约有 400 条是 256 字截断误杀的。**

---

## 3. 为什么不全量 AI（成本账）

| 方案 | 数量 | 估算成本 |
|---|---|---|
| 全量 LLM | 77,282 条 | **¥120+** |
| 本方案（只判候选+模型高分） | 3,711 条 | **¥6.75** |

关键洞察：**关键词候选只有 2,694 条，其余 7.4 万条的描述根本没有任何渲染/ZB 相关词。**
这些要么确实无关，要么是作者连一句技术描述都没写——后者交给人眼也只能靠标题猜。

---

## 4. 判定口径

### 4.1 三个标签

- `yes`：明确需要。渲染管线 / 自定义 shader / 3D 相机 / 实时 3D 物体 / 第一人称 /
  JVM 注入 / 运行时改内容；或标题描述出现 ZombieBuddy、ZB、Viewpoint、VP；
  或命名是 VP/ZB 生态的补丁分支（`X for Viewpoint`、`Viewpoint Patch/Fix/Addon/Extension/Fork`）。
- `unsure`：两轮矛盾且无证据，或只暗示渲染但无法确定。
- `no`：Lua 能做（物品/配方/车辆/地图/UI/音效/动画/换贴图）、明确写了不需要、
  ReShade/GShade 预设、只覆盖 `media/shaders` 原生 `.glsl`、可选兼容。

### 4.2 必须记住的边界规则

| 情况 | 判定 |
|---|---|
| VP 依赖 ZB，提到 VP 就等于需要 ZB | yes |
| `compatible with Viewpoint` / `optional support` | **no**（可选≠依赖） |
| `X for Viewpoint` / `Viewpoint X Patch` | **yes** |
| ReShade / GShade 预设（外部 .ini 后处理） | **no** |
| 只替换 `media/shaders` 下的原生 .glsl | **no** |
| `real-time 3D model` / `3D preview` / `photo mode` | **yes** |
| `runtime textures` / `no restart` / `overlays` | **yes** |
| 画面好看、贴图精细 | **no** |
| 描述为空 | unsure，不猜 no |

完整提示词见 `scripts/zb-prompt.txt`。

---

## 5. 流水线三步

```
L0 规则       显式 ZB/VP/shader/3D 相机词 → 直接 yes
              显式「不需要 ZB / 原版兼容 / ReShade」 → 直接 no
                    ↓ 剩余
L1 本地模型   TF-IDF char n-gram + 逻辑回归（用旧 DeepSeek 标签训练）
              全库 77k 打分，2 分 20 秒，0 成本
                    ↓ 分数 0.05–0.7 或含强渲染词
L2 LLM 精判   3,711 条送模型（OpenAI 兼容端点，Agnes / DeepSeek 都行）
              两轮交叉验证 + 证据词仲裁
```

L1 打分分布（全库 77,282）：
- 0–0.01：27,625
- 0.01–0.10：35,782
- 0.10–0.50：10,713
- 0.50–0.70：639
- 0.70+：2,523

约 82% 的模组分数低于 0.10，说明「无关」是压倒性多数。

---

## 6. 文件清单（路径示例）

项目根目录：`C:\Users\Legion\.zcode\workspace\draft-5cbdd5e7-854d-486a-a470-8f3c13bd19c6\pz-launcher\`

### 6.1 最终产出（接手的核心文件）

| 路径 | 内容 | 行数 |
|---|---|---|
| `.cache/allmeta/zb-yes.tsv` | **1,531 个正样本**，含 confidence / core 标记 / 订阅量 | 1,532 |
| `.cache/allmeta/zb-final.jsonl` | 全库 77,282 条最终标签 | 77,282 |
| `.cache/allmeta/zb-unsure.tsv` | 168 条待人工确认 | 169 |
| `.cache/allmeta/zb-divergence.tsv` | 241 条两轮二值分歧明细 | 242 |

`zb-yes.tsv` 字段：
```
id  title  confidence  subs_total  is_zb
```
`confidence`：`high`（两轮一致）/ `refined`（证据词仲裁）/ `incremental`（增量新判）
`is_zb`：标题含 viewpoint/zombiebuddy 时标 `core`

### 6.2 中间产物（可追溯，不必改）

| 路径 | 内容 | 行数 |
|---|---|---|
| `.cache/allmeta/full-desc.jsonl.gz` | 全量完整描述（源数据） | 77,282 |
| `.cache/allmeta/all-mods.json` | 全量元数据（含 creator/tags/subs） | 77,282 |
| `.cache/allmeta/zb-triage.jsonl` | L0+L1 全库打分 | 77,282 |
| `.cache/allmeta/zb-queue-full.jsonl` | 送检队列（cand 2694 / model_high 702 / strong_low 315） | 3,711 |
| `.cache/allmeta/zb-review-full.jsonl` | 第一轮 LLM 判定（DeepSeek） | 3,711 |
| `.cache/allmeta/zb-review-agnes.jsonl` | 第二轮 LLM 判定（Agnes） | 3,711 |
| `ai-review.json` | **旧流程**的 3,188 行（去重 718 个 id，631 yes） | 3,188 |
| `.cache/allmeta/agnes-review.log` | 第二轮运行日志 | — |

### 6.3 已废弃（别用）

| 路径 | 原因 |
|---|---|
| `.cache/allmeta/zb-review-queue.jsonl` | 早期宽口径产物，19,965 条，太宽，已被 `zb-queue-full.jsonl` 取代 |
| `.cache/allmeta/candidates.json` | 旧候选 246 条，与本次无关 |

### 6.4 测试样例（给网页版 AI 手工试的）

| 路径 | 内容 |
|---|---|
| `.cache/allmeta/zb-single-test.md` | 1 条模组（ShaderZ Vivid，陷阱题），约 2.8KB |
| `.cache/allmeta/zb-batch-test.md` | 22 条完整描述，约 5.6 万 token |

---

## 7. 脚本清单与用法

全部在 `scripts/` 下，Python 3.11，依赖 `scikit-learn` + `numpy`（已装）。

### 7.1 `zb-triage.py` — L0 规则 + L1 本地模型

```bash
python -I scripts/zb-triage.py
```
- 耗时约 2 分 20 秒，0 成本
- 输出 `zb-triage.jsonl` + `zb-review-queue.jsonl`（默认队列，宽口径）
- 参数：`--neg-sample`（负样本抽样数，默认 30000）、`--seed`

### 7.2 `zb-review.py` — L2 批量精判（通用）

```bash
python -I scripts/zb-review.py \
  --queue .cache/allmeta/zb-queue-full.jsonl \
  --out .cache/allmeta/zb-review-agnes.jsonl \
  --batch 40 --concurrency 3 \
  --base-url https://apihub.agnes-ai.com/v1 \
  --model agnes-3.0-flash \
  --key "$AGNES_KEY"
```
- 断点续跑：`--out` 里已有的 id 自动跳过
- 漏判的 id 不写入，下次自动补
- `--max-tokens 0` 时按 `batch × 80` 自动放大（之前 1600 会截断输出，已修）
- 任何 OpenAI 兼容端点都能用：`--base-url` / `--model` / `--key`

### 7.3 `zb-incremental.py` — 增量判定（日常用这个）

```bash
# 只看新增，免费
python -I scripts/zb-incremental.py --dry-run

# 判定并合并回主库
python -I scripts/zb-incremental.py --merge --key "$AGNES_KEY"

# 只看最近 7 天冒出来的
python -I scripts/zb-incremental.py --since 7 --dry-run
```
- diff 逻辑：`zb-final.jsonl` 里已有的 id **永久跳过**，不管描述怎么更新
- 输出时用 `[VP命中]` 标记新模组标题/描述里是否含 VP/ZB
- `--merge` 会追加进 `zb-final.jsonl` 并重生成 `zb-yes.tsv`

### 7.4 `zb-prompt.txt` — 判定提示词

所有 LLM 调用共用。改判定口径只改这个文件，不用动代码。

### 7.5 上游数据脚本（已有，不是本次写的）

```bash
python -I scripts/fetch-mods.py --out .cache/allmeta/all-mods.json
python -I scripts/fetch-full-desc.py --resume
```
`fetch-full-desc.py --resume` 只拉新增 id 的完整描述（append-only）。

---

## 8. 日常增量维护

新模组一天几十个，流程四条命令：

```bash
# ① 更新模组列表（拉 Steam，含新 id）
python -I scripts/fetch-mods.py --out .cache/allmeta/all-mods.json

# ② 拉新增的完整描述（自动跳过已下载）
python -I scripts/fetch-full-desc.py --resume

# ③ 看新增了什么（免费）
python -I scripts/zb-incremental.py --dry-run

# ④ 判定 + 合并
python -I scripts/zb-incremental.py --merge --key "$AGNES_KEY"
```

成本：实测 5 条 = 2,955 token ≈ **¥0.01**。按每天 20–50 条算，一天几分钱，全年 < ¥20。

**设计前提（勿改）**：老 ID 更新**不需要重判**。一个模组不会用着用着改前置依赖，那属于大重构，等于换了个模组；真发生的话标题/描述会变，关键词能抓到，人工扫一眼即可。

---

## 9. 已知限制

1. **7.3 万 no 没有逐条 LLM 复核**，是本地 TF-IDF + 规则兜底。描述完全不提技术词但实际依赖 ZB 的会漏——这是关键词口径的固有上限，不是 bug。
2. **两轮分歧 241 条**（`zb-divergence.tsv`）。Agnes 偏松（提 Viewpoint 就 yes），DeepSeek 偏严（区分可选兼容）。仲裁后：27 条证据明确入 yes，70 条可选兼容入 no，168 条证据缺失入 unsure。
3. **168 条 unsure 值得人工扫一遍**，量很小（`zb-unsure.tsv`）。
4. `zb-final.jsonl` 的 `source=model` 行（7.3 万）只有分数没有理由，别把它们当人工结论。
5. `ShaderZ Vivid` 这类「只替换原生 .glsl」的模组，当前提示词偏保守会判 yes，属于已知误报面。

---

## 10. 关键决策记录

| 决策 | 原因 |
|---|---|
| 不用 256 字，用完整描述 | `QueryFiles` 的 short_description 只有 256 字符，会藏掉页面下半段的关键信息；实测旧 no 翻案率 53% |
| 只判 2,694 候选 + 模型高分，不全量 | 全量 ¥120+，候选只占 3.5%，覆盖了绝大多数真 yes |
| 两轮 LLM 交叉 | 单轮误判无法自检；两轮一致率 91.4%，分歧集中而可定位 |
| 分歧时用证据词仲裁，不简单取一边 | 两边各有对错：Agnes 把可选兼容判成 yes，DS 把「实时 3D」判成 no |
| 采用「任一轮 yes → yes」再精炼 | 用户口径是召回优先（旧的 no 不一定 no）；先宽后精，避免漏 |
| 老 ID 不重判 | 改前置依赖属于大重构，视为新模组 |

---

## 11. 接手后先做的事

```bash
# 1. 确认数据完整
wc -l .cache/allmeta/zb-final.jsonl        # 应为 77282
wc -l .cache/allmeta/zb-yes.tsv            # 应为 1532（含表头）

# 2. 看正样本是否合理（按订阅量排序，前几行应该是 ZB/Viewpoint 本体）
head -20 .cache/allmeta/zb-yes.tsv

# 3. 抽查 unsure
head -20 .cache/allmeta/zb-unsure.tsv

# 4. 跑一次增量 dry-run，确认基线对得上
python -I scripts/zb-incremental.py --dry-run   # 应输出「新增 0 条」

# 5. 抽查一条真实判定（成本约 ¥0.01）
#    用 .cache/allmeta/zb-batch-test.md 粘进网页 AI 或直接调 Agnes
```

如果第 4 步报「新增 数万条」，说明 `--baseline` 路径不对或 `zb-final.jsonl` 被覆盖了。
