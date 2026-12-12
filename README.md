# ZombieBuddy_PRO

![ZombieBuddy_PRO](docs/screenshot.png)

**简体中文** · [English](README.en.md)

自动扫描游戏并注入 ZombieBuddy 加载器（Tauri 2 + Rust + TypeScript）。

> **非官方项目。** ZombieBuddy 由 **zed-0xff** 开发与维护，本仓库只是第三方启动器，不包含、不修改其二进制。

## 下载

| 入口 | 地址 |
|---|---|
| 官网 | https://zb.xjtx.cc |
| 直接下载 | https://zbbin-launcher.oss-cn-beijing.aliyuncs.com/ZombieBuddy_PRO.exe |
| Gitee 镜像 | https://gitee.com/shinato/ZombieBuddy_PRO/releases |

## 功能

- 自动定位 Steam 与非 Steam 安装的游戏目录，读取游戏版本
- 写入三处启动入口：`ProjectZomboid64.json`、`.bat`、Steam 启动参数
- ZB 文件分块下载、断点续传、30 秒停滞检测
- 两段式自更新：下载并校验后，下次启动替换旧 exe，不在运行时覆盖自己
- 多源更新：自建 OSS → 自建 VPS → Gitee，逐级回退
- ZB 模组市场：<https://zb.xjtx.cc/market/>，收录 1749 个基于 ZombieBuddy 的模组，支持搜索、来源筛选和跳转创意工坊

## 文档

- [项目文档](docs/PROJECT.md)：架构、启动与注入流程、自更新链、mod 数据管线
- [构建说明](docs/BUILD.md)

## 上游

| | |
|---|---|
| 作者 | zed-0xff |
| 源码 | https://github.com/zed-0xff/ZombieBuddy |
| 网站与镜像服务 | `web/`（页面）、`site/`（Caddyfile、服务端脚本、systemd） |
| Workshop（stable） | https://steamcommunity.com/sharedfiles/filedetails/?id=3619862853 |
| Workshop（beta） | https://steamcommunity.com/sharedfiles/filedetails/?id=3812624292 |

ZB 靠字节码 patch 工作，不跟随游戏版本自动兼容。上游标注的支持范围是 `B41`、`B42.12 – B42.21`。

## 开源协议

本项目源代码以 **GNU GPL v3** 授权，并附带一条依据第 7 条 b) 项加入的附加条款：再分发或发布修改版时，必须保留原作者署名（界面上的「Shinato & zed-0xff」）以及「ZombieBuddy 由 zed-0xff 开发与维护、本项目是非官方第三方启动器」的声明。除此之外没有其他附加限制。

- [LICENSE](LICENSE)：GNU GPL v3 原文
- [LICENSE-ADDITIONAL-TERMS.md](LICENSE-ADDITIONAL-TERMS.md)：附加条款全文

ZombieBuddy 本体遵循其上游协议（MIT），不在此授权范围内。

## 分发

GitHub 是主仓库，每次 push 自动编译 Windows 便携版；Gitee 仓库是只读镜像，由 GitHub Actions 单向同步（代码、标签、发行版附件）。Gitee 侧不运行任何工作流。
