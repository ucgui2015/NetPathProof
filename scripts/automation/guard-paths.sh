#!/usr/bin/env bash
# Decides whether the changes an agent produced may be committed. Runs in the publish job, on a
# clean checkout, after the agent's patch has been applied to the index. It never trusts what the
# agent says it changed: it reads the index.
#
#   guard-paths.sh <stage> <base-sha> [<warnings-file>]
#
# stage  plan  only acceptance tests may change
#        dev   anything may change except the protected paths
#
# Protected paths are the pipeline itself and the instructions agents run under. An agent that
# could edit them could remove its own limits, so only a person changes them.
#
# Exit 0: allowed (warnings, if any, are written to <warnings-file> for the reviewer).
# Exit 1: refused; the offending paths are printed.
set -u

stage=${1:?stage}
base=${2:?base sha}
warnings=${3:-/dev/null}

protected() {
  case "$1" in
    .github/* | .claude/* | .grok/* | scripts/automation/* | AGENTS.md | CLAUDE.md | LICENSE) return 0 ;;
    # The agent's scratch space is never committed.
    .agent-in/* | .agent-out/*) return 0 ;;
  esac
  return 1
}

is_test() {
  case "$1" in
    crates/*/tests/* | server/*/test/* | apps/client/tests/*) return 0 ;;
  esac
  return 1
}

refused=0
: >"$warnings"
warn() { echo "- $1" >>"$warnings"; }

changes=$(git diff --cached --name-status --no-renames "$base" --)
if [ -z "$changes" ]; then
  exit 0
fi

while IFS="$(printf '\t')" read -r status path; do
  [ -z "$path" ] && continue

  if protected "$path"; then
    echo "refused: $path is a protected path (pipeline or agent instructions)"
    refused=1
    continue
  fi

  case "$stage" in
    plan)
      if ! is_test "$path"; then
        echo "refused: $path is not an acceptance test (the plan stage may only add tests)"
        refused=1
      fi
      ;;
    dev)
      if is_test "$path" && [ "$status" != A ]; then
        warn "\`$path\` is an existing test that was $([ "$status" = D ] && echo deleted || echo modified). Check that it was not weakened."
      fi
      case "$path" in
        Cargo.lock | pnpm-lock.yaml | Cargo.toml | */Cargo.toml | package.json | */package.json)
          warn "\`$path\` changed: review any new or updated dependency." ;;
        apps/client/src-tauri/capabilities/* | apps/client/src-tauri/tauri.conf.json)
          warn "\`$path\` changed: check it against the look-don't-touch rule (docs/architecture.md 2.1)." ;;
        spec/* | presets/*)
          warn "\`$path\` changed: this is a format or target-list change, not only code." ;;
      esac
      ;;
    *)
      echo "guard-paths: unknown stage '$stage'" >&2
      exit 64
      ;;
  esac
done <<EOF
$changes
EOF

exit "$refused"
