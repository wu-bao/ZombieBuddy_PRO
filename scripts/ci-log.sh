#!/usr/bin/env bash
# Follow a GitHub Actions run from the terminal.
#
#   ./scripts/ci-log.sh                 # newest run of any workflow
#   ./scripts/ci-log.sh mods-full       # newest run of one workflow
#   ./scripts/ci-log.sh 48627567787     # a specific run id
#   ./scripts/ci-log.sh 48627567787 1   # ...and append the downloadable log
#
# Polls the run's log every few seconds and prints only the new lines, so a
# 12-minute sweep shows its progress instead of dumping everything at the end.
set -euo pipefail

REPO=${GH_REPO:-wu-bao/ZombieBuddy_PRO}
POLL=${POLL:-10}

arg=${1:-}
appendix=${2:-}

if [[ "$arg" =~ ^[0-9]+$ ]]; then
  run=$arg
else
  if [ -n "$arg" ]; then
    run=$(gh run list --repo "$REPO" --workflow "$arg" --limit 1 \
      --json databaseId --jq '.[0].databaseId // empty')
  else
    run=$(gh run list --repo "$REPO" --limit 1 \
      --json databaseId --jq '.[0].databaseId // empty')
  fi
fi

if [ -z "$run" ]; then
  echo "no run found" >&2
  exit 1
fi

echo "watching run $run on $REPO (poll ${POLL}s)"
gh run view "$run" --repo "$REPO" \
  --json workflowName,displayTitle,headBranch,status,conclusion,url \
  --jq '"\(.workflowName) | \(.headBranch) | \(.status)\(.conclusion|if . then " / " + . else "" end)\n\(.url)"'

tmp=$(mktemp)
trap 'rm -f "$tmp"' EXIT
printed=0

while :; do
  # `--log` fails loudly while the run is still going; keep the previous file
  # in that case instead of wiping what we already printed.
  if gh run view "$run" --repo "$REPO" --log > "$tmp.new" 2>/dev/null; then
    mv "$tmp.new" "$tmp"
  else
    rm -f "$tmp.new"
  fi

  total=$(wc -l < "$tmp" 2>/dev/null || echo 0)
  if [ "$total" -gt "$printed" ]; then
    tail -n "+$((printed + 1))" "$tmp"
    printed=$total
  fi

  status=$(gh run view "$run" --repo "$REPO" --json status --jq '.status' 2>/dev/null || echo unknown)
  if [ "$status" = "completed" ]; then
    conclusion=$(gh run view "$run" --repo "$REPO" --json conclusion --jq '.conclusion' 2>/dev/null || echo '?')
    echo
    echo "== run $run finished: $conclusion"
    break
  fi
  sleep "$POLL"
done

# The readable summary GitHub renders on the run page is not in --log.
if [ "${appendix:-}" != "" ]; then
  echo
  echo "== annotated log"
  gh run view "$run" --repo "$REPO" --log-failed 2>/dev/null || echo "(no failed steps)"
fi

# A sweep also uploads its own log; pull it when asked.
if [ "${FETCH_ARTIFACTS:-0}" = "1" ]; then
  dest=${ARTIFACT_DIR:-.cache/ci}
  mkdir -p "$dest"
  echo
  echo "== artifacts -> $dest"
  gh run download "$run" --repo "$REPO" --dir "$dest" 2>&1 | tail -5 || true
  ls -la "$dest" 2>/dev/null | tail -10
fi
