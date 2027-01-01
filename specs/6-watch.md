# 6: Start the next ready issue without a command

**Goal:** The label `ready` alone starts the work. A script in the Linux of the agent looks for it every 5 minutes, and starts `/work-next` in a fresh Claude.

**Not part of it:**
- It never merges, and changes nothing about what `/work-next` does.
- No service of systemd, and no limit for what a run may cost.
- It does not notice a second window with the same script, or a `/work-next` that somebody starts by hand meanwhile. The docs say to use only one at a time.
- After two failures in a row it stays stopped, as `/work-next` does today. How the owner resets that is an issue of its own.

## Decisions
- **A window that stays open**, with `python3 scripts/watch.py`. The owner sees what happens, and Ctrl+C stops it. A timer of systemd would be hidden, and WSL probably shuts down when only services run (not tested).
- **It can start with Windows.** `docs/setup-agent.md` describes one scheduled task that opens the window when the owner signs in. That needs no code.
- **The script is `scripts/watch.py`**, because the hook refuses edits of the agent in `scripts/workflow/`. It uses the functions of `work.py` and `issues.py` from there and changes neither. It holds the list of allowed commands, so the owner protects it by hand, in the same pull request and before the merge.
- **Each round is a new process**, so that merged changes of the scripts count at once.
- **A round** brings `master` up to date, runs `issues.py`, and looks at the limits of `work.py` and for a ready issue. Without the update, a spec that was just merged would be missing, and `issues.py` would take `ready` away. It does not use `work.py next`, because that already takes the issue.
- **Claude only starts if there is something to do.** Everything before that uses no tokens.
- **Only the commands on a list are allowed**, and everything else is refused without a question. The list is what the trial with the first mistake has needed. It prevents accidents and is no wall, because `cargo` and `python3` can run anything. The wall is the separate Linux.
- **A run without a result is a failure.** If Claude ends and `work-log.tsv` has no new line for the issue, for example at a limit of use, the script writes it down as `blocked` and says so in a comment. Otherwise the issue would stay `in-progress` or start again every 5 minutes, and the limit of two failures would never count it.
- **What Claude prints** is in the window, and in a file for each run in `.claude/runs/`, which Git ignores.

## Acceptance checks
1. With no ready issue, a round starts no Claude, and the next one comes after 5 minutes.
2. With two ready issues, the older one starts first, and the second only after the first Claude has ended.
3. With the file `PAUSE`, three waiting pull requests, or two failures in a row, no Claude starts, and the window says why.
4. A spec that was merged on GitHub a moment ago counts in the next round, and the issue keeps `ready`.
5. If the checkout is not on `master`, or cannot be brought up to date without a merge, no Claude starts, and the window says why.
6. If GitHub cannot be reached, the window says so, and the next round tries again.
7. If Claude ends without a new line in `work-log.tsv`, the issue has `blocked` and not `in-progress`, a comment says what happened, and the log has one line with `blocked`.
8. If Claude ends with a new line for the issue, the script changes no label and writes no comment.
9. A command that is not on the list is refused, and the run goes on without waiting for an answer. This is also so for the agents that `/work-next` starts.
10. What a run has printed is in its file in `.claude/runs/`.
11. By the owner: after signing in to Windows, the window opens by itself, and a round in it finds `claude`, `cargo` and `bun`.

Tests in `scripts/tests/test_watch.py` cover 1 to 3, 5 to 8 and 10, with a made-up Claude and GitHub. 4, 9 and 11 are tried once by hand.

**Lines:** 78 net, without tests and generated files. That is the sketch below and 30% more.
| File | Lines |
|---|---|
| `scripts/watch.py` | 59 |
| `.gitignore` | 1 |
| `docs/workflow.md`, `docs/setup-agent.md` | texts, not counted |

**By the owner, by hand, in the same pull request:** `/scripts/watch.py` in `.github/CODEOWNERS`, and `scripts/tests` beside `scripts/workflow` in the step "tests of the scripts" of `check`. Both files are protected.

**Before `ready`:** the first mistake was fixed with `/work-next`, and the owner has written the list of commands as a comment on the issue.

**Difficulty:** easy
**The agent may decide:** the names inside of the script, the words in the window and in the comment, and the names of the files in `.claude/runs/`.
**The agent stops if:** the list of commands is missing, `/work-next` cannot be started with `claude -p`, a refused command waits for an answer instead, or it would have to change a protected file.
