#!/usr/bin/env node
// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 吴泽浩 (Shinato / wu-bao). Licensed under GNU GPL v3 with an additional
// term under section 7(b): preserve the author attributions.
// See LICENSE and LICENSE-ADDITIONAL-TERMS.md at the root of this repository.

// UI automation for the dev build, over the WebView2 DevTools protocol.
//
// The debug build opens 127.0.0.1:9333 (src-tauri/src/lib.rs, run()). Input is
// injected into the real webview and screenshots come from the page itself, so
// nothing here activates the window or moves the user's pointer. If the window
// is minimized it is parked off-screen (restored without activation) for the
// duration of one command and minimized again afterwards.
//
//   node scripts/zb-ui.mjs shot [out.png]
//   node scripts/zb-ui.mjs click "<css selector>" | click <x> <y>
//   node scripts/zb-ui.mjs hover <x> <y>
//   node scripts/zb-ui.mjs key Escape | Enter | Tab | Space | ArrowDown | ...
//   node scripts/zb-ui.mjs eval "<js>"
//   node scripts/zb-ui.mjs targets
//   node scripts/zb-ui.mjs window [minimize | restore]
//
// Coordinates are CSS pixels of the page viewport: the 948x704 window has a
// 24px transparent gutter, so a point (x, y) on the visible sheet is (x + 24,
// y + 24) here.

import { execFileSync } from "node:child_process";
import { existsSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import path from "node:path";
import { fileURLToPath } from "node:url";

const PORT = Number(process.env.ZB_UI_PORT || 9333);
const BASE = `http://127.0.0.1:${PORT}`;
const PS1 = path.join(path.dirname(fileURLToPath(import.meta.url)), "zb-ui-window.ps1");
const SAVE = path.join(tmpdir(), "zb-ui-placement.json");
const KEYS = {
  Escape: 27, Enter: 13, Tab: 9, Space: 32, Backspace: 8, Delete: 46,
  ArrowDown: 40, ArrowUp: 38, ArrowLeft: 37, ArrowRight: 39, Home: 36, End: 35,
};

const sleep = (ms) => new Promise((resolve) => setTimeout(resolve, ms));

function windowAction(action) {
  // windowsHide: no console window is created, so nothing flashes or takes focus
  const args = ["-NoProfile", "-WindowStyle", "Hidden", "-ExecutionPolicy", "Bypass", "-File", PS1, "-Action", action, "-SavePath", SAVE];
  return execFileSync("powershell.exe", args, { encoding: "utf8", windowsHide: true }).trim();
}

async function pageTarget() {
  const list = await (await fetch(`${BASE}/json/list`)).json();
  const pages = list.filter((t) => t.type === "page");
  // ZB_UI_TARGET=debug.html attaches to the debug console instead
  const wanted = process.env.ZB_UI_TARGET || "";
  return (wanted ? pages.find((t) => t.url.includes(wanted)) : pages.find((t) => !/debug\.html/.test(t.url))) ?? pages[0];
}

async function connect() {
  const target = await pageTarget();
  if (!target) throw new Error(`no page target at ${BASE}/json/list - is the dev build running?`);
  const ws = new WebSocket(target.webSocketDebuggerUrl);
  await new Promise((ok, err) => {
    ws.onopen = ok;
    ws.onerror = () => err(new Error(`websocket to ${target.webSocketDebuggerUrl} failed`));
  });
  let next = 1;
  const pending = new Map();
  ws.onmessage = (event) => {
    const message = JSON.parse(event.data);
    const entry = pending.get(message.id);
    if (!entry) return;
    pending.delete(message.id);
    if (message.error) entry.reject(new Error(message.error.message));
    else entry.resolve(message.result);
  };
  const send = (method, params = {}, timeoutMs = 15000) =>
    new Promise((resolve, reject) => {
      const id = next++;
      const timer = setTimeout(() => {
        pending.delete(id);
        reject(new Error(`${method} timed out after ${timeoutMs}ms`));
      }, timeoutMs);
      pending.set(id, {
        resolve: (value) => {
          clearTimeout(timer);
          resolve(value);
        },
        reject: (error) => {
          clearTimeout(timer);
          reject(error);
        },
      });
      ws.send(JSON.stringify({ id, method, params }));
    });
  return { send, close: () => ws.close() };
}

async function evaluate(send, expression) {
  const { result, exceptionDetails } = await send("Runtime.evaluate", { expression, returnByValue: true, awaitPromise: true });
  if (exceptionDetails) throw new Error(exceptionDetails.exception?.description ?? exceptionDetails.text);
  return result.value;
}

/** True when the page is producing frames; a hidden or minimized window is not. */
async function rendering(send) {
  try {
    await send("Runtime.evaluate", { expression: "new Promise(r => requestAnimationFrame(() => r(1)))", awaitPromise: true }, 1500);
    return true;
  } catch {
    return false;
  }
}

async function mouse(send, type, x, y, extra = {}) {
  await send("Input.dispatchMouseEvent", { type, x, y, button: "left", clickCount: 1, pointerType: "mouse", ...extra });
}

async function main() {
  const [command, ...args] = process.argv.slice(2);
  if (!command || command === "help") {
    console.log("usage: zb-ui.mjs <shot [out.png] | click <selector | x y> | hover x y | key <key> | eval <js> | targets | window [minimize|restore]>");
    return;
  }
  if (command === "window") {
    console.log(windowAction(args[0] ?? "state"));
    return;
  }
  if (command === "targets") {
    console.log(JSON.stringify(await (await fetch(`${BASE}/json/list`)).json(), null, 2));
    return;
  }

  const before = windowAction("state");
  // Park only a minimized window: it is in the background by definition. A
  // window the user is looking at is never touched — no activation, and no
  // demoting it to the background either. A foreground window renders its own
  // frames, so it needs no parking.
  const parked = /iconic=True/.test(before) && !/fgApp=True/.test(before);
  if (parked) {
    windowAction("park");
    await sleep(250);
  }
  const { send, close } = await connect();
  try {
    if (!(await rendering(send))) throw new Error("the page is not rendering (window hidden); screenshot and hover states would be stale");

    if (command === "eval") {
      const value = await evaluate(send, args.join(" "));
      console.log(typeof value === "string" ? value : JSON.stringify(value, null, 2));
    } else if (command === "shot") {
      const { data } = await send("Page.captureScreenshot", { format: "png" }, 20000);
      const out = args[0] ?? path.join(tmpdir(), "zb-ui-shot.png");
      writeFileSync(out, Buffer.from(data, "base64"));
      console.log(out);
    } else if (command === "key") {
      const key = args[0];
      if (!key) throw new Error("key name required");
      const code = KEYS[key] ? key : `Key${key.toUpperCase()}`;
      const base = { key, code, windowsVirtualKeyCode: KEYS[key] ?? key.toUpperCase().charCodeAt(0), modifiers: args.includes("shift") ? 8 : 0 };
      await send("Input.dispatchKeyEvent", { type: "keyDown", ...base, text: key === "Enter" ? "\r" : key.length === 1 ? key : undefined });
      await send("Input.dispatchKeyEvent", { type: "keyUp", ...base });
      console.log(`key ${key}`);
    } else if (command === "click" || command === "hover") {
      let x;
      let y;
      if (args.length >= 2 && args.every((a) => /^\d+(\.\d+)?$/.test(a))) {
        [x, y] = args.map(Number);
      } else {
        const selector = args.join(" ");
        const rect = await evaluate(send, `(() => { const el = document.querySelector(${JSON.stringify(selector)}); if (!el) return null; el.scrollIntoView({ block: "nearest" }); const r = el.getBoundingClientRect(); return { x: r.left + r.width / 2, y: r.top + r.height / 2 }; })()`);
        if (!rect) throw new Error(`no element matches ${selector}`);
        ({ x, y } = rect);
      }
      await mouse(send, "mouseMoved", x, y, { button: "none" });
      if (command === "click") {
        await mouse(send, "mousePressed", x, y);
        await mouse(send, "mouseReleased", x, y);
      }
      console.log(`${command} ${Math.round(x)},${Math.round(y)}`);
    } else {
      throw new Error(`unknown command: ${command}`);
    }
  } finally {
    close();
    if (parked) windowAction("unpark");
    // The contract is "never in front": say so loudly if this command pulled
    // the app forward. A window the user put there themselves is not ours.
    if (!/fgApp=True/.test(before) && /fgApp=True/.test(windowAction("state"))) {
      console.error("warning: this command brought the app window to the foreground");
      process.exitCode = 3;
    }
  }
}

main().catch((error) => {
  console.error(existsSync(PS1) ? error.message : `missing ${PS1}`);
  process.exit(1);
});
