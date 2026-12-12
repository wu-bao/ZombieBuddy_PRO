# ZombieBuddy_PRO

![ZombieBuddy_PRO](docs/screenshot-en.png)

[简体中文](README.md) · **English**

Scans for the game and injects the ZombieBuddy loader (Tauri 2 + Rust + TypeScript).

> **Unofficial.** ZombieBuddy is developed and maintained by **zed-0xff**. This repository is a third-party launcher only; it does not bundle or modify the binaries.

## Download

| Entry | Address |
|---|---|
| Website | https://zb.xjtx.cc |
| Direct download | https://zbbin-launcher.oss-cn-beijing.aliyuncs.com/ZombieBuddy_PRO.exe |
| Gitee mirror | https://gitee.com/shinato/ZombieBuddy_PRO/releases |

## Features

- Finds Steam and non-Steam installs, reads the game version
- Writes all three launch entries: `ProjectZomboid64.json`, the `.bat`, and Steam launch options
- Chunked ZB download with resume and a 30 s stall detector
- Two-stage self-update: stage and verify, then swap on the next launch — never overwrite a running exe
- Multiple update sources: self-hosted OSS → VPS → Gitee, each a fallback for the previous
- Mod market: <https://zb.xjtx.cc/market/> — 1,749 ZombieBuddy-based mods with search and filtering

## Docs

- [Project docs](docs/PROJECT.md): architecture, launch/inject flow, update chain, mod data pipeline
- [Build](docs/BUILD.md)

## Upstream

| | |
|---|---|
| Author | zed-0xff |
| Source | https://github.com/zed-0xff/ZombieBuddy |
| Website & mirror services | `web/` (pages), `site/` (Caddyfile, server scripts, systemd) |
| Workshop (stable) | https://steamcommunity.com/sharedfiles/filedetails/?id=3619862853 |
| Workshop (beta) | https://steamcommunity.com/sharedfiles/filedetails/?id=3812624292 |

ZB works by patching bytecode at runtime and does not follow game updates automatically. Upstream lists `B41` and `B42.12 – B42.21` as supported.

## License

The source code of this project is licensed under the **GNU GPL v3**, with one additional term under section 7(b): any redistribution or modified version must preserve the authors' attribution ("Shinato & zed-0xff" in the interface) and the notice that ZombieBuddy is developed and maintained by zed-0xff and that this is an unofficial third-party launcher. There are no other additional restrictions.

- [LICENSE](LICENSE): the GNU GPL v3 text
- [LICENSE-ADDITIONAL-TERMS.md](LICENSE-ADDITIONAL-TERMS.md): the additional term in full

ZombieBuddy itself is covered by its upstream license (MIT) and is not part of this grant.

## Distribution

GitHub is the source of truth and builds a portable Windows exe on every push. The Gitee repository is a read-only mirror kept in sync by a GitHub Actions job (code, tags and release assets); no workflows run on the Gitee side.
