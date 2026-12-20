#!/usr/bin/env bash
# Gathers what an agent may read for one stage into a directory, which the workflow hands to the
# agent as .agent-in/. The agent itself has no GitHub access.
#
#   collect-context.sh spec   <issue> <dir>
#   collect-context.sh plan   <issue> <dir>
#   collect-context.sh dev    <pr>    <dir>
#   collect-context.sh verify <pr>    <dir>
#
# What goes in is deliberate. The issue text is untrusted and is only shown to the spec stage (and
# to the plan stage, for reference). From then on agents work from the specification and plan a
# maintainer approved, plus comments written by people with write access.
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)
# shellcheck source=scripts/automation/lib.sh
. "$here/lib.sh"

stage=${1:?stage}
number=${2:?issue or pull request number}
out=${3:?output directory}
mkdir -p "$out"

write_issue() {
  gh api "repos/$GH_REPO/issues/$1" |
    jq -r '"# \(.title)\n\nOpened by \(.user.login) (\(.author_association)).\n\n\(.body // "")"' >"$out/issue.md"
}

write_spec() {
  marked_comment "$1" "$SPEC_MARKER" >"$out/spec.md"
  [ -s "$out/spec.md" ] || die "issue #$1 has no specification yet. Add the label agent:spec first."
}

case "$stage" in
  spec)
    write_issue "$number"
    marked_comment "$number" "$SPEC_MARKER" >"$out/previous-spec.md"
    if [ -s "$out/previous-spec.md" ]; then
      maintainer_comments "$number" "$(marked_comment_time "$number" "$SPEC_MARKER")" >"$out/feedback.md"
    else
      rm -f "$out/previous-spec.md"
    fi
    ;;

  plan)
    write_issue "$number"
    write_spec "$number"
    ;;

  dev | verify)
    pr=$(gh api "repos/$GH_REPO/pulls/$number")
    branch=$(jq -r .head.ref <<<"$pr")
    issue=$(issue_of_branch "$branch")
    if [ -n "$issue" ]; then
      write_spec "$issue"
    fi
    jq -r '.body // ""' <<<"$pr" >"$out/plan.md"

    if [ "$stage" = dev ]; then
      {
        # The newest verification report, if the verifier sent the work back.
        marked_comment "$number" "$VERIFY_MARKER"
        echo
        maintainer_comments "$number" "1970-01-01T00:00:00Z"
        gh api --paginate "repos/$GH_REPO/pulls/$number/reviews?per_page=100" | jq -s -r 'add // [] | .[]
          | select(.author_association == "OWNER" or .author_association == "MEMBER" or .author_association == "COLLABORATOR")
          | select((.body // "") != "")
          | "### Review by \(.user.login): \(.state)\n\n\(.body)\n"'
        gh api --paginate "repos/$GH_REPO/pulls/$number/comments?per_page=100" | jq -s -r 'add // [] | .[]
          | select(.author_association == "OWNER" or .author_association == "MEMBER" or .author_association == "COLLABORATOR")
          | "### \(.user.login) on \(.path):\(.line // .original_line // "?")\n\n\(.body)\n"'
      } >"$out/feedback.md"
      # An empty file would read as "there is feedback"; drop it instead.
      grep -q '[^[:space:]]' "$out/feedback.md" || rm -f "$out/feedback.md"
    fi
    ;;

  *)
    die "unknown stage '$stage'"
    ;;
esac

for f in "$out"/*.md; do
  [ -f "$f" ] && clip "$f"
done
ls -l "$out"
