# What a change has to pass

    ./check            everything
    ./check --fast     everything but the tests

On Windows it is `.\check.cmd`. It needs Python, Rust and Bun, and runs on your computer: GitHub only publishes the page. It fails if one of these is true:

| Step | Fails if |
|---|---|
| format | `cargo fmt` or `bun fmt` would change something |
| silenced lints | a lint is turned off in a place that is not in `scripts/checks/exceptions.tsv` |
| use of the lab | anything outside of `lab/` uses something in it |
| code of the games | five lines in a row are in the decompiled code too. It looks in `$AIMPORT_REF`, `/ref` or `decompiled/`, and says so if there is none |
| lints and limits | there is a new warning, unused code or dependency, duplicate, or something over a limit |
| types of the page, tests | they fail |

**Limits:** 40 lines and 4 parameters for a function, a complexity of 10, and 300 lines for a file. Ten equal lines of code are a duplicate.

**Old code** is compared with the commit on GitHub's `master` that the change comes from. What was over a limit there may stay, but not grow, and the number of duplicate lines may only fall. That commit is measured once, in the worktree `.claude/worktrees/check-base`, and remembered in `target/check-results`.

**Protected files** are those in `.github/CODEOWNERS`. Only the owner approves changes of them.

## Hooks

- **Git:** `git config core.hooksPath .githooks` turns on the check of commit messages, such as `fix(#42): keep target size when importing from Aimbeast`.
- **Claude Code:** `scripts/checks/hook.py` refuses edits of protected files, formats each edited file, and runs `./check` before Claude ends its work, if code has changed. If it still fails the second time, Claude may end, so that it can say what is in the way. Only the owner adds it to `.claude/settings.json`:

```json
{
  "hooks": {
    "PreToolUse": [{ "matcher": "Edit|Write", "hooks": [{ "type": "command", "command": "python3 \"$CLAUDE_PROJECT_DIR/scripts/checks/hook.py\" before" }] }],
    "PostToolUse": [{ "matcher": "Edit|Write", "hooks": [{ "type": "command", "command": "python3 \"$CLAUDE_PROJECT_DIR/scripts/checks/hook.py\" after" }] }],
    "Stop": [{ "hooks": [{ "type": "command", "command": "python3 \"$CLAUDE_PROJECT_DIR/scripts/checks/hook.py\" stop", "timeout": 900 }] }]
  }
}
```
