# ZombieBuddy_PRO

Project Zomboid 的 **ZombieBuddy 启动辅助工具**（Tauri 2 + Rust + 原生 TypeScript 前端）。

自动定位 Steam / PZ 安装，获取 ZombieBuddy 二进制，并把加载参数写进正确的启动入口，省掉手动改 `vmArgs` / `SET _JAVA_OPTIONS` / Steam 启动项。

## 界面

- 无边框窗口 + 自绘标题栏（拖动 / 双击最大化 / 最小化 / 关闭）
- 顶部状态卡：游戏路径、核心文件（2/2）、三路注入徽章（JSON / BAT / Steam）
- 日志终端：按级别着色（成功 / 警告 / 错误 / 阶段分隔），可复制、清空
- 耗时操作在后台线程执行，界面不冻结，顶部有进度条
- 代理选择、更新地址、自建下载基址会本地记忆

## 功能

- **自动定位**
  - 注册表 `SteamPath`（HKCU / HKLM / WOW6432Node）
  - `steamapps/libraryfolders.vdf` 遍历所有库
  - 注册表 `Uninstall\Steam App 108600` 兜底
  - 盘符固定路径扫描（最后兜底）
- **获取 ZombieBuddy（三选一）**
  1. Steam Workshop 订阅后「自动获取」（打开订阅页 + 轮询下载完成 + 导入）
  2. 从自建服务器 / GitHub Release 按 URL 下载（`<base>/zbNative.dll`、`<base>/ZombieBuddy.jar`，输出 sha256）
  3. 手动把文件放进游戏根目录
- **增量更新**
  - 读取 `update.json` 清单，按 sha256 只下载变化的文件
  - 内置 gh-proxy.com / githubproxy.cc 镜像，失败自动回退直连，最终校验 sha256
- **写入加载参数**
  - `ProjectZomboid64.json` → `vmArgs` 插入 `-agentlib:zbNative`
  - `ProjectZomboid64.bat` → `SET _JAVA_OPTIONS=`（保留 CRLF）
  - Steam `localconfig.vdf` → `LaunchOptions`（支持 `%command%` 包裹写法）
- **一键卸载**：反向清理文件与三处配置
- **启动游戏**：直接拉起 `ProjectZomboid64.exe`（回退 `.bat`）
- **Steam 运行检测**：Steam 开着时界面会提示「启动项退出时会被回写」

> 注意：`zbNative.dll` 和 `ZombieBuddy.jar` 必须位于**游戏根目录**（与 `ProjectZomboid64.json` 同级），不是 `Zomboid/mods`。

## 开发

```bash
npm install
npm run tauri dev
```

构建：

```bash
npm run tauri build
```

## 目录结构

```
index.html              无边框窗口结构（自绘标题栏 + 状态卡 + 面板 + 日志）
src/main.ts             前端逻辑（检测渲染、代理回退、任务互斥、日志分级）
src/styles.css          深色主题、状态徽章、按钮/表单、日志终端
public/logo.png         标题栏图标
src-tauri/src/
  lib.rs                Tauri commands（异步 spawn_blocking）: detect / install / uninstall / launch / open_zb_page / import_zb / download_zb / sync_update
  steam.rs              Steam 与 PZ 定位、Steam 进程检测
  vdf.rs                VDF 文本级读写（库路径、LaunchOptions）
  config.rs             JSON vmArgs / BAT SET _JAVA_OPTIONS
  zb.rs                 ZombieBuddy 查找、复制、下载、安装编排
.github/workflows/      每 5 分钟同步上游 ZB 到 Release（update.json + 两个二进制）
```

## 依赖的第三方

- [ZombieBuddy](https://github.com/zed-0xff/ZombieBuddy)（MIT）——本项目不包含其二进制文件，由用户从 Workshop / 自建源 / Release 获取。

## 已知限制

- PZ 官方**不支持** Java mod，游戏更新可能导致 loader 失效，请锁版本使用。
- Steam 在运行时改启动项，退出 Steam 会被回写覆盖：界面的注入状态卡会给出提示，关闭 Steam 后重新安装一次即可。
- 首次启动 ZombieBuddy 需要在游戏内完成一次批准（approval，hash 绑定）。
