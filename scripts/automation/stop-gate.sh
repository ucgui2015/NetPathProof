#!/usr/bin/env bash
# Stop hook: an agent may not end its turn while the checks for the code it touched fail.
#
# One script, two agents. It is registered in .claude/settings.json, which Claude Code reads and
# which Grok Build reads too (for a trusted folder), with the same contract: the event arrives
# as JSON on stdin, and exit 2 sends stderr back to the agent as the reason to keep working.
#
# It stays out of the way when nothing relevant changed, and when the current state of the tree
# has already passed. After a number of failed attempts in one session it lets the turn end and
# says so, rather than looping for ever. (Grok Build has its own cap of 8 as well.)
#
# In the CI pipeline it applies to the developer agent only. The planning agent writes tests
# that are meant to fail, and the verifier writes tests to break things: neither can be held to
# "everything passes".
set -u

max_blocks=3
input=$(cat)

[ "${NPP_SKIP_STOP_GATE:-}" = 1 ] && exit 0
cd "${CLAUDE_PROJECT_DIR:-.}" 2>/dev/null || exit 0
root=$(git rev-parse --show-toplevel 2>/dev/null) || exit 0
cd "$root" || exit 0
gate="$root/scripts/automation/verify.sh"
[ -x "$gate" ] || exit 0

field() { printf '%s' "$input" | jq -r "$1" 2>/dev/null; }

# Grok Build also fires Stop when a session closes, with nothing left to continue. Claude Code
# sends no reason at all.
reason=$(field '.reason // "end_turn"')
[ "$reason" = end_turn ] || exit 0

# .agent-in/ exists only in the pipeline, where the workflow records the agent's role in it.
if [ -d .agent-in ]; then
  [ "$(cat .agent-in/role 2>/dev/null)" = dev ] || exit 0
  max_blocks=6
fi

suites=$("$gate" --changed --dry-run 2>/dev/null)
[ -z "$suites" ] && exit 0

state_dir="$(git rev-parse --absolute-git-dir)/npp-stop-gate"
mkdir -p "$state_dir"
session=$(field '.session_id // .sessionId // "unknown"' | tr -cd 'A-Za-z0-9_-')
[ -n "$session" ] || session=unknown
blocks_file="$state_dir/blocks-$session"

base=$(git merge-base HEAD origin/main 2>/dev/null || git rev-parse HEAD)
fingerprint=$({
  git rev-parse HEAD
  git diff "$base" --
  git ls-files --others --exclude-standard | LC_ALL=C sort | while IFS= read -r f; do
    [ -f "$f" ] && shasum -a 256 "$f"
  done
} | shasum -a 256 | cut -d' ' -f1)

if [ "$(cat "$state_dir/passed" 2>/dev/null)" = "$fingerprint" ]; then
  exit 0
fi

# A hook inherits the agent's environment, API key included, and the checks run code the agent
# just wrote. That code gets no secrets.
for name in $(env | sed -n 's/^\([A-Za-z_][A-Za-z0-9_]*\)=.*/\1/p' | grep -Ei 'KEY|SECRET|TOKEN'); do
  unset "$name"
done

if output=$("$gate" --changed 2>&1); then
  echo "$fingerprint" >"$state_dir/passed"
  rm -f "$blocks_file"
  exit 0
fi

blocks=$(($(cat "$blocks_file" 2>/dev/null || echo 0) + 1))
echo "$blocks" >"$blocks_file"

if [ "$blocks" -gt "$max_blocks" ]; then
  rm -f "$blocks_file"
  jq -n --arg m "Stop gate: checks still fail after $max_blocks attempts, so the turn was allowed to end. Run scripts/automation/verify.sh --changed to see what fails." \
    '{systemMessage: $m}' 2>/dev/null
  exit 0
fi

{
  echo "The project checks fail for the code changed in this session (attempt $blocks of $max_blocks)."
  echo "Fix the cause and finish again. Do not weaken or delete a test to get past this."
  echo "If a failure has nothing to do with your change, say so plainly instead of working around it."
  echo
  printf '%s\n' "$output"
} >&2
exit 2
