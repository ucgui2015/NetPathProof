#!/usr/bin/env bash
# The only place that knows how to start the coding agent, Grok Build (`grok`). Everything else
# in the pipeline talks to "an agent that reads .agent-in/ and leaves files in .agent-out/", so
# changing a flag, or the agent, is a change to this file alone.
#
#   run-agent.sh <role> <prompt-file>
#
# role: spec | plan | dev | verify
#
# What each role is allowed, from least to most:
#   spec    reads issue text written by the public, so it gets no shell, no editing and no web:
#           only the tools that read the repository. Its final answer is the specification.
#   plan    may edit and run commands inside the repository (to write the acceptance tests).
#   dev     the same; the Stop hook (stop-gate.sh) keeps it working until the checks pass.
#   verify  the same, but its edits are thrown away. Its final answer must match
#           prompts/verdict.schema.json, which Grok Build enforces.
#
# Left in .agent-out/ for the publish job:
#   run.json   how the run ended: stop reason, turns, cost, session id, error
#   spec.md | summary.md | verdict.json   taken from the agent's final answer where the role
#              calls for it (the agent writes its other files itself)
#
# Environment:
#   AGENT_WORKDIR   repository the agent works in (default: current directory)
#   XAI_API_KEY     API key for Grok Build
#   GROK_MODEL      optional model id (see `grok models`)
#   GROK_EFFORT     optional reasoning effort
#   AGENT_SANDBOX   optional sandbox profile, overriding the role's (for diagnosis)
#   AGENT_TIMEOUT   wall-clock limit, as understood by timeout(1) (default 45m)
#   AGENT_CMD       test hook: run this instead of grok, as
#                   $AGENT_CMD <role> <prompt-file> <workdir> <result-file>
#
# Flags and output format are taken from the Grok Build source and its bundled user guide
# (github.com/xai-org/grok-build, docs/user-guide 10, 14, 18, 22), read on 2026-12-20.
set -euo pipefail

role=${1:?role}
prompt_file=${2:?prompt file}
workdir=${AGENT_WORKDIR:-$PWD}
here=$(cd "$(dirname "$0")" && pwd)
out="$workdir/.agent-out"
mkdir -p "$out"

args=(
  --no-auto-update
  --cwd "$workdir"
  # The prompt goes in as text, read here. The sandbox covers the whole grok process from its
  # start, and `strict` reads only the work tree and ~/.grok, so grok cannot open a prompt file
  # that sits in the trusted checkout next to it.
  "--single=$(cat "$prompt_file")"
  # One JSON object on stdout when the run ends: the final answer and how the run went.
  --output-format json
  # Load this repository's own rules: AGENTS.md, the permission rules in .grok/config.toml and
  # .claude/settings.json, and the Stop hook. A headless run skips them without this. They are
  # protected paths, so what gets loaded is what a maintainer wrote.
  --trust
  # Inputs are files and outputs are files. The agent has no reason to reach the web.
  --disable-web-search
)

case "$role" in
  spec)
    sandbox=strict
    args+=(--max-turns 40 --tools "read_file,grep,list_dir")
    ;;
  plan)
    sandbox=workspace
    args+=(--max-turns 80 --always-approve)
    ;;
  dev)
    sandbox=workspace
    args+=(--max-turns 200 --always-approve)
    ;;
  verify)
    sandbox=workspace
    args+=(--max-turns 120 --always-approve --json-schema "$(cat "$here/prompts/verdict.schema.json")")
    ;;
  *)
    echo "run-agent: unknown role '$role'" >&2
    exit 64
    ;;
esac
args+=(--sandbox "${AGENT_SANDBOX:-$sandbox}")

# Deny rules hold in every permission mode, always-approve included.
for rule in 'Bash(git push *)' 'Bash(gh *)' 'Bash(sudo *)' 'Bash(curl *)' 'Bash(wget *)' 'WebFetch' 'WebSearch'; do
  args+=(--deny "$rule")
done
if [ -n "${GROK_MODEL:-}" ]; then args+=(--model "$GROK_MODEL"); fi
if [ -n "${GROK_EFFORT:-}" ]; then args+=(--effort "$GROK_EFFORT"); fi

result=$(mktemp)
status=0

if [ -n "${AGENT_CMD:-}" ]; then
  # shellcheck disable=SC2086
  $AGENT_CMD "$role" "$prompt_file" "$workdir" "$result" || status=$?
else
  : "${XAI_API_KEY:?XAI_API_KEY is not set}"

  if [ -n "${CI:-}" ]; then
    # The runner's own Grok configuration, from the trusted checkout. It keeps secrets out of
    # the environment of the commands the agent runs. The sandbox makes this file read-only to
    # the agent.
    grok_home=${GROK_HOME:-$HOME/.grok}
    mkdir -p "$grok_home/hooks"
    cp "$here/grok/ci-config.toml" "$grok_home/config.toml"
    # The Stop hook, as the runner's own hook. Grok Build finds a project's hooks through the
    # git root, and it cannot open a SHA-256 repository such as this one ("unknown object
    # format 'sha256'"), so the hook in .claude/settings.json is never loaded from the work
    # tree. This is the same entry, taken from the trusted checkout; should a later version
    # load both, an identical hook runs once.
    jq '{hooks: .hooks}' "$here/../../.claude/settings.json" >"$grok_home/hooks/npp-project.json"
    # For the job log: the version, and the rules and hooks this run loads.
    {
      grok --version
      (cd "$workdir" && grok --trust inspect </dev/null)
    } >&2 || true
  fi
  # Nothing carries over between runs except what is in the repository and in .agent-in/.
  export GROK_MEMORY=0

  limit=()
  if command -v timeout >/dev/null 2>&1; then
    limit=(timeout "${AGENT_TIMEOUT:-45m}")
  fi
  ${limit[@]+"${limit[@]}"} grok "${args[@]}" >"$result" || status=$?
fi

# How the run ended. An error object ({"type":"error","message":...}) or output that is not
# JSON at all both end up as an "error" here.
if ! jq '{
      stopReason: (.stopReason // null),
      turns: (.num_turns // null),
      costUsd: (.total_cost_usd // null),
      sessionId: (.sessionId // null),
      error: (if .type == "error" then (.message // "unknown error") else null end)
    }' "$result" >"$out/run.json" 2>/dev/null; then
  jq -n --arg e "the agent printed no result (exit status $status)" \
    '{stopReason: null, turns: null, costUsd: null, sessionId: null, error: $e}' >"$out/run.json"
fi
jq -c --argjson status "$status" '. + {exitStatus: $status}' "$out/run.json" >"$out/run.json.tmp" && mv "$out/run.json.tmp" "$out/run.json"
echo "run: $(cat "$out/run.json")"

answer=$(jq -r '.text // empty' "$result" 2>/dev/null || true)
case "$role" in
  spec)
    # The spec agent cannot write files. Its final answer is the specification.
    if [ -n "$answer" ]; then printf '%s\n' "$answer" >"$out/spec.md"; fi
    ;;
  dev)
    # If the agent forgot its summary file, its final answer is the next best thing.
    if [ ! -s "$out/summary.md" ] && [ -n "$answer" ]; then printf '%s\n' "$answer" >"$out/summary.md"; fi
    ;;
  verify)
    # The verdict is the schema-checked final answer, not a file the agent may or may not have
    # written correctly.
    if jq -e '.structuredOutput | type == "object"' "$result" >/dev/null 2>&1; then
      jq '.structuredOutput' "$result" >"$out/verdict.json"
    fi
    ;;
esac

rm -f "$result"
exit "$status"
