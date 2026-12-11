#!/usr/bin/env python3
"""Upstream watcher for the ZombieBuddy mirrors.

Bandwidth profile (the VPS has a monthly traffic cap):
  * every run        : one small upstream releases API call (~10 KB)
  * not up to date   : POST workflow_dispatch (~1 KB), no file download
  * release is ready : download the two binaries once (13 MB) into /opt/zb

The GitHub Action does the heavy lifting (download, release, OSS upload);
this box only acts as a reliable clock and a slow fallback mirror.
"""
import hashlib
import json
import os
import sys
import urllib.request

UPSTREAM_API = (
    "https://api.github.com/repos/zed-0xff/ZombieBuddy/releases?per_page=10"
)
OUR_RELEASE = (
    "https://github.com/wu-bao/ZombieBuddy_PRO/releases/download/zb-latest"
)
DISPATCH = (
    "https://api.github.com/repos/wu-bao/ZombieBuddy_PRO"
    "/actions/workflows/sync-zb.yml/dispatches"
)
HOST = os.environ.get("ZB_MIRROR_HOST", "http://127.0.0.1:8082")
DIR = os.environ.get("ZB_MIRROR_DIR", "/opt/zb")
TOKEN = os.environ.get("GH_TOKEN", "")
UA = "zb-mirror/2"


def fetch(url, data=None, headers=None, timeout=60):
    req = urllib.request.Request(url, data=data, headers={"User-Agent": UA, **(headers or {})})
    with urllib.request.urlopen(req, timeout=timeout) as resp:
        return resp.read()


def upstream_version():
    raw = fetch(UPSTREAM_API, headers={"Accept": "application/vnd.github+json"})
    releases = json.loads(raw)
    jar_tag = dll_tag = None
    for rel in releases:  # newest first
        names = {asset.get("name") for asset in rel.get("assets", [])}
        if jar_tag is None and "ZombieBuddy.jar" in names:
            jar_tag = rel.get("tag_name")
        if dll_tag is None and "zbNative.dll" in names:
            dll_tag = rel.get("tag_name")
        if jar_tag and dll_tag:
            break
    if not jar_tag or not dll_tag:
        return None
    return f"{jar_tag}+{dll_tag}"


def our_release_version():
    try:
        return json.loads(fetch(OUR_RELEASE + "/update.json", timeout=30)).get("version")
    except Exception:
        return None


def local_version():
    try:
        with open(os.path.join(DIR, "update-server.json"), encoding="utf-8") as handle:
            return json.load(handle).get("version")
    except Exception:
        return None


def trigger_workflow():
    if not TOKEN:
        print("GH_TOKEN missing, cannot dispatch", file=sys.stderr)
        return False
    body = json.dumps({"ref": "main"}).encode()
    fetch(
        DISPATCH,
        data=body,
        headers={
            "Authorization": f"Bearer {TOKEN}",
            "Accept": "application/vnd.github+json",
            "Content-Type": "application/json",
        },
        timeout=30,
    )
    print("dispatched workflow")
    return True


def refresh_mirror():
    manifest = json.loads(fetch(OUR_RELEASE + "/update.json", timeout=30))
    for name, meta in manifest["files"].items():
        data = fetch(meta["url"])
        digest = hashlib.sha256(data).hexdigest()
        if digest != meta["sha256"]:
            raise SystemExit(f"sha256 mismatch for {name}")
        with open(os.path.join(DIR, name), "wb") as handle:
            handle.write(data)
        meta["url"] = HOST + "/" + name
    with open(os.path.join(DIR, "update-server.json"), "w", encoding="utf-8") as handle:
        json.dump(manifest, handle, indent=2)
    print("mirror refreshed to", manifest["version"])


def main():
    upstream = upstream_version()
    if not upstream:
        print("could not resolve upstream version", file=sys.stderr)
        sys.exit(1)
    ours = our_release_version()
    local = local_version()
    print(f"upstream={upstream} release={ours} local={local}")

    if ours == upstream:
        if local != upstream:
            refresh_mirror()
        else:
            print("up to date")
        return

    # our release is behind: ask GitHub Actions to publish, do not download yet
    trigger_workflow()


if __name__ == "__main__":
    main()
