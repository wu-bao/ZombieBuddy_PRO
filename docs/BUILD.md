# 构建

**简体中文** · [English](BUILD.en.md)

## 环境

- Node.js 18+
- Rust stable（MSVC toolchain）
- Windows 10/11 x64

## 开发

```bash
npm install
npm run tauri dev
```

## 打包

```bash
npm run tauri build
```

`tauri.conf.json` 里 `bundle.active = false`，所以只产出便携 exe，不会生成安装包：

```
src-tauri/target/release/zombiebuddy-pro.exe
```

单文件运行，配置写在 `%APPDATA%\ZombieBuddy_PRO\`，不写程序目录。

## 目录

```
src/                前端（TypeScript + CSS，Vite 构建）
src-tauri/src/      Rust 后端
  lib.rs            Tauri commands
  steam.rs          Steam / PZ 定位
  vdf.rs            VDF 读写
  config.rs         JSON vmArgs / BAT 环境变量
  zb.rs             查找、下载、校验、安装编排
public/             图标、贴图、公告页
```

## 自动更新

启动器启动 6 秒后会请求 `launcher.json`，比较版本，有新版就下载、校验 sha256、替换自身并重启。清单地址（按顺序尝试）：

```
https://zbbin-launcher.oss-cn-beijing.aliyuncs.com/launcher.json
http://38.95.75.2:8082/launcher.json
```

清单格式见仓库根目录的 `launcher.example.json`：

```json
{
  "version": "0.1.1",
  "url": "https://zbbin-launcher.oss-cn-beijing.aliyuncs.com/ZombieBuddy_PRO.exe",
  "sha256": "exe 的 sha256",
  "notes": "更新内容：
- 修正 B41 提示文案
- 关于页新增雨云入口"
}
```

`notes` 是更新日志，会显示在标题栏「更新中 / 已下载」的悬停卡片里，支持换行。

发布新版本的步骤：

1. 把 `src-tauri/tauri.conf.json` 的 `version` 加一
2. `npm run tauri build`
3. 上传 `src-tauri/target/release/zombiebuddy-pro.exe` 到清单里的 `url`
4. 算出 sha256 填进清单，把清单上传成 `launcher.json`

版本没变就不会触发更新；清单拉取失败时静默跳过，不影响启动。
