/**
 * SPDX-License-Identifier: GPL-3.0-only
 * Copyright (C) 2026 吴泽浩 (Shinato / wu-bao). Licensed under GNU GPL v3 with an additional
 * term under section 7(b) (preserve the author attributions) — see LICENSE and
 * LICENSE-ADDITIONAL-TERMS.md at the root of this repository.
 */

import { getVersion } from "@tauri-apps/api/app";
import { emit, listen } from "@tauri-apps/api/event";
import { invoke } from "@tauri-apps/api/core";

const logEl = document.getElementById("log") as HTMLDivElement;
const stateEl = document.getElementById("state") as HTMLSpanElement;
const curVerEl = document.getElementById("cur-ver") as HTMLSpanElement;

function log(line: string, kind: "ok" | "warn" | "" = "") {
  const time = new Date().toLocaleTimeString("zh-CN", { hour12: false });
  const row = document.createElement("div");
  if (kind) row.className = kind;
  row.textContent = `[${time}] ${line}`;
  logEl.appendChild(row);
  logEl.scrollTop = logEl.scrollHeight;
}

function say(text: string) {
  stateEl.textContent = text;
}

/**
 * Fake release history. Mirrors the tags the real notes use so the preview
 * looks exactly like a real skip across several builds.
 */
const HISTORY: Record<string, string> = {
  "0.1.1": "【优化】下载体验\n【修复】汉化不完全的问题",
  "0.1.2": "【新增】版本模拟调试台\n【优化】安装向导布局",
  "0.1.3": "【修复】部分系统无法启动的问题",
  "0.1.4": "【新增】更新日志跨版本汇总\n【优化】下载速度",
  "0.1.5": "【修复】重启后更新提示重复出现",
};

const versions = Object.keys(HISTORY).sort((a, b) => a.localeCompare(b, undefined, { numeric: true }));

function cmp(a: string, b: string): number {
  const left = a.split(".").map((part) => Number.parseInt(part, 10) || 0);
  const right = b.split(".").map((part) => Number.parseInt(part, 10) || 0);
  for (let i = 0; i < Math.max(left.length, right.length); i += 1) {
    const diff = (left[i] ?? 0) - (right[i] ?? 0);
    if (diff !== 0) return diff;
  }
  return 0;
}

function noteFor(version: string): string {
  return HISTORY[version] ?? `【模拟】${version} 没有真实更新日志，这条是调试台生成的。`;
}

function summarize(from: string, to: string): string {
  const between = versions.filter((v) => cmp(v, from) > 0 && cmp(v, to) <= 0);
  const blocks = between.map((v) => `${v}\n${noteFor(v)}`);
  // a typed version is not in the release history: describe the target itself
  if (!HISTORY[to]) blocks.push(`${to}\n${noteFor(to)}`);
  const head =
    between.length > 1
      ? `从 ${from} 跨越 ${between.length} 个版本更新到 ${to}`
      : `从 ${from} 升级到 ${to}`;
  return blocks.length ? `${head}\n\n${blocks.join("\n\n")}` : head;
}

async function boot() {
  let version = "0.1.1";
  try {
    version = await getVersion();
    curVerEl.textContent = `v${version}`;
  } catch {
    curVerEl.textContent = "dev";
  }

  const netBox = document.getElementById("net-off") as HTMLInputElement;
  try {
    netBox.checked = await invoke<boolean>("net_off");
  } catch {
    /* command unavailable in dev web mode; leave unchecked */
  }

  netBox.addEventListener("change", async () => {
    try {
      await invoke("set_net_off", { off: netBox.checked });
      log(`模拟断网 ${netBox.checked ? "开启" : "关闭"}`, "warn");
    } catch (err) {
      log(`设置失败：${err}`, "warn");
    }
  });

  const customEl = document.getElementById("sim-version-custom") as HTMLInputElement;

  const srcNow = document.getElementById("src-now") as HTMLSpanElement;
  const srcCustom = document.getElementById("src-custom") as HTMLInputElement;
  let sourceRows: { id: string; name: string; url: string; proxy: string | null; enabled: boolean }[] = [];

  try {
    const saved = localStorage.getItem("zb.source.custom");
    const parsed = saved ? (JSON.parse(saved) as { url?: string }) : null;
    srcCustom.value = parsed && typeof parsed.url === "string" ? parsed.url : "";
  } catch {
    /* unreadable prefs: leave the field empty */
  }

  await listen<{
    sources: { id: string; name: string; url: string; proxy: string | null; enabled: boolean }[];
    current: { id: string; name: string } | null;
  }>("debug-sources-state", (event) => {
    sourceRows = event.payload.sources;
    srcNow.textContent = `当前：${event.payload.current?.name ?? "—"}`;
  });
  await emit("debug-sources-request");

  document.getElementById("btn-src-test")?.addEventListener("click", async () => {
    const enabled = sourceRows.filter((row) => row.enabled);
    if (!enabled.length) {
      log("没有启用的下载源", "warn");
      return;
    }
    const good: { name: string; ms: number }[] = [];
    for (const row of enabled) {
      try {
        const probe = await invoke<{ ok: boolean; ms: number; status: number | null; error: string | null }>(
          "probe_source",
          { url: row.url, proxy: row.proxy },
        );
        if (probe.ok && !probe.error) {
          good.push({ name: row.name, ms: probe.ms });
          log(`${row.name}: ${probe.ms} ms`, "ok");
        } else {
          log(`${row.name}: 失败 ${probe.error ?? `HTTP ${probe.status}`}`, "warn");
        }
      } catch (err) {
        log(`${row.name}: 探测失败 ${err}`, "warn");
      }
    }
    good.sort((a, b) => a.ms - b.ms);
    if (good.length) log(`最快：${good[0].name} ${good[0].ms} ms`, "ok");
  });

  const applyCustom = async (url: string) => {
    await emit("debug-source-custom", { url });
    await emit("debug-sources-request");
    log(`自定义源 → ${url || "已清除"}`);
  };

  document.getElementById("btn-src-apply")?.addEventListener("click", () => {
    void applyCustom(srcCustom.value.trim());
  });
  srcCustom.addEventListener("keydown", (event) => {
    if (event.key === "Enter") void applyCustom(srcCustom.value.trim());
  });
  document.getElementById("btn-src-clear")?.addEventListener("click", () => {
    srcCustom.value = "";
    void applyCustom("");
  });

  const gameEl = document.getElementById("game-version") as HTMLInputElement;
  try {
    const saved = localStorage.getItem("zb.veroverride");
    // only prefill a real version; anything else falls back to automatic
    gameEl.value = saved && /^\d+(\.\d+)*$/.test(saved) ? saved : "";
  } catch {
    /* localStorage unavailable: leave the field empty */
  }

  const applyGameVersion = async () => {
    const typed = gameEl.value.trim();
    await emit("debug-game-version", { version: typed });
    log(`游戏版本 → ${typed || "自动"}`);
  };

  document.getElementById("btn-game-version")?.addEventListener("click", () => {
    void applyGameVersion();
  });
  gameEl.addEventListener("keydown", (event) => {
    if (event.key === "Enter") void applyGameVersion();
  });

  document.getElementById("btn-sim")?.addEventListener("click", async () => {
    const target = customEl.value.trim();
    if (!/^\d+(\.\d+)*$/.test(target)) {
      log(`版本号无效：${target || "空"}`, "warn");
      return;
    }
    if (cmp(target, version) <= 0) {
      log(`目标版本 ${target} 不高于当前 ${version}，换一个再试`, "warn");
      return;
    }
    const notes = summarize(version, target);
    const steps =
      versions.filter((v) => cmp(v, version) > 0 && cmp(v, target) <= 0).length +
      (HISTORY[target] ? 0 : 1);
    say(`模拟中 → ${target}`);
    log(`模拟更新 ${version} → ${target}（跨度 ${steps}）`);
    await emit("debug-simulate-update", { version: target, notes });
    setTimeout(() => say("就绪"), 4200);
  });

  document.getElementById("btn-sim-clear")?.addEventListener("click", () => {
    void emit("debug-clear-update");
    log("已清除更新提示");
  });

  document.getElementById("btn-rescan")?.addEventListener("click", () => {
    void emit("debug-rescan");
    log("已请求重新扫描");
  });

  document.getElementById("btn-delete")?.addEventListener("click", () => {
    void emit("debug-delete");
    log("已请求删除并重下", "warn");
  });

  document.getElementById("btn-restart")?.addEventListener("click", async () => {
    log("正在重启…", "warn");
    try {
      await invoke("restart_app");
    } catch (err) {
      log(`重启失败：${err}`, "warn");
    }
  });

  log("调试台已连接", "ok");
}

void boot();
