#!/usr/bin/env bash
# SessionStart hook: put the dev shell into the session's Bash environment.
# A GUI frontend (T3 Code) starts claude without it, so `cargo` is not on PATH
# and agents either stop or wrap every command in `nix develop -c`, against
# CLAUDE.md's "the direnv dev shell is already loaded". Fails open.
[[ -n ${CLAUDE_ENV_FILE:-} ]] && command -v direnv >/dev/null || exit 0
cd "${CLAUDE_PROJECT_DIR:-.}" || exit 0
direnv export bash >>"$CLAUDE_ENV_FILE" 2>/dev/null
exit 0
