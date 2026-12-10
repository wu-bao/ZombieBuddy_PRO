# Build

[简体中文](BUILD.md) · **English**

## Requirements

- Node.js 18+
- Rust stable (MSVC toolchain)
- Windows 10/11 x64

## Development

```bash
npm install
npm run tauri dev
```

## Packaging

```bash
npm run tauri build
```

`bundle.active = false` in `tauri.conf.json`, so only the portable exe is produced:

```
src-tauri/target/release/zombiebuddy-pro.exe
```

Single file, no install directory. Configuration lives in `%APPDATA%\ZombieBuddy_PRO\`.
