#!/usr/bin/env bash
# Commits what the developer agent produced to the pull request branch, then starts CI and the
# independent verification. Run from a clean checkout of the branch, at the commit the agent
# started from.
#
#   publish-dev.sh <pr> <agent-output-dir> <base-sha> <round>
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)
# shellcheck source=scripts/automation/lib.sh
. "$here/lib.sh"

pr=${1:?pull request}
out=${2:?agent output directory}
base=${3:?base sha}
round=${4:-1}

branch=$(gh api "repos/$GH_REPO/pulls/$pr" --jq .head.ref)
issue=$(issue_of_branch "$branch")
[ -n "$issue" ] || die "#$pr is not on an agent branch"

needs_human() {
  note=$(run_note "$out")
  gh pr comment "$pr" --body "The developer agent stopped without a usable result: $1${note:+ ($note)} See the [run]($(run_url)). Add \`agent:revise\` to try again, or take the branch over by hand."
  relabel "$pr" -plan:approved -agent:revise +needs-human
  die "$1"
}

[ "$(git rev-parse HEAD)" = "$base" ] || needs_human "the branch moved while the agent was working."
[ -s "$out/changes.patch" ] || needs_human "it changed nothing."
git apply --index --binary "$out/changes.patch" || needs_human "its changes do not apply cleanly."

warnings=$(mktemp)
if ! guard_output=$("$here/guard-paths.sh" dev "$base" "$warnings"); then
  needs_human "it changed files an agent may not touch:

\`\`\`
$guard_output
\`\`\`
"
fi

# The subject line comes from the agent, so it is reduced to one short printable line.
subject=$(head -n 1 "$out/commit-message.txt" 2>/dev/null | LC_ALL=C tr -cd '[:print:]' | cut -c1-72 || true)
[ -n "$subject" ] || subject="feat: implement #$issue"

git_identity
git commit --quiet -m "$subject" -m "Refs #$issue
Agent-Run: $(run_url)"
git push --quiet origin "HEAD:refs/heads/$branch"
commit=$(git rev-parse HEAD)

body=$(mktemp)
{
  echo "### Developer agent, round $round"
  echo
  if [ -s "$out/summary.md" ]; then
    cat "$out/summary.md"
  else
    echo "_The agent left no summary._"
  fi
  if [ -s "$warnings" ]; then
    echo
    echo "**For the reviewer** (found by the path guard, not by the agent):"
    echo
    cat "$warnings"
  fi
  echo
  footer "Commit ${commit}, CI and independent verification started," "$out"
} >"$body"
clip "$body"
gh pr comment "$pr" --body-file "$body"

relabel "$pr" -plan:approved -agent:revise -stage:plan-review -stage:human-review -needs-human +stage:verify

# A push made with the workflow token does not start other workflows, so they are started here.
default_branch=$(gh api "repos/$GH_REPO" --jq .default_branch)
gh workflow run ci.yml --ref "$branch"
gh workflow run agent-verify.yml --ref "$default_branch" -f "pr=$pr" -f "round=$round"
