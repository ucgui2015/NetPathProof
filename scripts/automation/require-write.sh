#!/usr/bin/env bash
# Stops the workflow unless the person who applied the label has write access to the repository.
# Labels are the approval gates, and GitHub lets the triage role apply labels too, so the role is
# checked here instead of assumed. A label applied by a bot never counts as an approval.
#
#   require-write.sh <login> <account-type>
set -euo pipefail

login=${1:?login}
type=${2:-User}

if [ "$type" != User ]; then
  echo "error: '$login' is not a person. Approvals come from people." >&2
  exit 1
fi

permission=$(gh api "repos/$GH_REPO/collaborators/$login/permission" --jq .permission 2>/dev/null || echo none)
case "$permission" in
  admin | maintain | write)
    echo "$login has '$permission' access."
    ;;
  *)
    echo "error: '$login' has '$permission' access. Write access is required to move the pipeline." >&2
    exit 1
    ;;
esac
