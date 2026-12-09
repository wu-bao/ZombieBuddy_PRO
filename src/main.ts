import { invoke } from "@tauri-apps/api/core";
import { getCurrentWindow } from "@tauri-apps/api/window";

const appWindow = getCurrentWindow();

// ---------------------------------------------------------------------------
// types mirroring the Rust side
// ---------------------------------------------------------------------------

interface DetectResult {
  steam_path: string | null;
  pz_path: string | null;
  zb_libs: string | null;
  files_installed: string[];
  json_patched: boolean;
  bat_patched: boolean;
  steam_patched: boolean;
  steam_running: boolean;
  steam_launch_options: string | null;
  errors: string[];
}

interface InstallReport {
  copied: boolean;
  json_changed: boolean;
  bat_changed: boolean;
  steam_changed: boolean;
  log: string[];
}

type Level = "info" | "ok" | "warn" | "err" | "head";
type ProxyChoice = "auto" | "gh-proxy" | "githubproxy" | "none";

const PROXIES = ["https://gh-proxy.com", "https://githubproxy.cc"];

// ---------------------------------------------------------------------------
// DOM helpers
// ---------------------------------------------------------------------------

function $<T extends Element = HTMLElement>(selector: string): T {
  const el = document.querySelector(selector);
  if (!el) throw new Error(`missing element: ${selector}`);
  return el as T;
}

const logEl = $<HTMLPreElement>("#log");
const logEmpty = $("#log-empty");

// ---------------------------------------------------------------------------
// log
// ---------------------------------------------------------------------------

function classify(line: string): Level {
  const s = line.toLowerCase();
  if (/(skipped|warning|not patched|was not)/.test(s)) return "warn";
  if (/(error|failed|mismatch|denied|missing|not found|cannot|unavailable)/.test(s)) return "err";
  if (/(patched|updated|copied|started|imported|up to date|opened|already|not needed|version:)/.test(s))
    return "ok";
  return "info";
}

function appendLog(lines: string | string[], level?: Level) {
  const list = Array.isArray(lines) ? lines : [lines];
  for (const line of list) {
    const span = document.createElement("span");
    span.className = `log-line l-${level ?? classify(line)}`;
    span.textContent = line;
    logEl.appendChild(span);
    logEl.appendChild(document.createTextNode("\n"));
  }
  logEmpty.classList.toggle("hidden", logEl.childNodes.length > 0);
  logEl.scrollTop = logEl.scrollHeight;
}

function section(title: string) {
  const ts = new Date().toLocaleTimeString("zh-CN", { hour12: false });
  appendLog(`\n── ${title} · ${ts} ──`, "head");
}

// ---------------------------------------------------------------------------
// busy guard: one long task at a time, all buttons disabled while running
// ---------------------------------------------------------------------------

let busy = false;

function actionButtons(): HTMLButtonElement[] {
  return Array.from(document.querySelectorAll<HTMLButtonElement>("button.btn"));
}

function setBusy(on: boolean) {
  busy = on;
  $("#busybar").hidden = !on;
  document.body.classList.toggle("busy", on);
  for (const button of actionButtons()) button.disabled = on;
}

async function task(label: string, fn: () => Promise<void>) {
  if (busy) return;
  section(label);
  setBusy(true);
  const started = performance.now();
  let ok = true;
  try {
    await fn();
  } catch (err) {
    ok = false;
    appendLog(String(err), "err");
  } finally {
    const ms = Math.round(performance.now() - started);
    appendLog(`[${label}] ${ok ? "完成" : "失败"} · ${ms} ms`, ok ? "ok" : "err");
    setBusy(false);
  }
}

// ---------------------------------------------------------------------------
// proxy fallback
// ---------------------------------------------------------------------------

function proxyChain(): (string | null)[] {
  const choice = ($<HTMLSelectElement>("#proxy").value || "auto") as ProxyChoice;
  switch (choice) {
    case "gh-proxy":
      return [PROXIES[0]];
    case "githubproxy":
      return [PROXIES[1]];
    case "none":
      return [null];
    default:
      return [...PROXIES, null];
  }
}

async function withProxyFallback<T>(fn: (proxy: string | null) => Promise<T>): Promise<T> {
  let lastErr: unknown;
  for (const proxy of proxyChain()) {
    try {
      if (proxy) appendLog(`→ 尝试代理 ${proxy}`, "info");
      return await fn(proxy);
    } catch (err) {
      lastErr = err;
      appendLog(proxy ? `代理 ${proxy} 失败：${err}` : `直连失败：${err}`, "warn");
    }
  }
  throw new Error(lastErr instanceof Error ? lastErr.message : String(lastErr));
}

// ---------------------------------------------------------------------------
// status rendering
// ---------------------------------------------------------------------------

function setBadge(key: string, on: boolean) {
  const badge = document.querySelector<HTMLElement>(`.badge[data-key="${key}"]`);
  if (!badge) return;
  badge.classList.toggle("on", on);
}

/** Keep the drive and the tail (folder name) visible; elide the middle. */
function shortenPath(path: string, max = 40): string {
  if (path.length <= max) return path;
  const tailLen = Math.floor(max * 0.62);
  let head = path.slice(0, max - tailLen - 1);
  if (head.endsWith("\\")) head = head.slice(0, -1);
  let tail = path.slice(-tailLen);
  // Start the tail on a separator so the ellipsis never cuts a folder name.
  const sep = tail.indexOf("\\");
  if (sep > 0) tail = tail.slice(sep);
  return `${head}\\…${tail}`;
}

function renderStatus(result: DetectResult) {
  const pzPath = $("#pz-path");
  if (result.pz_path) {
    pzPath.textContent = shortenPath(result.pz_path);
    pzPath.title = result.pz_path;
  } else {
    pzPath.textContent = "未找到游戏目录";
    pzPath.title = result.errors.join("\n");
  }

  const steamSub = $("#steam-path");
  steamSub.classList.toggle("err", !result.steam_path && result.errors.length > 0);
  if (result.steam_path) {
    steamSub.textContent = `Steam: ${shortenPath(result.steam_path, 46)}`;
    steamSub.title = result.steam_path;
  } else {
    steamSub.textContent = result.errors[0] ?? "";
    steamSub.title = result.errors.join("\n");
  }

  const count = result.files_installed.length;
  const fileBox = $("#zb-files");
  fileBox.replaceChildren();
  const dot = document.createElement("span");
  dot.className = `dot ${count === 2 ? "dot-ok" : count > 0 ? "dot-warn" : "dot-idle"}`;
  const text = document.createElement("span");
  text.className = "ov-text";
  text.textContent = count === 2 ? "已就位（2/2）" : count === 0 ? "未安装" : `不完整（${count}/2）`;
  fileBox.append(dot, text);

  const libs = $("#zb-libs");
  if (result.zb_libs) {
    libs.textContent = `工坊源：${shortenPath(result.zb_libs)}`;
    libs.title = result.zb_libs;
  } else {
    libs.textContent = "工坊源未找到 · 可直接从 GitHub 下载";
    libs.title = "";
  }

  setBadge("json", result.json_patched);
  setBadge("bat", result.bat_patched);
  setBadge("steam", result.steam_patched);

  const patched = [result.json_patched, result.bat_patched, result.steam_patched].filter(Boolean).length;
  const hint = $("#inject-hint");
  hint.classList.toggle("warn", result.steam_running);
  if (result.steam_running) {
    hint.textContent = "Steam 正在运行 · 启动项退出时会被回写";
  } else {
    hint.textContent =
      patched === 3 ? "三路均已注入" : patched === 0 ? "未注入任何启动路径" : `${patched}/3 路已注入`;
  }

  $<HTMLInputElement>("#steam-options").value = result.steam_launch_options ?? "—";
}

async function refreshDetect(verbose: boolean): Promise<DetectResult | undefined> {
  try {
    const result = await invoke<DetectResult>("detect");
    renderStatus(result);
    if (verbose) {
      if (result.errors.length > 0) appendLog(result.errors, "warn");
      else appendLog("环境检测完成。", "ok");
    }
    return result;
  } catch (err) {
    appendLog(`检测失败：${err}`, "err");
    return undefined;
  }
}

// ---------------------------------------------------------------------------
// actions
// ---------------------------------------------------------------------------

function targets(): string[] {
  const picked: string[] = [];
  if ($<HTMLInputElement>("#t-json").checked) picked.push("json");
  if ($<HTMLInputElement>("#t-bat").checked) picked.push("bat");
  if ($<HTMLInputElement>("#t-steam").checked) picked.push("steam");
  return picked;
}

async function doInstall() {
  const picked = targets();
  appendLog(`注入目标：${picked.length > 0 ? picked.join(", ") : "（无，仅复制文件）"}`);
  const report = await invoke<InstallReport>("install", { targets: picked });
  appendLog(report.log);
  await refreshDetect(false);
}

async function doUninstall() {
  if (
    !confirm(
      "确定卸载？\n\n将删除游戏根目录的 zbNative.dll / ZombieBuddy.jar，并清除 JSON / BAT / Steam 三处注入。",
    )
  ) {
    appendLog("已取消卸载。", "warn");
    return;
  }
  const report = await invoke<InstallReport>("uninstall");
  appendLog(report.log);
  await refreshDetect(false);
}

async function doUpdate() {
  const url = $<HTMLInputElement>("#update-url").value.trim();
  if (!url) {
    appendLog("请先在高级设置里填写更新清单 URL。", "warn");
    return;
  }
  const lines = await withProxyFallback((proxy) =>
    invoke<string[]>("sync_update", { manifestUrl: url, proxy }),
  );
  appendLog(lines);
  await refreshDetect(false);
}

async function doDownload() {
  const base = $<HTMLInputElement>("#zb-url").value.trim();
  if (!base) {
    appendLog("请先在高级设置里填写自建下载基址。", "warn");
    return;
  }
  const lines = await withProxyFallback((proxy) =>
    invoke<string[]>("download_zb", { baseUrl: base, proxy }),
  );
  appendLog(lines);
  await refreshDetect(false);
}

async function doLaunch() {
  appendLog(await invoke<string>("launch"), "ok");
}

async function doImport() {
  appendLog(await invoke<string>("import_zb"));
  await refreshDetect(false);
}

async function doOpenWorkshop() {
  appendLog(await invoke<string>("open_zb_page"));
}

// ---------------------------------------------------------------------------
// log tools
// ---------------------------------------------------------------------------

async function copyLog() {
  const text = logEl.innerText;
  if (!text.trim()) {
    appendLog("日志为空，没有可复制的内容。", "warn");
    return;
  }
  try {
    await navigator.clipboard.writeText(text);
    appendLog("日志已复制到剪贴板。", "ok");
  } catch {
    const area = document.createElement("textarea");
    area.value = text;
    document.body.appendChild(area);
    area.select();
    document.execCommand("copy");
    area.remove();
    appendLog("日志已复制到剪贴板。", "ok");
  }
}

function clearLog() {
  logEl.replaceChildren();
  logEmpty.classList.remove("hidden");
}

// ---------------------------------------------------------------------------
// title bar
// ---------------------------------------------------------------------------

function bindTitlebar() {
  const titlebar = $("#titlebar");

  titlebar.addEventListener("mousedown", async (event) => {
    if (event.button !== 0) return;
    if ((event.target as HTMLElement).closest("button")) return;
    try {
      await appWindow.startDragging();
    } catch (err) {
      console.error("startDragging failed:", err);
    }
  });

  titlebar.addEventListener("dblclick", async (event) => {
    if ((event.target as HTMLElement).closest("button")) return;
    try {
      await appWindow.toggleMaximize();
    } catch (err) {
      console.error("toggleMaximize failed:", err);
    }
  });

  $("#win-min").addEventListener("click", () => void appWindow.minimize());
  $("#win-max").addEventListener("click", () => void appWindow.toggleMaximize());
  $("#win-close").addEventListener("click", () => void appWindow.close());
}

// ---------------------------------------------------------------------------
// boot
// ---------------------------------------------------------------------------

function bindProxyHint() {
  const labels: Record<ProxyChoice, string> = {
    auto: "自动",
    "gh-proxy": "gh-proxy.com",
    githubproxy: "githubproxy.cc",
    none: "直连",
  };
  const select = $<HTMLSelectElement>("#proxy");
  const hint = $("#proxy-hint");

  const saved = localStorage.getItem("zb.proxy");
  if (saved && saved in labels) select.value = saved;

  const sync = () => (hint.textContent = labels[select.value as ProxyChoice] ?? "自动");
  select.addEventListener("change", () => {
    localStorage.setItem("zb.proxy", select.value);
    sync();
  });
  sync();
}

/** Restore a text field from localStorage and save it on every edit. */
function persistInput(id: string, key: string) {
  const el = $<HTMLInputElement>(`#${id}`);
  const saved = localStorage.getItem(key);
  if (saved !== null) el.value = saved;
  el.addEventListener("input", () => localStorage.setItem(key, el.value));
}

window.addEventListener("DOMContentLoaded", () => {
  bindTitlebar();
  bindProxyHint();
  persistInput("update-url", "zb.updateUrl");
  persistInput("zb-url", "zb.baseUrl");

  $("#btn-detect").addEventListener("click", () => void task("重新检测", () => refreshDetect(true).then(() => undefined)));
  $("#btn-install").addEventListener("click", () => void task("安装 / 修复", doInstall));
  $("#btn-uninstall").addEventListener("click", () => void task("卸载", doUninstall));
  $("#btn-update").addEventListener("click", () => void task("检查更新", doUpdate));
  $("#btn-launch").addEventListener("click", () => void task("启动游戏", doLaunch));
  $("#btn-download").addEventListener("click", () => void task("从基址下载", doDownload));
  $("#btn-import").addEventListener("click", () => void task("从创意工坊导入", doImport));
  $("#btn-workshop").addEventListener("click", () => void task("打开创意工坊", doOpenWorkshop));
  $("#btn-copy-log").addEventListener("click", () => void copyLog());
  $("#btn-clear-log").addEventListener("click", clearLog);

  appendLog("ZombieBuddy_PRO 启动器已就绪，正在检测环境…", "info");
  void task("初始检测", () => refreshDetect(true).then(() => undefined));
});
