#!/usr/bin/env bash
# Mirror GitHub into Gitee: branches, tags, release assets, and the newest CI
# build. GitHub is the source of truth; Gitee is read-only distribution and
# never runs its own workflows.
#
# Required env:
#   GITEE_TOKEN   Gitee personal access token (projects scope)
#   GITEE_REPO    e.g. shinato/ZombieBuddy_PRO
#   GH_REPO       e.g. wu-bao/ZombieBuddy_PRO
#   GH_TOKEN      token for the GitHub API (GITHUB_TOKEN is fine)
#
# Optional:
#   EVENT_NAME    "workflow_run" also mirrors the triggering run's artifact
#   RUN_ID        the run to download artifacts from
#   BRANCH        default branch name (default: main)
set -euo pipefail

GITEE_REPO=${GITEE_REPO:?GITEE_REPO is required}
GH_REPO=${GH_REPO:?GH_REPO is required}
GITEE_TOKEN=${GITEE_TOKEN:?GITEE_TOKEN is required}
GH_TOKEN=${GH_TOKEN:?GH_TOKEN is required}
BRANCH=${BRANCH:-main}
GITEE_API="https://gitee.com/api/v5/repos/${GITEE_REPO}"
GH_API="https://api.github.com/repos/${GH_REPO}"
WORK=$(mktemp -d)
trap 'rm -rf "$WORK"' EXIT

say() { printf '\n== %s\n' "$*"; }
warn() { printf 'warning: %s\n' "$*" >&2; }

# --------------------------------------------------------------------------
# 1. code: every branch and tag, force-updated
# --------------------------------------------------------------------------
say "sync branches and tags"
REMOTE="https://oauth2:${GITEE_TOKEN}@gitee.com/${GITEE_REPO}.git"
git remote remove gitee >/dev/null 2>&1 || true
git remote add gitee "$REMOTE"
git fetch --prune origin
git push --prune gitee "+refs/remotes/origin/*:refs/heads/*" --force
git push gitee --tags --force

# --------------------------------------------------------------------------
# 2. file tree check: report anything present on one side only
# --------------------------------------------------------------------------
say "compare file trees"
gh_api_tree() {
  gh api "${GH_API}/git/trees/${BRANCH}?recursive=1" --jq \
    '.tree[] | select(.type=="blob") | .path' 2>/dev/null | sort -u || true
}
gitee_api_tree() {
  curl -fsS "${GITEE_API}/git/trees/${BRANCH}?recursive=1&access_token=${GITEE_TOKEN}" \
    | python3 -c 'import sys,json; d=json.load(sys.stdin); [print(x["path"]) for x in d.get("tree",[]) if x.get("type")=="blob"]' \
    | sort -u || true
}
gh_api_tree >"$WORK/gh.txt"
gitee_api_tree >"$WORK/gitee.txt"
MISSING=$(comm -23 "$WORK/gh.txt" "$WORK/gitee.txt" || true)
EXTRA=$(comm -13 "$WORK/gh.txt" "$WORK/gitee.txt" || true)
if [ -n "$MISSING" ]; then
  say "missing on gitee (will be pushed)"
  printf '%s\n' "$MISSING"
else
  echo "no files missing on gitee"
fi
if [ -n "$EXTRA" ]; then
  say "only on gitee (kept, not deleted)"
  printf '%s\n' "$EXTRA"
fi

# --------------------------------------------------------------------------
# 3. releases: create missing ones and upload missing assets
# --------------------------------------------------------------------------
# Gitee answers 200 with a literal `null` for a tag that has no release, so a
# successful HTTP call is not enough: validate the payload.
gitee_release_by_tag() {
  curl -fsS "${GITEE_API}/releases/tags/$1?access_token=${GITEE_TOKEN}" 2>/dev/null \
    | python3 -c '
import sys, json
try:
    d = json.load(sys.stdin)
except Exception:
    sys.exit(0)
if isinstance(d, dict) and d.get("id"):
    print(json.dumps(d))' 2>/dev/null || true
}

sync_release() {
  local tag=$1 name=$2 prerelease=$3
  local body existing id
  # `gh release list` has no body field, so read it per tag
  body=$(gh release view "$tag" --repo "$GH_REPO" --json body --jq '.body // ""' 2>/dev/null || true)
  existing=$(gitee_release_by_tag "$tag")
  if [ -z "$existing" ]; then
    say "create gitee release $tag"
    id=$(curl -fsS -X POST "${GITEE_API}/releases?access_token=${GITEE_TOKEN}" \
      --data-urlencode "tag_name=${tag}" \
      --data-urlencode "name=${name}" \
      --data-urlencode "body=${body}" \
      --data-urlencode "prerelease=${prerelease}" \
      --data-urlencode "target_commitish=${BRANCH}" \
      | python3 -c 'import sys,json; print(json.load(sys.stdin).get("id",""))')
  else
    id=$(printf '%s' "$existing" | python3 -c 'import sys,json; print(json.load(sys.stdin).get("id",""))')
    echo "release $tag already exists (id=$id)"
  fi
  if [ -z "$id" ]; then
    warn "could not create or find release $tag"
    return
  fi

  local have want missing
  have=$(gitee_release_by_tag "$tag" | python3 -c '
import sys,json
try:
    d=json.load(sys.stdin)
except Exception:
    d={}
print("\n".join(a.get("name","") for a in d.get("assets",[])))' 2>/dev/null || true)
  want=$(gh release view "$tag" --repo "$GH_REPO" --json assets --jq '.assets[].name' 2>/dev/null || true)
  missing=$(comm -23 <(printf '%s\n' "$want" | sed '/^$/d' | sort -u) \
                     <(printf '%s\n' "$have" | sed '/^$/d' | sort -u) || true)

  if [ -z "$missing" ]; then
    echo "  all assets present"
    return
  fi

  mkdir -p "$WORK/$tag"
  while IFS= read -r asset; do
    [ -n "$asset" ] || continue
    echo "  fetch $asset"
    timeout 300 gh release download "$tag" --repo "$GH_REPO" --pattern "$asset" \
      --dir "$WORK/$tag" --skip-existing >/dev/null 2>&1 \
      || warn "download failed: $asset"
  done <<<"$missing"

  for file in "$WORK/$tag"/*; do
    [ -f "$file" ] || continue
    base=$(basename "$file")
    echo "  upload $base"
    curl -fsS -X POST "${GITEE_API}/releases/${id}/attach_files?access_token=${GITEE_TOKEN}" \
      -F "file=@${file}" >/dev/null || warn "upload failed: $base"
  done
}

say "sync releases"
gh release list --repo "$GH_REPO" --limit 30 --json tagName,name,isPrerelease \
  | python3 -c '
import sys,json
for r in json.load(sys.stdin):
    if not r.get("tagName"):
        continue
    print("\t".join([r.get("tagName",""), r.get("name") or r.get("tagName",""),
                     "true" if r.get("isPrerelease") else "false"]))' \
  >"$WORK/releases.tsv"
while IFS=$'\t' read -r tag name prerelease; do
  [ -n "$tag" ] || continue
  sync_release "$tag" "$name" "$prerelease"
done <"$WORK/releases.tsv"

# --------------------------------------------------------------------------
# 4. newest CI build: overwrite the ci-latest prerelease
# --------------------------------------------------------------------------
if [ -n "${RUN_ID:-}" ]; then
  say "mirror CI artifact of run $RUN_ID"
  mkdir -p "$WORK/ci"
  got_ci=0
  if timeout 480 gh run download "$RUN_ID" --repo "$GH_REPO" --dir "$WORK/ci" >/dev/null 2>&1; then
    got_ci=1
  else
    warn "run $RUN_ID has no artifacts; trying the newest successful build"
    LATEST=$(gh run list --workflow=build --status success --limit 1 \
      --json databaseId --jq '.[0].databaseId // empty' 2>/dev/null || true)
    if [ -n "$LATEST" ] && timeout 480 gh run download "$LATEST" --repo "$GH_REPO" --dir "$WORK/ci" >/dev/null 2>&1; then
      echo "  using build $LATEST"
      got_ci=1
    fi
  fi
  if [ "$got_ci" = "1" ]; then
    CI_TAG="ci-latest"
    existing=$(gitee_release_by_tag "$CI_TAG")
    if [ -z "$existing" ]; then
      curl -fsS -X POST "${GITEE_API}/releases?access_token=${GITEE_TOKEN}" \
        --data-urlencode "tag_name=${CI_TAG}" \
        --data-urlencode "name=CI build" \
        --data-urlencode "body=Latest successful build, not a release." \
        --data-urlencode "prerelease=true" \
        --data-urlencode "target_commitish=${BRANCH}" >/dev/null || warn "creating $CI_TAG failed"
    fi
    CI_ID=$(gitee_release_by_tag "$CI_TAG" | python3 -c '
import sys, json
try:
    d = json.load(sys.stdin)
except Exception:
    d = {}
print(d.get("id", "") if isinstance(d, dict) else "")' 2>/dev/null || true)
    if [ -n "$CI_ID" ]; then
      find "$WORK/ci" -type f | while read -r file; do
        base=$(basename "$file")
        echo "  upload $base"
        curl -fsS -X POST "${GITEE_API}/releases/${CI_ID}/attach_files?access_token=${GITEE_TOKEN}" \
          -F "file=@${file}" >/dev/null || warn "upload failed: $base"
      done
    fi
  else
    warn "could not download artifacts for run $RUN_ID"
  fi
fi

say "done"
