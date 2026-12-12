/**
 * SPDX-License-Identifier: GPL-3.0-only
 * Copyright (C) 2026 吴泽浩 (Shinato / wu-bao). Licensed under GNU GPL v3 with an additional
 * term under section 7(b) (preserve the author attributions) — see LICENSE and
 * LICENSE-ADDITIONAL-TERMS.md at the root of this repository.
 */

import "@fontsource/bebas-neue/400.css";
import { invoke } from "@tauri-apps/api/core";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { emit, listen } from "@tauri-apps/api/event";
import { open } from "@tauri-apps/plugin-dialog";
import { openUrl } from "@tauri-apps/plugin-opener";
import { getVersion } from "@tauri-apps/api/app";

// ---------------------------------------------------------------------------
// i18n
// ---------------------------------------------------------------------------

type Lang = "zh-CN" | "zh-TW" | "en";

var I18N: Record<Lang, Record<string, string>> = {
  "zh-CN": {
    welcome: "欢迎使用 ZombieBuddy_PRO",
    subtitle: "请选择您偏好的语言，随时可以在设置中更改",
    oss_title: "使用的开源项目",
    oss_subtitle: "点击任意一项打开项目主页",
    oss_providers: "使用的服务商",
    ver_label: "游戏版本",
    ver_b41: "您正在使用 B41。该版本已于 2026-12-08 停止提供，Steam 会把玩家升级到 B42。未更新的话仍可正常安装并使用 ZB。",
    install_title: "注入位置",
    target_json_desc: "Steam 点「开始游戏」时生效 · 游戏更新会覆盖",
    target_bat_desc: "双击 bat 启动时生效 · 更新不会覆盖",
    target_steam_desc: "从 Steam 客户端启动时生效 · 需先关闭 Steam",
    install_start: "开始安装",
    restore: "还原",
    installing: "安装中…",
    restoring: "还原中…",
    back: "上一步",
    oss_close: "关闭",
    steam_missing: "未检测到 Steam",
    steam_running_hint: "Steam 正在运行，退出后才能写入",
    steam_never_launched: "请先用 Steam 启动一次游戏",
    installed: "已安装",
    continue: "继续",
    manual: "手动指定路径",
    dialog_title: t("dialog_title"),
    dbg_source: "源",
    dbg_scan: "扫描",
    dbg_rescan: "重新搜寻",
    dbg_delete: "删除并重下",
    dbg_version: "版本",
    dbg_version_auto: "自动",
    about: "关于",
    update_downloading: "更新中",
    update_downloading_short: "下载中",
    update_done: "已下载",
    update_ready: "下次启动生效",
    updating: "正在更新新版本…",
    free_before: "本软件免费且已在",
    free_and: "和",
    free_after: "开源。如果您是付费得到此软件，请立刻退款并给差评。",
    change_lang: "语言",
    link_douyin: "抖音",
    link_rainyun: "雨云",
    loc_title: "先确认一下运行位置",
    loc_installer: "您发现下载的安装程序非常小了吗？这是为了在某些有大小限制的平台上方便传输而设计的，但这也只是一个下载器。目前下载下来的本体在这里：",
    loc_download: "检测到程序是从这个下载文件夹运行的：",
    loc_other: "检测到程序是从这里运行的：",
    loc_advice: "为了方便，我们建议您点击「放置到桌面」，或者手动复制到别的位置，以防误删，谢谢！",
    loc_advice_installer: "为了方便，我们建议您点击「放置到桌面」，或者手动复制到别的位置，以防下次无法打开。",
    loc_open: "打开文件夹",
    loc_desktop: "放置到桌面",
    loc_copied: "已放到桌面：",
    loc_desktop_failed: "放到桌面失败：",
    settings_viewpoint: "3D 模式",
    settings_shader: "打开光影文件夹",
    settings_shader_note: "把光影包 zip 直接放进去，不要解压，游戏里按 Delete 选择",
    settings_approval: "重置模组授权弹窗",
    settings_approval_done: "已删除 {n} 个授权记录，下次启动会重新询问",
    configure: "修改",
    cfg_cancel: "取消",
    zb_flags_failed: "写入 ZB 配置失败，开关已还原",
    zb_fix_order: "自动修正 mod 顺序",
    zb_fix_order_desc: "按依赖重排加载顺序，减少顺序错导致的崩溃",
    zb_fix_cursor: "修复审批弹窗光标",
    zb_fix_cursor_desc: "审批弹窗点不动时打开",
    reinstall: "重新安装",
    adv_title: "高级配置",
    adv_sub: "一般保持默认即可",
    summary_title: "确认配置",
    summary_sub: "将按以下配置安装",
    summary_policy: "模组授权",
    summary_unsigned: "未签名 mod",
    summary_experimental: "实验性补丁",
    summary_memory: "内存",
    summary_debug: "调试模式",
    on: "开",
    off: "关",
    policy_prompt: "默认（逐个确认）",
    policy_allow: "允许所有",
    policy_deny: "拒绝所有",
    adv_unsigned: "允许加载未签名 mod",
    adv_unsigned_desc: "允许加载没有 zbs 签名的第三方 mod",
    adv_experimental: "实验性补丁",
    adv_experimental_desc: "部分 mod 依赖此开关打开",
    vanilla_title: "原版设置",
    vanilla_sub: "游戏本身的内存与调试开关",
    memory_label: "内存（-Xmx）",
    memory_help_btn: "作者建议",
    memory_help_title: "内存怎么填",
    memory_help_body:
      "内存不是越大越好！如果你设置了一个最高很高的内存，游戏启动时会去申请这么大的内存然后发现根本没有，连游戏都无法启动。正确的做法是预估游戏的内存，并且将最大值给定到可能吃的最大的内存，请注意永远不要超过电脑启动游戏前的内存，例如你电脑内存 16G、启动游戏前就占了 6GB，就不要给游戏分配超过 10GB 最大值的空间。当游戏中 3D 变成 2D、光影等突然失效时，说明你炸内存了。",
    memory_help_ok: "知道了",
    memory_min: "最小",
    memory_max: "最大",
    memory_desc: "3D 模式吃内存",
    memory_auto: "自动",
    cfg_title: "启动参数",
    cfg_policy: "模组授权",
    cfg_default: "默认",
    cfg_default_desc: "每个 mod 都需要手动同意后才能加载",
    cfg_allow: "允许所有（建议）",
    cfg_allow_desc: "不询问，加载所有 mod（当默认配置弹窗遇到问题如无法点击等请切换到此配置）",
    cfg_deny: "拒绝所有",
    cfg_deny_desc: "不会加载任何 mod，相当于 ZB 白装了，不推荐",
    cfg_debug: "调试模式",
    cfg_debug_desc: "正常不要开启",
    next_step: "下一步",
    zb_not_ready: "ZB 文件未就绪，请检查网络后重试",
    install_failed: "安装失败，请重试",
    dbg_netoff: "模拟断网",
    settings: "设置",
    src_oss: "阿里云 OSS（北京）",
    src_ghfast: "ghfast.top",
    src_vps: "自建镜像",
    src_ghproxy: "gh-proxy.com",
    src_raw: "github raw",
    src_custom: "自定义源",
    settings_sources: "下载源",
    settings_first: "首选",
    settings_local: "本地文件",
    settings_pick: "选择",
    settings_picked: "已选择",
    settings_apply: "导入到游戏目录",
    settings_applying: "导入中…",
    scan_searching: "正在寻找 Project Zomboid…",
    scan_stuck: "搜索超过 3 秒，可能卡住了",
    scan_notfound: "未找到 Project Zomboid",
    download_failed: "ZombieBuddy 下载失败",
    download_failed_hint: "已尝试所有下载源",
    zb_checking: "检查更新…",
    zb_downloading: "下载中",
    zb_ready: "就绪",
    zb_failed: "获取失败",
    zb_deleting: "删除中…",
    zb_redownloading: "重新下载…",
    zb_redownload_failed: "重下失败",
  },
  "zh-TW": {
    welcome: "歡迎使用 ZombieBuddy_PRO",
    subtitle: "請選擇您偏好的語言，隨時可以在設定中更改",
    oss_title: "使用的開源專案",
    oss_subtitle: "點擊任意一項開啟專案主頁",
    oss_providers: "使用的服務商",
    ver_label: "遊戲版本",
    ver_b41: "您正在使用 B41。該版本已於 2026-12-08 停止提供，Steam 會把玩家升級到 B42。未更新的話仍可正常安裝並使用 ZB。",
    install_title: "注入位置",
    target_json_desc: "Steam 點「開始遊戲」時生效 · 遊戲更新會覆蓋",
    target_bat_desc: "雙擊 bat 啟動時生效 · 更新不會覆蓋",
    target_steam_desc: "從 Steam 客戶端啟動時生效 · 需先關閉 Steam",
    install_start: "開始安裝",
    restore: "還原",
    installing: "安裝中…",
    restoring: "還原中…",
    back: "上一步",
    oss_close: "關閉",
    steam_missing: "未偵測到 Steam",
    steam_running_hint: "Steam 正在執行，結束後才能寫入",
    steam_never_launched: "請先用 Steam 啟動一次遊戲",
    installed: "已安裝",
    continue: "繼續",
    manual: "手動指定路徑",
    dialog_title: "選擇 Steam 目錄或 Project Zomboid 目錄",
    dbg_source: "來源",
    dbg_scan: "掃描",
    dbg_rescan: "重新搜尋",
    dbg_delete: "刪除並重下",
    dbg_version: "版本",
    dbg_version_auto: "自動",
    about: "關於",
    update_downloading: "更新中",
    update_downloading_short: "下載中",
    update_done: "已下載",
    update_ready: "下次啟動生效",
    updating: "正在更新新版本…",
    free_before: "本軟體免費且已在",
    free_and: "和",
    free_after: "開源。如果您是付費得到此軟體，請立刻退款並給差評。",
    change_lang: "語言",
    link_douyin: "抖音",
    link_rainyun: "雨雲",
    loc_title: "先確認一下執行位置",
    loc_installer: "您發現下載的安裝程式非常小了嗎？這是為了在某些有大小限制的平台上方便傳輸而設計的，但這也只是一個下載器。目前下載下來的主程式在這裡：",
    loc_download: "偵測到程式是從這個下載資料夾執行的：",
    loc_other: "偵測到程式是從這裡執行的：",
    loc_advice: "為了方便，我們建議您點擊「放置到桌面」，或者手動複製到別的位置，以防誤刪，謝謝！",
    loc_advice_installer: "為了方便，我們建議您點擊「放置到桌面」，或者手動複製到別的位置，以防下次無法開啟。",
    loc_open: "開啟資料夾",
    loc_desktop: "放置到桌面",
    loc_copied: "已放到桌面：",
    loc_desktop_failed: "放到桌面失敗：",
    settings_viewpoint: "3D 模式",
    settings_shader: "開啟光影資料夾",
    settings_shader_note: "把光影包 zip 直接放進去，不要解壓，遊戲裡按 Delete 選擇",
    settings_approval: "重設模組授權彈窗",
    settings_approval_done: "已刪除 {n} 個授權記錄，下次啟動會重新詢問",
    configure: "修改",
    cfg_cancel: "取消",
    zb_flags_failed: "寫入 ZB 設定失敗，開關已還原",
    zb_fix_order: "自動修正 mod 順序",
    zb_fix_order_desc: "按依賴重排載入順序，減少順序錯導致的崩潰",
    zb_fix_cursor: "修復審批彈窗游標",
    zb_fix_cursor_desc: "審批彈窗點不動時打開",
    reinstall: "重新安裝",
    adv_title: "進階設定",
    adv_sub: "一般保持預設即可",
    summary_title: "確認設定",
    summary_sub: "將按以下設定安裝",
    summary_policy: "模組授權",
    summary_unsigned: "未簽名 mod",
    summary_experimental: "實驗性補丁",
    summary_memory: "記憶體",
    summary_debug: "除錯模式",
    on: "開",
    off: "關",
    policy_prompt: "預設（逐個確認）",
    policy_allow: "允許全部",
    policy_deny: "拒絕全部",
    adv_unsigned: "允許載入未簽名 mod",
    adv_unsigned_desc: "允許載入沒有 zbs 簽名的第三方 mod",
    adv_experimental: "實驗性補丁",
    adv_experimental_desc: "部分 mod 依賴此開關開啟",
    vanilla_title: "原版設定",
    vanilla_sub: "遊戲本身的記憶體與除錯開關",
    memory_label: "記憶體（-Xmx）",
    memory_help_btn: "作者建議",
    memory_help_title: "記憶體怎麼填",
    memory_help_body:
      "記憶體不是越大越好！如果你設定了一個最高很高的記憶體，遊戲啟動時會去申請這麼大的記憶體然後發現根本沒有，連遊戲都無法啟動。正確的做法是預估遊戲的記憶體，並且將最大值給定到可能吃的最大的記憶體，請注意永遠不要超過電腦啟動遊戲前的記憶體，例如你電腦記憶體 16G、啟動遊戲前就佔了 6GB，就不要給遊戲分配超過 10GB 最大值的空間。當遊戲中 3D 變成 2D、光影等突然失效時，說明你炸記憶體了。",
    memory_help_ok: "知道了",
    memory_min: "最小",
    memory_max: "最大",
    memory_desc: "3D 模式吃記憶體",
    memory_auto: "自動",
    cfg_title: "啟動參數",
    cfg_policy: "模組授權",
    cfg_default: "預設",
    cfg_default_desc: "每個 mod 都需要手動同意後才能載入",
    cfg_allow: "允許全部（建議）",
    cfg_allow_desc: "不詢問，載入所有 mod（當預設設定彈窗遇到問題如無法點擊等請切換到此設定）",
    cfg_deny: "拒絕全部",
    cfg_deny_desc: "不會載入任何 mod，相當於 ZB 白裝了，不推薦",
    cfg_debug: "除錯模式",
    cfg_debug_desc: "正常不要開啟",
    next_step: "下一步",
    zb_not_ready: "ZB 檔案未就緒，請檢查網路後重試",
    install_failed: "安裝失敗，請重試",
    dbg_netoff: "模擬斷網",
    settings: "設定",
    src_oss: "阿里雲 OSS（北京）",
    src_ghfast: "ghfast.top",
    src_vps: "自建鏡像",
    src_ghproxy: "gh-proxy.com",
    src_raw: "github raw",
    src_custom: "自訂源",
    settings_sources: "下載來源",
    settings_first: "首選",
    settings_local: "本地檔案",
    settings_pick: "選擇",
    settings_picked: "已選擇",
    settings_apply: "匯入到遊戲目錄",
    settings_applying: "匯入中…",
    scan_searching: "正在尋找 Project Zomboid…",
    scan_stuck: "搜尋超過 3 秒，可能卡住了",
    scan_notfound: "未找到 Project Zomboid",
    download_failed: "ZombieBuddy 下載失敗",
    download_failed_hint: "已嘗試所有下載來源",
    zb_checking: "檢查更新…",
    zb_downloading: "下載中",
    zb_ready: "就緒",
    zb_failed: "取得失敗",
    zb_deleting: "刪除中…",
    zb_redownloading: "重新下載…",
    zb_redownload_failed: "重新下載失敗",
  },
  en: {
    welcome: "Welcome to ZombieBuddy_PRO",
    subtitle: "Pick your language. You can change it later in Settings.",
    oss_title: "Open source projects",
    oss_subtitle: "Click any item to open its homepage",
    oss_providers: "Providers",
    ver_label: "Game version",
    ver_b41: "You are on B41. That build was retired on 2026-12-08 and Steam upgrades players to B42. If you have not updated, ZB still installs and works.",
    install_title: "Injection points",
    target_json_desc: "Applies when Steam launches the game · overwritten by updates",
    target_bat_desc: "Applies when starting via the .bat file · survives updates",
    target_steam_desc: "Applies when launching from the Steam client · close Steam first",
    install_start: "Install",
    restore: "Restore",
    installing: "Installing…",
    restoring: "Restoring…",
    back: "Back",
    oss_close: "Close",
    steam_missing: "Steam not detected",
    steam_running_hint: "Steam is running — close it before patching",
    steam_never_launched: "Launch the game once through Steam first",
    installed: "Installed",
    continue: "Continue",
    manual: "Set path manually",
    dialog_title: "Select the Steam or Project Zomboid folder",
    dbg_source: "Source",
    dbg_scan: "Scan",
    dbg_rescan: "Rescan",
    dbg_delete: "Delete & re-download",
    dbg_version: "Version",
    dbg_version_auto: "Auto",
    about: "About",
    update_downloading: "Updating",
    update_downloading_short: "Downloading",
    update_done: "Downloaded",
    update_ready: "Applies on next launch",
    updating: "Updating to a new version…",
    free_before: "This software is free and open source on",
    free_and: "and",
    free_after: "If you paid for it, get a refund and leave a bad review.",
    change_lang: "Language",
    link_douyin: "CN TK",
    link_rainyun: "rainyun",
    loc_title: "Where is this running from?",
    loc_installer: "The installer you downloaded is very small on purpose: some platforms limit attachment size. It is only a downloader. The real client is here:",
    loc_download: "This copy is running from your Downloads folder:",
    loc_other: "This copy is running from here:",
    loc_advice: "We suggest clicking Place on desktop, or copying the file somewhere else, so it cannot be deleted by accident.",
    loc_advice_installer: "We suggest clicking Place on desktop, or copying the file somewhere else, so you can open it again later.",
    loc_open: "Open folder",
    loc_desktop: "Place on desktop",
    loc_copied: "Copied to desktop: ",
    loc_desktop_failed: "Could not copy to desktop: ",
    settings_viewpoint: "3D mode",
    settings_shader: "Open shaderpack folder",
    settings_shader_note: "Drop shaderpack zips in directly, without unzipping. Pick one in game with Delete",
    settings_approval: "Reset mod approval",
    settings_approval_done: "Cleared {n} approval record(s); the dialog will ask again next launch",
    configure: "Modify",
    cfg_cancel: "Cancel",
    zb_flags_failed: "Could not write the ZombieBuddy config; switches reverted",
    zb_fix_order: "Auto-fix mod order",
    zb_fix_order_desc: "Reorders mods by dependency to avoid load-order crashes",
    zb_fix_cursor: "Fix approval dialog cursor",
    zb_fix_cursor_desc: "Turn on if the approval dialog does not respond",
    reinstall: "Reinstall",
    adv_title: "Advanced",
    adv_sub: "Leave these at their defaults unless told otherwise",
    summary_title: "Review",
    summary_sub: "Install with these settings",
    summary_policy: "Mod approval",
    summary_unsigned: "Unsigned mods",
    summary_experimental: "Experimental patches",
    summary_memory: "Memory",
    summary_debug: "Debug mode",
    on: "On",
    off: "Off",
    policy_prompt: "Default (approve each)",
    policy_allow: "Allow all",
    policy_deny: "Deny all",
    adv_unsigned: "Allow unsigned mods",
    adv_unsigned_desc: "Load third-party mods without a zbs signature",
    adv_experimental: "Experimental patches",
    adv_experimental_desc: "Some mods need this switch",
    vanilla_title: "Game settings",
    vanilla_sub: "Memory and debug switch for the game itself",
    memory_label: "Memory (-Xmx)",
    memory_help_btn: "Author's advice",
    memory_help_title: "How to pick a size",
    memory_help_body:
      "Bigger is not better. If you set the maximum very high, the game asks for that much memory at launch, the machine does not have it, and the game fails to start. Estimate what the game needs instead and cap the maximum at that: never more than the memory left before you launch the game. For example, with 16 GB total and 6 GB already in use, do not give the game more than 10 GB. If 3D collapses into 2D or the lighting suddenly stops working in game, you have run out of memory.",
    memory_help_ok: "Got it",
    memory_min: "Min",
    memory_max: "Max",
    memory_desc: "3D mode is memory hungry",
    memory_auto: "Auto",
    cfg_title: "Launch options",
    cfg_policy: "Mod approval",
    cfg_default: "Default",
    cfg_default_desc: "Every mod must be approved by hand before it loads",
    cfg_allow: "Allow all (recommended)",
    cfg_allow_desc: "No prompts, load every mod (switch to this if the default dialog cannot be clicked)",
    cfg_deny: "Deny all",
    cfg_deny_desc: "Loads nothing — ZombieBuddy would be pointless; not recommended",
    cfg_debug: "Debug mode",
    cfg_debug_desc: "Leave off for normal play",
    next_step: "Next",
    zb_not_ready: "ZB files are not ready. Check your connection and retry.",
    install_failed: "Install failed. Please retry.",
    dbg_netoff: "Fake offline",
    settings: "Settings",
    src_oss: "Alibaba Cloud OSS (Beijing)",
    src_ghfast: "ghfast.top",
    src_vps: "Self-hosted mirror",
    src_ghproxy: "gh-proxy.com",
    src_raw: "github raw",
    src_custom: "Custom source",
    settings_sources: "Download sources",
    settings_first: "First",
    settings_local: "Local files",
    settings_pick: "Choose",
    settings_picked: "Selected",
    settings_apply: "Copy into game folder",
    settings_applying: "Copying…",
    scan_searching: "Looking for Project Zomboid…",
    scan_stuck: "Search has run for over 3 seconds, it may be stuck",
    scan_notfound: "Project Zomboid not found",
    download_failed: "ZombieBuddy download failed",
    download_failed_hint: "All download sources were tried",
    zb_checking: "Checking for updates…",
    zb_downloading: "Downloading",
    zb_ready: "Ready",
    zb_failed: "Fetch failed",
    zb_deleting: "Deleting…",
    zb_redownloading: "Re-downloading…",
    zb_redownload_failed: "Re-download failed",
  },
};

function detectLang(): Lang {
  const saved = localStorage.getItem("zb.lang");
  if (saved === "zh-CN" || saved === "zh-TW" || saved === "en") return saved;
  const nav = (navigator.language || "en").toLowerCase();
  if (nav.startsWith("zh")) {
    return /(tw|hk|mo|hant)/.test(nav) ? "zh-TW" : "zh-CN";
  }
  return "en";
}

let currentLang: Lang = detectLang();

function t(key: string): string {
  // var + guard: during module evaluation some early caller may still hit
  // this before I18N is assigned; degrade to the raw key instead of throwing.
  const table = I18N;
  if (!table) return key;
  return table[currentLang]?.[key] ?? table["zh-CN"]?.[key] ?? key;
}

function applyLang(lang: Lang) {
  currentLang = lang;
  localStorage.setItem("zb.lang", lang);
  document.documentElement.lang = lang;

  for (const node of document.querySelectorAll<HTMLElement>("[data-i18n]")) {
    const key = node.dataset.i18n;
    if (key) node.textContent = t(key);
  }
  for (const option of document.querySelectorAll<HTMLElement>(".lang-option")) {
    const selected = option.dataset.lang === lang;
    option.classList.toggle("selected", selected);
    option.setAttribute("aria-checked", selected ? "true" : "false");
  }

  renderStatusLine();
  renderZb();
  renderSourceList(); // source names follow the language too
  syncOssLabel();
  updateInstallButton(); // its label and the danger state are dynamic

  const raccoon = el<HTMLImageElement>("raccoon-img");
  if (raccoon) {
    const images: Record<Lang, string> = {
      "zh-CN": "/raccoon/zh-cn.png",
      "zh-TW": "/raccoon/zh-tw.jpg",
      en: "/raccoon/en.jpg",
    };
    raccoon.src = images[lang];
  }
}

const appWindow = getCurrentWindow();

/**
 * Riot-style boot sequence: the head drops in huge and invisible, settles,
 * glides left, and only after it lands does the wordmark appear on the right —
 * first line the instant it lands, second line 200ms later, each one snapping
 * in with no transition. The window stays transparent the whole time.
 *
 * SPEED > 1 stretches every beat so the sequence can be inspected frame by
 * frame (debug knob).
 */
const SPLASH_SPEED = 1;

// Beat lengths, ms at 1x.
const DROP_MS = 640;
const PAN_DELAY_MS = 640;
const PAN_MS = 720;
const PAN_END_MS = PAN_DELAY_MS + PAN_MS; // 1360
const LINE1_MS = PAN_END_MS; // first line snaps in the moment the pan ends
const LINE2_MS = LINE1_MS + 200; // second line 200ms later
const HOLD_END_MS = 2400; // begin hand-off into the main surface
// hand-off: the lockup starts sliding left, the panel follows 0.3s later
const HERO_SHIFT_DELAY_MS = 150;
const WIZARD_DELAY_MS = 300;

let splashToken = 0;

interface SplashNodes {
  splash: HTMLElement;
  lockup: HTMLElement;
  icon: HTMLImageElement;
  wordmark: HTMLElement;
  line1: HTMLElement;
  line2: HTMLElement;
}

/**
 * Rebuild the splash subtree from a clean clone. Replaying after the window has
 * been dragged around can leave paused WAAPI animations attached to the old
 * nodes; replacing them guarantees a clean start (no in-place jitter).
 */
function rebuildSplash(): SplashNodes | null {
  const old = document.getElementById("splash");
  if (!old) return null;
  const fresh = old.cloneNode(true) as HTMLElement;
  fresh.hidden = false;
  old.replaceWith(fresh);
  return {
    splash: fresh,
    lockup: fresh.querySelector<HTMLElement>("#splash-lockup")!,
    icon: fresh.querySelector<HTMLImageElement>("#splash-icon")!,
    wordmark: fresh.querySelector<HTMLElement>("#splash-wordmark")!,
    line1: fresh.querySelector<HTMLElement>("#word-line-1")!,
    line2: fresh.querySelector<HTMLElement>("#word-line-2")!,
  };
}

async function playSplash(): Promise<void> {
  const token = ++splashToken;
  const app = document.getElementById("app");
  const nodes = rebuildSplash();
  if (!app || !nodes) return;

  const { splash, lockup, icon, wordmark, line1, line2 } = nodes;
  const S = SPLASH_SPEED;

  // cloneNode copies inline styles from the previous run
  lockup.style.transform = "";
  line1.style.opacity = "";
  line2.style.opacity = "";
  document.querySelector(".hero")?.classList.remove("shift-left");
  el("wizard")?.classList.remove("show");
  const wizardReset = el("wizard");
  if (wizardReset) wizardReset.style.opacity = "";
  heroReady = false;
  applyStartPage();
  resetCredits();
  resetBrandSpin();

  if (window.matchMedia("(prefers-reduced-motion: reduce)").matches) {
    heroReady = true;
    splash.hidden = true;
    setAppVisible(true);
    paintGameVersion();
    return;
  }

  setAppVisible(false);
  app.style.backgroundColor = "";
  for (const el of [app, document.getElementById("titlebar")]) {
    if (!el) continue;
    for (const animation of el.getAnimations()) animation.cancel();
    el.style.opacity = "";
  }

  // Land on a decoded bitmap, never on an empty image box.
  try {
    await icon.decode();
  } catch {
    // not fatal: the cached bitmap is still usable
  }
  // Measure the wordmark only after the web font is ready, otherwise the
  // offset is computed from the fallback metrics and the lockup lands off-center.
  try {
    await document.fonts.ready;
  } catch {
    // keep going with fallback metrics
  }
  if (token !== splashToken) return;

  // Shift the lockup right so the icon starts dead center; the pan then lands
  // icon + wordmark as one centered group.
  const gap = Number.parseFloat(getComputedStyle(lockup).columnGap) || 31;
  const offset = (wordmark.offsetWidth + gap) / 2;
  lockup.style.transform = `translateX(${offset}px)`;

  // 1) drop: huge + invisible -> settled + visible, small overshoot.
  // Every keyframe carries opacity: a missing value falls back to the CSS
  // opacity (0) and would fade the icon back out at the end.
  icon.animate(
    [
      { transform: "translateY(-8%) scale(4.4)", opacity: 0 },
      { transform: "translateY(0) scale(0.965)", opacity: 1, offset: 0.72 },
      { transform: "translateY(0) scale(1)", opacity: 1, offset: 1 },
    ],
    { duration: DROP_MS * S, easing: "cubic-bezier(0.16, 1, 0.3, 1)", fill: "forwards" },
  );

  // 2) glide left; the right side stays empty until the icon has landed
  lockup.animate([{ transform: `translateX(${offset}px)` }, { transform: "translateX(0px)" }], {
    duration: PAN_MS * S,
    delay: PAN_DELAY_MS * S,
    easing: "cubic-bezier(0.05, 0.7, 0.1, 1)",
    fill: "forwards",
  });

  // 3) instant reveals: first line the moment the pan ends, second 200ms later
  window.setTimeout(() => {
    if (token === splashToken) line1.style.opacity = "1";
  }, LINE1_MS * S);
  window.setTimeout(() => {
    if (token === splashToken) line2.style.opacity = "1";
  }, LINE2_MS * S);

  // 4) the main surface takes over the exact same lockup box in the same
  //    frame, so the splash can be hidden instantly — the wordmark never
  //    fades. Only the white sheet and the title bar fade in.
  await new Promise<void>((resolve) => {
    window.setTimeout(
      () => {
        if (token !== splashToken) {
          resolve();
          return;
        }
        setAppVisible(true);
        splash.hidden = true;
        appShownAt = performance.now();
        window.setTimeout(updateManualButton, 3100);

        // the panel must never show up before the lockup has moved out of the
        // way: hold it invisible for one beat, then let it enter
        const wizard = el("wizard");
        if (wizard) {
          wizard.style.opacity = "0";
          window.setTimeout(
            () => {
              if (token !== splashToken) return;
              wizard.style.opacity = "";
              wizard.classList.add("show");
              // one-shot entrance so the panel can never stay invisible
              wizard.animate(
                [
                  { opacity: 0, transform: "translateY(-50%) translateX(16px)" },
                  { opacity: 1, transform: "translateY(-50%)" },
                ],
                { duration: 520, easing: "cubic-bezier(0.05, 0.7, 0.1, 1)", fill: "none" },
              );
            },
            WIZARD_DELAY_MS * S,
          );
        }

        // glide the lockup left once the white surface is visible
        window.setTimeout(() => {
          document.querySelector(".hero")?.classList.add("shift-left");
        }, HERO_SHIFT_DELAY_MS * S);

        // the sheet fades in on the container itself: animating an opaque layer
        // could be left transparent by an interrupted fade and leak the desktop
        const sheet = getComputedStyle(app).backgroundColor;
        app.style.backgroundColor = "rgba(0, 0, 0, 0)";
        const sheetFade = app.animate(
          [{ backgroundColor: "rgba(0, 0, 0, 0)" }, { backgroundColor: sheet }],
          { duration: 340 * S, easing: "cubic-bezier(0.2, 0, 0, 1)", fill: "forwards" },
        );

        // belt and braces: if the fade animation is interrupted, force opaque
        window.setTimeout(() => {
          app.style.backgroundColor = "";
          sheetFade.cancel();
        }, 420);

        const layers = [document.getElementById("titlebar")];
        const fades = layers
          .filter((el): el is HTMLElement => el !== null)
          .map((el) =>
            el.animate([{ opacity: 0 }, { opacity: 1 }], {
              duration: 340 * S,
              easing: "cubic-bezier(0.2, 0, 0, 1)",
              fill: "none",
            }),
          );
        Promise.all(fades.map((animation) => animation.finished.catch(() => {}))).then(() => {
          resolve();
          // start the credits only after the lockup has finished sliding left
          window.setTimeout(() => {
            if (token === splashToken) playCredits();
          }, 420);
        });
      },
      HOLD_END_MS * S,
    );
  });
}

let splashReplaying = false;

async function replaySplash() {
  if (splashReplaying) return;
  splashReplaying = true;
  try {
    // Reset the credits while the surface is still visible: once it is
    // display:none the finished fill:both animations are invisible to
    // getAnimations() and would flash back complete on the next hand-off.
    resetCredits();
    // Hide the main surface first, otherwise the credit line flashes while the
    // window is being re-centred.
    setAppVisible(false);
    // Replay always happens from the centre of the screen: un-maximize if
    // needed, then re-centre the window before the lockup starts.
    try {
      if (await appWindow.isMaximized()) await appWindow.unmaximize();
    } catch {
      // not fatal
    }
    try {
      await appWindow.center();
    } catch {
      // not fatal
    }
    await new Promise((resolve) => window.setTimeout(resolve, 30));
    await playSplash();
  } finally {
    splashReplaying = false;
  }
}

// ---------------------------------------------------------------------------
// author credits
// ---------------------------------------------------------------------------

const CREDIT_ENTER_EASING = "cubic-bezier(0.05, 0.7, 0.1, 1)"; // M3 emphasized-decelerate
const CREDIT_BOUNCE_EASING = "cubic-bezier(0.34, 1.56, 0.64, 1)"; // back-out

/** Split author names into single-letter spans (once, at boot). */
function splitAuthors() {
  for (const word of document.querySelectorAll<HTMLElement>("#credits .is-author")) {
    if (word.dataset.split === "1") continue;
    const text = word.textContent ?? "";
    word.textContent = "";
    for (const ch of text) {
      const span = document.createElement("span");
      span.className = "credit-char";
      span.textContent = ch;
      word.appendChild(span);
    }
    word.dataset.split = "1";
  }
}

function resetCredits() {
  const container = document.getElementById("credits");
  if (container) container.style.opacity = "";
  for (const word of document.querySelectorAll<HTMLElement>("#credits .credit-word")) {
    for (const animation of word.getAnimations()) animation.cancel();
    // `display:none` hides WAAPI animations from getAnimations(), so cancel()
    // can miss the finished fill:both ones. Pin opacity with an inline style
    // as the reliable fallback — the next playCredits() animation overrides it.
    word.style.opacity = "0";
    word.style.color = "";
    word.style.transform = "";
  }
  for (const ch of document.querySelectorAll<HTMLElement>("#credits .credit-char")) {
    for (const animation of ch.getAnimations()) animation.cancel();
    ch.style.color = "";
    ch.style.transform = "";
  }
}

/**
 * "By Shinato & zed-0xff" — each word drops in from a large scale, then every
 * letter of the two author names bounces and turns green, one after another.
 */
function playCredits() {
  const container = document.getElementById("credits");
  if (container) container.style.opacity = "1";
  const words = Array.from(document.querySelectorAll<HTMLElement>("#credits .credit-word"));
  if (words.length === 0) return;

  const ENTER_STEP = 120;
  const ENTER_MS = 420;
  const CHAR_STEP = 42;
  const text = getComputedStyle(document.documentElement);

  words.forEach((word, index) => {
    word.animate(
      [
        { opacity: 0, transform: "scale(2.1)" },
        { opacity: 1, transform: "scale(1)" },
      ],
      {
        duration: ENTER_MS,
        delay: index * ENTER_STEP,
        easing: CREDIT_ENTER_EASING,
        fill: "both",
      },
    );
  });

  // the version chip appears only after the last of these has come to rest
  const longest = Math.max(
    0,
    ...words.map((word) => word.querySelectorAll(".credit-char").length),
  );
  const settled =
    (words.length - 1) * ENTER_STEP + ENTER_MS + 80 + Math.max(0, longest - 1) * CHAR_STEP + 320;
  window.setTimeout(() => {
    heroReady = true;
    paintGameVersion();
  }, settled + 60);

  const muted = text.getPropertyValue("--ink-dim").trim() || "#6b7078";
  const green = text.getPropertyValue("--green").trim() || "#2f8f3c";

  // Each author name lights up letter by letter as soon as *that* word has
  // landed — it does not wait for "&" or the other name to finish entering.
  words.forEach((word, wordIndex) => {
    if (!word.classList.contains("is-author")) return;
    const wordEnd = wordIndex * ENTER_STEP + ENTER_MS;
    const chars = Array.from(word.querySelectorAll<HTMLElement>(".credit-char"));
    chars.forEach((ch, index) => {
      ch.animate(
        [
          { color: muted, transform: "translateY(0)" },
          { color: green, transform: "translateY(-3.5px)", offset: 0.4 },
          { color: green, transform: "translateY(0)" },
        ],
        {
          duration: 320,
          delay: wordEnd + 80 + index * CHAR_STEP,
          easing: CREDIT_BOUNCE_EASING,
          fill: "both",
        },
      );
    });
  });
}

// ---------------------------------------------------------------------------
// brand easter egg: click the lockup, the head spins one full turn
// ---------------------------------------------------------------------------

let brandSpin = 0;

/** One full turn of the zombie head. Cheap enough to run on every click. */
function spinBrand() {
  const icon = document.querySelector<HTMLImageElement>(".brand-icon");
  if (!icon) return;
  brandSpin += 360;
  icon.style.transform = `rotate(${brandSpin}deg)`;
}

function bindBrandSpin() {
  const brand = document.getElementById("brand-lockup");
  if (brand) brand.addEventListener("click", spinBrand);
  // Every button press turns the head: next/back/about/language/install and
  // the rest, so the UI answers with one consistent motion.
  document.addEventListener("click", (event) => {
    const target = event.target as HTMLElement | null;
    if (target?.closest("button")) spinBrand();
  });
}

function resetBrandSpin() {
  brandSpin = 0;
  const icon = document.querySelector<HTMLImageElement>(".brand-icon");
  if (icon) icon.style.transform = "";
}

// ---------------------------------------------------------------------------
// silent background work: library scan + ZombieBuddy sync
// ---------------------------------------------------------------------------

const GH_RELEASE_MANIFEST =
  "https://github.com/wu-bao/ZombieBuddy_PRO/releases/download/zb-latest/update.json";

/** Primary source: public-read OSS bucket (oss-cn-beijing). */
const OSS_MANIFEST = "https://zbbin-launcher.oss-cn-beijing.aliyuncs.com/update-oss.json";

/** Tried in order; first working manifest wins. `id` is the stable key that
 *  user preferences are stored against; the shown name follows the language.
 *  The VPS mirror was dropped on purpose: its uplink is too small for mod
 *  binaries, so every download goes through OSS or a GitHub mirror. */
const MANIFEST_SOURCES: { id: string; name: string; url: string; proxy: string | null }[] = [
  { id: "oss", name: "src_oss", url: OSS_MANIFEST, proxy: null },
  { id: "ghfast", name: "src_ghfast", url: GH_RELEASE_MANIFEST, proxy: "https://ghfast.top" },
  { id: "ghproxy", name: "src_ghproxy", url: GH_RELEASE_MANIFEST, proxy: "https://gh-proxy.com" },
  {
    id: "raw",
    name: "src_raw",
    url: "https://raw.githubusercontent.com/wu-bao/ZombieBuddy_PRO/zb-bin/update.json",
    proxy: null,
  },
];

/** Preferences saved before the names became localised used the bare label. */
/** A user-supplied manifest URL, stored on its own and served first. */
const CUSTOM_SOURCE_KEY = "zb.source.custom";

function customSource(): (typeof MANIFEST_SOURCES)[number] | null {
  try {
    const raw = localStorage.getItem(CUSTOM_SOURCE_KEY);
    if (!raw) return null;
    const parsed = JSON.parse(raw) as { url?: unknown };
    if (typeof parsed.url !== "string" || !/^https?:\/\//.test(parsed.url)) return null;
    return { id: "custom", name: "src_custom", url: parsed.url, proxy: null };
  } catch {
    return null;
  }
}

function allSources(): (typeof MANIFEST_SOURCES)[number][] {
  const custom = customSource();
  return custom ? [custom, ...MANIFEST_SOURCES] : MANIFEST_SOURCES;
}

const LEGACY_SOURCE_IDS: Record<string, string> = {
  "阿里云 OSS": "oss",
  "阿里雲 OSS": "oss",
  ghfast: "ghfast",
  "ghfast.top": "ghfast",
  自建镜像: "vps",
  自建鏡像: "vps",
  "gh-proxy.com": "ghproxy",
  "github raw": "raw",
};
interface DetectResultLite {
  pz_path: string | null;
  manual: boolean;
  steam_path: string | null;
  files_installed: string[];
  json_patched: boolean;
  bat_patched: boolean;
  steam_patched: boolean;
  steam_running: boolean;
  steam_config_found: boolean;
  steam_launch_options: string | null;
  agent: string | null;
  game_version: string | null;
  errors: string[];
}

interface ZbProgress {
  file: string;
  received: number;
  total: number | null;
}

const progressMap = new Map<string, { received: number; total: number }>();
let zbPct = 0;
/** Downloads that finish inside this window never paint a progress bar. */
const DL_UI_DELAY_MS = 1000;
let zbStartedAt = 0;

// ---------------------------------------------------------------------------
// status line under the credits
// ---------------------------------------------------------------------------

type ScanPhase = "scanning" | "found" | "notfound";

let scanPhase: ScanPhase = "scanning";
let scanStuck = false;
let scanTimer: number | undefined;
let downloadFailed = false;
let appShownAt = 0;
let lastDetect: DetectResultLite | null = null;
/** Runs after every detect result lands; the install page reuses the stored
 *  options here so a late detection still wins over the defaults. */
const afterDetect: Array<() => void> = [];
function updateManualButton() {
  const toggle = el("btn-manual-toggle");
  const app = document.getElementById("app");
  if (!toggle) return;
  if (!app || app.hidden) {
    toggle.hidden = true;
    return;
  }
  const visibleFor = performance.now() - appShownAt;
  const needsManual = scanPhase === "notfound" || scanStuck;
  toggle.hidden = !(visibleFor >= 3000 && needsManual);
}

/** A wedged IPC command must never leave the UI in a spinner forever. */
function withTimeout<T>(promise: Promise<T>, ms: number, label: string): Promise<T> {
  return Promise.race([
    promise,
    new Promise<T>((_, reject) => {
      window.setTimeout(() => reject(new Error(`${label} timed out after ${ms} ms`)), ms);
    }),
  ]);
}

function el<T extends HTMLElement = HTMLElement>(id: string): T | null {
  return document.getElementById(id) as T | null;
}

/** Show/hide the main surface, also clearing the inline FOUC guard. */
function setAppVisible(visible: boolean) {
  const app = document.getElementById("app");
  if (!app) return;
  app.hidden = !visible;
  app.style.display = visible ? "flex" : "none";
}

function renderStatusLine() {
  const area = el("status-area");
  const dot = el("status-dot");
  const text = el("status-text");
  const hint = el("status-hint");
  const barWrap = el("status-bar-wrap");
  if (!area || !dot || !text || !hint || !barWrap) return;

  dot.className = "status-dot";
  barWrap.hidden = true;

  const zbBusy =
    zbState?.kind === "checking" ||
    zbState?.kind === "downloading" ||
    zbState?.kind === "deleting" ||
    zbState?.kind === "redownloading";

  // Healthy path (game found, ZB synced): stay completely invisible.
  if (scanPhase === "found" && !downloadFailed && !zbBusy) {
    area.hidden = true;
    updateManualButton();
    return;
  }

  // A CDN download can finish before a bar could even be drawn; showing one for
  // 80ms reads as a glitch, so nothing is painted inside the first second.
  if (zbBusy && !downloadFailed && zbStartedAt > 0 && performance.now() - zbStartedAt < DL_UI_DELAY_MS) {
    area.hidden = true;
    updateManualButton();
    return;
  }

  area.hidden = false;

  if (zbBusy && !downloadFailed && zbState) {
    const kind = zbState.kind;
    const label =
      kind === "downloading"
        ? `${t("zb_downloading")} ${Math.round(zbPct)}%`
        : t(
            kind === "checking" ? "zb_checking" : kind === "deleting" ? "zb_deleting" : "zb_redownloading",
          );
    text.textContent = label;
    dot.classList.add("scanning", "spin");
    hint.hidden = true;
    barWrap.hidden = false;
    renderDownloadRows();
    updateManualButton();
    return;
  }

  if (downloadFailed) {
    text.textContent = t("download_failed");
    dot.classList.add("err");
    hint.textContent = t("download_failed_hint");
    hint.hidden = false;
    updateManualButton();
    return;
  }

  if (scanPhase === "notfound") {
    text.textContent = t("scan_notfound");
    dot.classList.add("err");
    hint.hidden = true;
    updateManualButton();
    return;
  }

  text.textContent = t("scan_searching");
  dot.classList.add("scanning", "spin");
  hint.textContent = t("scan_stuck");
  hint.hidden = !scanStuck;
  updateManualButton();
}

/** Transient message under the status row; forces the row visible. */
function showHint(message: string, ms = 5000) {
  const hint = el("status-hint");
  const area = el("status-area");
  if (!hint) return;
  if (area) area.hidden = false;
  hint.textContent = message;
  hint.hidden = false;
  window.setTimeout(() => {
    hint.hidden = true;
  }, ms);
}

function beginScan() {
  scanPhase = "scanning";
  scanStuck = false;
  renderStatusLine();
  updateManualButton();
  window.clearTimeout(scanTimer);
  scanTimer = window.setTimeout(() => {
    if (scanPhase === "scanning") {
      scanStuck = true;
      renderStatusLine();
      updateManualButton();
    }
  }, 3000);
}

function finishScan(result: DetectResultLite) {
  window.clearTimeout(scanTimer);
  scanStuck = false;
  if (result.pz_path) {
    scanPhase = "found";
  } else {
    scanPhase = "notfound";
  }
  renderGameVersion(result.game_version);
  renderStatusLine();
  updateManualButton();
  // the install page may already be on screen (onboarded launch): its button
  // state depends on this detection result
  if (currentWizardPage() === "wizard-install") renderInstallPage();
  for (const hook of afterDetect) hook();
}

/**
 * Show the installed build. B41 was pulled from Steam on 2026-12-08, so anything
 * on the 41 line gets a notice: it still runs, and ZB still installs into it,
 * but the official branch is gone and Steam will push those players to B42.
 */
function renderGameVersion(version: string | null | undefined) {
  lastGameVersion = version ?? null;
  paintGameVersion();
}

/** Only painted once the author line has settled; before that it stays hidden. */
function paintGameVersion() {
  const block = el("ver-block");
  const chip = el("game-ver");
  const value = el("game-ver-value");
  const banner = el("ver-banner");
  if (!block || !chip || !value || !banner) return;

  if (!heroReady) {
    block.hidden = true;
    return;
  }

  // the debug panel can pin a build to preview the notice without touching the game
  const shown = versionOverride === "auto" ? lastGameVersion : versionOverride;
  if (!shown) {
    block.hidden = true;
    chip.classList.remove("is-retired");
    banner.hidden = true;
    return;
  }

  value.textContent = shown;
  const retired = shown.startsWith("41.");
  chip.classList.toggle("is-retired", retired);
  banner.hidden = !retired;
  block.hidden = false;
}


function setDownloading() {
  // reset per-source so a retry does not mix two files' byte counters
  progressMap.clear();
  for (const slot of ["jar", "dll"] as const) {
    const row = el(`dl-row-${slot}`);
    const fill = el(`dl-fill-${slot}`);
    if (row) {
      row.classList.add("is-done");
      delete row.dataset.settling;
    }
    if (fill) fill.style.width = "0%";
  }
  const pending = el("dl-pending");
  if (pending) pending.classList.remove("is-done");
}

/** One row per file; a finished file disappears instead of inflating a total. */
function renderDownloadRows() {
  for (const [file, item] of progressMap) {
    const slot = file.toLowerCase().includes("jar") ? "jar" : "dll";
    const row = el(`dl-row-${slot}`);
    const fill = el(`dl-fill-${slot}`);
    const name = row?.querySelector<HTMLElement>(".dl-name");
    if (!row || !fill) continue;
    if (name) name.textContent = file;

    const pct = item.total > 0 ? (item.received / item.total) * 100 : 0;
    fill.style.width = `${Math.max(0, Math.min(100, pct))}%`;

    if (pct >= 99.9) {
      // hold the full bar for a beat so completion is visible, then fold it away
      if (row.dataset.settling !== "1") {
        row.dataset.settling = "1";
        window.setTimeout(() => {
          if (row.dataset.settling !== "1") return; // a retry took over
          row.classList.add("is-done");
          delete row.dataset.settling;
        }, 1000);
      }
    } else {
      delete row.dataset.settling;
      row.classList.remove("is-done");
    }
  }

  // until the first byte arrives there is nothing to divide, so show a moving
  // bar instead of an empty track that reads as "nothing is happening"
  const pending = el("dl-pending");
  if (pending) pending.classList.toggle("is-done", progressMap.size > 0);
}



function finishDownload() {
  renderStatusLine();
}

function setScan(ms: number, path: string | null) {
  const el = document.getElementById("dbg-scan");
  if (!el) return;
  el.textContent = ms >= 0 ? `${ms} ms` : "失败";
  el.title = path ?? "";
}

type ZbState =
  | { kind: "checking" }
  | { kind: "downloading"; pct: number }
  | { kind: "ready"; version?: string }
  | { kind: "failed" }
  | { kind: "deleting" }
  | { kind: "redownloading" }
  | { kind: "redownloadFailed" };

let zbState: ZbState | null = null;

function zbReady(): boolean {
  return zbState?.kind === "ready";
}

function setZbState(state: ZbState | null) {
  zbState = state;
  renderZb();
  renderStatusLine();
  // the install button is owned by the download while it runs: hand it back
  if (state?.kind === "ready" || state?.kind === "failed" || state === null) {
    renderInstallPage();
  }
  // a fresh download invalidates any "not ready" warning left on screen
  if (state?.kind === "ready") {
    const hint = el("status-hint");
    if (hint) hint.hidden = true;
  }
}

function renderZb() {
  const node = document.getElementById("dbg-zb");
  if (!node) return;
  if (!zbState) {
    node.textContent = "…";
    return;
  }
  switch (zbState.kind) {
    case "checking":
      node.textContent = t("zb_checking");
      break;
    case "downloading":
      node.textContent = `${t("zb_downloading")} ${Math.round(zbState.pct)}%`;
      break;
    case "ready":
      node.textContent = zbState.version
        ? `${t("zb_ready")} ${zbState.version}`
        : t("zb_ready");
      break;
    case "failed":
      node.textContent = t("zb_failed");
      break;
    case "deleting":
      node.textContent = t("zb_deleting");
      break;
    case "redownloading":
      node.textContent = t("zb_redownloading");
      break;
    case "redownloadFailed":
      node.textContent = t("zb_redownload_failed");
      break;
  }
}

function setSource(label: string) {
  const el = document.getElementById("dbg-source");
  if (el) el.textContent = label;
}

function setFill(pct: number) {
  const el = document.getElementById("dbg-fill");
  if (el) el.style.width = `${Math.max(0, Math.min(100, pct))}%`;
}

async function bindProgress() {
  await listen<ZbProgress>("zb-progress", (event) => {
    // Events are emitted from the blocking download thread and can land after
    // `sync_update` has already resolved; without this guard the last tick
    // repaints a finished download as "downloading 100%" forever.
    if (zbState?.kind === "ready" || zbState?.kind === "failed") return;

    const { file, received, total } = event.payload;
    // Range chunks download on several threads and their events can arrive out
    // of order; keep the monotonic max so the bar never jumps backwards.
    const previous = progressMap.get(file);
    progressMap.set(file, {
      received: Math.max(previous?.received ?? 0, received),
      total: Math.max(previous?.total ?? 0, total ?? 0),
    });

    let got = 0;
    let all = 0;
    for (const item of progressMap.values()) {
      got += item.received;
      all += item.total;
    }
    const pct = all > 0 ? (got / all) * 100 : 0;
    zbPct = pct;
    setFill(pct);
    renderDownloadRows();
    setZbState({ kind: "downloading", pct });
  });
}

let zbTask: Promise<void> | null = null;

/**
 * Download the binaries once. The background check and the install button both
 * call this; the second caller joins the first one instead of starting a
 * parallel download.
 */
function startZbSync(): Promise<void> {
  if (zbTask) return zbTask;

  zbPct = 0;
  zbStartedAt = performance.now();
  setZbState({ kind: "checking" });
  // nothing repaints on its own during a slow connect, so re-check once the
  // suppression window has passed
  window.setTimeout(renderStatusLine, DL_UI_DELAY_MS + 60);
  zbTask = (async () => {
    try {
      const lines = await syncZb();
      downloadFailed = false;
      const version = lines.find((line) => line.startsWith("version: "));
      zbPct = 100;
      setFill(100);
      // hold the finished rows only when the bars were on screen at all
      if (performance.now() - zbStartedAt >= DL_UI_DELAY_MS) {
        await new Promise((resolve) => window.setTimeout(resolve, 1000));
      }
      setZbState({ kind: "ready", version: version?.replace("version: ", "") });
    } catch (error) {
      downloadFailed = true;
      zbPct = 0;
      setFill(0);
      setZbState({ kind: "failed" });
      throw error;
    } finally {
      finishDownload();
      zbTask = null;
    }
  })();
  return zbTask;
}

async function syncZb(): Promise<string[]> {
  let lastError: unknown;
  for (const source of activeSources()) {
    setSource(t(source.name));
    setDownloading();
    try {
      return await invoke<string[]>("sync_update", {
        manifestUrl: source.url,
        proxy: source.proxy,
      });
    } catch (error) {
      lastError = error;
    }
  }
  throw lastError instanceof Error ? lastError : new Error(String(lastError));
}

/**
 * Scan and cloud sync run independently in the background. Neither is a
 * blocking "task": the window is usable immediately and each one just updates
 * its own status line when it finishes.
 */
function runBackgroundWork() {
  beginScan();

  const scanStarted = performance.now();
  void withTimeout(invoke<DetectResultLite>("detect"), 15_000, "detect")
    .then((result) => {
      lastDetect = result;
      setScan(Math.round(performance.now() - scanStarted), result.pz_path);
      finishScan(result);
    })
    .catch(() => {
      scanPhase = "notfound";
      renderStatusLine();
    });

  void startZbSync().catch(() => {});
}

/** Re-run detection (debug panel button). */
async function rescan() {
  beginScan();
  const started = performance.now();
  try {
    const result = await withTimeout(invoke<DetectResultLite>("detect"), 15_000, "detect");
    setScan(Math.round(performance.now() - started), result.pz_path);
    finishScan(result);
  } catch {
    scanPhase = "notfound";
    renderStatusLine();
  }
}

function deleteAndRedownload(): Promise<void> {
  // same slot as startZbSync(): clicking install meanwhile must join this one,
  // not fire a second download that races it for the same files
  if (zbTask) return zbTask;

  zbStartedAt = performance.now();
  zbTask = (async () => {
    setZbState({ kind: "deleting" });
    setFill(0);
    progressMap.clear();
    try {
      await invoke<string[]>("delete_zb");
      setZbState({ kind: "redownloading" });
      const lines = await syncZb();
      downloadFailed = false;
      const version = lines.find((line) => line.startsWith("version: "));
      zbPct = 100;
      setFill(100);
      if (performance.now() - zbStartedAt >= DL_UI_DELAY_MS) {
        await new Promise((resolve) => window.setTimeout(resolve, 1000));
      }
      setZbState({ kind: "ready", version: version?.replace("version: ", "") });
    } catch {
      downloadFailed = true;
      setZbState({ kind: "redownloadFailed" });
    } finally {
      finishDownload();
      zbTask = null;
    }
  })();
  return zbTask;
}

/** Clicking a green author name opens its GitHub project. */
const AUTHOR_LINKS: Record<string, string> = {
  Shinato: "https://github.com/wu-bao/ZombieBuddy_PRO",
  "zed-0xff": "https://github.com/zed-0xff/ZombieBuddy",
};

function bindAuthorLinks() {
  for (const word of document.querySelectorAll<HTMLElement>("#credits .credit-word.is-author")) {
    word.addEventListener("click", (event) => {
      event.stopPropagation();
      const name = (word.textContent ?? "").trim();
      const url = AUTHOR_LINKS[name];
      if (url) void openUrl(url);
    });
  }
}

// ---------------------------------------------------------------------------
// manual path picker (native Windows folder dialog)
// ---------------------------------------------------------------------------

function bindManualPanel() {
  const toggle = el("btn-manual-toggle");
  toggle?.addEventListener("click", async () => {
    const selected = await open({
      directory: true,
      multiple: false,
      title: t("dialog_title"),
    }).catch(() => null);

    if (typeof selected !== "string") return;

    try {
      const result = await invoke<DetectResultLite>("set_manual_path", { input: selected });
      finishScan(result);
    } catch (err) {
      const hint = el("status-hint");
      if (hint) {
        hint.textContent = String(err).slice(0, 160);
        hint.hidden = false;
        window.setTimeout(() => {
          hint.hidden = true;
        }, 4000);
      }
    }
  });
}

// ---------------------------------------------------------------------------
// self update
// ---------------------------------------------------------------------------

/**
 * `launcher.json` on OSS is authoritative, with the Gitee release API as the
 * fallback for users who cannot reach Aliyun. The backend understands both
 * manifest shapes. Nothing here points at the VPS any more: its bandwidth is
 * reserved for the website shell, not for 14 MB binaries.
 */
const SELF_UPDATE_MANIFESTS = [
  "https://zbbin-launcher.oss-cn-beijing.aliyuncs.com/launcher.json",
  "https://gitee.com/api/v5/repos/shinato/ZombieBuddy_PRO/releases/latest",
];

/**
 * A verified download left by the previous launch takes priority over booting:
 * show the notice, swap the exe and let the backend restart into the new build.
 */
async function applyPendingUpdate(): Promise<boolean> {
  let staged = false;
  try {
    staged = await invoke<boolean>("pending_update");
  } catch {
    return false;
  }
  if (!staged) return false;

  const overlay = el("updating");
  if (overlay) overlay.hidden = false;
  const app = el("app");
  if (app) app.hidden = true;

  try {
    await invoke("apply_pending_update");
  } catch (error) {
    console.error(error);
    if (overlay) overlay.hidden = true;
  }
  return true;
}

interface LauncherUpdateEvent {
  phase: "found" | "progress" | "done";
  version?: string;
  notes?: string;
  received?: number;
  total?: number | null;
}

/**
 * Mirrors the backend's update events onto the title-bar pill. The bar lives
 * only inside the hover card, so a download never paints over the main UI.
 */
async function bindUpdateBadge() {
  await listen<LauncherUpdateEvent>("launcher-update", (event) => {
    const { phase } = event.payload;
    const pill = el("tb-update");
    const label = el("tb-update-label");
    const version = el("tb-update-ver");
    const state = el("tb-update-state");
    const fill = el("tb-update-fill");
    const notes = el("tb-update-notes");
    if (!pill || !label || !version || !state || !fill || !notes) return;

    if (phase === "found") {
      pill.hidden = false;
      pill.classList.remove("is-done");
      label.textContent = t("update_downloading");
      version.textContent = `v${event.payload.version ?? ""}`;
      state.textContent = t("update_downloading_short");
      notes.textContent = event.payload.notes ?? "";
      fill.style.width = "0%";
      return;
    }

    if (phase === "progress") {
      const { received = 0, total } = event.payload;
      const pct = total && total > 0 ? Math.min(100, (received / total) * 100) : 0;
      fill.style.width = `${pct}%`;
      state.textContent = total ? `${Math.round(pct)}%` : t("update_downloading_short");
      return;
    }

    if (phase === "done") {
      pill.hidden = false;
      pill.classList.add("is-done");
      label.textContent = t("update_done");
      version.textContent = `v${event.payload.version ?? ""}`;
      state.textContent = t("update_ready");
      notes.textContent = event.payload.notes ?? "";
    }
  });
}

/**
 * Ask each mirror for a newer build. The backend stages it and restarts the
 * app itself, so nothing has to be applied here: a `string` result means the
 * process is about to be replaced.
 */
async function checkSelfUpdate() {
  for (const manifestUrl of SELF_UPDATE_MANIFESTS) {
    try {
      const installed = await invoke<string | null>("self_update", { manifestUrl });
      if (installed) return; // newer build found; the backend is restarting
      return; // reachable and already current
    } catch {
      // mirror down or malformed: try the next one
    }
  }
}

// ---------------------------------------------------------------------------
// welcome wizard
// ---------------------------------------------------------------------------

/** Set once the wizard has been walked to the end: later launches open on it. */
const ONBOARDED_KEY = "zb.onboarded";

const WIZARD_PAGES = [
  "wizard-lang",
  "wizard-location",
  "wizard-raccoon",
  "wizard-oss",
  "wizard-install",
] as const;

interface RuntimeInfo {
  exe: string;
  dir: string;
  kind: "installer" | "full";
  install_exe: string | null;
  desktop: string | null;
  downloads: string | null;
  on_desktop: boolean;
  in_downloads: boolean;
  debug: boolean;
  ram_gb: number;
}

let runtimeTarget: { folder: string; file: string } | null = null;
let runtimeInfoCache: Promise<RuntimeInfo> | null = null;

function loadRuntimeInfo(): Promise<RuntimeInfo> {
  runtimeInfoCache ??= invoke<RuntimeInfo>("runtime_info");
  return runtimeInfoCache;
}

/** Debug builds say so next to the wordmark and skip the location warning. */
async function markDebugBuild() {
  try {
    const info = await loadRuntimeInfo();
    if (!info.debug) return;
    const badge = el("brand-debug");
    if (badge) badge.hidden = false;
  } catch {
    // command missing (plain web preview): nothing to mark
  }
}

/**
 * First-run guard: a client started from Downloads (or anywhere else that is
 * not the desktop) can be wiped by a cleanup tool, and the tiny installer only
 * leaves the real client buried in LocalAppData. Both cases get a way to open
 * the folder and one click to put the exe on the desktop.
 */
function paintLocation(info: RuntimeInfo) {
  const title = el("loc-title");
  const body = el("loc-body");
  const pathEl = el("loc-path");
  const advice = el("loc-advice");
  if (!title || !body || !pathEl || !advice) return;

  const installer = info.kind === "installer";
  const target = installer ? info.install_exe ?? info.dir : info.exe;
  runtimeTarget = { folder: info.dir, file: target };

  if (!installer && info.on_desktop) {
    // already on the desktop: nothing to warn about
    switchPage("wizard-location", "wizard-raccoon", "forward");
    return;
  }

  const shown = installer ? info.install_exe ?? info.dir : info.exe;
  body.textContent = installer
    ? t("loc_installer")
    : info.in_downloads
      ? t("loc_download")
      : t("loc_other");
  pathEl.textContent = shown;
  advice.textContent = installer ? t("loc_advice_installer") : t("loc_advice");

  if (installer && info.install_exe) {
    runtimeTarget.folder = info.install_exe.replace(/[\\/][^\\/]+$/, "");
  }
}

async function enterLocationPage() {
  let info: RuntimeInfo | null = null;
  try {
    info = await loadRuntimeInfo();
  } catch {
    // no backend (plain web preview): skip the step entirely
  }

  // Debug builds never stop here, and nobody sees a flash of the page.
  if (!info || info.debug) {
    switchPage("wizard-lang", "wizard-raccoon", "forward");
    return;
  }

  switchPage("wizard-lang", "wizard-location", "forward");
  paintLocation(info);
}

function isOnboarded(): boolean {
  return localStorage.getItem(ONBOARDED_KEY) === "1";
}

function currentWizardPage(): (typeof WIZARD_PAGES)[number] | null {
  for (const id of WIZARD_PAGES) {
    const page = el(id);
    if (page && !page.hidden) return id;
  }
  return null;
}

/**
 * The about pill only exists when there is a single page left: during the intro
 * wizard it would sit on top of a flow the user has not finished yet.
 */
function updateAboutButton() {
  const button = el("btn-oss");
  if (button) button.hidden = !isOnboarded();
}

/** Landing page on every launch: straight to install once the intro is done. */
function applyStartPage() {
  const done = isOnboarded();
  const landing = done ? "wizard-install" : "wizard-lang";
  for (const id of WIZARD_PAGES) {
    const page = el(id);
    if (!page) continue;
    page.hidden = id !== landing;
  }
  if (done) {
    renderInstallPage();
    syncOssLabel();
  } else {
    paintGameVersion();
  }
  updateAboutButton();
}

/** oss is a step the first time; opened from the title bar it just closes. */
function syncOssLabel() {
  const button = el("btn-oss-next");
  if (!button) return;
  const done = isOnboarded();
  button.textContent = t(done ? "oss_close" : "continue");
  // a plain return to the launcher is a secondary action, not the page's primary
  button.classList.toggle("is-ghost", done);
}

function enterInstall() {
  const from = currentWizardPage();
  if (!from || from === "wizard-install") return;
  switchPage(from, "wizard-install", "forward");
  localStorage.setItem(ONBOARDED_KEY, "1");
  renderInstallPage();
  syncOssLabel();
  updateAboutButton();
}

/** Title-bar entry to the open-source credits; returns to where it came from. */
function openOssPage() {
  const from = currentWizardPage();
  if (!from) return;
  if (from === "wizard-oss") {
    const target = isOnboarded() ? "wizard-install" : "wizard-lang";
    switchPage("wizard-oss", target, "back");
    if (target === "wizard-install") renderInstallPage();
    return;
  }
  switchPage(from, "wizard-oss", "forward");
  syncOssLabel();
}

function bindWizard() {
  for (const option of document.querySelectorAll<HTMLButtonElement>(".lang-option")) {
    option.addEventListener("click", () => {
      const lang = option.dataset.lang as Lang | undefined;
      if (lang) applyLang(lang);
    });
  }

  el("btn-continue")?.addEventListener("click", () => void enterLocationPage());

  el("loc-open")?.addEventListener("click", () => {
    if (runtimeTarget) void invoke("open_folder", { path: runtimeTarget.folder });
  });

  el("loc-desktop")?.addEventListener("click", async () => {
    if (!runtimeTarget) return;
    try {
      const copied = await invoke<string>("place_on_desktop", { path: runtimeTarget.file });
      const advice = el("loc-advice");
      if (advice) advice.textContent = t("loc_copied") + copied;
    } catch (error) {
      const advice = el("loc-advice");
      if (advice) advice.textContent = t("loc_desktop_failed") + String(error);
    }
  });

  el("loc-next")?.addEventListener("click", () =>
    switchPage("wizard-location", "wizard-raccoon", "forward"),
  );

  el("btn-raccoon-next")?.addEventListener("click", () =>
    switchPage("wizard-raccoon", "wizard-oss", "forward"),
  );

  for (const input of document.querySelectorAll<HTMLInputElement>(".target-card input")) {
    input.addEventListener("change", () => updateInstallButton());
  }

  for (const row of document.querySelectorAll<HTMLButtonElement>(
    ".oss-row, .provider, .about-mini, .about-douyin, .free-link",
  )) {
    row.addEventListener("click", () => {
      const url = row.dataset.url;
      if (url) void openUrl(url);
    });
  }

  el("btn-oss-next")?.addEventListener("click", enterInstall);

  el("btn-oss")?.addEventListener("click", openOssPage);

  // Re-running the intro: drop the marker so the next launch shows it again.
  el("btn-lang")?.addEventListener("click", () => {
    localStorage.removeItem(ONBOARDED_KEY);
    syncOssLabel();
    updateAboutButton();
    switchPage("wizard-install", "wizard-lang", "back");
    const wizard = el("wizard");
    if (wizard) {
      wizard.classList.remove("show");
      void wizard.offsetWidth; // force a reflow so the entrance replays
      wizard.classList.add("show");
    }
  });

  /** Slide the config sheet up; the hero and the install column slide out. */
  function openConfigPage() {
    const sheet = el("cfg-sheet");
    const app = document.getElementById("app");
    const apply = el<HTMLButtonElement>("btn-cfg-apply");
    if (apply) apply.textContent = t(isInstalled() ? "reinstall" : "install_start");
    if (!sheet || !app) return;
    // the sheet owns the page now: the wizard column must not keep focus traps
    app.classList.add("cfg-moving", "cfg-open");
    sheet.hidden = false;
    // next frame so the transform transition actually plays
    requestAnimationFrame(() => sheet.classList.add("open"));
    window.setTimeout(() => app.classList.remove("cfg-moving"), 300);
  }

  /** Play the reverse and hide the sheet once it is off-screen. */
  function closeConfigPage() {
    const sheet = el("cfg-sheet");
    const app = document.getElementById("app");
    if (!sheet || !app || sheet.hidden) return;
    app.classList.add("cfg-moving");
    app.classList.remove("cfg-open");
    sheet.classList.remove("open");
    window.setTimeout(() => {
      app.classList.remove("cfg-moving");
      if (!sheet.classList.contains("open")) sheet.hidden = true;
    }, 300);
  }

  el("btn-install")?.addEventListener("click", () => {
    const button = el<HTMLButtonElement>("btn-install");
    if (!button || button.disabled) return;
    // With targets selected the click only opens the policy sheet; the actual
    // install runs from there. Restoring still runs immediately.
    if (pendingTargets().length > 0) {
      // An existing install already carries a configuration, so an extra
      // injection point is applied straight away instead of asking again.
      // `btn-install-config` stays available for changing it.
      if (isInstalled()) {
        void runInstall({ ...selection(), force: false });
        return;
      }
      openConfigPage();
      return;
    }
    void runInstall({
      policy: "default",
      debug: false,
      allowUnsigned: true,
      experimental: false,
      force: false,
    });
  });

  el("btn-install-config")?.addEventListener("click", openConfigPage);

  el("btn-cfg-cancel")?.addEventListener("click", closeConfigPage);

  el("btn-cfg-apply")?.addEventListener("click", () => {
    const button = el<HTMLButtonElement>("btn-cfg-apply");
    if (button) button.disabled = true;
    closeConfigPage();
    // the sheet is gone first, so the install reads as happening on the main
    // page and the two columns are already back when the result lands
    void runInstall({ ...selection(), force: isInstalled() }).finally(() => {
      if (button) button.disabled = false;
    });
  });

  // Esc closes the sheet, matching the modal behaviour.
  document.addEventListener("keydown", (event) => {
    if (event.key !== "Escape") return;
    const sheet = el("cfg-sheet");
    if (sheet && !sheet.hidden) closeConfigPage();
  });

  const memEl = (id: string) => document.getElementById(id) as HTMLInputElement | null;

  // Range follows the machine: max = physical RAM, default max = half of it.
  void loadRuntimeInfo()
    .then((info) => {
      const min = memEl("mem-min");
      const max = memEl("mem-max");
      if (!min || !max) return;
      const total = Math.max(4, Math.min(info.ram_gb, 64));
      for (const el of [min, max]) {
        el.min = "3";
        el.max = String(total);
      }
      max.value = String(Math.max(4, Math.round(total / 2)));
      min.value = "3";
      paintMemory();
    })
    .catch(() => {})
    // Runs after the RAM-derived defaults are painted, so a stored choice wins.
    .finally(() => restoreInstallPrefs());
  afterDetect.push(restoreInstallPrefs);

  el("mem-help")?.addEventListener("click", () => {
    const modal = document.getElementById("mem-modal");
    if (modal) showModal(modal);
  });

  for (const closer of document.querySelectorAll<HTMLElement>("[data-close]")) {
    closer.addEventListener("click", () => {
      const modal = document.getElementById(closer.dataset.close ?? "");
      if (modal) hideModal(modal);
    });
  }

  /** Pop the dialog in. Dropping .closing restarts the enter animation. */
  function showModal(modal: HTMLElement) {
    modal.classList.remove("closing");
    modal.hidden = false;
  }

  /**
   * Play the exit animation first, then hide. The timeout is a fallback for
   * reduced-motion, where the animation may never fire its end event.
   */
  function hideModal(modal: HTMLElement) {
    if (modal.hidden || modal.classList.contains("closing")) return;
    modal.classList.add("closing");
    let done = false;
    const finish = () => {
      if (done) return;
      done = true;
      modal.classList.remove("closing");
      modal.hidden = true;
    };
    const card = modal.querySelector(".modal-card");
    card?.addEventListener(
      "animationend",
      (event) => {
        // ignore the enter animation finishing while we are closing
        if ((event as AnimationEvent).animationName === "dialog-out") finish();
      },
      { once: true },
    );
    window.setTimeout(finish, 220);
  }

  function paintMemory() {
    const min = memEl("mem-min");
    const max = memEl("mem-max");
    const fill = document.getElementById("mem-fill");
    const minLabel = document.getElementById("mem-min-label");
    const maxLabel = document.getElementById("mem-max-label");
    if (!min || !max) return;

    const low = Number(min.value);
    const high = Number(max.value);
    const floor = Number(min.min || 3);
    const span = Math.max(1, Number(max.max || 10) - floor);
    if (fill) {
      fill.style.left = `${((low - floor) / span) * 100}%`;
      fill.style.right = `${100 - ((high - floor) / span) * 100}%`;
    }
    if (minLabel) minLabel.textContent = `${low} GB`;
    if (maxLabel) maxLabel.textContent = `${high} GB`;
  }

  el("mem-min")?.addEventListener("input", paintMemory);
  el("mem-max")?.addEventListener("input", paintMemory);
  paintMemory();

  const selection = () => {
    const picked = document.querySelector<HTMLInputElement>(
      'input[name="zb-policy"]:checked',
    );
    const box = (id: string) => document.getElementById(id) as HTMLInputElement | null;
    const low = Number(memEl("mem-min")?.value ?? 3);
    const high = Number(memEl("mem-max")?.value ?? 8);
    return {
      policy: picked?.value ?? "default",
      debug: box("zb-debug")?.checked === true,
      allowUnsigned: box("zb-unsigned")?.checked !== false,
      experimental: box("zb-experimental")?.checked === true,
      memoryMb: high * 1024,
      memoryMinMb: low * 1024,
    };
  };

  // The wizard is walked once. The picked options are kept so a later
  // "add one more injection point" run reuses them without asking again.
  const INSTALL_PREF_KEY = "zb.install.v1";

  interface InstallPrefs {
    policy: string;
    debug: boolean;
    allowUnsigned: boolean;
    experimental: boolean;
    memoryMb: number;
    memoryMinMb: number;
  }

  /** Options are also encoded in the injected agent argument; parse them back
   *  so an install made before this build still keeps its policy. */
  function prefsFromAgent(agent: string | null | undefined): Partial<InstallPrefs> | null {
    if (!agent || !agent.includes("=")) return null;
    const parts = agent
      .slice(agent.indexOf("=") + 1)
      .split(",")
      .map((part) => part.trim());
    return {
      policy: parts.includes("policy=allow-all")
        ? "allow"
        : parts.includes("policy=deny-new")
          ? "deny"
          : "default",
      allowUnsigned: !parts.includes("allow_unsigned_mods=false"),
      experimental: parts.includes("experimental"),
    };
  }

  function saveInstallPrefs(prefs: InstallPrefs) {
    try {
      localStorage.setItem(INSTALL_PREF_KEY, JSON.stringify(prefs));
    } catch {
      // storage full or blocked: the install itself already succeeded
    }
  }

  function restoreInstallPrefs() {
    let saved: Partial<InstallPrefs> | null = null;
    try {
      const raw = localStorage.getItem(INSTALL_PREF_KEY);
      saved = raw ? (JSON.parse(raw) as Partial<InstallPrefs>) : null;
    } catch {
      saved = null;
    }
    if (!saved) saved = prefsFromAgent(lastDetect?.agent);
    if (!saved) return;

    const box = (id: string) => document.getElementById(id) as HTMLInputElement | null;

    if (saved.policy) {
      const radio = document.querySelector<HTMLInputElement>(
        `input[name="zb-policy"][value="${saved.policy}"]`,
      );
      if (radio) radio.checked = true;
    }
    if (typeof saved.allowUnsigned === "boolean") {
      const input = box("zb-unsigned");
      if (input) input.checked = saved.allowUnsigned;
    }
    if (typeof saved.experimental === "boolean") {
      const input = box("zb-experimental");
      if (input) input.checked = saved.experimental;
    }
    if (typeof saved.debug === "boolean") {
      const input = box("zb-debug");
      if (input) input.checked = saved.debug;
    }
    const min = box("mem-min");
    const max = box("mem-max");
    if (saved.memoryMinMb && min) min.value = String(Math.round(saved.memoryMinMb / 1024));
    if (saved.memoryMb && max) max.value = String(Math.round(saved.memoryMb / 1024));
    paintMemory();
  }

  async function runInstall(options: {
    policy: string;
    debug: boolean;
    allowUnsigned: boolean;
    experimental: boolean;
    memoryMb?: number;
    memoryMinMb?: number;
    force?: boolean;
  }) {
    const {
      policy,
      debug,
      allowUnsigned,
      experimental,
      memoryMb,
      memoryMinMb,
      force = false,
    } = options;
    const button = el<HTMLButtonElement>("btn-install");
    if (!button) return;

    const pending = pendingTargets();
    const isRestore = !force && pending.length === 0 && isInstalled();
    const targets = force && pending.length === 0 ? ["json", "bat", "steam"] : pending;
    if (!isRestore) {
      button.disabled = true;
    }

    // The binaries must be on disk before injection means anything: join the
    // background download (the status bar shows its progress) instead of
    // patching a game folder that has no jar to load.
    if (!isRestore && !zbReady()) {
      await withTimeout(startZbSync(), 300_000, "download").catch(() => {});
      if (!zbReady()) {
        showHint(t("zb_not_ready"), 6000);
        return;
      }
    }

    button.disabled = true;
    button.classList.remove("is-danger");

    // No "installing" state: the copy is nearly instant, and a spinner that
    // blinks for one frame reads as a glitch. The status bar already covers the
    // only slow case (first-time download).
    let failed = false;
    let selfHealed = false;
    try {
      // `targets`, not `pending`: a forced reinstall fills targets with all
      // three points while pending stays empty (everything is already patched),
      // which used to fall through to the uninstall branch.
      if (targets.length > 0) {
        try {
          await withTimeout(
            invoke<{ log: string[] }>("install", { targets, policy, debug, allowUnsigned, experimental, memoryMb, memoryMinMb }),
            120_000,
            "install",
          );
        } catch (first) {
          // The binaries may have been deleted since the last sync (the panel
          // still says "ready" because nothing re-checks the folder). Heal once
          // instead of making the user retry by hand.
          if (!String(first).toLowerCase().includes("workshop")) throw first;
          selfHealed = true;
          await withTimeout(startZbSync(), 300_000, "download").catch(() => {});
          if (!zbReady()) throw first;
          await withTimeout(
            invoke<{ log: string[] }>("install", { targets, policy, debug, allowUnsigned, experimental, memoryMb, memoryMinMb }),
            120_000,
            "install",
          );
        }
      } else if (isInstalled()) {
        await withTimeout(invoke<{ log: string[] }>("uninstall"), 120_000, "uninstall");
      }
    } catch (err) {
      failed = true;
      console.error(err);
      const raw = String(err);
      // the backend message is a multi-line English tip block; show the reason,
      // not the essay
      showHint(raw.toLowerCase().includes("workshop") ? t("zb_not_ready") : t("install_failed"), 6000);
    } finally {
      // re-check the real state before showing the result
      try {
        lastDetect = await withTimeout(invoke<DetectResultLite>("detect"), 10_000, "detect");
        finishScan(lastDetect);
      } catch (err) {
        failed = true;
        console.error(err);
      }

      button.classList.remove("loading");
      button.disabled = false;
      renderInstallPage();

      // A failed run must not overwrite the configuration that already worked.
      if (!failed) {
        saveInstallPrefs({
          policy,
          debug,
          allowUnsigned,
          experimental,
          memoryMb: memoryMb ?? 0,
          memoryMinMb: memoryMinMb ?? 0,
        });
      }

      if (!failed && !selfHealed) {
        button.animate(
          [
            { transform: "scale(1)" },
            { transform: "scale(1.04)" },
            { transform: "scale(1)" },
          ],
          { duration: 340, easing: "cubic-bezier(0.34, 1.56, 0.64, 1)" },
        );
      }
    }
  }
}

/**
 * Single-page step switch: hide the old page immediately, slide the new one in
 * from the travel direction. Only one page is ever visible, so a transition can
 * never leave the panel blank.
 */
function switchPage(fromId: string, toId: string, direction: "forward" | "back" = "forward") {
  const from = el(fromId);
  const to = el(toId);
  if (!from || !to) return;
  const sign = direction === "forward" ? 1 : -1;

  from.hidden = true;
  to.hidden = false;

  to.animate(
    [
      { opacity: 0, transform: `translateX(${26 * sign}px)` },
      { opacity: 1, transform: "translateX(0px)" },
    ],
    { duration: 190, easing: "cubic-bezier(0.05, 0.7, 0.1, 1)" },
  );
}

/** Warn (and disable) the Steam option when it cannot be written. */
function updateSteamHint() {
  const steamInput = document.querySelector<HTMLInputElement>('[data-target="steam"]');
  const hint = el("steam-hint");
  if (!steamInput || !hint || !lastDetect) return;

  hint.classList.remove("warn");
  if (!lastDetect.steam_path) {
    hint.textContent = t("steam_missing");
    hint.classList.add("warn");
    steamInput.disabled = true;
    steamInput.checked = false;
    return;
  }
  if (lastDetect.steam_running) {
    hint.textContent = t("steam_running_hint");
    hint.classList.add("warn");
    // writing while Steam is open gets reverted, so do not offer it
    steamInput.disabled = true;
    steamInput.checked = false;
    return;
  }
  if (!lastDetect.steam_config_found) {
    hint.textContent = t("steam_never_launched");
    hint.classList.add("warn");
    steamInput.disabled = true;
    steamInput.checked = false;
    return;
  }
  hint.textContent = t("target_steam_desc");
}

/** Poll the Steam process so the hint flips as soon as Steam closes. */
function startSteamWatcher() {
  window.setInterval(async () => {
    if (!lastDetect) return;
    try {
      const running = await invoke<boolean>("steam_running");
      if (lastDetect.steam_running !== running) {
        lastDetect.steam_running = running;
        updateSteamHint();
      }
    } catch {
      // ignore transient IPC errors
    }
  }, 2000);
}

function isInstalled(): boolean {
  if (!lastDetect || lastDetect.files_installed.length !== 2) return false;
  return lastDetect.json_patched || lastDetect.bat_patched || lastDetect.steam_patched;
}

function isPatched(target: string): boolean {
  if (!lastDetect) return false;
  if (target === "json") return lastDetect.json_patched;
  if (target === "bat") return lastDetect.bat_patched;
  return lastDetect.steam_patched;
}

/** Selected targets that are not injected yet. */
function pendingTargets(): string[] {
  return Array.from(document.querySelectorAll<HTMLInputElement>(".target-card input:checked"))
    .map((input) => input.dataset.target)
    .filter((target): target is string => Boolean(target) && !isPatched(target as string));
}

function updateInstallButton() {
  const button = el<HTMLButtonElement>("btn-install");
  const config = el<HTMLButtonElement>("btn-install-config");
  const installed = isInstalled();
  if (config) {
    config.hidden = !installed;
    // 修改 is the row's single primary while installed
    config.textContent = t("configure");
    config.classList.remove("is-ghost");
  }
  if (!button) return;
  if (installed) {
    // installed: 修改 (primary) + 还原 (secondary, danger label)
    button.textContent = t("restore");
    button.classList.add("is-danger");
    return;
  }
  button.textContent = t(pendingTargets().length > 0 ? "next_step" : "install_start");
  button.classList.remove("is-danger");
}

/** Reflect the real install state on the target page. */
function renderInstallPage() {
  const installed = isInstalled();
  const badge = el("install-badge");
  const button = el<HTMLButtonElement>("btn-install");
  const inputs = Array.from(document.querySelectorAll<HTMLInputElement>(".target-card input"));

  // a running download owns the button: patching now would inject nothing
  const busy =
    zbState?.kind === "downloading" ||
    zbState?.kind === "checking" ||
    zbState?.kind === "redownloading" ||
    zbState?.kind === "deleting";
  if (busy && button) {
    button.disabled = true;
    button.classList.remove("is-danger", "loading");
    button.textContent = t("zb_downloading").replace(/\s*\d+%$/, "");
    return;
  }

  if (installed && lastDetect) {
    if (badge && badge.hidden) {
      badge.hidden = false;
      badge.animate(
        [
          { opacity: 0, transform: "scale(0.92)" },
          { opacity: 1, transform: "scale(1)" },
        ],
        { duration: 220, easing: "cubic-bezier(0.34, 1.56, 0.64, 1)" },
      );
    }
    for (const input of inputs) {
      const key = input.dataset.target ?? "";
      const patched = isPatched(key);
      input.checked = patched;
      // only injected points are locked; a missing one can still be added
      input.disabled = patched;
    }
    updateInstallButton();
    updateSteamHint();
    if (button) button.disabled = false;
    return;
  }

  if (badge) badge.hidden = true;
  for (const input of inputs) {
    input.disabled = false;
    input.checked = true;
  }
  updateInstallButton();
  updateSteamHint();
  if (button) button.disabled = false;
}

// ---------------------------------------------------------------------------
// debug panel toggle (`/` or `` ` ``)
// ---------------------------------------------------------------------------

/**
 * Settings sheet: download-source order/enablement plus a local-file path that
 * skips the network entirely.
 */
const SOURCE_PREFS_KEY = "zb.sources.v1";

interface SourcePref {
  id: string;
  enabled: boolean;
}

function sourcePrefs(): SourcePref[] {
  let order: string[] = [];
  let off: string[] = [];
  try {
    const raw = localStorage.getItem(SOURCE_PREFS_KEY);
    if (raw) {
      const parsed = JSON.parse(raw) as { order?: unknown; off?: unknown };
      if (Array.isArray(parsed.order)) order = parsed.order.filter((x): x is string => typeof x === "string");
      if (Array.isArray(parsed.off)) off = parsed.off.filter((x): x is string => typeof x === "string");
    }
  } catch {
    // corrupted prefs: fall back to the built-in order
  }

  order = order.map((entry) => LEGACY_SOURCE_IDS[entry] ?? entry);
  off = off.map((entry) => LEGACY_SOURCE_IDS[entry] ?? entry);

  const known = allSources().map((source) => source.id);
  const seen = order.filter((id) => known.includes(id));
  for (const id of known) if (!seen.includes(id)) seen.push(id);
  return seen.map((id) => ({ id, enabled: !off.includes(id) }));
}

function saveSourcePrefs(prefs: SourcePref[]) {
  localStorage.setItem(
    SOURCE_PREFS_KEY,
    JSON.stringify({
      order: prefs.map((pref) => pref.id),
      off: prefs.filter((pref) => !pref.enabled).map((pref) => pref.id),
    }),
  );
}

/** Sources to try, in the user's order. At least one always stays active. */
function activeSources() {
  const prefs = sourcePrefs().filter((pref) => pref.enabled);
  const byId = new Map(allSources().map((source) => [source.id, source]));
  const enabled = prefs
    .map((pref) => byId.get(pref.id))
    .filter((source): source is (typeof MANIFEST_SOURCES)[number] => Boolean(source));
  return enabled.length > 0 ? enabled : allSources();
}

function renderSourceList() {
  const list = el("source-list");
  if (!list) return;

  const prefs = sourcePrefs();
  list.innerHTML = "";

  prefs.forEach((pref, index) => {
    const item = document.createElement("li");
    item.className = pref.enabled ? "source-item" : "source-item off";
    item.dataset.source = pref.id;

    const check = document.createElement("input");
    check.type = "checkbox";
    check.className = "src-check";
    check.checked = pref.enabled;
    check.addEventListener("change", () => {
      const next = sourcePrefs();
      const target = next.find((entry) => entry.id === pref.id);
      if (!target) return;
      if (!check.checked && next.filter((entry) => entry.enabled).length === 1) {
        check.checked = true; // keep the last one alive
        return;
      }
      target.enabled = check.checked;
      saveSourcePrefs(next);
      renderSourceList();
    });

    const name = document.createElement("span");
    name.className = "source-name";
    const source = allSources().find((entry) => entry.id === pref.id);
    name.textContent = source ? t(source.name) : pref.id;

    item.append(check, name);

    if (index === 0) {
      const badge = document.createElement("span");
      badge.className = "source-badge";
      badge.textContent = t("settings_first");
      item.appendChild(badge);
    }

    // drag to reorder. HTML5 drag events never fire inside the WebView2
    // window (Tauri swallows them), and pointer capture dies the moment the
    // row is re-inserted — so the move/up listeners live on the document.
    item.addEventListener("pointerdown", (event) => {
      if (event.button !== 0) return;
      if ((event.target as HTMLElement).closest("input")) return; // let the checkbox work
      const rows = Array.from(list.querySelectorAll<HTMLElement>(".source-item"));
      const step =
        rows.length > 1
          ? rows[1].getBoundingClientRect().top - rows[0].getBoundingClientRect().top
          : 50;
      const origin = rows.indexOf(item);
      dragRow = {
        item,
        list,
        rows,
        origin,
        step,
        target: origin,
        startY: event.clientY,
        dy: 0,
        active: false,
      };
    });

    list.appendChild(item);
  });
}

interface DragRow {
  item: HTMLElement;
  list: HTMLElement;
  rows: HTMLElement[]; // order at pointerdown
  origin: number;
  step: number;
  target: number;
  startY: number;
  dy: number;
  active: boolean;
}

let dragRow: DragRow | null = null;

/**
 * The grabbed row rides the pointer while every other row slides one slot out
 * of the way, so the gap you see is the gap you get. Slots are counted from
 * the row's own origin plus the distance travelled, which cannot oscillate.
 */
function onDragMove(event: PointerEvent) {
  const drag = dragRow;
  if (!drag) return;

  if (!drag.active) {
    if (Math.abs(event.clientY - drag.startY) < 4) return;
    drag.active = true;
    drag.item.classList.add("dragging");
  }

  // stay inside the list: past either end the row would float over the
  // sections below, so the travel is clamped to the first/last slot
  const minDy = -drag.origin * drag.step;
  const maxDy = (drag.rows.length - 1 - drag.origin) * drag.step;
  drag.dy = Math.max(minDy, Math.min(maxDy, event.clientY - drag.startY));
  drag.item.style.transform = `translateY(${drag.dy}px)`;

  const next = Math.max(
    0,
    Math.min(drag.rows.length - 1, drag.origin + Math.round(drag.dy / drag.step)),
  );
  if (next === drag.target) return;
  drag.target = next;
  applyRowShifts(drag);
}

/** Everything except the grabbed row steps aside by whole slots. */
function applyRowShifts(drag: DragRow) {
  drag.rows.forEach((row, index) => {
    if (row === drag.item) return;
    let shift = 0;
    if (index > drag.origin && index <= drag.target) shift = -1;
    else if (index < drag.origin && index >= drag.target) shift = 1;
    row.style.transform = shift ? `translateY(${shift * drag.step}px)` : "";
  });
}

function onDragEnd() {
  const drag = dragRow;
  if (!drag) return;
  dragRow = null;
  drag.item.classList.remove("dragging");

  // drop the in-flight transforms in the same frame the DOM order changes, so
  // nothing is seen sliding back
  drag.list.classList.add("no-anim");
  drag.item.style.transform = "";
  for (const row of drag.rows) row.style.transform = "";

  if (!drag.active) {
    drag.list.classList.remove("no-anim");
    return;
  }

  const order = drag.rows.slice();
  order.splice(drag.origin, 1);
  order.splice(drag.target, 0, drag.item);
  for (const row of order) drag.list.appendChild(row);

  const prefsNow = sourcePrefs();
  const ranked = order
    .map((row) => prefsNow.find((entry) => entry.id === row.dataset.source))
    .filter((entry): entry is SourcePref => Boolean(entry));
  if (ranked.length === prefsNow.length) saveSourcePrefs(ranked);

  renderSourceList();
  requestAnimationFrame(() => drag.list.classList.remove("no-anim"));
}

let pickedDll: string | null = null;
let pickedJar: string | null = null;

function bindSettings() {
  const scrim = el("settings-scrim");
  const sheet = el("settings-sheet");
  if (!scrim || !sheet) return;

  const openSheet = () => {
    renderSourceList();
    updateApplyState();
    scrim.hidden = false;
    sheet.hidden = false;
    // next frame so the transition has a start value to animate from
    requestAnimationFrame(() => {
      scrim.classList.add("open");
      sheet.classList.add("open");
    });
  };

  const closeSheet = () => {
    scrim.classList.remove("open");
    sheet.classList.remove("open");
    window.setTimeout(() => {
      scrim.hidden = true;
      sheet.hidden = true;
    }, 280);
  };

  document.addEventListener("pointermove", onDragMove);
  document.addEventListener("pointerup", onDragEnd);
  document.addEventListener("pointercancel", onDragEnd);

  el("btn-settings")?.addEventListener("click", openSheet);
  el("settings-close")?.addEventListener("click", closeSheet);
  scrim.addEventListener("click", closeSheet);
  window.addEventListener("keydown", (event) => {
    if (event.key === "Escape" && !sheet.hidden) closeSheet();
  });

  const pick = async (kind: "dll" | "jar") => {
    const selected = await open({
      multiple: false,
      directory: false,
      title: kind === "dll" ? "zbNative.dll" : "ZombieBuddy.jar",
      filters: kind === "dll" ? [{ name: "DLL", extensions: ["dll"] }] : [{ name: "JAR", extensions: ["jar"] }],
    }).catch(() => null);
    if (typeof selected !== "string") return;

    if (kind === "dll") pickedDll = selected;
    else pickedJar = selected;

    const label = el(kind === "dll" ? "pick-dll" : "pick-jar");
    if (label) {
      label.textContent = t("settings_picked");
      label.classList.add("is-picked");
    }
    const note = el("local-note");
    if (note) {
      note.textContent = selected;
      note.hidden = false;
    }
    updateApplyState();
  };

  el("pick-dll")?.addEventListener("click", () => void pick("dll"));
  el("pick-jar")?.addEventListener("click", () => void pick("jar"));

  el("apply-local")?.addEventListener("click", async () => {
    const button = el<HTMLButtonElement>("apply-local");
    if (!button) return;
    button.disabled = true;
    button.textContent = t("settings_applying");
    try {
      const lines = await invoke<string[]>("apply_local_files", { dll: pickedDll, jar: pickedJar });
      const note = el("local-note");
      if (note) {
        note.textContent = lines.join(" · ");
        note.hidden = false;
      }
      const result = await invoke<DetectResultLite>("detect");
      lastDetect = result;
      finishScan(result);
      renderInstallPage();
      pickedDll = null;
      pickedJar = null;
      for (const id of ["pick-dll", "pick-jar"]) {
        const target = el(id);
        if (target) {
          target.textContent = t("settings_pick");
          target.classList.remove("is-picked");
        }
      }
    } catch (error) {
      const note = el("local-note");
      if (note) {
        note.textContent = String(error).slice(0, 160);
        note.hidden = false;
      }
    } finally {
      button.textContent = t("settings_apply");
      updateApplyState();
    }
  });
}

function updateApplyState() {
  const button = el<HTMLButtonElement>("apply-local");
  if (!button) return;
  button.disabled = !pickedDll && !pickedJar;
}

/**
 * Announcement window. The page is a plain file under `public/promo/`, so it
 * can be swapped for an image or a rebuilt HTML without touching the app; a
 * remote URL works too (pass it to `open_promo`). Shown at most once a day.
 */
const PROMO_ON_KEY = "zb.promo.on";
const PROMO_LAST_KEY = "zb.promo.last";

/** No UI switch on purpose; `zb.promo.on = 0` still turns it off. */
function promoEnabled() {
  return localStorage.getItem(PROMO_ON_KEY) !== "0";
}

function todayStamp() {
  const now = new Date();
  const pad = (value: number) => String(value).padStart(2, "0");
  return `${now.getFullYear()}-${pad(now.getMonth() + 1)}-${pad(now.getDate())}`;
}

/** `promo.json` lives on OSS only, next to the binaries. */
const PROMO_MANIFESTS = [
  "https://zbbin-launcher.oss-cn-beijing.aliyuncs.com/promo.json",
];

interface PromoItem {
  id: string;
  url: string;
  /** inclusive lower bound, e.g. "0.1.0" */
  min?: string;
  /** inclusive upper bound, e.g. "0.1.9" */
  max?: string;
}

function versionTuple(value: string): number[] {
  return value
    .trim()
    .replace(/^v/i, "")
    .split(/[.+-]/)
    .map((part) => Number.parseInt(part, 10) || 0);
}

function compareVersions(a: string, b: string): number {
  const left = versionTuple(a);
  const right = versionTuple(b);
  for (let index = 0; index < Math.max(left.length, right.length); index += 1) {
    const diff = (left[index] ?? 0) - (right[index] ?? 0);
    if (diff !== 0) return diff < 0 ? -1 : 1;
  }
  return 0;
}

function promoMatches(item: PromoItem, version: string): boolean {
  if (item.min && compareVersions(version, item.min) < 0) return false;
  if (item.max && compareVersions(version, item.max) > 0) return false;
  return true;
}

async function fetchPromoItems(): Promise<PromoItem[]> {
  for (const manifestUrl of PROMO_MANIFESTS) {
    try {
      const text = await invoke<string>("fetch_promo", { manifestUrl });
      const data = JSON.parse(text) as { items?: PromoItem[] };
      if (Array.isArray(data?.items)) return data.items;
      return [];
    } catch {
      // mirror down: try the next one
    }
  }
  return [];
}

/**
 * The server decides which announcement goes to which build: every item carries
 * an optional `min` / `max` version and the first match for this build wins,
 * once per day.
 */
async function maybeShowPromo() {
  if (!promoEnabled()) return;

  const items = await fetchPromoItems();
  if (items.length === 0) return;

  let version = "";
  try {
    version = await getVersion();
  } catch {
    return;
  }

  const match = items.find((item) => item.url && promoMatches(item, version));
  if (!match) return;

  const seenKey = `${PROMO_LAST_KEY}.${match.id}`;
  if (localStorage.getItem(seenKey) === todayStamp()) return;
  localStorage.setItem(seenKey, todayStamp());

  try {
    await invoke("open_promo", { url: match.url });
  } catch {
    // the announcement is never allowed to break startup
  }
}

/**
 * Test switch: makes every outbound request of this app fail on the spot,
 * without touching the machine's real connectivity. The state is remembered
 * so a restart keeps the offline case reproducible.
 */

/** Debug override for the version chip, so the retired-build notice is testable. */
const VER_OVERRIDE_KEY = "zb.veroverride";
let versionOverride = "auto";
let lastGameVersion: string | null = null;
let heroReady = false;


/**
 * Debug mode: `/` or `` ` `` toggles the panel and the replay button together.
 * Both stay hidden during normal use.
 */
function bindDebugToggle() {
  window.addEventListener("keydown", (event) => {
    if (event.key !== "/" && event.key !== "`") return;
    const target = event.target as HTMLElement | null;
    if (target && (target.tagName === "INPUT" || target.tagName === "TEXTAREA")) return;

    event.preventDefault();
    // The panel became a real window: it survives the main window being busy,
    // and every control in it is clickable instead of a keyboard-only aside.
    void invoke("open_debug_window");
  });
}

/**
 * The debug window drives the main one through app-wide events, so the fake
 * update run never touches the network or the filesystem.
 */
async function bindDebugBridge() {
  await listen<{ version: string; notes: string }>("debug-simulate-update", (event) => {
    const { version, notes } = event.payload;
    const pill = el("tb-update");
    const label = el("tb-update-label");
    const ver = el("tb-update-ver");
    const state = el("tb-update-state");
    const fill = el("tb-update-fill");
    const notesEl = el("tb-update-notes");
    if (!pill || !label || !ver || !state || !fill || !notesEl) return;

    pill.hidden = false;
    pill.classList.remove("is-done");
    label.textContent = t("update_downloading");
    ver.textContent = `v${version}`;
    state.textContent = "0%";
    notesEl.textContent = notes;
    fill.style.width = "0%";

    let pct = 0;
    const timer = window.setInterval(() => {
      pct = Math.min(100, pct + 4);
      fill.style.width = `${pct}%`;
      state.textContent = `${pct}%`;
      if (pct < 100) return;
      window.clearInterval(timer);
      pill.classList.add("is-done");
      label.textContent = t("update_done");
      state.textContent = t("update_ready");
    }, 60);
  });

  await listen("debug-clear-update", () => {
    const pill = el("tb-update");
    if (pill) pill.hidden = true;
  });

  await listen("debug-rescan", () => {
    void rescan();
  });

  await listen("debug-delete", () => {
    void deleteAndRedownload();
  });

  await listen<{ version: string }>("debug-game-version", (event) => {
    const typed = (event.payload.version ?? "").trim();
    versionOverride = typed || "auto";
    if (versionOverride === "auto") localStorage.removeItem(VER_OVERRIDE_KEY);
    else localStorage.setItem(VER_OVERRIDE_KEY, versionOverride);
    renderGameVersion(lastGameVersion);
  });

  // mirrors: the console shows the ordered list and can add its own
  const pushSources = () => {
    const prefs = sourcePrefs();
    const byId = new Map(allSources().map((source) => [source.id, source]));
    const sources = prefs.map((pref) => {
      const source = byId.get(pref.id);
      return {
        id: pref.id,
        name: source ? t(source.name) : pref.id,
        url: source?.url ?? "",
        proxy: source?.proxy ?? null,
        enabled: pref.enabled,
      };
    });
    const current = sources.find((source) => source.enabled) ?? sources[0] ?? null;
    void emit("debug-sources-state", {
      sources,
      current: current ? { id: current.id, name: current.name } : null,
    });
  };

  await listen("debug-sources-request", () => {
    pushSources();
  });

  await listen<{ url: string }>("debug-source-custom", (event) => {
    const url = (event.payload.url ?? "").trim();
    if (!url) localStorage.removeItem(CUSTOM_SOURCE_KEY);
    else localStorage.setItem(CUSTOM_SOURCE_KEY, JSON.stringify({ url }));

    // a freshly added mirror goes first (and on), so it is the one tried next;
    // the rest keeps the user's order
    const before = sourcePrefs();
    const byId = new Map(before.map((pref) => [pref.id, pref]));
    const rest = before.map((pref) => pref.id).filter((id) => id !== "custom");
    const ordered = url ? ["custom", ...rest] : rest;
    saveSourcePrefs(ordered.map((id) => ({ id, enabled: id === "custom" ? true : (byId.get(id)?.enabled ?? true) })));

    renderSourceList();
    pushSources();
  });
}

// ---------------------------------------------------------------------------
// window chrome
// ---------------------------------------------------------------------------

let windowDragging = false;

/** Drop the shadow gutter and rounding when the window is maximized. */
async function syncWindowShape() {
  try {
    document.body.classList.toggle("maximized", await appWindow.isMaximized());
  } catch {
    // ignore: the class simply stays as-is
  }
}

function bindTitlebar() {
  const titlebar = document.getElementById("titlebar");

  titlebar?.addEventListener("mousedown", async (event) => {
    if (event.button !== 0) return;
    if ((event.target as HTMLElement).closest("button")) return;
    // Re-entering the OS move loop (a second startDragging before the first
    // one returns) is what makes the window jitter in place after a few drags.
    if (windowDragging) return;
    windowDragging = true;
    try {
      await appWindow.startDragging();
    } catch (err) {
      console.error("startDragging failed:", err);
    } finally {
      windowDragging = false;
    }
  });

  // Fixed-size window: double-clicking the title bar must not maximize.

  // The window is fixed at its configured size: no double-click maximize, no
  // maximize button, no drag-resize (resizable=false in tauri.conf.json).
  document
    .getElementById("win-min")
    ?.addEventListener("click", () => void appWindow.minimize());
  document
    .getElementById("win-close")
    ?.addEventListener("click", () => void appWindow.close());
}

/**
 * ZombieBuddy's own `config.json` switches. They are written immediately (not
 * on install) and picked up the next time the game starts.
 */
function bindZbFlags() {
  const order = () => document.getElementById("zb-fix-order") as HTMLInputElement | null;
  const cursor = () => document.getElementById("zb-fix-cursor") as HTMLInputElement | null;

  // a switch must never keep a state the file does not have
  let saved = { order: false, cursor: false };

  const showError = (message: string | null) => {
    const slot = document.getElementById("zb-flags-err");
    if (!slot) return;
    slot.textContent = message ?? "";
    slot.hidden = message === null;
  };

  const push = async () => {
    const next = { order: order()?.checked === true, cursor: cursor()?.checked === true };
    try {
      await invoke("set_zb_flags", {
        autoFixModOrder: next.order,
        fixApprovalDialogCursor: next.cursor,
      });
      saved = next;
      showError(null);
    } catch (err) {
      console.error("set_zb_flags failed:", err);
      const o = order();
      const c = cursor();
      if (o) o.checked = saved.order;
      if (c) c.checked = saved.cursor;
      showError(t("zb_flags_failed"));
    }
  };

  order()?.addEventListener("change", () => void push());
  cursor()?.addEventListener("change", () => void push());

  void invoke<{ auto_fix_mod_order: boolean; fix_approval_dialog_cursor: boolean }>("zb_flags")
    .then((flags) => {
      const o = order();
      const c = cursor();
      if (o) o.checked = flags.auto_fix_mod_order;
      if (c) c.checked = flags.fix_approval_dialog_cursor;
      saved = { order: flags.auto_fix_mod_order, cursor: flags.fix_approval_dialog_cursor };
    })
    .catch(() => {
      // older builds have no such command; leave both switches off
    });
}

// ---------------------------------------------------------------------------
// boot
// ---------------------------------------------------------------------------

window.addEventListener("DOMContentLoaded", () => {
  bindTitlebar();
  bindZbFlags();
  splitAuthors();
  bindBrandSpin();
  void markDebugBuild();
  bindAuthorLinks();
  bindManualPanel();
  bindWizard();
  bindDebugToggle();
  void bindDebugBridge();
  bindSettings();
  applyLang(currentLang);
  startSteamWatcher();
  document.getElementById("btn-replay")?.addEventListener("click", () => void replaySplash());
  void bindUpdateBadge();
  // fire immediately: it is a detached request, nothing waits on it
  void checkSelfUpdate();
  void syncWindowShape();
  void appWindow.onResized(() => void syncWindowShape());

  // A staged download wins: swap the exe, restart, and never boot the UI for
  // this run at all.
  void applyPendingUpdate().then((restarting) => {
    if (restarting) return;

    // The window is created hidden (tauri.conf `visible: false`): show it only
    // once the page is ready, so the white WebView never flashes before the
    // splash animation has even started.
    void appWindow
      .show()
      .then(() => appWindow.center())
      .catch(() => undefined)
      .finally(() => {
        void playSplash();
        // let the hand-off finish before a second window steals the focus
        window.setTimeout(() => void maybeShowPromo(), 3600);
      });
  });

  void bindProgress().then(runBackgroundWork);
});
