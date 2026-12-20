#!/usr/bin/env bash
# Records the outcome of independent verification on a pull request: a report comment and the
# 'agent-verify' commit status that branch protection requires. On a pass the pull request is
# marked ready for a person. On a fail the work goes back to the developer agent, a limited
# number of times, and then to a person.
#
# The result is a pass only if both hold:
#   - the deterministic checks (verify.sh --all), run by the workflow itself, passed
#   - the verifier agent's verdict says "pass" (verdict.json is its final answer, which Grok
#     Build checks against prompts/verdict.schema.json; see run-agent.sh)
# The agent cannot turn failing checks into a pass, and passing checks alone are not enough.
#
#   publish-verify.sh <pr> <agent-output-dir> <head-sha> <checks-outcome> <round>
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)
# shellcheck source=scripts/automation/lib.sh
. "$here/lib.sh"

pr=${1:?pull request}
out=${2:?agent output directory}
sha=${3:?head sha}
checks=${4:?checks outcome}
round=${5:-1}
# Development rounds in total: the first attempt plus automatic fixes.
max_rounds=${MAX_DEV_ROUNDS:-3}

info=$(gh api "repos/$GH_REPO/pulls/$pr")
branch=$(jq -r .head.ref <<<"$info")
if [ "$(jq -r .head.sha <<<"$info")" != "$sha" ]; then
  echo "#$pr has new commits since verification started. This result is stale and is not recorded."
  exit 0
fi

verdict=$(jq -r '.verdict // "invalid"' "$out/verdict.json" 2>/dev/null || echo invalid)
case "$verdict" in pass | fail) ;; *) verdict=invalid ;; esac

result=fail
if [ "$checks" = success ] && [ "$verdict" = pass ]; then
  result=pass
fi

mark() { [ "$1" = "$2" ] && echo "✅ $3" || echo "❌ $4"; }

body=$(mktemp)
{
  echo "$VERIFY_MARKER"
  echo "### Independent verification, round $round: $(mark "$result" pass passed failed)"
  echo
  echo "| | |"
  echo "| --- | --- |"
  echo "| Project checks (\`verify.sh --all\`, run by the workflow) | $(mark "$checks" success passed failed) |"
  echo "| Verifier agent (fresh context, no access to the developer's reasoning) | $(mark "$verdict" pass pass "$verdict") |"
  echo "| Commit | ${sha} |"
  echo
  if [ -s "$out/report.md" ]; then
    cat "$out/report.md"
  else
    echo "_The verifier agent left no report._"
  fi
  echo
  footer "Verifier agent" "$out"
} >"$body"
clip "$body"
gh pr comment "$pr" --body-file "$body"

gh api -X POST "repos/$GH_REPO/statuses/$sha" \
  -f state="$([ "$result" = pass ] && echo success || echo failure)" \
  -f context=agent-verify \
  -f description="Independent verification $result (round $round)" \
  -f target_url="$(run_url)" >/dev/null

if [ "$result" = pass ]; then
  gh pr ready "$pr" >/dev/null 2>&1 || true
  relabel "$pr" -stage:verify -agent:verify -needs-human +stage:human-review
  gh pr comment "$pr" --body "**Gate 3: merge.** Verification passed and this pull request is ready for review. Approve and merge it yourself on GitHub, or comment \`/npp approve merge <code>\`. To send it back instead, leave review comments and add \`agent:revise\` or comment \`/npp revise\`."
  exit 0
fi

relabel "$pr" -agent:verify
if [ -n "$(issue_of_branch "$branch")" ] && [ "$round" -lt "$max_rounds" ]; then
  default_branch=$(gh api "repos/$GH_REPO" --jq .default_branch)
  gh workflow run agent-dev.yml --ref "$default_branch" -f "pr=$pr" -f "round=$((round + 1))"
  gh pr comment "$pr" --body "Verification failed. The report has been sent back to the developer agent (development round $((round + 1)) of $max_rounds)."
else
  relabel "$pr" -stage:verify +needs-human
  gh pr comment "$pr" --body "Verification failed and the automatic fix rounds are used up. A person needs to look at the report above. Add \`agent:revise\` or comment \`/npp revise\` to hand it back to the developer agent with your comments."
fi
