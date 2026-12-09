# ZombieBuddy_PRO

Project Zomboid 的 **ZombieBuddy 启动辅助工具**（Tauri 2 + Rust + 极简前端）。

自动定位 Steam / PZ 安装，获取 ZombieBuddy 二进制，并把加载参数写进正确的启动入口，省掉手动改 `vmArgs` / `SET _JAVA_OPTIONS` / Steam 启动项。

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
- **写入加载参数**
  - `ProjectZomboid64.json` → `vmArgs` 插入 `-agentlib:zbNative`
  - `ProjectZomboid64.bat` → `SET _JAVA_OPTIONS=`（保留 CRLF）
  - Steam `localconfig.vdf` → `LaunchOptions`（支持 `%command%` 包裹写法）
- **一键卸载**：反向清理文件与三处配置
- **启动游戏**：直接拉起 `ProjectZomboid64.exe`（回退 `.bat`）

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
src/                    极简前端（按钮 + 日志）
src-tauri/src/
  lib.rs                Tauri commands: detect / install / uninstall / launch / open_zb_page / import_zb / download_zb
  steam.rs              Steam 与 PZ 定位
  vdf.rs                VDF 文本级读写（库路径、LaunchOptions）
  config.rs             JSON vmArgs / BAT SET _JAVA_OPTIONS
  zb.rs                 ZombieBuddy 查找、复制、下载、安装编排
```

## 依赖的第三方

- [ZombieBuddy](https://github.com/zed-0xff/ZombieBuddy)（MIT）——本项目不包含其二进制文件，由用户从 Workshop / 自建源 / Release 获取。

## 已知限制

- PZ 官方**不支持** Java mod，游戏更新可能导致 loader 失效，请锁版本使用。
- 修改 Steam 配置前建议先关闭 Steam（当前版本未做运行检测）。
- 首次启动 ZombieBuddy 需要在游戏内完成一次批准（approval，hash 绑定）。
