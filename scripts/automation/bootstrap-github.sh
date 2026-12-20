#!/usr/bin/env bash
# One-time repository setup for the agent pipeline. Run it yourself, as the repository owner,
# after the pipeline's workflows are on the default branch.
#
#   bootstrap-github.sh            show what would change
#   bootstrap-github.sh --apply    make the changes
#
# It sets up the things the gates depend on and that cannot live in the repository:
#   1. the labels that move work through the pipeline
#   2. permission for workflows to open pull requests
#   3. the 'release' and 'store' environments, each requiring your approval
#   4. branch protection on the default branch
#
# It does not store any secret. Add the agent's API key yourself:
#   gh secret set XAI_API_KEY
# Use a key made for this repository, with a spending limit: the agents run code next to it.
#
# Safe to run again: every step sets a state instead of adding to one.
set -euo pipefail

apply=false
[ "${1:-}" = --apply ] && apply=true

repo=$(gh repo view --json nameWithOwner --jq .nameWithOwner)
branch=$(gh repo view --json defaultBranchRef --jq .defaultBranchRef.name)
me=$(gh api user --jq .login)
my_id=$(gh api user --jq .id)

echo "Repository: $repo (default branch: $branch), acting as $me"
$apply || echo "Dry run. Nothing is changed. Re-run with --apply to make these changes."
echo

step() { echo "== $1"; }
do_it() {
  if $apply; then
    "$@" >/dev/null
    echo "   done"
  else
    echo "   would run: $*" | cut -c1-200
  fi
}

step "1. Labels"
label() { do_it gh label create "$1" --repo "$repo" --color "$2" --description "$3" --force; }
#       name               colour  what it means
label agent:spec         1d76db "Ask the spec agent to write (or rewrite) a specification for this issue"
label stage:spec-review  fbca04 "A specification is waiting for a maintainer"
label spec:approved      0e8a16 "Gate 1: specification approved, plan may be written"
label stage:plan-review  fbca04 "A plan and acceptance tests are waiting for a maintainer"
label plan:approved      0e8a16 "Gate 2: plan approved, development may start"
label agent:revise       1d76db "Send this pull request back to the developer agent with the review comments"
label stage:verify       c5def5 "Being developed or verified by agents"
label agent:verify       1d76db "Ask the verifier agent to check this pull request"
label stage:human-review fbca04 "Gate 3: verified, waiting for a maintainer to review and merge"
label needs-human        d93f0b "The agents are stuck; a person needs to look"

step "2. Let workflows open pull requests"
echo "   (GitHub ties this to 'approve pull requests' in one switch. A workflow's approval never"
echo "    counts as yours: branch protection below requires a code-owner review.)"
do_it gh api -X PUT "repos/$repo/actions/permissions/workflow" \
  -f default_workflow_permissions=read -F can_approve_pull_request_reviews=true

step "3. Environments that need your approval"
for env in release store; do
  if $apply; then
    jq -n --argjson id "$my_id" '{
      reviewers: [{type: "User", id: $id}],
      deployment_branch_policy: {protected_branches: true, custom_branch_policies: false}
    }' | gh api -X PUT "repos/$repo/environments/$env" --input - >/dev/null
    echo "   $env: done"
  else
    echo "   would create environment '$env' with $me as required reviewer, protected branches only"
  fi
done

step "4. Branch protection on $branch"
protection=$(jq -n '{
  required_status_checks: {
    strict: false,
    contexts: [
      "i18n, issuer, client UI",
      "core and CLI (ubuntu-latest)",
      "core and CLI (macos-latest)",
      "core and CLI (windows-latest)",
      "agent-verify"
    ]
  },
  enforce_admins: false,
  required_pull_request_reviews: {
    required_approving_review_count: 1,
    require_code_owner_reviews: true,
    dismiss_stale_reviews: true
  },
  required_conversation_resolution: true,
  restrictions: null,
  allow_force_pushes: false,
  allow_deletions: false
}')
if $apply; then
  gh api -X PUT "repos/$repo/branches/$branch/protection" --input - <<<"$protection" >/dev/null
  echo "   done"
else
  echo "   would require: a pull request, 1 code-owner approval (stale approvals dismissed),"
  echo "   resolved conversations, and these checks:"
  jq -r '.required_status_checks.contexts[] | "     - \(.)"' <<<"$protection"
  echo "   Administrators are not held to it (enforce_admins: false): you cannot approve your own"
  echo "   pull requests, so you need the bypass for changes you make yourself."
fi

echo
echo "Optional: to approve from a chat assistant instead of GitHub, see scripts/automation/setup-chat-approval.sh"
if gh secret list --repo "$repo" 2>/dev/null | grep -q '^XAI_API_KEY'; then
  echo "XAI_API_KEY is set."
else
  echo "Still to do, by you: gh secret set XAI_API_KEY --repo $repo"
fi
