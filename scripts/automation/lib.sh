# Shared helpers for the pipeline scripts. Source it; do not run it.
# Needs gh and jq, and GH_TOKEN and GH_REPO in the environment.
# shellcheck shell=bash

BOT_LOGIN='github-actions[bot]'
SPEC_MARKER='<!-- npp:spec -->'
PLAN_MARKER='<!-- npp:plan -->'
VERIFY_MARKER='<!-- npp:verify -->'
BRANCH_PREFIX='agent/issue-'
# GitHub rejects comments and descriptions over 65536 characters.
MAX_BODY_BYTES=60000

die() {
  echo "error: $*" >&2
  exit 1
}

run_url() {
  echo "${GITHUB_SERVER_URL:-https://github.com}/${GH_REPO}/actions/runs/${GITHUB_RUN_ID:-0}"
}

# All comments on an issue or pull request, as one JSON array.
comments_json() {
  gh api --paginate "repos/$GH_REPO/issues/$1/comments?per_page=100" | jq -s 'add // []'
}

# Body of the newest comment the pipeline posted with the given marker; empty if there is none.
# A maintainer may edit that comment: the edit keeps the bot as author and becomes the text used.
marked_comment() {
  comments_json "$1" | jq -r --arg bot "$BOT_LOGIN" --arg marker "$2" \
    '[.[] | select(.user.login == $bot and (.body | startswith($marker)))] | last | .body // empty'
}

marked_comment_time() {
  comments_json "$1" | jq -r --arg bot "$BOT_LOGIN" --arg marker "$2" \
    '[.[] | select(.user.login == $bot and (.body | startswith($marker)))] | last | .created_at // "1970-01-01T00:00:00Z"'
}

# Comments written by people with write access, newer than the given time. Text from anyone else
# never reaches an agent after the specification stage. Approval commands are left out: they are
# decisions, not feedback.
maintainer_comments() {
  comments_json "$1" | jq -r --arg since "$2" '
    .[] | select(.created_at > $since)
        | select(.body | startswith("/npp approve") | not)
        | select(.author_association == "OWNER" or .author_association == "MEMBER" or .author_association == "COLLABORATOR")
        | select(.user.type == "User")
        | "### \(.user.login) at \(.created_at)\n\n\(.body)\n"'
}

# Issue number encoded in an agent branch name; empty for any other branch.
issue_of_branch() {
  case "$1" in
    "$BRANCH_PREFIX"*)
      n=${1#"$BRANCH_PREFIX"}
      case "$n" in '' | *[!0-9]*) ;; *) echo "$n" ;; esac
      ;;
  esac
}

# Cuts a file to the size GitHub accepts, marking the cut.
clip() {
  if [ "$(wc -c <"$1")" -gt "$MAX_BODY_BYTES" ]; then
    head -c "$MAX_BODY_BYTES" "$1" >"$1.clipped"
    printf '\n\n_(truncated)_\n' >>"$1.clipped"
    mv "$1.clipped" "$1"
  fi
}

# relabel <issue-or-pr> [+label | -label]...
# Adds and removes labels one at a time, so removing a label that is not there cannot stop the
# others from being applied.
relabel() {
  target=$1
  shift
  for change in "$@"; do
    name=${change#[+-]}
    case "$change" in
      +*) gh api -X POST "repos/$GH_REPO/issues/$target/labels" -f "labels[]=$name" >/dev/null ;;
      -*) gh api -X DELETE "repos/$GH_REPO/issues/$target/labels/$name" >/dev/null 2>&1 || true ;;
    esac
  done
}

# How to approve at a gate, for the text the pipeline posts: approve_hint <label> <command>.
# With APPROVAL_MODE=code the label does nothing, so it is not offered.
approve_hint() {
  if [ "${APPROVAL_MODE:-}" = code ]; then
    echo "comment \`/npp $2 <code>\`, with the current code from your authenticator app."
  else
    echo "add the label \`$1\`, or comment \`/npp $2 <code>\`."
  fi
}

# One line on how an agent run went, from the run.json that run-agent.sh leaves behind: turns,
# cost, and anything other than a normal finish. Prints nothing if there is no run.json.
run_note() {
  [ -s "$1/run.json" ] || return 0
  jq -r '
    [ (if .turns then "\(.turns) turns" else empty end),
      (if .costUsd then "$\(.costUsd * 100 | round / 100)" else empty end),
      (if .error then "error: \(.error)"
       elif .stopReason == "max_turn_requests" then "stopped at the turn limit"
       elif .stopReason and .stopReason != "end_turn" then "stopped: \(.stopReason)"
       else empty end)
    ] | join(" · ")' "$1/run.json" 2>/dev/null || true
}

# The standard last line of a pipeline comment: which agent, which run, how it went.
footer() {
  note=$(run_note "$2")
  echo "<sub>$1 in this [run]($(run_url))${note:+ · $note}.</sub>"
}

git_identity() {
  git config user.name "$BOT_LOGIN"
  git config user.email '41898282+github-actions[bot]@users.noreply.github.com'
}
