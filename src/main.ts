import { invoke } from "@tauri-apps/api/core";

const logEl = document.querySelector<HTMLPreElement>("#log")!;

function log(message: string) {
  logEl.textContent = message;
}

function logLines(lines: string[]) {
  logEl.textContent = lines.join("\n");
}

function targets(): string[] {
  const out: string[] = [];
  if (document.querySelector<HTMLInputElement>("#t-json")!.checked) out.push("json");
  if (document.querySelector<HTMLInputElement>("#t-bat")!.checked) out.push("bat");
  if (document.querySelector<HTMLInputElement>("#t-steam")!.checked) out.push("steam");
  return out;
}

async function detect() {
  try {
    const result = await invoke<unknown>("detect");
    logLines(["=== detect ===", JSON.stringify(result, null, 2)]);
  } catch (err) {
    log(`detect failed:\n${String(err)}`);
  }
}

async function install() {
  try {
    const report = await invoke<{ log: string[] }>("install", { targets: targets() });
    logLines(["=== install ===", ...report.log]);
  } catch (err) {
    log(`install failed:\n${String(err)}`);
  }
}

async function uninstall() {
  try {
    const report = await invoke<{ log: string[] }>("uninstall");
    logLines(["=== uninstall ===", ...report.log]);
  } catch (err) {
    log(`uninstall failed:\n${String(err)}`);
  }
}

const PROXIES = ["https://gh-proxy.com", "https://githubproxy.cc"];

type ProxyChoice = "auto" | "gh-proxy" | "githubproxy" | "none";

function proxyChain(): (string | null)[] {
  const choice = (document.querySelector<HTMLSelectElement>("#proxy")?.value ??
    "auto") as ProxyChoice;
  switch (choice) {
    case "gh-proxy":
      return [PROXIES[0]];
    case "githubproxy":
      return [PROXIES[1]];
    case "none":
      return [null];
    default:
      // auto: try each mirror, then direct connection
      return [...PROXIES, null];
  }
}

async function withProxyFallback<T>(fn: (proxy: string | null) => Promise<T>): Promise<T> {
  let lastErr: unknown;
  for (const proxy of proxyChain()) {
    try {
      return await fn(proxy);
    } catch (err) {
      lastErr = err;
      if (proxy) {
        log(`代理 ${proxy} 失败，尝试下一个…\n${String(err)}`);
      }
    }
  }
  throw lastErr instanceof Error ? lastErr : new Error(String(lastErr));
}

async function download() {
  const base = document.querySelector<HTMLInputElement>("#zb-url")!.value.trim();
  if (!base) {
    log("请先填写下载基址，例如 https://your-server/zb");
    return;
  }
  try {
    const lines = await withProxyFallback((proxy) =>
      invoke<string[]>("download_zb", { baseUrl: base, proxy }),
    );
    logLines(["=== download ===", ...lines]);
  } catch (err) {
    log(`download failed:\n${String(err)}`);
  }
}

async function update() {
  const url = document.querySelector<HTMLInputElement>("#update-url")!.value.trim();
  if (!url) {
    log("请填写 update.json 地址");
    return;
  }
  try {
    const lines = await withProxyFallback((proxy) =>
      invoke<string[]>("sync_update", { manifestUrl: url, proxy }),
    );
    logLines(["=== update ===", ...lines]);
  } catch (err) {
    log(`update failed:\n${String(err)}`);
  }
}

async function launch() {
  try {
    log(await invoke<string>("launch"));
  } catch (err) {
    log(`launch failed:\n${String(err)}`);
  }
}

window.addEventListener("DOMContentLoaded", () => {
  document.querySelector("#btn-detect")!.addEventListener("click", detect);
  document.querySelector("#btn-download")!.addEventListener("click", download);
  document.querySelector("#btn-update")!.addEventListener("click", update);
  document.querySelector("#btn-install")!.addEventListener("click", install);
  document.querySelector("#btn-uninstall")!.addEventListener("click", uninstall);
  document.querySelector("#btn-launch")!.addEventListener("click", launch);
});
