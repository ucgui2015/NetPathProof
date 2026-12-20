#!/usr/bin/env bash
# Decides what the release workflow does for the current commit.
#
# A release is asked for in one of two ways, both of which a person did on purpose:
#   - a push to main changed the version (the version bump went through an approved pull request)
#   - someone started the release workflow by hand
# and in both cases only if the version has no tag yet. Anything else is packaged, not published.
#
# Publishing also needs the 'release' environment to have required reviewers. GitHub creates a
# missing environment on first use with no protection at all, which would turn the approval gate
# into nothing, so this script checks and refuses instead.
#
# Prints key=value lines (version, tag, release) and appends them to $GITHUB_OUTPUT if set.
# Fails if the places that carry the version disagree.
#
# Environment (all optional, set by the workflow): GITHUB_EVENT_NAME, BEFORE_SHA, GH_REPO, GH_TOKEN.
set -euo pipefail

cd "$(git rev-parse --show-toplevel)"

version_in() {
  sed -n '/^\[workspace\.package\]/,/^\[/s/^version *= *"\(.*\)"/\1/p'
}

version=$(version_in <Cargo.toml)
[ -n "$version" ] || { echo "error: no version in [workspace.package] of Cargo.toml" >&2; exit 1; }

mismatch=0
for file in apps/client/src-tauri/tauri.conf.json apps/client/package.json server/issuer/package.json; do
  other=$(jq -r .version "$file")
  if [ "$other" != "$version" ]; then
    echo "error: $file says $other, Cargo.toml says $version" >&2
    mismatch=1
  fi
done
[ "$mismatch" = 0 ] || exit 1

tag="v$version"
release=false
reason="not asked for"

asked=false
case "${GITHUB_EVENT_NAME:-}" in
  workflow_dispatch)
    asked=true
    ;;
  push)
    before=${BEFORE_SHA:-}
    if [ -n "$before" ] && git fetch --quiet --depth=1 origin "$before" 2>/dev/null; then
      previous=$(git show "$before:Cargo.toml" 2>/dev/null | version_in || true)
      if [ -n "$previous" ] && [ "$previous" != "$version" ]; then
        asked=true
      else
        reason="this push did not change the version"
      fi
    else
      reason="cannot read the version before this push"
    fi
    ;;
esac

if [ "$asked" = true ]; then
  if git ls-remote --exit-code --tags origin "refs/tags/$tag" >/dev/null 2>&1; then
    reason="$tag already exists"
  else
    reviewers=$(gh api "repos/${GH_REPO:-}/environments/release" \
      --jq '[.protection_rules[]? | select(.type == "required_reviewers")] | length' 2>/dev/null) || reviewers=0
    case "$reviewers" in '' | *[!0-9]*) reviewers=0 ;; esac
    if [ "$reviewers" -gt 0 ]; then
      release=true
      reason="version $version has no tag yet"
    else
      reason="the 'release' environment has no required reviewers (run scripts/automation/bootstrap-github.sh)"
      echo "::warning::Not publishing $tag: $reason."
    fi
  fi
fi

echo "release decision: $release ($reason)" >&2
{
  echo "version=$version"
  echo "tag=$tag"
  echo "release=$release"
} | tee -a "${GITHUB_OUTPUT:-/dev/null}"
