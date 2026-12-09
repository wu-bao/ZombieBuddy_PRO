# Material 3 设计 token（本地参考）

来源：`material-components/material-web` 官方仓库
（`tokens/versions/v0_192/`，Design system version **v0.192**）。
下载日期：2026-12-09。原始文件见同目录：

| 文件 | 内容 |
|---|---|
| `md-sys-shape-v0_192.scss` | 形状（圆角）token 值 |
| `values-_md-sys-motion.scss` | 动效时长与缓动曲线 |
| `values-_md-sys-typescale.scss` | 字体层级（display / headline / title / body / label） |
| `values-_md-sys-color.scss` | 颜色角色（primary / surface / outline …） |
| `_md-sys-shape.scss` / `_md-sys-motion.scss` / `_md-sys-typescale.scss` / `_md-sys-color.scss` | 各 token 的支持列表与 `--md-sys-*` 变量生成逻辑 |
| `_md-sys-elevation.scss` | 高度层级 |

## 形状（圆角）定义

M3 明确规定了圆角层级，组件按层级选用：

| Token | 值 | 典型用途 |
|---|---|---|
| `corner-none` | 0 | 全宽分割区域 |
| `corner-extra-small` | 4px | 菜单项、chip 内部 |
| `corner-small` | 8px | 输入框、小卡片 |
| `corner-medium` | 12px | 卡片、列表项 |
| `corner-large` | 16px | FAB、中等容器、对话框 |
| `corner-extra-large` | 28px | 大面板、bottom sheet、大对话框 |
| `corner-full` | 9999px | 按钮、滑块、头像、圆形按钮 |

本项目取值：**窗口/主面板 `corner-extra-large` 28px**，内部控件按层级用 16px / 8px / full。

## 动效（motion）

时长：

| Token | 值 |
|---|---|
| short1 / 2 / 3 / 4 | 50 / 100 / 150 / 200 ms |
| medium1 / 2 / 3 / 4 | 250 / 300 / 350 / 400 ms |
| long1 / 2 / 3 / 4 | 450 / 500 / 550 / 600 ms |
| extra-long1 … 4 | 700 / 800 / 900 / 1000 ms |

缓动：

| Token | 值 |
|---|---|
| `easing-emphasized` | `cubic-bezier(0.2, 0, 0, 1)` |
| `easing-emphasized-decelerate` | `cubic-bezier(0.05, 0.7, 0.1, 1)` |
| `easing-emphasized-accelerate` | `cubic-bezier(0.3, 0, 0.8, 0.15)` |
| `easing-standard` | `cubic-bezier(0.2, 0, 0, 1)` |
| `easing-standard-decelerate` | `cubic-bezier(0, 0, 0, 1)` |
| `easing-standard-accelerate` | `cubic-bezier(0.3, 0, 1, 1)` |
| `easing-legacy` | `cubic-bezier(0.4, 0, 0.2, 1)` |
| `easing-linear` | `linear` |

> 说明：以上是官方 **web tokens v0.192**（2023）的数值，圆角层级自 M3 发布以来未变。
> M3 Expressive（2025）在此之上增加了 shape morph（形状间插值）与基于 spring 的
> 空间动效，但没有另设一套圆角数值；Expressive 的 spring 曲线属于平台实现细节，
> 官方 web token 未提供对应 CSS 值，因此本项目沿用上面的 emphasized 曲线，
> 弹跳类动效用标准 back-out `cubic-bezier(0.34, 1.56, 0.64, 1)` 近似。
