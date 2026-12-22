#!/usr/bin/env -S python3 -I
"""Which game systems name which systems' types: the measurement behind
docs/briefs/system-hierarchy.md.

A file's system is its top-level module under game/src (game/src/X.rs, game/src/X/), or
under game/src/base for the types game-split moved there (base/X.rs is system X's
vocabulary); base's kernel files count as `kernel`. A component's home is its writer in
scripts/owners.tsv when listed. Test code (tests.rs, tests/, *_tests.rs, a trailing
`#[cfg(test)] mod`) is left out. Names are matched as text: a type named in a comment
counts, and a name defined in two systems is dropped.

Usage (from the repo root; system python, no packages):
  scripts/systems.py              fan-in table, type reach, the knot, its edges
  scripts/systems.py --history D  also replay the last D days of feat/fix commits
"""

import collections
import os
import re
import subprocess
import sys

SRC = "game/src"
KERNEL = {
    "state", "command", "turn", "resolve", "event", "time", "rng", "content", "entity",
    "components", "blueprint", "blueprints", "save", "action", "holding", "spawn", "spawning",
    "scratch", "cell", "input", "prio", "cost", "verbs", "map", "mod", "lib", "testkit_verbs",
    "provoked", "side", "zone", "worth", "rarity",
}
SKIP = {"testkit", "testing", "properties"}
# What option A (docs/briefs/system-hierarchy.md) puts above every system: the closed lists,
# the state and its capabilities, the routing and the bench.
TOP_TYPES = {
    "Command", "ComponentDef", "Blueprints", "BlueprintError", "ResolvedBlueprint", "GameState",
    "InputEvent", "PlayerAction", "Rngs", "Building", "Beside", "Resolve", "Mutate", "Reads",
}
DEF = re.compile(r"^\s*pub(?:\([^)]*\))?\s+(?:struct|enum|trait|type)\s+([A-Z][A-Za-z0-9]*)", re.M)
IDENT = re.compile(r"\b[A-Z][A-Za-z0-9]*\b")


def stem(name):
    return name[:-3] if name.endswith(".rs") else name


def system_of(path):
    rel = os.path.relpath(path, SRC).split(os.sep)
    if rel[0] == "base":
        s = stem(rel[1])
        return "kernel" if s in KERNEL else s
    s = stem(rel[0])
    if s == "lib":
        return None
    if s == "assembly" and len(rel) > 1:
        return "assembly/" + stem(rel[1])
    return s


def is_top(s):
    return s.startswith("assembly") or s in ("balance", "rating", "kernel")


def load():
    files = {}
    for d, _, names in os.walk(SRC):
        for f in names:
            p = os.path.join(d, f)
            if not f.endswith(".rs") or "/tests/" in p or f == "tests.rs" or f.endswith("_tests.rs"):
                continue
            s = system_of(p)
            if s is None or s in SKIP:
                continue
            text = open(p, encoding="utf-8").read()
            m = re.search(r"^#\[cfg\(test\)\]\s*\n\s*mod\s+\w+\s*\{", text, re.M)
            files[p] = (s, text[: m.start()] if m else text)
    owners = {}
    for line in open("scripts/owners.tsv", encoding="utf-8"):
        if line.startswith("#") or not line.strip():
            continue
        part, mod = line.split("\t")[:2]
        owners[part] = mod.split("/")[-1] if mod.startswith("base/") else mod.split("/")[0]
    home, dup = {}, set()
    for p, (s, t) in files.items():
        if "/base/" in p:
            for name in DEF.findall(t):
                h = owners.get(name, s)
                if name in home and home[name] != h:
                    dup.add(name)
                home[name] = h
    for n in dup:
        home.pop(n, None)
    uses = collections.defaultdict(set)
    lines = collections.Counter()
    for _, (s, t) in files.items():
        uses[s].update(n for n in IDENT.findall(t) if n in home)
        lines[s] += t.count("\n")
    return home, dup, uses, lines


def sccs(graph):
    index, low, stack, on, out, counter = {}, {}, [], set(), [], [0]
    sys.setrecursionlimit(10000)

    def visit(v):
        index[v] = low[v] = counter[0]
        counter[0] += 1
        stack.append(v)
        on.add(v)
        for w in graph.get(v, ()):
            if w not in graph:
                continue
            if w not in index:
                visit(w)
                low[v] = min(low[v], low[w])
            elif w in on:
                low[v] = min(low[v], index[w])
        if low[v] == index[v]:
            comp = []
            while True:
                w = stack.pop()
                on.discard(w)
                comp.append(w)
                if w == v:
                    break
            out.append(sorted(comp))

    for v in graph:
        if v not in index:
            visit(v)
    return out


def main():
    home, dup, uses, lines = load()
    users = collections.defaultdict(set)  # type -> systems naming it (not its home)
    fanout = collections.defaultdict(set)
    for s, names in uses.items():
        for n in names:
            if home[n] != s:
                users[n].add(s)
                fanout[s].add(home[n])
    systems = sorted(set(home.values()) | set(uses))
    fanin = {h: {u for u in systems if h in fanout[u]} for h in systems}
    ntypes = collections.Counter(home.values())

    print(f"types with a home: {len(home)} (names in two systems dropped: {len(dup)})")
    print("\n== systems by fan-in: how many other systems name its types ==")
    print(f"{'system':20} {'in':>3} {'out':>3} {'types':>5} {'lines':>6}  used by")
    for h in sorted(systems, key=lambda h: (-len(fanin[h]), h)):
        print(f"{h:20} {len(fanin[h]):>3} {len(fanout[h]):>3} {ntypes[h]:>5} {lines[h]:>6}  "
              + ", ".join(sorted(fanin[h]))[:140])

    reach = collections.Counter(len(v) for v in users.values())
    print("\n== type reach: how many types are named by N other systems ==")
    print(f"0: {len([n for n in home if n not in users])} "
          + " ".join(f"{k}: {reach[k]}" for k in sorted(reach)))

    graph = {s: {h for h in fanout[s] if not is_top(h)} for s in systems if not is_top(s)}
    comps = sccs(graph)
    knot = max(comps, key=len)
    print("\n== with the closed lists, state and routing on top: the knot (largest cycle) ==")
    print(f"{len(knot)} systems, {sum(lines[s] for s in knot)} non-test lines: {', '.join(knot)}")
    comp_of = {v: i for i, c in enumerate(comps) for v in c}
    down = collections.defaultdict(set)
    for v, ws in graph.items():
        down[comp_of[v]].update(comp_of[w] for w in ws if w in graph and comp_of[w] != comp_of[v])
    level = {}

    def lvl(i):
        if i not in level:
            level[i] = 1 + max((lvl(j) for j in down[i]), default=-1)
        return level[i]

    by = collections.defaultdict(list)
    for i, c in enumerate(comps):
        by[lvl(i)].append("{knot}" if c == knot else c[0] if len(c) == 1 else "{" + ",".join(c) + "}")
    for k in sorted(by):
        print(f"L{k}: {', '.join(sorted(by[k]))}")

    print("\n== edges inside the knot: user -> home, the types named ==")
    ks = set(knot)
    for u in knot:
        named = collections.defaultdict(set)
        for n in uses[u]:
            if home[n] in ks and home[n] != u:
                named[home[n]].add(n)
        for h in sorted(named):
            print(f"{u:12} -> {h:12} {' '.join(sorted(named[h]))[:100]}")

    if "--history" in sys.argv:
        days = sys.argv[sys.argv.index("--history") + 1]
        history(days, home, users)


def history(days, home, users):
    """Replay commits: which touched a base type's definition (a hunk inside it or a line
    defining it), and how widely named is the widest such type outside TOP_TYPES."""
    log = subprocess.run(
        ["git", "log", f"--since={days}.days", "--format=%h", "-E",
         "--grep=^(feat|fix|balance|content)", "--no-merges"],
        capture_output=True, text=True, check=True).stdout.split()
    hunk = re.compile(r"^@@[^@]*@@\s*(?:pub(?:\([^)]*\))?\s+)?(?:struct|enum)\s+([A-Z][A-Za-z0-9]*)", re.M)
    line = re.compile(r"^[+-]\s*(?:pub(?:\([^)]*\))?\s+)?(?:struct|enum|trait|type)\s+([A-Z][A-Za-z0-9]*)", re.M)
    total = data = rules = 0
    cls = collections.Counter()
    hot = collections.Counter()
    for h in log:
        names = subprocess.run(["git", "show", "--name-only", "--format=", h],
                               capture_output=True, text=True).stdout.split()
        if not any(n.startswith(("game/", "data/")) for n in names):
            continue
        total += 1
        if not any(n.startswith("game/src/") and n.endswith(".rs") for n in names):
            data += 1
            continue
        diff = subprocess.run(["git", "show", "--format=", h, "--", "game/src/*.rs"],
                              capture_output=True, text=True).stdout
        touched = (set(hunk.findall(diff)) | set(line.findall(diff))) & set(home)
        if not touched:
            rules += 1
            continue
        worst = "closed lists only"
        for t in touched - TOP_TYPES:
            n = len(users.get(t, ()))
            if n >= 3:
                hot[t] += 1
            k = "named by 8+" if n >= 8 else "named by 3-7" if n >= 3 else "named by 0-2"
            order = ["closed lists only", "named by 0-2", "named by 3-7", "named by 8+"]
            worst = max(worst, k, key=order.index)
        cls[worst] += 1
    print(f"\n== history, last {days} days: {total} commits touching game/ or data/ ==")
    print(f"data only {data}, rules only {rules}, edit a base type {total - data - rules}")
    for k, v in cls.most_common():
        print(f"  {v:>4} widest edited type {k}")
    print("most-edited types named by 3+: "
          + ", ".join(f"{t} {c}x (named by {len(users[t])})" for t, c in hot.most_common(15)))


if __name__ == "__main__":
    main()
