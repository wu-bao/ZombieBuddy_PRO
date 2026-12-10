import { invoke } from "@tauri-apps/api/core";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { listen } from "@tauri-apps/api/event";
import { open } from "@tauri-apps/plugin-dialog";
import { openUrl } from "@tauri-apps/plugin-opener";
import "@fontsource/bebas-neue/400.css";

// ---------------------------------------------------------------------------
// i18n
// ---------------------------------------------------------------------------

type Lang = "zh-CN" | "zh-TW" | "en";

var I18N: Record<Lang, Record<string, string>> = {
  "zh-CN": {
    welcome: "欢迎使用 ZombieBuddy_PRO",
    subtitle: "自动安装程序",
    oss_title: "使用的开源项目",
    oss_subtitle: "点击任意一项打开项目主页",
    oss_providers: "使用的服务商",
    install_title: "安装到哪里",
    install_subtitle: "选择启动入口，可多选。建议全选，互为备份。",
    target_json_desc: "Steam 点「开始游戏」时生效 · 游戏更新会覆盖",
    target_bat_desc: "双击 bat 启动时生效 · 更新不会覆盖",
    target_steam_desc: "从 Steam 客户端启动时生效 · 需先关闭 Steam",
    install_start: "开始安装",
    restore: "还原",
    installing: "安装中…",
    restoring: "还原中…",
    back: "上一步",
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
    dbg_netoff: "模拟断网",
    settings: "设置",
    src_oss: "阿里云 OSS（北京）",
    src_ghfast: "ghfast.top",
    src_vps: "自建镜像",
    src_ghproxy: "gh-proxy.com",
    src_raw: "github raw",
    settings_sources: "下载源",
    settings_first: "首选",
    settings_general: "启动",
    settings_promo: "启动时展示公告",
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
    subtitle: "自動安裝程式",
    oss_title: "使用的開源專案",
    oss_subtitle: "點擊任意一項開啟專案主頁",
    oss_providers: "使用的服務商",
    install_title: "安裝到哪裡",
    install_subtitle: "選擇啟動入口，可多選。建議全選，互為備份。",
    target_json_desc: "Steam 點「開始遊戲」時生效 · 遊戲更新會覆蓋",
    target_bat_desc: "雙擊 bat 啟動時生效 · 更新不會覆蓋",
    target_steam_desc: "從 Steam 客戶端啟動時生效 · 需先關閉 Steam",
    install_start: "開始安裝",
    restore: "還原",
    installing: "安裝中…",
    restoring: "還原中…",
    back: "上一步",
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
    dbg_netoff: "模擬斷網",
    settings: "設定",
    src_oss: "阿里雲 OSS（北京）",
    src_ghfast: "ghfast.top",
    src_vps: "自建鏡像",
    src_ghproxy: "gh-proxy.com",
    src_raw: "github raw",
    settings_sources: "下載來源",
    settings_first: "首選",
    settings_general: "啟動",
    settings_promo: "啟動時顯示公告",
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
    subtitle: "Automatic installer",
    oss_title: "Open source projects",
    oss_subtitle: "Click any item to open its homepage",
    oss_providers: "Providers",
    install_title: "Where to install",
    install_subtitle: "Pick one or more entry points. Select all — they back each other up.",
    target_json_desc: "Applies when Steam launches the game · overwritten by updates",
    target_bat_desc: "Applies when starting via the .bat file · survives updates",
    target_steam_desc: "Applies when launching from the Steam client · close Steam first",
    install_start: "Install",
    restore: "Restore",
    installing: "Installing…",
    restoring: "Restoring…",
    back: "Back",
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
    dbg_netoff: "Fake offline",
    settings: "Settings",
    src_oss: "Alibaba Cloud OSS (Beijing)",
    src_ghfast: "ghfast.top",
    src_vps: "Self-hosted mirror",
    src_ghproxy: "gh-proxy.com",
    src_raw: "github raw",
    settings_sources: "Download sources",
    settings_first: "First",
    settings_general: "Startup",
    settings_promo: "Show announcement on launch",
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
  const langPage = el("wizard-lang");
  const raccoonPage = el("wizard-raccoon");
  const ossPage = el("wizard-oss");
  const installPage = el("wizard-install");
  if (langPage) langPage.hidden = false;
  if (raccoonPage) raccoonPage.hidden = true;
  if (ossPage) ossPage.hidden = true;
  if (installPage) installPage.hidden = true;
  resetCredits();
  resetBrandSpin();

  if (window.matchMedia("(prefers-reduced-motion: reduce)").matches) {
    splash.hidden = true;
    setAppVisible(true);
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

function bindBrandSpin() {
  const brand = document.getElementById("brand-lockup");
  const icon = document.querySelector<HTMLImageElement>(".brand-icon");
  if (!brand || !icon) return;
  brand.addEventListener("click", () => {
    brandSpin += 360;
    icon.style.transform = `rotate(${brandSpin}deg)`;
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

/** Stable fallback mirror on the user's own VPS (slow but always reachable). */
const VPS_MANIFEST = "http://38.95.75.2:8082/update-server.json";

/** Tried in order; first working manifest wins. `id` is the stable key that
 *  user preferences are stored against; the shown name follows the language. */
const MANIFEST_SOURCES: { id: string; name: string; url: string; proxy: string | null }[] = [
  { id: "oss", name: "src_oss", url: OSS_MANIFEST, proxy: null },
  { id: "ghfast", name: "src_ghfast", url: GH_RELEASE_MANIFEST, proxy: "https://ghfast.top" },
  { id: "vps", name: "src_vps", url: VPS_MANIFEST, proxy: null },
  { id: "ghproxy", name: "src_ghproxy", url: GH_RELEASE_MANIFEST, proxy: "https://gh-proxy.com" },
  {
    id: "raw",
    name: "src_raw",
    url: "https://raw.githubusercontent.com/wu-bao/ZombieBuddy_PRO/zb-bin/update.json",
    proxy: null,
  },
];

/** Preferences saved before the names became localised used the bare label. */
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
  errors: string[];
}

interface ZbProgress {
  file: string;
  received: number;
  total: number | null;
}

const progressMap = new Map<string, { received: number; total: number }>();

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

  // Healthy path (game found, ZB synced): stay completely invisible.
  if (scanPhase === "found" && !downloadFailed) {
    area.hidden = true;
    updateManualButton();
    return;
  }

  area.hidden = false;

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
  renderStatusLine();
  updateManualButton();
}

function setDownloading() {
  // reset per-source so a retry does not mix two files' byte counters
  progressMap.clear();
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

function setZbState(state: ZbState | null) {
  zbState = state;
  renderZb();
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
    setFill(pct);
    setZbState({ kind: "downloading", pct });
  });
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
  void invoke<DetectResultLite>("detect")
    .then((result) => {
      lastDetect = result;
      setScan(Math.round(performance.now() - scanStarted), result.pz_path);
      finishScan(result);
    })
    .catch(() => {
      scanPhase = "notfound";
      renderStatusLine();
    });

  void (async () => {
    setZbState({ kind: "checking" });
    try {
      const lines = await syncZb();
      downloadFailed = false;
      const version = lines.find((line) => line.startsWith("version: "));
      setFill(100);
      setZbState({ kind: "ready", version: version?.replace("version: ", "") });
    } catch {
      downloadFailed = true;
      setFill(0);
      setZbState({ kind: "failed" });
    } finally {
      finishDownload();
    }
  })();
}

/** Re-run detection (debug panel button). */
async function rescan() {
  beginScan();
  const started = performance.now();
  try {
    const result = await invoke<DetectResultLite>("detect");
    setScan(Math.round(performance.now() - started), result.pz_path);
    finishScan(result);
  } catch {
    scanPhase = "notfound";
    renderStatusLine();
  }
}

async function deleteAndRedownload() {
  setZbState({ kind: "deleting" });
  setFill(0);
  progressMap.clear();
  try {
    await invoke<string[]>("delete_zb");
    setZbState({ kind: "redownloading" });
    const lines = await syncZb();
    downloadFailed = false;
    const version = lines.find((line) => line.startsWith("version: "));
    setFill(100);
    setZbState({ kind: "ready", version: version?.replace("version: ", "") });
  } catch {
    downloadFailed = true;
    setZbState({ kind: "redownloadFailed" });
  } finally {
    finishDownload();
  }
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
// welcome wizard
// ---------------------------------------------------------------------------

function bindWizard() {
  for (const option of document.querySelectorAll<HTMLButtonElement>(".lang-option")) {
    option.addEventListener("click", () => {
      const lang = option.dataset.lang as Lang | undefined;
      if (lang) applyLang(lang);
    });
  }

  el("btn-continue")?.addEventListener("click", () =>
    switchPage("wizard-lang", "wizard-raccoon", "forward"),
  );

  el("btn-raccoon-back")?.addEventListener("click", () =>
    switchPage("wizard-raccoon", "wizard-lang", "back"),
  );

  el("btn-raccoon-next")?.addEventListener("click", () =>
    switchPage("wizard-raccoon", "wizard-oss", "forward"),
  );

  for (const input of document.querySelectorAll<HTMLInputElement>(".target-card input")) {
    input.addEventListener("change", () => updateInstallButton());
  }

  for (const row of document.querySelectorAll<HTMLButtonElement>(".oss-row, .provider")) {
    row.addEventListener("click", () => {
      const url = row.dataset.url;
      if (url) void openUrl(url);
    });
  }

  el("btn-oss-back")?.addEventListener("click", () =>
    switchPage("wizard-oss", "wizard-lang", "back"),
  );

  el("btn-install-back")?.addEventListener("click", () =>
    switchPage("wizard-install", "wizard-oss", "back"),
  );

  el("btn-oss-next")?.addEventListener("click", () => {
    switchPage("wizard-oss", "wizard-install", "forward");
    renderInstallPage();
  });

  el("btn-install")?.addEventListener("click", async () => {
    const button = el<HTMLButtonElement>("btn-install");
    if (!button || button.disabled) return;

    const pending = pendingTargets();
    const isRestore = pending.length === 0 && isInstalled();

    // M3 loading state in place of the button label
    button.disabled = true;
    button.classList.remove("is-danger");
    button.classList.add("loading");
    button.setAttribute("aria-label", t(isRestore ? "restoring" : "installing"));
    // inline SVG ring: renders reliably in WebView2, no text
    button.innerHTML =
      '<svg class="btn-spinner" viewBox="0 0 24 24" aria-hidden="true">' +
      '<circle cx="12" cy="12" r="9" fill="none" stroke="rgba(255,255,255,.28)" stroke-width="3"/>' +
      '<path d="M12 3a9 9 0 0 1 9 9" fill="none" stroke="#fff" stroke-width="3" stroke-linecap="round"/>' +
      "</svg>";
    const spinnerLabel = document.createElement("span");
    spinnerLabel.textContent = t(isRestore ? "restoring" : "installing");
    button.append(spinnerLabel);

    const started = performance.now();
    let failed = false;
    try {
      if (pending.length > 0) {
        await invoke<{ log: string[] }>("install", { targets: pending });
      } else if (isInstalled()) {
        await invoke<{ log: string[] }>("uninstall");
      }
    } catch (err) {
      failed = true;
      console.error(err);
      const hint = el("status-hint");
      if (hint) {
        hint.textContent = String(err).slice(0, 200);
        hint.hidden = false;
        window.setTimeout(() => {
          hint.hidden = true;
        }, 5000);
      }
    }

    // keep the spinner up for at least one second
    const elapsed = performance.now() - started;
    if (elapsed < 1000) {
      await new Promise((resolve) => window.setTimeout(resolve, 1000 - elapsed));
    }

    // re-check the real state before showing the result
    try {
      lastDetect = await invoke<DetectResultLite>("detect");
      finishScan(lastDetect);
    } catch (err) {
      failed = true;
      console.error(err);
    }

    button.classList.remove("loading");
    renderInstallPage();
    button.disabled = false;

    if (!failed) {
      button.animate(
        [
          { transform: "scale(1)" },
          { transform: "scale(1.04)" },
          { transform: "scale(1)" },
        ],
        { duration: 340, easing: "cubic-bezier(0.34, 1.56, 0.64, 1)" },
      );
    }
  });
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
    { duration: 320, easing: "cubic-bezier(0.05, 0.7, 0.1, 1)" },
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
  if (!button) return;
  if (pendingTargets().length > 0) {
    button.textContent = t("install_start");
    button.classList.remove("is-danger");
    return;
  }
  if (isInstalled()) {
    button.textContent = t("restore");
    button.classList.add("is-danger");
    return;
  }
  button.textContent = t("install_start");
  button.classList.remove("is-danger");
}

/** Reflect the real install state on the target page. */
function renderInstallPage() {
  const installed = isInstalled();
  const badge = el("install-badge");
  const button = el<HTMLButtonElement>("btn-install");
  const inputs = Array.from(document.querySelectorAll<HTMLInputElement>(".target-card input"));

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

  const known = MANIFEST_SOURCES.map((source) => source.id);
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
  const byId = new Map(MANIFEST_SOURCES.map((source) => [source.id, source]));
  const enabled = prefs
    .map((pref) => byId.get(pref.id))
    .filter((source): source is (typeof MANIFEST_SOURCES)[number] => Boolean(source));
  return enabled.length > 0 ? enabled : MANIFEST_SOURCES;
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
    const source = MANIFEST_SOURCES.find((entry) => entry.id === pref.id);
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

function promoEnabled() {
  return localStorage.getItem(PROMO_ON_KEY) !== "0";
}

function todayStamp() {
  const now = new Date();
  const pad = (value: number) => String(value).padStart(2, "0");
  return `${now.getFullYear()}-${pad(now.getMonth() + 1)}-${pad(now.getDate())}`;
}

/** The bundled page advertises its own emptiness, so a blank promo is never
 *  shown. Drop the marker (or point `open_promo` at a remote URL) to go live. */
async function promoHasContent(): Promise<boolean> {
  try {
    const response = await fetch("/promo/index.html", { cache: "no-store" });
    if (!response.ok) return false;
    const html = await response.text();
    return !html.includes("promo: empty");
  } catch {
    return false;
  }
}

async function maybeShowPromo() {
  if (!promoEnabled()) return;
  if (!(await promoHasContent())) return; // nothing to show: no stamp, no window
  if (localStorage.getItem(PROMO_LAST_KEY) === todayStamp()) return;
  localStorage.setItem(PROMO_LAST_KEY, todayStamp());
  try {
    await invoke("open_promo", { url: null });
  } catch {
    // the announcement is never allowed to break startup
  }
}

function bindPromo() {
  const box = document.getElementById("promo-toggle") as HTMLInputElement | null;
  if (!box) return;
  box.checked = promoEnabled();
  box.addEventListener("change", () => {
    localStorage.setItem(PROMO_ON_KEY, box.checked ? "1" : "0");
  });
}

/**
 * Test switch: makes every outbound request of this app fail on the spot,
 * without touching the machine's real connectivity. The state is remembered
 * so a restart keeps the offline case reproducible.
 */
const NET_OFF_KEY = "zb.netoff";

async function bindNetOff() {
  const box = document.getElementById("dbg-netoff") as HTMLInputElement | null;
  if (!box) return;

  const saved = localStorage.getItem(NET_OFF_KEY) === "1";
  box.checked = saved;
  try {
    await invoke<boolean>("set_net_off", { off: saved });
  } catch {
    // backend without the switch: leave it inert
  }

  box.addEventListener("change", () => {
    const off = box.checked;
    localStorage.setItem(NET_OFF_KEY, off ? "1" : "0");
    void invoke<boolean>("set_net_off", { off });
    const zb = document.getElementById("dbg-zb");
    if (zb && off) zb.textContent = "offline (test)";
  });
}

/**
 * Debug mode: `/` or `` ` `` toggles the panel and the replay button together.
 * Both stay hidden during normal use.
 */
function bindDebugToggle() {
  window.addEventListener("keydown", (event) => {
    if (event.key !== "/" && event.key !== "`") return;
    const target = event.target as HTMLElement | null;
    if (target && (target.tagName === "INPUT" || target.tagName === "TEXTAREA")) return;

    const panel = el("debug-panel");
    const replay = el("btn-replay");
    if (!panel) return;
    const show = panel.hidden;
    panel.hidden = !show;
    if (replay) replay.hidden = !show;
    event.preventDefault();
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

  titlebar?.addEventListener("dblclick", async (event) => {
    if ((event.target as HTMLElement).closest("button")) return;
    try {
      await appWindow.toggleMaximize();
    } catch (err) {
      console.error("toggleMaximize failed:", err);
    }
  });

  document
    .getElementById("win-min")
    ?.addEventListener("click", () => void appWindow.minimize());
  document
    .getElementById("win-max")
    ?.addEventListener("click", () => void appWindow.toggleMaximize());
  document
    .getElementById("win-close")
    ?.addEventListener("click", () => void appWindow.close());
}

// ---------------------------------------------------------------------------
// boot
// ---------------------------------------------------------------------------

window.addEventListener("DOMContentLoaded", () => {
  bindTitlebar();
  splitAuthors();
  bindBrandSpin();
  bindAuthorLinks();
  bindManualPanel();
  bindWizard();
  bindDebugToggle();
  bindSettings();
  bindPromo();
  applyLang(currentLang);
  startSteamWatcher();
  document.getElementById("btn-replay")?.addEventListener("click", () => void replaySplash());
  document.getElementById("btn-rescan")?.addEventListener("click", () => void rescan());
  document.getElementById("btn-del")?.addEventListener("click", () => void deleteAndRedownload());
  void bindNetOff();
  void syncWindowShape();
  void appWindow.onResized(() => void syncWindowShape());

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

  void bindProgress().then(runBackgroundWork);
});
