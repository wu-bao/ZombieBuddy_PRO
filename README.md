# ZombieBuddy_PRO

![ZombieBuddy_PRO](docs/screenshot.png)

**简体中文** · [English](README.en.md)

自动扫描游戏并注入 ZombieBuddy 加载器（Tauri 2 + Rust + TypeScript）。

> **非官方项目。** ZombieBuddy 由 **zed-0xff** 开发与维护，本仓库只是第三方启动器，不包含、不修改其二进制。

## 上游

| | |
|---|---|
| 作者 | zed-0xff |
| 源码 | https://github.com/zed-0xff/ZombieBuddy |
| Workshop（stable） | https://steamcommunity.com/sharedfiles/filedetails/?id=3619862853 |
| Workshop（beta） | https://steamcommunity.com/sharedfiles/filedetails/?id=3812624292 |

ZB 靠字节码 patch 工作，不跟随游戏版本自动兼容。上游标注的支持范围是 `B41`、`B42.12 – B42.21`。

## 文档

- [项目文档](docs/PROJECT.md)：架构、启动与注入流程、自更新链、mod 数据管线
- [构建说明](docs/BUILD.md)
