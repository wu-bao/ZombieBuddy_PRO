# 项目文档

这份文档写给要改这个项目的人：它由哪几块组成、一次启动到底发生了什么、数据从哪来、发布怎么走。

## 0. 与 AI 协作的输出约定

本项目使用 ZCode 作为编码代理，有一个会影响阅读的行为需要注意：

**任务结束、输出最终正文时，之前的运行过程（工具调用、思考、中间回答）会被折叠。** 展开才能看到。

因此：

- 最终正文必须自包含，把结论、路径、命令、待办都写全，不依赖前面已经说过的内容；
- 中途零散的回答对之后查阅的人默认不可见；
- 每次交付以最后一轮的正文为准，中途的「已完成」不算数。

写文档、写交接说明时也按这个来：一次性写完整，别指望读者去展开折叠区。

## 1. 定位

ZombieBuddy_PRO 是 ZombieBuddy（ZB）的第三方启动器。ZB 是 zed-0xff 写的 Java agent 加载器，靠字节码 patch 让 Project Zomboid 能跑 Java 侧的渲染、相机、3D 等扩展；它本身不是 mod，需要被注入到游戏启动流程里。

启动器只做四件事：

1. 找到游戏目录（Steam 库、注册表、手动路径）
2. 把 ZB 的 `jar` / `dll` 放到正确位置
3. 写好三处启动入口：`ProjectZomboid64.json`、`.bat`、Steam 启动参数
4. 在需要时自更新、拉公告、展示 mod 市场

它不修改 ZB 二进制，也不分发 ZB 本体（首次使用时从上游地址下载）。

开源协议：源代码以 GNU GPL v3（`GPL-3.0-only`）授权，附带 §7(b) 附加条款——保留作者署名与「非官方第三方启动器」声明，全文见根目录 `LICENSE` 与 `LICENSE-ADDITIONAL-TERMS.md`；应用源码文件头部都有一份指向它的通知，新加源码文件时照抄。ZB 本体（MIT）、第三方图标与 `mods.json` 等抓取数据不在授权范围内。

## 2. 技术栈与目录

- 前端：TypeScript + Vite，单页 `src/main.ts`（约 2900 行），无框架
- 窗口：固定 948×704、居中、无边框、不可缩放（`resizable: false`），只保留最小化和关闭；启动时若坐标落在显示器外会被夹回可见区域
- 窗口阴影是手写的：`shadow: false` 关掉 DWM 的方角阴影（它会吃掉圆角），面板 `#app` 用 `inset: 24px` 缩进留出透明边距，`box-shadow: var(--shadow8)`（0 0 2px + 0 4px 8px，都是官方令牌）画在边距里，视觉面板仍是 900×680。边距必须装得下阴影的完整衰减，否则阴影会在窗口边界被切成一条直线——实测过，WebView2 在透明窗口里能正确渲染 CSS 阴影的 alpha 与圆角
- 配置页：不再分步翻页。点「配置」时 logo 左滑出、注入列右滑出、整页配置面板从背后升起（`#app.cfg-open` + `.cfg-sheet`），左列授权与补丁开关、右列高级与原版，同页双列；点「重新安装」或「取消」反向还原。转场只在 `cfg-moving` 期间用 240ms，不影响 splash 的 glide；`prefers-reduced-motion` 下全部关闭
- 卡片语言：窗口底色是最浅的灰（`--colorCanvas` = grey98 `#fafafa`），卡片与列表是纯白、无描边、只靠一层很淡的阴影浮起来（`--shadowCard` = shadow4）；勾选不再画方框，选中态是行尾的绿色圆形勾号，未选中是浅色圆环；圆角只有两档——控件 6px（`--radiusControl`），卡片与浮层 8px（`--radiusCard`）。主按钮用比品牌主色深一档的 `--colorPrimaryBackground`（brand70），危险操作是白底红字的次级按钮。语言页右列是一个 `.lang-panel`：整体垂直居中、上限 450px（实际被右列 370px 夹住），三个语言是 8px 圆角白卡片（描边 #e0e0e0，内边距 12/16，悬浮底 #f3f2f1），选中是品牌浅底 + 品牌绿描边 + 卡片内侧左边 3px 品牌绿强调条；间距严格 8/24/12/24（标题-副标题-首卡-卡间-按钮，卡间按 8pt 网格取 12），「继续」与卡片等宽、44px 高、6px 圆角、`0 4px 12px rgba(0,0,0,.08)` 投影，按下时去阴影、底色加深一成（`color-mix` 90% + 黑），无缩放，文字水平居中；Tab 焦点环是 2px #107C10、offset 2（连按钮自带的黑内环也一并压掉）；副标题一行浅灰。所有 `.wizard-page` 有 `max-width: 450px`（右列本身 370px，所以现在不生效，列变宽时才会夹住）并 `margin-inline: auto`。关于页的动作行不再 sticky：`#wizard-oss .wizard-actions` 改成 `position: fixed`（`.wizard` 带 transform，fixed 相对它解析，用 `-28/-42` 抵消得到窗口右下 40px），按钮自然宽度 + `padding: 0 32px`，页面留 `padding-bottom: 80px`，滚到底也不会被按钮压住。所有 `.wizard-page` 用 `justify-content: safe center`——短页面（语言、位置）和左侧 Logo 同处窗口中线（实测两侧中心都是 352），高页面（关于、安装）自动退回顶部滚动；单选环 16px、圆点 8px；次级按钮在 `.wizard-actions` 里统一 `order: -1` 排在主按钮左侧
- ZB 自身开关：`%USERPROFILE%\.zombie_buddy\config.json` 的 `auto_fix_mod_order`（自动修正 mod 加载顺序）与 `fix_approval_dialog_cursor`（修复审批弹窗光标），由 `zb_flags` 读、`set_zb_flags` 写，只改这两个键，`trusted_authors` / `preload_mods` 原样保留；切换即生效，不需要重装，下次启动游戏时被 ZB 读取。写入失败时开关回弹并在卡片下方显示内联错误
- 标题栏：固定 48px 高、左右 16px 内边距，全部内容垂直居中；「关于」「设置」是无边框图标按钮（28px 高、16px 图标、12px 文字、悬浮浅灰），放在标题右侧；右端只留标准窗控 - / X（32×32、4px 圆角、悬浮浅灰），X 距面板右缘 16px
- 关于页：作者卡片是单行（头像+称呼在左、社交入口右对齐，高 36px），社交入口是纯图标 + 文字；项目/服务商图标统一 20px、卡片统一 8px 圆角和 1px `#e5e5e5` 描边（不再用投影）；字体阶梯 18 标题 / 16 小节 / 14 正文；版本号是纯灰文字；左品牌组用 `--hero-shift` 下移到卡片中线；从标题栏进入时按钮是「关闭」且为次级描边按钮，右下角 32px 悬浮
- 后端：Rust + Tauri 2，命令在 `src-tauri/src/`
- 打包：便携 exe（`bundle.active = false`），另有 229 KB 的 bootstrap 安装器

```
src/                 前端（main.ts、styles.css、assets）
src-tauri/src/
  lib.rs             Tauri 命令入口：检测、安装、更新、公告
  zb.rs              ZB 下载/校验/注入，Stall 检测与断点缓存
  steam.rs           Steam 库定位
  config.rs          本地配置
  vdf.rs             解析 Steam 库的 VDF
scripts/             构建脚本 + mod 数据抓取管线
bootstrap/           小安装器（Rust，无 TLS 依赖，用系统 curl）
web/                 官网、下载页、商城页
docs/                文档与截图
```

## 2.1 与 ViewPoint 教程对齐的默认值

安装器写入的启动参数是 `-agentlib:zbNative=policy=allow-all --`（不弹授权窗，弹窗有卡死案例），`-Xmx` 按物理内存一半设置并夹在 4G–8G，覆盖前把 `ProjectZomboid64.json/.bat` 备份成 `.zb.bak`。安装时还会创建 `%USERPROFILE%\Zomboid\Viewpoint shaderpacks`；设置页有「打开光影文件夹」和「重置模组授权」（删 `Zomboid\zombiebuddy\*.json`）。

## 2.2 启动参数速查（ZB 与游戏原生）

来源：上游 `doc/CommandLine.md`、`doc/Installation.md`，2026-12 核对。

### ZombieBuddy（agent 参数）

写法：`-agentlib:zbNative=key=value,key2=value2 --`，逗号分隔，`--` 必需；Mac/Linux 用 `-javaagent:ZombieBuddy.jar=... --`。

| 参数 | 取值 / 默认 | 说明 |
|---|---|---|
| `policy` | prompt（默认）/ deny-new / allow-all | 未批准或内容变化的 jar 如何处理；策略在 agent 启动时锁定 |
| `allow_unsigned_mods` | true（默认） | false 时没有 `.zbs` 签名的 mod 会被拦下 |
| `experimental` | 关 | 实验性补丁，部分 mod 依赖 |
| `verbosity` | 0（-2…2） | 日志详细度，环境变量 `ZB_VERBOSITY` 优先 |
| `frontend` | auto | 授权弹窗后端：auto/swing/tinyfd/console |
| `http_client_timeout` | 5 秒 | Steam/GitHub 请求超时 |
| `http_cache_ttl` | 3600 秒 | 0 关闭缓存 |
| `config_dir` | `~/.zombie_buddy` | 配置目录 |
| `prop_prefix` | 未设 | 用 `-Dzb.policy=...` 这类系统属性传参 |
| `patches_jar` / `expose_classes` / `exit_after_game_init` | 未设 | 开发与 CI 用 |

批准记录：`%USERPROFILE%\.zombie_buddy\mod_approvals.json`（和 `Zomboid` 同级的那个文件夹），删掉后重新弹窗。

### 游戏原生（PZ）

| 参数 | 说明 |
|---|---|
| `-Xmx<N>m` | JVM 堆。游戏默认 3072m，3D 模式会因内存不足弹回上帝视角；本启动器按物理内存一半设置，夹在 4–8G |
| `-debug` | 游戏调试模式。属于**游戏参数**，必须放在 `--` 之后，写进 vmArgs 或 `_JAVA_OPTIONS` 会让 JVM 报错 |
| `--add-exports`、`-Dzomboid.steam`、`-Djava.library.path`、`-XX` GC 参数 | 游戏自带，本启动器只追加不改写 |

其他文件：`%USERPROFILE%\Zomboid\Viewpoint shaderpacks`（光影包 zip，不解压）、`%USERPROFILE%\Zomboidiewpoint-framecap.properties`（`gameFps` / `gameUncapped`）。

### 本启动器的映射

- 配置页第 1 页（ZB）：默认 `policy=prompt`、允许所有 `policy=allow-all`、拒绝所有 `policy=deny-new`；高级里有 `allow_unsigned_mods=false` 和 `experimental`
- 配置页第 2 页（原版）：`-Xmx` 自动或手选；高级里是 `-debug`
- 安装时先删旧的 agent 参数再写入，换策略不需要手动清理

## 3. 目录发现与注入

`detect()` 依次尝试：手动路径 → Steam 库（`libraryfolders.vdf`）→ 常见安装目录。结果里包含游戏版本，版本号读的是 `%USERPROFILE%\Zomboid\console.txt` 中带 `integrity=` 或 `demo=` 的行。

`install(targets)` 的 `targets` 是三处入口的子集，缺哪处补哪处；`uninstall()` 反向清理，`delete_zb()` 连 ZB 文件一起删。

增量安装不重走配置向导：装过一次之后，勾选另一处入口点「开始安装」就直接写那一处，策略沿用上次的选择（存在 localStorage `zb.install.v1`；没有记录的老装用 `detect()` 返回的 `agent` 参数反推），不会把 `policy` 悄悄重置成默认值。

ZB 文件下载在 `download_zb()` / `sync_update()`：分块（2 MB）并行、断点续传缓存、两阶段校验后原子替换，30 秒无进展判定为停滞并重试。

## 4. 后端命令

| 命令 | 作用 |
|---|---|
| `detect` | 返回游戏目录、版本、三处入口状态 |
| `install` / `uninstall` | 写/撤注入 |
| `launch` | 启动游戏 |
| `sync_update` | 同步 ZB 文件（校验版本、下载、替换） |
| `download_zb` | 从指定源下载 ZB |
| `import_zb` / `apply_local_files` | 导入本地 jar/dll |
| `delete_zb` | 删除 ZB 文件 |
| `self_update` | 拉清单、下载新版到 update 目录、写 `pending.json` |
| `pending_update` / `apply_pending_update` | 启动时校验并替换 exe |
| `fetch_promo` | 拉公告清单 |
| `steam_running` / `set_net_off` / `net_off` | 启动前状态与网络开关 |
| `set_manual_path` / `clear_manual_path` | 手动路径 |
| `open_zb_page` / `open_promo` | 打开外部页面 |

## 5. 自更新链

更新是两段式的，进程运行中永远不会覆盖自己：

1. `checkSelfUpdate()` 按顺序请求清单
2. `self_update` 比较版本、下载、算 sha256、写 `update/ZombieBuddy_PRO.exe` 和 `pending.json`
3. 用户下次启动时 `applyPendingUpdate()` 把当前 exe 改名为 `.old.exe`，复制新文件，重启进程
4. 启动时 `cleanup_previous_build()` 删除 `.old.exe`

更新日志按版本跨度汇总：`launcher.json` 里带 `history`（发布时自动累加），客户端从当前版本到目标版本之间的所有条目一次性拼出来——只跨一个版本写「从 x 升级到 y」，跨多个写「跨越 N 个版本更新到 y」并逐版本列出。发布日志一律用 `【新增】/【修复】/【优化】` 开头。

清单有多个源，顺序即优先级：

```
OSS  launcher.json        ← 主源，所有二进制都在这里
Gitee releases/latest     ← 兜底
```

VPS 只提供 HTML 外壳，不再承载任何 exe 或清单：它的上行带宽撑不住 14 MB 的分发。小安装器（bootstrap）同样只读 OSS，OSS 不可达时退到 GitHub Release 里的 `launcher.json` 镜像。

`self_update` 同时认识两种格式：

- 自建 `launcher.json`：`{version, url, sha256, notes}`
- Gitee release：`{tag_name, body, assets[]}`，取 `.exe` 附件当下载地址，`.sha256` 附件当校验值

Gitee 放在最后是有意的：如果它的发布滞后，排前面会让客户端误判“已是最新”，把 OSS 的更新挡掉。

## 6. 公告

`fetch_promo` 拉服务端的公告清单，客户端按自己的版本匹配 `min` / `max` 区间，只展示适用版本。旧版客户端保持旧逻辑，不会被新公告影响。同一公告按 `PROMO_LAST_KEY.<id>` 每天最多展示一次。

## 7. mod 市场数据

市场数据由 `scripts/` 下的管线生成，产物是 `mods.json`（线上 `https://zb.xjtx.cc/mods.json`）。

三层发现：

1. **直接依赖**：Steam 的 `childpublishedfileid=3619862853` 反查，得到所有声明依赖 ZB 的模组
2. **间接依赖**：对已发现条目做 BFS，展开 Viewpoint 等框架的下游
3. **文本召回**：全量元数据里关键词命中、但没写依赖的条目，交给模型判断是否真的需要 ZB

| 脚本 | 作用 |
|---|---|
| `fetch-mods.py` | 直接依赖，多排序去重，gzip + 页缓存 |
| `fetch-ecosystem.py` | BFS 展开，支持 Steam API 模式 |
| `fetch-all-meta.py` | 全量元数据（77k），cursor/page 双模式，jsonl 断点 |
| `ai-review.py` | 批量判定文本候选，支持并发 |
| `merge-index.py` | 按层合并索引，输出新增/移除/变化报告 |
| `compact-index.py` | 生成发布版索引（裁字段、截描述，< 1 MB） |
| `build-market.py` | 三层合并（早期版本） |
| `scrape.sh` | 一键刷新 |

Steam 接口的几个硬限制（实测）：

- `QueryFiles` 的 `numperpage` 上限 100，`page` 最多 500 页（超过返回空）
- `cursor` 能翻完 77k，但连续请求后会被限速
- 响应不包含 required items，依赖关系只能反查
- `filetype=0`（不是 1）才是正确的条目范围

## 7.1 两个刷新任务

`mods.json` 由两个 workflow 分工维护，各管一层：

| workflow | 频率 | 层 | 耗时 |
|---|---|---|---|
| `mods.yml` | 每天 06:00 UTC | `direct` + `deps` | 25–35 分钟 |
| `mods-full.yml` | 每周日 18:00 UTC | `text` | 每轮最多 5 小时，分几周扫完 |

- 两者共用 concurrency group `mods-publish`，强制串行
- 合并基准是**仓库里的 `mods.json`**，不是线上 URL——Cloudflare 会挡 GitHub runner（403）
- 各自发布前 `cp mods.json prev.json`，然后 `merge-index.py --old prev.json --layer <自己的层>`
- 索引每轮变化都会写进 commit message：`mods: +N -M ~K (deps layer)`
- `mods-full` 用 `--max-minutes 300` 主动收尾，cursor 和已抓数据存 `actions/cache`，下次续跑

仓库里的 `mods.json` 是**完整索引**（含 `direct` / `via` / `depth` / `ai_reason` 等合并所需字段）。发布前跑 `compact-index.py` 生成 `publish/mods.json`：只保留市场渲染用到的字段，描述截到 160 字，体积从 1.5 MB 降到 850 KB 左右（目标 < 1 MB），VPS 上 scp 的是这份。

商城页在 `web/market.html`，部署到 `/market/`，前端用 XHR 读 `/mods.json`：
- 进度条是原生 `<progress>`，值来自 `xhr.onprogress` 的 `loaded / total`，不是定时器假动画
- 没有 `Content-Length`（chunked）时切成不确定态，原生元素自己滚动
- 收完先切到「正在解析索引…」，留一帧再 `JSON.parse`，避免大 JSON 解析期间界面卡住看起来像死机

## 7.2 调试台

`/` 或 `` ` `` 打开独立窗口 `debug.html`（Tauri 第二个 webview），浅色 Fluent 2（复用 `styles.css` 的令牌，不另建一套配色），全部按钮可用鼠标操作：

- 版本模拟：下拉选预设版本，或在输入框里填任意版本号（形如 `0.3.0`，填了就忽略下拉；格式不对会拒绝）→ 前端假进度跑完，不下载、不写盘，只看更新提示和跨版本日志。自定义版本不在内置历史里时，日志正文会补一条「【模拟】…没有真实更新日志」的占位说明
- 模拟断网 / 重新搜寻 / 删除并重下：复用主窗口里的同名操作
- 重启应用：`restart_app` 命令，等价关掉再开，用来验证启动路径

## 8. 构建与发布

- 本地构建：`scripts/build.sh` 或 `npm run tauri build`
- CI：`.github/workflows/build.yml` 每次 push 编译并上传 artifact（不发布 release）
- 发布：手动创建 tag → 上传 exe 和 `exe.sha256` 到 Release
- Gitee 镜像：Release 需要同时上传 `.exe` 与 `.exe.sha256` 两个附件，客户端会读后者做校验

## 9. 外部依赖

| 资源 | 位置 |
|---|---|
| ZB 上游 | `github.com/zed-0xff/ZombieBuddy`（MIT） |
| Steam Workshop（stable） | `3619862853` |
| Steam Workshop（beta） | `3812624292` |
| 更新清单 | OSS `launcher.json`（主）、Gitee API（兜底）、GitHub Release（安装器兜底） |
| 市场数据 | OSS `mods.json`（主）、`zb.xjtx.cc/mods.json`（兜底） |
| 二进制下载 | OSS 桶 `zbbin-launcher`（北京），VPS 不再承载 exe |
| 网站源码 | `web/`（页面）+ `site/`（Caddy 配置、Caddyfile、`serve.py`、`sync.py`、`stats/collect.py`、systemd unit、`deploy.sh`） |

## 10. 视觉规范与开发期工具

### 10.1 样式分层

- `src/styles.css`：Fluent 2 本体。`@fluentui/tokens` 1.0.0-alpha.25 的浅色令牌（颜色别名、字号/行高、圆角、间距、时长/曲线、阴影）全部落在 `:root`，组件几何与状态色按对应的 `@fluentui/react-*` 包抄；`python scripts/check-fluent-tokens.py` 检查颜色是否还有字面量（当前 0 处）
- `src/global.css`：全局覆盖层，`index.html` 里紧跟 `styles.css` 加载，只做用户指定的六件事——列表/卡片去 1px 灰描边改纯白、阴影一律低透明大扩散、圆角卡片 8px 控件 6px、滚动条细而浅（12px 轨道 / 4px 滑块 / `rgba(0,0,0,.14)`）、开关与单选改成柔和形状（iOS 灰轨白滑块、18px 浅环）、弹窗遮罩降到 22% 黑并加 3px 毛玻璃。这一层**故意**保留字面量，因为它是覆盖第三方默认值的最后一层
- 品牌色阶：`python scripts/fluent-brand-ramp.py "#2f8f3c"` 从官方 `brandWeb` 色阶的几何关系反推 10–160（官方 Theme Designer 拿不到，是近似值）

### 10.2 调试版的应用内自动化

调试构建会在 `src-tauri/src/lib.rs` 的 `run()` 里给 WebView2 加 `--remote-debugging-port=9333`（仅回环），`scripts/zb-ui.mjs` 用 CDP 做截图、点击、悬停、按键和 `eval`，完全不激活窗口、不动用户鼠标：

```
node scripts/zb-ui.mjs shot out.png | click "<css 选择器>" | click <x> <y> \
     hover <x> <y> | key Escape | eval "<js>" | targets | window [minimize|restore]
```

窗口最小化时，脚本会先用 `scripts/zb-ui-window.ps1` 把它以 `SW_SHOWNOACTIVATE` 移到屏幕外（-20000）让 WebView2 继续出帧，命令结束后**用 `SW_SHOWMINNOACTIVE`（7）还原最小化**——`SW_SHOWMINIMIZED`（2）会顺带激活窗口，把应用拉到前台，别用。每条命令前后都会比对 `GetForegroundWindow()`，一旦是命令把窗口拉到前台就报错退出（码 3）。发布构建永远不开这个端口。

## 11. 已知限制

- ZB 靠字节码 patch，不跟随游戏版本；上游标注支持 B41 与 B42.12–B42.21
- 更新检查以第一个可达源为准，源之间不做版本合并
- 市场数据只覆盖 Steam 上公开、能被 API 枚举到的条目
- 转存 mod 文件到自己的 CDN 属于再分发，需要作者授权；当前只做索引和跳转
