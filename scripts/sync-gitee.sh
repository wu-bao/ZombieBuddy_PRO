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
  local tag=$1 attempt payload parsed
  for attempt in 1 2 3; do
    payload=$(curl -sS "${GITEE_API}/releases/tags/${tag}?access_token=${GITEE_TOKEN}" 2>/dev/null || true)
    parsed=$(printf '%s' "$payload" | python3 -c '
import sys, json
try:
    d = json.load(sys.stdin)
except Exception:
    sys.exit(0)
if isinstance(d, dict) and d.get("id"):
    print(json.dumps(d))' 2>/dev/null || true)
    if [ -n "$parsed" ]; then
      printf '%s\n' "$parsed"
      return 0
    fi
    # `null` is Gitee's authoritative "no release here" answer: stop retrying.
    case "$payload" in
      null|""|"[]") return 0 ;;
    esac
    sleep "$attempt"
  done
  return 0
}

# Fallback for the times /releases/tags/{tag} answers with something unusable
# (Gitee 5xx, throttling). One list call covers every tag we care about.
gitee_find_release() {
  curl -sS "${GITEE_API}/releases?page=1&per_page=100&access_token=${GITEE_TOKEN}" 2>/dev/null \
    | python3 -c '
import sys, json
tag = sys.argv[1]
try:
    rows = json.load(sys.stdin)
except Exception:
    sys.exit(0)
if not isinstance(rows, list):
    sys.exit(0)
for row in rows:
    if isinstance(row, dict) and row.get("tag_name") == tag and row.get("id"):
        print(json.dumps(row))
        break' "$1" 2>/dev/null || true
}

# POST a release and keep Gitee's error body: `curl -f` reports a bare 400 and
# throws away the reason. Echoes the new release id on success.
gitee_create_release() {
  local tag=$1 name=$2 body=$3 prerelease=$4 resp code payload
  resp=$(curl -sS -X POST "${GITEE_API}/releases?access_token=${GITEE_TOKEN}" \
    --data-urlencode "tag_name=${tag}" \
    --data-urlencode "name=${name}" \
    --data-urlencode "body=${body}" \
    --data-urlencode "prerelease=${prerelease}" \
    --data-urlencode "target_commitish=${BRANCH}" \
    -w $'\n__HTTP__%{http_code}' 2>/dev/null || true)
  code=$(printf '%s' "$resp" | tail -n1 | sed 's/^__HTTP__//')
  payload=$(printf '%s' "$resp" | sed '$d')
  case "$code" in
    200|201)
      printf '%s' "$payload" | python3 -c '
import sys, json
try:
    print(json.load(sys.stdin).get("id", ""))
except Exception:
    pass' 2>/dev/null || true
      return 0
      ;;
  esac
  warn "create ${tag} -> HTTP ${code:-none}: $(printf '%s' "$payload" | tr '\n' ' ' | head -c 300)"
  return 0
}

# Drop every attachment on the rolling ci-latest release. The next upload puts
# back exactly one copy of each file, keeping the release at a few assets.
prune_ci_assets() {
  local id=$1 attach
  curl -sS "${GITEE_API}/releases/${id}?access_token=${GITEE_TOKEN}" 2>/dev/null \
    | python3 -c '
import sys, json
try:
    d = json.load(sys.stdin)
except Exception:
    sys.exit(0)
for a in d.get("assets") or []:
    if isinstance(a, dict) and a.get("id"):
        print(a["id"])' 2>/dev/null \
    | while read -r attach; do
        [ -n "$attach" ] || continue
        curl -sS -X DELETE \
          "${GITEE_API}/releases/${id}/attach_files/${attach}?access_token=${GITEE_TOKEN}" \
          >/dev/null 2>&1 || warn "could not delete asset $attach"
      done
}

sync_release() {
  local tag=$1 name=$2 prerelease=$3
  local body existing id
  # `gh release list` has no body field, so read it per tag
  body=$(gh release view "$tag" --repo "$GH_REPO" --json body --jq '.body // ""' 2>/dev/null || true)
  existing=$(gitee_release_by_tag "$tag")
  if [ -z "$existing" ]; then
    existing=$(gitee_find_release "$tag")
  fi
  if [ -z "$existing" ]; then
    say "create gitee release $tag"
    id=$(gitee_create_release "$tag" "$name" "$body" "$prerelease")
    if [ -z "$id" ]; then
      # the POST may have lost a race with a release that appeared meanwhile
      existing=$(gitee_find_release "$tag")
      if [ -n "$existing" ]; then
        id=$(printf '%s' "$existing" | python3 -c 'import sys,json; print(json.load(sys.stdin).get("id",""))')
      fi
    fi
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
      existing=$(gitee_find_release "$CI_TAG")
    fi
    if [ -z "$existing" ]; then
      gitee_create_release "$CI_TAG" "CI build" \
        "Latest successful build, not a release." true >/dev/null
      existing=$(gitee_find_release "$CI_TAG")
    fi
    CI_ID=$(printf '%s' "$existing" | python3 -c '
import sys, json
try:
    d = json.load(sys.stdin)
except Exception:
    d = {}
print(d.get("id", "") if isinstance(d, dict) else "")' 2>/dev/null || true)
    if [ -n "$CI_ID" ]; then
      # Gitee does not replace same-named attachments, it appends. Without this
      # prune ci-latest grew to 189 assets (73 copies of the exe), and every
      # lookup had to pull that whole payload.
      prune_ci_assets "$CI_ID"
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
