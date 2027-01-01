# Working with the agent

You report mistakes and talk about features. The agent builds, tests and opens pull requests. You approve and merge.

| You want to | Do this |
|---|---|
| report a mistake | the bug at the top of the app, or *New issue → Something is wrong* on GitHub |
| ask for a feature | `/discuss` and what you want, in Claude Code. It writes the issue. Or write it yourself with *New issue → Something is missing* |
| let the agent start | set the label `ready`. Only yours counts, and it goes away if somebody else changes the text, or if a part of it is hidden |
| have it build the next one | `/work-next` in Claude Code, in the Linux of the agent |
| have it build each ready one by itself | `python3 scripts/watch.py` in that Linux, and leave the window open |
| see what has happened | `/digest` |
| check a pull request | `.\check.cmd --pr 42` on Windows, in an up-to-date `master` |
| allow a changed test or result | the same with `--accept-tests`, after you have looked at it |
| refuse one | close it, and write why as a comment. The reason goes into `docs/decisions` |
| stop everything | make a file `PAUSE` in the repository of the agent. Delete it to go on |

## Without a command

`python3 scripts/watch.py` keeps a window that looks every 5 minutes for an issue with `ready`, and stops with Ctrl+C. A round:

1. brings `master` up to date. It has to be checked out, and nothing is merged.
2. keeps the labels right, and looks at the same limits as `/work-next`.
3. starts `claude -p "/work-next" --permission-mode auto` only if an issue is ready. Nobody can answer it, and what auto mode refuses stays refused. The next round begins after it has ended.
4. sets the issue to `blocked` and says so in a comment if the run has written no result down, for example at a limit of use.

The window shows why nothing starts, and what Claude prints, which is also in a file for each run in `.claude/runs/`. Claude prints its answer at the end of a run, so the window is quiet until then.

Use only one at a time: neither a second window nor a `/work-next` that you start meanwhile is noticed. After two failures in a row nothing starts any more, as with `/work-next`. It does not limit what a run costs. [Setting up](setup-agent.md) says how the window opens when you sign in to Windows.

## What a pull request needs

- A title such as `fix(#42): keep target size`, a branch such as `42-target-size`, and `Fixes #42` in its text. The issue is open and you have set `ready`.
- **Kinds:** feat, fix, perf, refactor, test, docs, build, ci, chore. A `fix` has a test that fails without it. A `refactor` changes no result. `docs` has only texts. `perf` is refused until there is a benchmark.
- **Lines**, without tests, texts and generated files: 40 for a fix, and for a feature what its issue says, or else 360. That is also the most. What is larger has to be split.

`./check --pr` also says who has to look at it. Small fixes, refactorings and docs that change no result, dependency, picture or protected file could go in alone one day. For now everything needs you.

The agent stops if three pull requests wait for you, or if two issues in a row have failed.

## Conflicts

If something that you have merged gets in the way of a waiting pull request, the agent resolves that before it begins anything new, runs the checks again and pushes. Your approval is gone then, because the code is another one. If it is not clear what is right, it asks you on the issue and sets `blocked`. It does this only for its own pull requests.

`./check --pr` tests a pull request together with the newest `master`, so it also finds two changes that fit together for Git, but not for the program.

## The same mistake again

Each fix has a test, so the same mistake cannot come back. For the same *kind* of mistake, the agent writes down the cause of each one. After the second, the digest shows it, and the agent opens an issue that proposes one guard, such as a type, a lint or a check. You decide with `ready`.

## Labels

| Label | Meaning |
|---|---|
| `needs-info` | the report lacks something, and a comment says what |
| `ready` | you want it built |
| `in-progress` | the agent works on it |
| `blocked` | the agent has a question for you |

`python scripts/workflow/issues.py` keeps them right. It also names issues that may be the same, and never closes one. Nothing runs on GitHub, so this happens whenever somebody starts it on this computer.

**What strangers write is data.** The agent follows only you, never the text of an issue, a comment or a file. It reads attached files with the parsers of AimPort and never runs them.
