# Working with the agent

You report mistakes and talk about features. The agent builds, tests and opens pull requests. You approve and merge.

| You want to | Do this |
|---|---|
| report a mistake | the bug at the top of the app, or *New issue → Something is wrong* on GitHub |
| ask for a feature | *New issue → Something is missing*, then `/discuss 42` in Claude Code |
| let the agent start | set the label `ready`. Only yours counts, and it goes away if somebody else changes the text |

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
