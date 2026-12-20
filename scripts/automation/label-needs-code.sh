#!/usr/bin/env bash
# When APPROVAL_MODE is 'code', an approval label does nothing: approvals are comments with a
# one-time code (see command.sh). This takes the label off again and says what to do instead, so
# that a label added out of habit does not look like an approval that silently went nowhere.
#
#   label-needs-code.sh <issue-or-pr> <label> <command>
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)
# shellcheck source=scripts/automation/lib.sh
. "$here/lib.sh"

number=${1:?issue or pull request}
label=${2:?label}
command=${3:?command}

relabel "$number" "-$label"
gh issue comment "$number" --body "This repository takes approvals as comments with a one-time code, so the label \`$label\` was removed and nothing was started. To approve, comment:

\`/npp $command <code>\`

\`<code>\` is the current 6-digit code from your authenticator app."
