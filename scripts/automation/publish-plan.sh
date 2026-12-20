#!/usr/bin/env bash
# Opens (or updates) the draft pull request for an issue: the plan as its description, and the
# acceptance tests as its first commit. Development does not start until a person approves it.
#
# Run from a clean checkout of the ref the agent worked on, at the commit it started from.
#
#   publish-plan.sh <issue> <agent-output-dir> <base-sha>
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)
# shellcheck source=scripts/automation/lib.sh
. "$here/lib.sh"

issue=${1:?issue}
out=${2:?agent output directory}
base=${3:?base sha}
branch="$BRANCH_PREFIX$issue"
plan="$out/plan.md"

fail() {
  note=$(run_note "$out")
  gh issue comment "$issue" --body "The planning agent did not produce a usable plan: $1${note:+ ($note)} See the [run]($(run_url)). Remove and re-add \`spec:approved\` to try again."
  die "$1"
}

[ -s "$plan" ] || fail "there is no plan.md in its output."
[ "$(git rev-parse HEAD)" = "$base" ] || fail "the branch moved while the agent was working."

if [ -s "$out/changes.patch" ]; then
  git apply --index --binary "$out/changes.patch" || fail "its changes do not apply cleanly."
fi
if ! guard_output=$("$here/guard-paths.sh" plan "$base"); then
  fail "it changed files the plan stage may not touch:

\`\`\`
$guard_output
\`\`\`
"
fi

git_identity
if git diff --cached --quiet; then
  git commit --quiet --allow-empty -m "chore: start work on #$issue"
else
  git commit --quiet -m "test: acceptance tests for #$issue" -m "These tests describe the approved specification and are expected to fail until it is implemented."
fi
git push --quiet origin "HEAD:refs/heads/$branch"

default_branch=$(gh api "repos/$GH_REPO" --jq .default_branch)
title=$(gh api "repos/$GH_REPO/issues/$issue" --jq .title)

body=$(mktemp)
{
  echo "$PLAN_MARKER"
  cat "$plan"
  echo
  echo "---"
  echo "Closes #$issue"
  echo
  echo "**Gate 2: plan.** No product code is written until a maintainer approves this plan and the acceptance tests in this pull request."
  echo
  echo "- Approve: $(approve_hint plan:approved 'approve plan')"
  echo "- Change it yourself: edit this description. The edited text is what the developer agent will follow."
  echo
  footer "Written by the planning agent" "$out"
} >"$body"
clip "$body"

pr=$(gh pr list --head "$branch" --state open --json number --jq '.[0].number // empty')
if [ -z "$pr" ]; then
  url=$(gh pr create --draft --base "$default_branch" --head "$branch" --title "$title" --body-file "$body")
  pr=${url##*/}
else
  gh pr edit "$pr" --body-file "$body" >/dev/null
fi
relabel "$pr" +stage:plan-review
relabel "$issue" -stage:spec-review
gh issue comment "$issue" --body "The plan and acceptance tests are in #$pr. Review them there. To start development: $(approve_hint plan:approved 'approve plan') The label goes on the pull request; the comment can go here or there."
