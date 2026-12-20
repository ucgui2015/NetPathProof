#!/usr/bin/env bash
# Stops the workflow unless the argument is the number of an issue (not a pull request) in this
# repository. Used when a stage is started with a typed-in number instead of by an issue event.
#
#   require-issue.sh <number>
set -euo pipefail

number=${1:-}
case "$number" in
  '' | *[!0-9]*)
    echo "error: the issue input is not a number" >&2
    exit 1
    ;;
esac
is_pr=$(gh api "repos/$GH_REPO/issues/$number" --jq 'has("pull_request")')
if [ "$is_pr" != false ]; then
  echo "error: #$number is a pull request, not an issue" >&2
  exit 1
fi
