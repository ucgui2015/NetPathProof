#!/usr/bin/env bash
# Posts the specification the spec agent wrote as a comment on the issue, for a person to approve.
#
#   publish-spec.sh <issue> <agent-output-dir>
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)
# shellcheck source=scripts/automation/lib.sh
. "$here/lib.sh"

issue=${1:?issue}
out=${2:?agent output directory}
spec="$out/spec.md"

if [ ! -s "$spec" ]; then
  note=$(run_note "$out")
  gh issue comment "$issue" --body "The specification agent produced no specification${note:+ ($note)}. See the [run]($(run_url)). Re-apply \`agent:spec\` or comment \`/npp spec\` to try again."
  relabel "$issue" -agent:spec
  die "no spec.md in the agent output"
fi

body=$(mktemp)
{
  echo "$SPEC_MARKER"
  cat "$spec"
  echo
  echo "---"
  echo "**Gate 1: requirements.** Nothing is built until a maintainer approves this specification."
  echo
  echo "- Approve: $(approve_hint spec:approved 'approve spec')"
  echo "- Change it yourself: edit this comment. The edited text is what the agents will use."
  echo "- Ask for a rewrite: comment with what to change, then add \`agent:spec\` again or comment \`/npp spec\`."
  echo
  footer "Written by the specification agent" "$out"
} >"$body"
clip "$body"

gh issue comment "$issue" --body-file "$body"
relabel "$issue" -agent:spec +stage:spec-review
