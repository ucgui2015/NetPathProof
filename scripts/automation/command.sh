#!/usr/bin/env bash
# Handles one "/npp ..." comment on an issue or pull request. This is the second way to move the
# pipeline, next to labels: a comment can be posted from anywhere, including by a chat assistant
# (Grok Bot) that holds a token for the maintainer's account.
#
# That is also the risk. A comment posted with the maintainer's token looks exactly like the
# maintainer, and an assistant that reads public issue text can be talked into posting one. So
# every approval needs a one-time code from the maintainer's authenticator app, which the
# assistant cannot produce. Two secrets, so that a code given for one kind of approval is useless
# for the other:
#   dev      approve spec, approve plan        (starts agents; nothing reaches main)
#   release  approve merge, approve release    (changes main; publishes binaries)
# A code is accepted once. Commands that approve nothing (spec, revise, verify) need no code.
#
# The assistant's token needs no more than permission to comment. Merging and approving a release
# are done here with OWNER_TOKEN, a token of the maintainer kept in the 'chat-approval'
# environment; without it those two commands answer that they are not enabled.
#
# Environment: GH_TOKEN, GH_REPO, COMMENT_BODY, COMMENT_AUTHOR, COMMENT_AUTHOR_TYPE,
# COMMENT_CREATED (ISO 8601, from the event), TARGET (issue or pull request number), IS_PR,
# and optionally TOTP_DEV, TOTP_RELEASE, OWNER_TOKEN, MERGE_METHOD.
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)
# shellcheck source=scripts/automation/lib.sh
. "$here/lib.sh"

body=${COMMENT_BODY:-}
author=${COMMENT_AUTHOR:?COMMENT_AUTHOR}
created=${COMMENT_CREATED:?COMMENT_CREATED}
target=${TARGET:?TARGET}
is_pr=${IS_PR:-false}

BADCODE_MARKER='<!-- npp:badcode -->'
MAX_BAD_CODES=5

accepted=false
reply() { gh issue comment "$target" --body "$1" >/dev/null; }
# Answers the comment and stops. The command did nothing.
refuse() {
  reply "$1"
  echo "refused: $1"
  exit 0
}
trap 'rc=$?; if [ "$rc" != 0 ] && $accepted; then reply "The command was accepted but could not be carried out. See the [run]($(run_url))."; fi' EXIT

# --- who ----------------------------------------------------------------------------------------
# Anyone can comment on a public repository. A command from someone without write access gets no
# answer at all, so it cannot be used to make the pipeline post.
if ! "$here/require-write.sh" "$author" "${COMMENT_AUTHOR_TYPE:-User}"; then
  echo "ignored: a command from '$author'"
  exit 0
fi

# --- what ---------------------------------------------------------------------------------------
# Only the first line is a command, and it has to match one of these exactly. The rest of the
# comment is free text (for 'revise' it is the feedback the developer agent gets).
IFS= read -r line <<<"$body" || true
line=${line%$'\r'}
re_plain='^/npp[[:space:]]+(spec|revise|verify)[[:space:]]*$'
re_approve='^/npp[[:space:]]+approve[[:space:]]+(spec|plan|merge)[[:space:]]+([0-9]{3})[[:space:]]?([0-9]{3})[[:space:]]*$'
re_release='^/npp[[:space:]]+approve[[:space:]]+release[[:space:]]+(v[0-9]+\.[0-9]+\.[0-9]+)[[:space:]]+([0-9]{3})[[:space:]]?([0-9]{3})[[:space:]]*$'
code=''
tag=''
if [[ $line =~ $re_plain ]]; then
  action=${BASH_REMATCH[1]}
elif [[ $line =~ $re_approve ]]; then
  action="approve-${BASH_REMATCH[1]}"
  code="${BASH_REMATCH[2]}${BASH_REMATCH[3]}"
elif [[ $line =~ $re_release ]]; then
  action=approve-release
  tag=${BASH_REMATCH[1]}
  code="${BASH_REMATCH[2]}${BASH_REMATCH[3]}"
else
  refuse "That is not a command I know. The first line of the comment has to be one of:

| Command | What it does |
| --- | --- |
| \`/npp spec\` | write (or rewrite) the specification for this issue |
| \`/npp approve spec <code>\` | gate 1: approve the specification |
| \`/npp approve plan <code>\` | gate 2: approve the plan and acceptance tests |
| \`/npp revise\` | send the pull request back to the developer agent; the rest of the comment is your feedback |
| \`/npp verify\` | run independent verification again |
| \`/npp approve merge <code>\` | gate 3: approve and merge the verified pull request |
| \`/npp approve release <tag> <code>\` | gate 4: approve the waiting release, for example \`v0.2.0\` |

\`<code>\` is the current 6-digit code from your authenticator app."
fi

# --- helpers ------------------------------------------------------------------------------------
default_branch=$(gh api "repos/$GH_REPO" --jq .default_branch)
dispatch() {
  workflow=$1
  shift
  gh workflow run "$workflow" --ref "$default_branch" "$@" >/dev/null
}

has_label() {
  gh api "repos/$GH_REPO/issues/$1/labels?per_page=100" | jq -e --arg l "$2" 'any(.[]; .name == $l)' >/dev/null
}

# Sets pr, pr_branch, pr_sha, pr_draft to the open pull request the comment is about: the one it
# was made on, or the agent pull request of the issue it was made on. Refuses if there is none.
find_pr() {
  if [ "$is_pr" = true ]; then
    pr=$target
  else
    pr=$(gh pr list --head "$BRANCH_PREFIX$target" --state open --json number --jq '.[0].number // empty')
    [ -n "$pr" ] || refuse "There is no open pull request for #$target yet."
  fi
  info=$(gh api "repos/$GH_REPO/pulls/$pr")
  [ "$(jq -r .state <<<"$info")" = open ] || refuse "#$pr is not open."
  [ "$(jq -r .head.repo.full_name <<<"$info")" = "$GH_REPO" ] || refuse "#$pr comes from a fork. Agents only work on branches of this repository."
  pr_branch=$(jq -r .head.ref <<<"$info")
  pr_sha=$(jq -r .head.sha <<<"$info")
  pr_draft=$(jq -r .draft <<<"$info")
}

need_agent_pr() {
  find_pr
  [ -n "$(issue_of_branch "$pr_branch")" ] || refuse "#$pr is not an agent pull request (its branch is \`$pr_branch\`)."
}

# Checks the one-time code for a tier ('dev' or 'release') and, if it is good and unused, sets
# 'ledger' to the marker that records its use. Refuses otherwise.
check_code() {
  tier=$1
  case "$tier" in
    dev) secret=${TOTP_DEV:-} ;;
    release) secret=${TOTP_RELEASE:-} ;;
  esac
  [ -n "$secret" ] || refuse "Approving by comment is not set up for this repository. Approve on GitHub, or run \`scripts/automation/setup-chat-approval.sh\` first."

  at=$(jq -rn --arg t "$created" '$t | fromdateiso8601')
  since=$(jq -rn --argjson t "$at" '$t - 3600 | todateiso8601')
  # Everything the pipeline said anywhere in the repository in the last hour: the record of
  # codes already used and of wrong codes.
  recent=$(gh api --paginate "repos/$GH_REPO/issues/comments?since=$since&per_page=100" |
    jq -s --arg bot "$BOT_LOGIN" --arg since "$since" \
      '[add // [] | .[] | select(.user.login == $bot and .created_at >= $since) | .body]')

  bad=$(jq --arg m "$BADCODE_MARKER" '[.[] | select(startswith($m))] | length' <<<"$recent")
  if [ "$bad" -ge "$MAX_BAD_CODES" ]; then
    refuse "There were $bad wrong codes in the last hour, so approving by comment is paused. Approve on GitHub, or try again later."
  fi

  if ! step=$(TOTP_SECRET=$secret node "$here/totp.mjs" verify "$code" "$at"); then
    refuse "$BADCODE_MARKER
That code was not accepted. Codes change every 30 seconds and \`approve $what\` needs the one labelled **$tier**. Nothing was approved."
  fi
  ledger="<!-- npp:cmd tier=$tier step=$step -->"
  if jq -e --arg m "$ledger" 'any(.[]; startswith($m))' <<<"$recent" >/dev/null; then
    refuse "$BADCODE_MARKER
That code has already been used. Wait for the next one and send the command again. Nothing was approved."
  fi
}

# Records an approval (and with it the use of the code) before anything is done.
accept() {
  reply "$ledger
✅ **$1** by @$author, confirmed with a one-time code. $2"
  accepted=true
}

started() {
  reply "▶️ $1 (asked by @$author)."
  accepted=true
}

# gh with the maintainer's own token, for the two things only the maintainer may do.
as_owner() { GH_TOKEN=$OWNER_TOKEN gh "$@"; }
need_owner_token() {
  [ -n "${OWNER_TOKEN:-}" ] || refuse "\`approve $what\` by comment is not enabled for this repository (there is no \`NPP_OWNER_TOKEN\`). Do this step on GitHub."
}

# --- do it --------------------------------------------------------------------------------------
case "$action" in
  spec)
    [ "$is_pr" = false ] || refuse "\`/npp spec\` goes on the issue, not on a pull request."
    started "Starting the specification agent"
    dispatch agent-spec.yml -f "issue=$target"
    ;;

  approve-spec)
    what=spec
    [ "$is_pr" = false ] || refuse "\`/npp approve spec\` goes on the issue, not on a pull request."
    has_label "$target" stage:spec-review || refuse "No specification is waiting for approval on #$target."
    [ -n "$(marked_comment "$target" "$SPEC_MARKER")" ] || refuse "#$target has no specification yet."
    check_code dev
    accept "Specification approved" "Starting the planning agent."
    relabel "$target" +spec:approved
    dispatch agent-plan.yml -f "issue=$target"
    ;;

  approve-plan)
    what=plan
    need_agent_pr
    has_label "$pr" stage:plan-review || refuse "No plan is waiting for approval on #$pr."
    check_code dev
    accept "Plan approved for #$pr" "Starting the developer agent."
    relabel "$pr" +plan:approved
    dispatch agent-dev.yml -f "pr=$pr" -f round=1
    ;;

  revise)
    need_agent_pr
    started "Sending #$pr back to the developer agent with the maintainers' comments"
    dispatch agent-dev.yml -f "pr=$pr" -f round=1
    ;;

  verify)
    find_pr
    started "Starting independent verification of #$pr"
    dispatch agent-verify.yml -f "pr=$pr" -f round=1
    ;;

  approve-merge)
    what=merge
    need_agent_pr
    has_label "$pr" stage:human-review || refuse "#$pr is not waiting for review: verification has not passed for its current commit."
    [ "$pr_draft" = false ] || refuse "#$pr is still a draft."
    need_owner_token

    # The maintainer's token can merge past branch protection, so the requirements are checked
    # here, for exactly the commit that will be merged.
    verify_state=$(gh api "repos/$GH_REPO/commits/$pr_sha/statuses?per_page=100" \
      --jq '[.[] | select(.context == "agent-verify")] | first | .state // "missing"')
    [ "$verify_state" = success ] || refuse "Independent verification of ${pr_sha:0:7} is '$verify_state', not 'success'. Not merged."
    runs=$(gh api "repos/$GH_REPO/commits/$pr_sha/check-runs?per_page=100")
    [ "$(jq '.check_runs | length' <<<"$runs")" -gt 0 ] || refuse "CI has not run on ${pr_sha:0:7}. Not merged."
    not_green=$(jq -r '[.check_runs[] | select(.status != "completed" or (.conclusion | IN("success", "neutral", "skipped") | not)) | .name] | join(", ")' <<<"$runs")
    [ -z "$not_green" ] || refuse "These checks have not passed on ${pr_sha:0:7}: $not_green. Not merged."

    check_code release
    accept "Merge of #$pr approved" "Merging ${pr_sha:0:7}."
    as_owner api -X POST "repos/$GH_REPO/pulls/$pr/reviews" -f event=APPROVE -f "commit_id=$pr_sha" \
      -f body="Approved with \`/npp approve merge\` and a one-time code. See the [run]($(run_url))." >/dev/null
    # 'sha' makes GitHub refuse if the branch moved after the checks above.
    as_owner api -X PUT "repos/$GH_REPO/pulls/$pr/merge" -f "sha=$pr_sha" \
      -f "merge_method=${MERGE_METHOD:-squash}" >/dev/null
    relabel "$pr" -stage:human-review
    reply "Merged #$pr."
    ;;

  approve-release)
    what=release
    need_owner_token
    # The release workflow run that is waiting for the 'release' environment, for this version.
    found=''
    for run in $(gh api "repos/$GH_REPO/actions/workflows/release.yml/runs?status=waiting&per_page=20" |
      jq -r --arg b "$default_branch" '.workflow_runs[] | select(.head_branch == $b) | "\(.id):\(.head_sha)"'); do
      run_id=${run%%:*}
      run_sha=${run#*:}
      version=$(gh api "repos/$GH_REPO/contents/Cargo.toml?ref=$run_sha" -H 'Accept: application/vnd.github.raw' |
        sed -n '/^\[workspace\.package\]/,/^\[/s/^version *= *"\(.*\)"/\1/p')
      [ "v$version" = "$tag" ] || continue
      env_id=$(gh api "repos/$GH_REPO/actions/runs/$run_id/pending_deployments" \
        --jq '[.[] | select(.environment.name == "release")] | first | .environment.id // empty')
      [ -n "$env_id" ] || continue
      found=$run_id
      break
    done
    [ -n "$found" ] || refuse "No release of $tag is waiting for approval."

    check_code release
    accept "Release $tag approved" "Publishing from ${run_sha:0:7}."
    jq -n --argjson id "$env_id" --arg who "$author" \
      '{environment_ids: [$id], state: "approved", comment: "Approved with /npp approve release and a one-time code, by \($who)."}' |
      as_owner api -X POST "repos/$GH_REPO/actions/runs/$found/pending_deployments" --input - >/dev/null
    ;;
esac
