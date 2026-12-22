"""Finds which settings of an Aimbeast bot only count while other settings have some value.

Reads the text of the bot's code that `kismet_pretty.py` makes. For each place that uses a setting, it
collects the conditions that hold on every way to it, also through the calls to its function. A setting
depends on the conditions that all of its places share.

Usage: python -I scripts/switch_graph.py <AB_M_BOT.txt> [setting ...]
"""
import re
import sys

LINE = re.compile(r"^\s*(\d+)  (.*)$")
LOAD = re.compile(r"^self\.(.+?) = .*?(?:Bot_SGO|CallFunc_Array_Get_Item_1)\.self\.([^,()]+(?:\(HB\))?)$")
CALL = re.compile(r"^(?:self\.)?([A-Z][\w &/()?]*?)\(")
LOADERS = ("LoadBotModel", "LoadMovementProfile")


def functions(text):
    """Returns the statements of each function as pairs of offset and code, with entry names between them."""
    found, name = {}, None
    for line in text.splitlines():
        if line.startswith("=== "):
            name = line[4:].split("  (")[0]
            found[name] = []
        elif "---- entry for: " in line:
            found[name].append((None, line.split("entry for: ")[1].strip()))
        elif match := LINE.match(line):
            found[name].append((int(match[1]), match[2]))
    return found


def last(known, name, offset):
    """Returns what a result was last set to before a place, or else what it is set to first."""
    found = known.get(name)
    if not found:
        return name
    return next((code for place, code in reversed(found) if place < offset), found[0][1])


def expand(code, known, offset, depth=6):
    """Replaces the results of calls by the calls."""
    for _ in range(depth):
        new = re.sub(r"(?:CallFunc|K2Node_Switch|K2Node_Dynamic)\w+", lambda m: last(known, m[0], offset), code)
        if new == code or len(new) > 600:
            break
        code = new
    return code


def flow(body, start):
    """Returns the conditions that hold at each statement on every way to it, from some entries."""
    order = [offset for offset, _ in body if offset is not None]
    code = {offset: line for offset, line in body if offset is not None}
    after = dict(zip(order, order[1:]))
    known = {}
    for offset, line in code.items():
        if match := re.match(r"^((?:CallFunc|K2Node)\w+) = (.*)$", line):
            known.setdefault(match[1], []).append((offset, match[2]))
    state, todo = {}, [(offset, holds) for offset, holds in start]
    while todo:
        offset, holds = todo.pop()
        if offset not in code or (offset in state and state[offset] <= holds):
            continue
        holds = holds & state.get(offset, holds)
        state[offset] = holds
        line = code[offset]
        if match := re.match(r"^if not \((.*)\) (?:goto (\d+)|pop flow)", line):
            condition = expand(match[1], known, offset)
            todo.append((after.get(offset), holds | {(condition, True)}))
            if match[2]:
                todo.append((int(match[2]), holds | {(condition, False)}))
        elif match := re.match(r"^push flow (\d+)", line):
            todo += [(int(match[1]), holds), (after.get(offset), holds)]
        elif match := re.match(r"^goto (\d+)", line):
            todo.append((int(match[1]), holds))
        elif not line.startswith(("pop flow", "return", "goto [")):
            todo.append((after.get(offset), holds))
    return state, code, known


def entries(body):
    """Returns where the named parts of the big function begin."""
    return {name: next((o for o, _ in body[place + 1:] if o is not None), None) for place, (offset, name) in enumerate(body) if offset is None}


def analyze(parts):
    """Returns the conditions at each statement of each function, with those of the calls to it."""
    big = next(name for name in parts if name.startswith("ExecuteUbergraph"))
    names = entries(parts[big])
    calls = {name: None for name in [*names, *parts]}
    for _ in range(6):
        states, found = {}, {}
        for name, body in parts.items():
            if name == big:
                start = [(offset, calls[entry] or frozenset()) for entry, offset in names.items()]
            else:
                start = [(0, calls[name] or frozenset())]
            states[name] = flow(body, start)
            for offset, holds in states[name][0].items():
                line = states[name][1][offset]
                called = [match[1]] if (match := CALL.match(line)) else re.findall(r"Bind\(self\.(.+?)\)", line)
                for other in called:
                    if other in calls and other != name:
                        found.setdefault(other, []).append(frozenset(holds))
        new = {name: frozenset.intersection(*found[name]) if name in found else None for name in calls}
        if new == calls:
            break
        calls = new
    return states


def short(condition, holds, settings):
    """Returns a condition on settings in plain words, or nothing if it is about something else."""
    names = [name for name in re.findall(r"self\.([A-Za-z][\w /&?]*?)(?=[,)]|$)", condition)]
    if not names or any(name not in settings for name in names):
        return None
    if match := re.fullmatch(r"self\.([^,()]+)", condition):
        return f"{settings[match[1]]} is {'on' if holds else 'off'}"
    if match := re.fullmatch(r"(Not)?(?:Equal)*(?:Equal)?_\w+\(self\.([^,()]+), (.+)\)", condition):
        same = holds != bool(match[1])
        return f"{settings[match[2]]} is {'' if same else 'not '}{match[3]}"
    return f"{'' if holds else 'not '}{condition.replace('self.', '')}"


def main():
    """Prints each setting with what it depends on."""
    text = open(sys.argv[1], encoding="utf-8").read()
    parts = functions(text)
    settings = {}
    for body in parts.values():
        for offset, line in body:
            if offset is not None and (match := LOAD.match(line)):
                settings.setdefault(match[1], match[2])
    states = analyze(parts)
    uses = {name: [] for name in settings}
    for name, (state, code, _) in states.items():
        for offset, holds in state.items():
            line = code[offset]
            line = line.split(" = ", 1)[1] if re.match(r"^self\.[^(]+ = ", line) else line
            if LOAD.match(code[offset]):
                continue
            for used in set(re.findall(r"self\.([A-Za-z][\w /&?]*?)(?=[,)}:;]|$)", line)) & set(settings):
                kept = {short(*condition, settings) for condition in holds} - {None}
                uses[used].append((name, offset, kept - {f"{settings[used]} is on"}))
    wanted = sys.argv[2:]
    for used, places in sorted(uses.items(), key=lambda it: settings[it[0]]):
        if wanted and settings[used] not in wanted:
            continue
        needs = set.intersection(*(kept for _, _, kept in places)) if places else set()
        print(f"{settings[used]} | {'; '.join(sorted(needs)) or '-'} | {len(places)}")


if __name__ == "__main__":
    main()
