/**
 * SPDX-License-Identifier: GPL-3.0-only
 * Copyright (C) 2026 吴泽浩 (Shinato / wu-bao). Licensed under GNU GPL v3 with an additional
 * term under section 7(b) (preserve the author attributions) — see LICENSE and
 * LICENSE-ADDITIONAL-TERMS.md at the root of this repository.
 */

import { getVersion } from "@tauri-apps/api/app";
import { emit } from "@tauri-apps/api/event";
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

function summarize(from: string, to: string): string {
  const between = versions.filter((v) => cmp(v, from) > 0 && cmp(v, to) <= 0);
  if (between.length === 0) return `从 ${from} 升级到 ${to}\n\n${HISTORY[to] ?? ""}`;
  if (between.length === 1) return `从 ${from} 升级到 ${between[0]}\n\n${HISTORY[between[0]]}`;
  let out = `从 ${from} 跨越 ${between.length} 个版本更新到 ${to}`;
  for (const v of between) out += `\n\n${v}\n${HISTORY[v]}`;
  return out;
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

  document.getElementById("btn-sim")?.addEventListener("click", async () => {
    const target = (document.getElementById("sim-version") as HTMLSelectElement).value;
    if (cmp(target, version) <= 0) {
      log(`目标版本 ${target} 不高于当前 ${version}，换一个再试`, "warn");
      return;
    }
    const notes = summarize(version, target);
    say(`模拟中 → ${target}`);
    log(`模拟更新 ${version} → ${target}（跨度 ${versions.filter((v) => v > version && v <= target).length}）`);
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
