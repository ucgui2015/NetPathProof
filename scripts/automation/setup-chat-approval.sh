#!/usr/bin/env bash
# One-time setup for approving by comment ("/npp approve ...", see command.sh), which is what
# makes it possible to run the pipeline from a chat assistant such as Grok Bot. Run it yourself,
# as the repository owner, in your own terminal, after bootstrap-github.sh --apply.
#
#   setup-chat-approval.sh             show what would change
#   setup-chat-approval.sh --apply     make the changes
#   setup-chat-approval.sh --apply --rotate    also replace one-time-code secrets that exist
#
# What it does:
#   1. creates the 'chat-approval' environment, usable from protected branches only
#   2. makes two one-time-code secrets, stores them in that environment, and shows each one to
#      you once so that you can add it to your authenticator app:
#        dev      for "approve spec" and "approve plan"
#        release  for "approve merge" and "approve release"
#   3. sets the repository variable APPROVAL_MODE=code, so that the labels spec:approved and
#      plan:approved stop working as approvals. Otherwise a token that can label issues could
#      approve without a code. Undo with: gh variable delete APPROVAL_MODE
#
# The secrets are written to your terminal, never to standard output, so they do not end up in a
# log or in the transcript of a tool that runs this script for you.
#
# It does not create any token. See docs/automation.md for the two you may want:
#   - the assistant's token (it only needs to read, and to comment on issues)
#   - NPP_OWNER_TOKEN, only if you want to merge and approve releases by comment
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)

apply=false
rotate=false
for arg in "$@"; do
  case "$arg" in
    --apply) apply=true ;;
    --rotate) rotate=true ;;
    *)
      echo "usage: setup-chat-approval.sh [--apply] [--rotate]" >&2
      exit 2
      ;;
  esac
done

environment=chat-approval
repo=$(gh repo view --json nameWithOwner --jq .nameWithOwner)
branch=$(gh repo view --json defaultBranchRef --jq .defaultBranchRef.name)

echo "Repository: $repo (default branch: $branch)"
$apply || echo "Dry run. Nothing is changed. Re-run with --apply to make these changes."
echo

if ! gh api "repos/$repo/branches/$branch/protection" >/dev/null 2>&1; then
  echo "error: $branch is not a protected branch. Run scripts/automation/bootstrap-github.sh --apply first:" >&2
  echo "       the '$environment' environment only releases its secrets to protected branches." >&2
  exit 1
fi
if $apply && ! { : >/dev/tty; } 2>/dev/null; then
  echo "error: no terminal. Run this in your own terminal: the secrets are shown there once." >&2
  exit 1
fi

echo "== 1. Environment '$environment'"
if $apply; then
  jq -n '{deployment_branch_policy: {protected_branches: true, custom_branch_policies: false}}' |
    gh api -X PUT "repos/$repo/environments/$environment" --input - >/dev/null
  echo "   done"
else
  echo "   would create it, usable from protected branches only, with no reviewers"
fi

echo "== 2. One-time-code secrets"
existing=$(gh secret list --repo "$repo" --env "$environment" --json name --jq '.[].name' 2>/dev/null || true)
for tier in dev release; do
  name="NPP_TOTP_$(echo "$tier" | tr '[:lower:]' '[:upper:]')"
  case "$tier" in
    dev) use='approve spec, approve plan' ;;
    release) use='approve merge, approve release' ;;
  esac
  if grep -qx "$name" <<<"$existing" && ! $rotate; then
    echo "   $name: already set, left alone (--rotate replaces it; the old authenticator entry then stops working)"
    continue
  fi
  if ! $apply; then
    echo "   would create $name ($use) and show it to you once"
    continue
  fi
  secret=$(node "$here/totp.mjs" new-secret)
  printf %s "$secret" | gh secret set "$name" --repo "$repo" --env "$environment"
  uri=$(TOTP_SECRET=$secret node "$here/totp.mjs" uri "$tier")
  {
    echo
    echo "   --- $name: add this to your authenticator app now. It is not shown again. ---"
    echo "   Entry name: NetPathProof ($tier)   used for: $use"
    if command -v qrencode >/dev/null 2>&1; then
      qrencode -t ANSIUTF8 "$uri"
    else
      echo "   (install 'qrencode' to get a QR code here; without it, type the key in by hand)"
    fi
    echo "   Key:  $secret"
    echo "   Type: time-based, SHA-1, 6 digits, 30 seconds"
    echo
  } >/dev/tty
  unset secret uri
  echo "   $name: stored"
done

echo "== 3. Approvals only by comment with a code"
if $apply; then
  gh variable set APPROVAL_MODE --repo "$repo" --body code >/dev/null
  echo "   done (APPROVAL_MODE=code)"
else
  echo "   would set the repository variable APPROVAL_MODE=code"
fi

echo
echo "Try it: comment '/npp approve spec <code>' on an issue whose specification is waiting."
if grep -qx NPP_OWNER_TOKEN <<<"$existing"; then
  echo "NPP_OWNER_TOKEN is set: merging and approving releases by comment are enabled."
else
  echo "Merging and approving releases by comment are off. To turn them on, create a fine-grained"
  echo "token for this repository only (Contents, Pull requests and Deployments: read and write)"
  echo "and store it yourself:  gh secret set NPP_OWNER_TOKEN --repo $repo --env $environment"
fi
if $apply; then
  echo "Clear your terminal's scrollback once the two entries are in your authenticator app."
fi
