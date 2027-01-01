# What a change has to pass

    ./check            everything
    ./check --fast     everything but the tests
    ./check --change   also what the change does to the tests, which takes minutes
    ./check --pr 42    the same for a pull request, with the scripts of your own checkout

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

## The tests of a change

`./check --change` is for the agent before it opens a pull request, and `./check --pr 42` for the owner before merging it, on Windows. The pull request is in a worktree of its own then, `.claude/worktrees/check-pr`, and cannot change what checks it. Its code still runs on your computer.

| Step | Fails if |
|---|---|
| weaker tests | a test is gone, ignored or claims less, or an expected result was changed (`core/tests/cases`, `recorded`, `confirmed`). If that is right, the owner runs it with `--accept-tests` |
| issue of each test | a new test or case does not name its issue, such as `(#42)` in its comment |
| proof of a fix | a commit is a `fix`, and a new test does not compile or does not fail without it |
| steady tests | a new or changed test does not pass ten times in a row |
| browser version | the converter in WebAssembly does not give the same answers as the program about each case in `core/tests/cases`: both plays, the report and the new files |
| coverage | a new line or branch is not reached by a test, or a changed file has more lines than before that are not |
| unnoticed mistakes | `cargo-mutants` changes the new code in a small way, and no test fails. The owner can accept one in `scripts/checks/exceptions.tsv`, with the file and the text of the change |
| tests | all tests of Rust take more than 60 seconds, without building them |

**Without coverage** are `lab/`, the window, and the parts of the page that only a browser shows (`apps/page/src/app/parts` and `state`).

**What it does not see:** a file that the change does not touch and that fewer tests reach now, a new row in the table of an old test that names no issue, and a test that is weaker in a way that leaves the number of its claims.

**If a line is not reached,** first delete it if nobody asked for it, then add a row to a test that is there, and only then write a new one. Never write a test only to reach a line, and never delete the handling of a real error.

## Confirmed scenarios

`core/tests/confirmed` has scenarios that the owner has compared in both games, with what has to come out of their conversion. Only scenarios that we made or may publish belong there. The agent may propose one, and only the owner approves it.

| File | What it is |
|---|---|
| `name.sce` or `name.scen` | the scenario |
| `name.json` | the versions of both games in which it was compared, and its issue |
| `name.expected` | the new file |

## Hooks

- **Git:** `git config core.hooksPath .githooks` turns on the check of commit messages, such as `fix(#42): keep target size when importing from Aimbeast`.
- **Claude Code:** `scripts/checks/hook.py` refuses edits of protected files, formats each edited file, and runs `./check` before Claude ends its work, if code has changed. If it still fails the second time, Claude may end, so that it can say what is in the way. It looks at the checkout in which Claude was started. Worktrees of other issues are checked before their pull request.
- **Made-up numbers:** `.claude/hooks/numbers.py` refuses numbers that are in neither game.

Only the owner turns the last two on, with this text in `.claude/settings.json`. That is the last step of the setup, because nobody but the owner can change the checks with Claude after it:

```json
{
  "hooks": {
    "PreToolUse": [
      { "matcher": "Edit|Write", "hooks": [{ "type": "command", "command": "sh \"$CLAUDE_PROJECT_DIR/scripts/checks/python\" \"$CLAUDE_PROJECT_DIR/scripts/checks/hook.py\" before" }] },
      { "matcher": "Bash|PowerShell|Edit|Write|NotebookEdit|mcp__serena__.*", "hooks": [{ "type": "command", "command": "sh \"$CLAUDE_PROJECT_DIR/scripts/checks/python\" \"$CLAUDE_PROJECT_DIR/.claude/hooks/numbers.py\"", "timeout": 20 }] }
    ],
    "PostToolUse": [{ "matcher": "Edit|Write", "hooks": [{ "type": "command", "command": "sh \"$CLAUDE_PROJECT_DIR/scripts/checks/python\" \"$CLAUDE_PROJECT_DIR/scripts/checks/hook.py\" after" }] }],
    "Stop": [{ "hooks": [{ "type": "command", "command": "sh \"$CLAUDE_PROJECT_DIR/scripts/checks/python\" \"$CLAUDE_PROJECT_DIR/scripts/checks/hook.py\" stop", "timeout": 900 }] }]
  }
}
```
