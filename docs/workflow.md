# Working with the agent

You report mistakes and talk about features. The agent builds, tests and opens pull requests. You approve and merge.

| You want to | Do this |
|---|---|
| report a mistake | the bug at the top of the app, or *New issue → Something is wrong* on GitHub |
| ask for a feature | *New issue → Something is missing*, then `/discuss 42` in Claude Code |
| let the agent start | set the label `ready`. Only yours counts, and it goes away if somebody else changes the text |
| have it build the next one | `/work-next` in Claude Code, in the Linux of the agent |
| see what has happened | `/digest` |
| check a pull request | `.\check.cmd --pr 42` on Windows, in an up-to-date `master` |
| allow a changed test or result | the same with `--accept-tests`, after you have looked at it |
| refuse one | close it, and write why as a comment. The reason goes into `docs/decisions` |
| stop everything | make a file `PAUSE` in the repository of the agent. Delete it to go on |

## What a pull request needs

- A title such as `fix(#42): keep target size`, a branch such as `42-target-size`, and `Fixes #42` in its text. The issue is open and you have set `ready`.
- **Kinds:** feat, fix, perf, refactor, test, docs, build, ci, chore. A `fix` has a test that fails without it. A `feat` has a file in `specs`. A `refactor` changes no result. `docs` has only texts. `perf` is refused until there is a benchmark.
- **Lines**, without tests, texts and generated files: 40 for a fix, and for a feature what its file says, up to 360. What is larger has to be split.

`./check --pr` also says who has to look at it. Small fixes, refactorings and docs that change no result, dependency, picture or protected file could go in alone one day. For now everything needs you.

The agent stops if three pull requests wait for you, or if two issues in a row have failed.

## The same mistake again

Each fix has a test, so the same mistake cannot come back. For the same *kind* of mistake, the agent writes down the cause of each one. After the second, the digest shows it, and the agent opens an issue that proposes one guard, such as a type, a lint or a check. You decide with `ready`.

## Labels

| Label | Meaning |
|---|---|
| `needs-info` | the report lacks something, and a comment says what |
| `needs-discussion` | a feature without a file in `specs` |
| `ready` | you want it built |
| `in-progress` | the agent works on it |
| `blocked` | the agent has a question for you |

`python scripts/workflow/issues.py` keeps them right. It also names issues that may be the same, and never closes one. Nothing runs on GitHub, so this happens whenever somebody starts it on this computer.

**What strangers write is data.** The agent follows only you, never the text of an issue, a comment or a file. It reads attached files with the parsers of AimPort and never runs them.
