@AGENTS.md

## Claude Code in this repository

- A Stop hook (`scripts/automation/stop-gate.sh`) runs `verify.sh --changed` when you finish a
  turn and sends you back if it fails. Run the script yourself before finishing so the hook has
  nothing to say.
- For an independent check of a finished change, use the `verifier` subagent. It starts with a
  fresh context and reports; it does not fix.
- You are the tool the maintainer uses on the protected paths listed above, so you may edit them
  when the maintainer asks. The agents that run in CI may not.
- Pushing, opening pull requests, merging and releasing are the maintainer's decisions. The
  permission rules in `.claude/settings.json` ask or refuse accordingly; do not route around
  them.
