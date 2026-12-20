#!/usr/bin/env bash
# The one quality gate. The Claude Code Stop hook, the agents in CI and people all run this
# script, so "passes" means the same thing everywhere. It mirrors .github/workflows/ci.yml.
#
#   verify.sh --all                 every check
#   verify.sh --changed [<base>]    only the suites touched since <base>
#                                   (default: the merge base with origin/main)
#   add --dry-run to print the suites that would run and exit
#
# Works on the repository that contains the current directory, not the one that contains this
# script: CI runs a trusted copy of the script against a checkout the agent has edited.
set -u

mode=--all
base=
dry_run=0
while [ $# -gt 0 ]; do
  case "$1" in
    --all) mode=--all ;;
    --changed)
      mode=--changed
      if [ $# -gt 1 ] && [ "${2#--}" = "$2" ]; then base=$2; shift; fi
      ;;
    --dry-run) dry_run=1 ;;
    *) echo "usage: verify.sh [--all | --changed [<base>]] [--dry-run]" >&2; exit 64 ;;
  esac
  shift
done

root=$(git rev-parse --show-toplevel 2>/dev/null) || { echo "verify: not inside a git repository" >&2; exit 64; }
cd "$root" || exit 64

rust=0
web=0
if [ "$mode" = --all ]; then
  rust=1
  web=1
else
  if [ -z "$base" ]; then
    base=$(git merge-base HEAD origin/main 2>/dev/null || git rev-parse HEAD)
  fi
  # Committed, staged, unstaged and untracked changes since the base.
  files=$({ git diff --name-only "$base" --; git ls-files --others --exclude-standard; } | sort -u)
  while IFS= read -r f; do
    case "$f" in
      "") ;;
      # The Tauri shell needs platform toolchains; ci.yml does not build it either.
      apps/client/src-tauri/*) ;;
      crates/* | Cargo.toml | Cargo.lock | presets/*) rust=1 ;;
      spec/* | i18n/*) rust=1; web=1 ;;
      apps/client/* | server/* | package.json | pnpm-lock.yaml | pnpm-workspace.yaml | scripts/check-i18n.mjs) web=1 ;;
    esac
  done <<EOF
$files
EOF
fi

if [ "$dry_run" = 1 ]; then
  [ "$rust" = 1 ] && echo rust
  [ "$web" = 1 ] && echo web
  exit 0
fi

if [ "$rust" = 0 ] && [ "$web" = 0 ]; then
  echo "verify: nothing to check"
  exit 0
fi

log=$(mktemp "${TMPDIR:-/tmp}/npp-verify.XXXXXX")
trap 'rm -f "$log"' EXIT
failed=0

run() {
  name=$1
  shift
  printf '• %s ... ' "$name"
  if "$@" >"$log" 2>&1; then
    echo ok
  else
    echo FAILED
    echo "  \$ $*"
    tail -n 40 "$log" | sed 's/^/  | /'
    failed=$((failed + 1))
  fi
}

vectors_digest() {
  find spec/test-vectors -type f | LC_ALL=C sort | xargs shasum -a 256 | shasum -a 256
}

# Regenerates the shared test vectors and fails if that changed them: a change to the check-code
# or policy logic must come with regenerated vectors.
vectors_fresh() {
  before=$(vectors_digest)
  pnpm -s gen:vectors || return 1
  if [ "$before" != "$(vectors_digest)" ]; then
    echo "spec/test-vectors was out of date. It has been regenerated: review and commit it."
    return 1
  fi
}

if [ "$web" = 1 ]; then
  if [ ! -d node_modules/.pnpm ]; then
    echo "• web checks ... FAILED"
    echo "  dependencies are not installed: run 'pnpm install --frozen-lockfile'"
    failed=$((failed + 1))
  else
    run "locale files" node scripts/check-i18n.mjs
    run "test vectors are up to date" vectors_fresh
    run "issuer tests" pnpm -s test:issuer
    run "typecheck" pnpm -s typecheck
    run "client UI build" pnpm -s build:client
  fi
fi

if [ "$rust" = 1 ]; then
  run "cargo fmt" cargo fmt --all --check
  run "cargo clippy" cargo clippy -p npp-core -p npp-cli --all-targets -- -D warnings
  run "cargo test" cargo test -p npp-core -p npp-cli
  run "cargo test (dev-keys)" cargo test -p npp-core -p npp-cli --features npp-core/dev-keys
fi

if [ "$failed" -gt 0 ]; then
  echo "verify: $failed check(s) failed"
  exit 1
fi
echo "verify: all checks passed"
