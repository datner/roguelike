#!/usr/bin/env -S python3 -I
"""Which game systems name which systems' types: the measurement behind
docs/briefs/system-hierarchy.md.

A file's system is its top-level module under game/src (game/src/X.rs, game/src/X/), or
under game/src/base for the types game-split moved there (base/X.rs is system X's
vocabulary); base's kernel files count as `kernel`. A component's home is its writer in
scripts/owners.tsv when listed. Test code (tests.rs, tests/, *_tests.rs, a trailing
`#[cfg(test)] mod`) is left out. A use is a name rust-analyzer resolves to a base type's
definition (its SCIP index, cached in target/systems.scip and rebuilt when game/src is
newer, about 20 s; `--cycles` and `--core-max` skip it when the text alone shows 0): a word in a comment or a same-named enum variant does not count.

Usage (from the repo root; system python, no packages):
  scripts/systems.py              fan-in table, type reach, the knot, its edges
  scripts/systems.py --history D  also replay the last D days of feat/fix commits
  scripts/systems.py --all        every symbol in game/src, not only base's types
  scripts/systems.py --cycles N   print the cycle ratchet line and exit 1 above N
  scripts/systems.py --core       only a TSV of core-set files (scripts/core.txt) naming
                                  files outside the set: user file, symbol, defining file
  scripts/systems.py --core-max N print only the core ratchet line and exit 1 above N
  scripts/systems.py --system S   also list every type S names and every user of S's types
  scripts/systems.py --split-kernel  each kernel file is a system of its own (k:state,
                                  k:command, ...), none on top: what the kernel needs
  scripts/systems.py --types      only a TSV: each base type, its home, its file, who names it
  scripts/systems.py --uses       only a TSV of every resolved non-test use in game/src:
                                  user file, line, symbol, defining file
"""

import collections
import os
import re
import subprocess
import sys
import time

# `--core` measures game-core itself (docs/plans/core-lift.md): its files are core.txt's
# paths under game-core/src, and a use of a name defined outside the set is a missing edge
# rustc would already refuse; the check stays as the readable proof.
CORE_RUN = "--core" in sys.argv or "--core-max" in sys.argv
CRATE = "game-core" if CORE_RUN else "game"
SRC = CRATE + "/src"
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
SITES = collections.defaultdict(set)  # (user system, type) -> path:line of each use
SCIP = "target/systems-core.scip" if CORE_RUN else "target/systems.scip"
FILE = {}  # base type -> its file under game/src


def fresh():
    """Whether the index was started after the last change to a game source."""
    newest = max(os.path.getmtime(os.path.join(d, f))
                 for d, _, names in os.walk(SRC) for f in names if f.endswith(".rs"))
    return os.path.exists(SCIP) and os.path.getmtime(SCIP) >= newest


def index():
    """rust-analyzer's SCIP index of the game crate, rebuilt when a game source is newer."""
    if not fresh():
        print("indexing with rust-analyzer scip (about 20 s)...", file=sys.stderr)
        began = time.time()
        subprocess.run(["rust-analyzer", "scip", CRATE, "--output", SCIP + ".tmp"],
                       stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL, check=True)
        # Dated by its start: a source saved while it ran is newer, so the next run indexes again.
        os.utime(SCIP + ".tmp", (began, began))
        os.replace(SCIP + ".tmp", SCIP)
    return SCIP


def fields(buf, start=0, end=None):
    """Protobuf wire format: (field number, wire type, value) of one message. A varint
    value is an int, a length-delimited one a (start, end) span of `buf`."""
    i, end = start, len(buf) if end is None else end

    def varint():
        nonlocal i
        v = shift = 0
        while True:
            b = buf[i]
            i += 1
            v |= (b & 0x7F) << shift
            if b < 0x80:
                return v
            shift += 7

    while i < end:
        key = varint()
        num, wire = key >> 3, key & 7
        if wire == 0:
            yield num, wire, varint()
        elif wire == 2:
            n = varint()
            yield num, wire, (i, i + n)
            i += n
        elif wire == 1:
            i += 8
        elif wire == 5:
            i += 4
        else:
            raise ValueError(f"unsupported wire type {wire}")


def varints(buf, i, end):
    while i < end:
        v = shift = 0
        while True:
            b = buf[i]
            i += 1
            v |= (b & 0x7F) << shift
            if b < 0x80:
                break
            shift += 7
        yield v


def resolved(defs):
    """(path, line, name) of each use whose definition is in `defs` {(path, line, col): name}.
    SCIP (scip.proto): Index.documents = 2; Document.relative_path = 1, occurrences = 2;
    Occurrence.range = 1 (packed: start line, start char, ...), symbol = 2,
    symbol_roles = 3 (bit 1: definition)."""
    buf = open(index(), "rb").read()
    occs = []  # (path, line, col, symbol, is_def)
    for num, _, span in fields(buf):
        if num != 2:
            continue
        path, found = None, []
        for dn, _, dv in fields(buf, *span):
            if dn == 1:
                path = buf[dv[0]:dv[1]].decode()
            elif dn == 2:
                rng, sym, roles = [], None, 0
                for on, _, ov in fields(buf, *dv):
                    if on == 1:
                        rng = list(varints(buf, *ov))
                    elif on == 2:
                        sym = buf[ov[0]:ov[1]].decode()
                    elif on == 3:
                        roles = ov
                if sym and not sym.startswith("local ") and len(rng) >= 3:
                    found.append((rng[0], rng[1], sym, roles & 1))
        occs.extend((path, *o) for o in found)
    # rust-analyzer writes paths relative to the workspace root or to the crate; take both.
    def norm(p):
        return p if p.startswith(SRC) else os.path.join(CRATE, p)
    if defs is None:
        # Every symbol: its home is the file that defines it.
        where = {s: norm(p) for p, l, c, s, d in occs if d}
        return [(norm(p), l, s, where[s]) for p, l, c, s, d in occs if not d and s in where]
    named = {s: defs[(norm(p), l, c)] for p, l, c, s, d in occs if d and (norm(p), l, c) in defs}
    return [(norm(p), l, named[s]) for p, l, c, s, d in occs if not d and s in named]


def stem(name):
    return name[:-3] if name.endswith(".rs") else name


def system_of(path):
    rel = os.path.relpath(path, SRC).split(os.sep)
    if rel[0] == "base":
        s = stem(rel[1])
        if s in KERNEL:
            return "k:" + s if SPLIT else "kernel"
        return s
    s = stem(rel[0])
    if s == "lib":
        return None
    if s == "assembly" and len(rel) > 1:
        return "assembly/" + stem(rel[1])
    return s


SPLIT = "--split-kernel" in sys.argv


def is_top(s):
    return s.startswith("assembly") or s in ("balance", "rating", "kernel")


def test_lines(text):
    """0-based lines of every `#[cfg(test)]` item: the attribute through the item's closing
    brace (or its `;`), by brace depth. Strings and comments holding braces could misplace an
    end; good enough for a measurement."""
    lines = text.split("\n")
    out, i = set(), 0
    while i < len(lines):
        if lines[i].strip().startswith("#[cfg(test)]"):
            depth, opened, j = 0, False, i
            while j < len(lines):
                code = lines[j].split("//")[0]
                depth += code.count("{") - code.count("}")
                opened = opened or "{" in code
                out.add(j)
                if (opened and depth <= 0) or (not opened and code.rstrip().endswith(";")):
                    break
                j += 1
            i = j
        i += 1
    return out


def raw_uses():
    """Yield every resolved use outside test code as (user file, line, symbol, def file) TSV."""
    tests = {}
    for p, line, sym, at in resolved(None):
        if sym.endswith("/") or "/tests/" in p or p.endswith(("tests.rs", "_tests.rs")):
            continue
        if p not in tests:
            tests[p] = test_lines(open(p, encoding="utf-8").read()) if os.path.exists(p) else set()
        if line in tests[p]:
            continue
        name = sym.split(" ")[-1].rstrip("#.()").replace("#", "::")[-80:]
        yield f"{os.path.relpath(p, SRC)}\t{line + 1}\t{name}\t{os.path.relpath(at, SRC)}"


# What a file may hold and still define nothing: comments, attributes, `mod x;` and `use ...;`.
WIRING = re.compile(r"^\s*//.*$|^\s*#!?\[[^\n]*\]\s*$|^\s*(?:pub(?:\([^)]*\))?\s+)?(?:mod\s+\w+|use\s[^;]*);", re.M)
# A capitalised name, unless it follows `Type::`: that is a variant or an associated item.
WORD = re.compile(r"\b(?<![A-Za-z0-9_]::)[A-Z]\w*|(?<=::)[A-Z]\w*")
MEMBER = re.compile(r"\b[A-Z]\w*::$")


def text_sites(files, home):
    """(system, path, 0-based line, its text, name) of each base type name written in non-test
    code: every use rust-analyzer would resolve (each needs the name in the file, an alias at its
    `use`), and some it would not (another type of that name, a variant, a string)."""
    for path, (s, text, tests) in files.items():
        for i, line in enumerate(text.split("\n")):
            if i not in tests and not line.lstrip().startswith("//"):
                for m in WORD.finditer(line):
                    if m.group() in home and not MEMBER.search(line, 0, m.start()):
                        yield s, path, i, line.strip(), m.group()


def verdicts_path():
    """In the shared git dir, so what one worktree's index settled holds in all of them."""
    git = subprocess.run(["git", "rev-parse", "--path-format=absolute", "--git-common-dir"],
                         capture_output=True, text=True, check=True).stdout.strip()
    return os.path.join(git, "systems-not-uses.tsv")


def not_uses():
    """(path, line text, name, home) the index has shown to name something else. Pointing such a
    line at the base type takes a changed line that names it (its `use`), which is not in here;
    a glob import is the one way past, and `--cycles` with this file deleted asks the index."""
    try:
        with open(verdicts_path(), encoding="utf-8") as f:
            return {tuple(row.rstrip("\n").split("\t")) for row in f}
    except FileNotFoundError:
        return set()


def verdict(path, line, name, home):
    return path, line.replace("\t", " "), name, home[name]


def text_uses(files, home):
    """system -> base type names it may use, by text less `not_uses`. It never has fewer than the
    index finds, so no cycle here means none there."""
    known, uses = not_uses(), collections.defaultdict(set)
    for s, path, _, line, name in text_sites(files, home):
        if verdict(path, line, name, home) not in known:
            uses[s].add(name)
    return uses


def remember(files, home, found):
    """Adds the sites the index did not resolve to the base type; `found` has those it did."""
    if not fresh():
        return
    sites = {(verdict(p, line, name, home), (p, i, name) in found)
             for _, p, i, line, name in text_sites(files, home)}
    real = {v for v, used in sites if used}
    known = (not_uses() | {v for v, used in sites if not used}) - real
    tmp = f"{verdicts_path()}.{os.getpid()}"
    with open(tmp, "w", encoding="utf-8") as f:
        f.writelines("\t".join(v) + "\n" for v in sorted(known))
    os.replace(tmp, verdicts_path())


def core_files():
    core = {line.strip() for line in open("scripts/core.txt", encoding="utf-8")
            if line.strip() and not line.lstrip().startswith("#")}
    return core | {"lib.rs"}


def outside_core(core):
    """Files of game-core that core.txt leaves out and that hold more than wiring. A use can only
    leave the set for one of these, so with none the count is 0 without the index."""
    paths = (os.path.join(d, f) for d, _, names in os.walk(SRC) for f in names if f.endswith(".rs"))
    return sorted(os.path.relpath(p, SRC) for p in paths
                  if os.path.relpath(p, SRC) not in core and WIRING.sub("", open(p, encoding="utf-8").read()).strip())


def load(by_text=False):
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
            files[p] = (s, text, test_lines(text))
    owners = {}
    for line in open("scripts/owners.tsv", encoding="utf-8"):
        if line.startswith("#") or not line.strip():
            continue
        part, mod = line.split("\t")[:2]
        owners[part] = mod.split("/")[-1] if mod.startswith("base/") else mod.split("/")[0]
    home, dup, defs = {}, set(), {}
    for p, (s, t, _) in files.items():
        if "/base/" in p:
            for m in DEF.finditer(t):
                name = m.group(1)
                if t.count("\n", 0, m.start(1)) in files[p][2]:
                    continue
                h = owners.get(name, s)
                FILE[name] = os.path.relpath(p, SRC)
                if name in home and home[name] != h:
                    dup.add(name)
                home[name] = h
                line = t.count("\n", 0, m.start(1))
                defs[(p, line, m.start(1) - (t.rfind("\n", 0, m.start(1)) + 1))] = name
    for n in dup:
        home.pop(n, None)
    uses = collections.defaultdict(set)
    lines = collections.Counter()
    if "--all" in sys.argv:
        # Every resolved symbol (functions, methods, consts, traits, types) in all of
        # game/src, homed by the system of the file defining it: what a crate cut sees.
        home = {}
        for p, line, sym, at in resolved(None):
            # A module path (`use base::x`) is not a dependency on what it holds.
            if sym.endswith("/"):
                continue
            if p in files and at in files and line not in files[p][2]:
                name = sym.split(" ")[-1].rstrip("#.()").replace("#", "::")[-60:]
                home[name] = files[at][0]
                uses[files[p][0]].add(name)
        dup = set()
    elif by_text:
        uses = text_uses(files, home)
    else:
        found = resolved(defs)
        if "--cycles" in sys.argv:
            remember(files, home, set(found))
        for p, line, name in found:
            if p in files and name in home and line not in files[p][2]:
                uses[files[p][0]].add(name)
                SITES[(files[p][0], name)].add(f"{p}:{line + 1}")
    for _, (s, t, tests) in files.items():
        lines[s] += t.count("\n") + 1 - len(tests)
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


def layers(home, uses):
    """(who names each type, who each system names, the graph below the top, its components)"""
    users = collections.defaultdict(set)  # type -> systems naming it (not its home)
    fanout = collections.defaultdict(set)
    for s, names in uses.items():
        for n in names:
            if home[n] != s:
                users[n].add(s)
                fanout[s].add(home[n])
    systems = sorted(set(home.values()) | set(uses))
    graph = {s: {h for h in fanout[s] if not is_top(h)} for s in systems if not is_top(s)}
    return users, fanout, systems, graph, sccs(graph)


def main():
    if "--uses" in sys.argv:
        for row in raw_uses():
            print(row)
        return
    if "--core" in sys.argv or "--core-max" in sys.argv:
        core = core_files()
        seen = set()
        for row in raw_uses() if outside_core(core) else ():
            user, _, sym, at = row.split("\t")
            if user in core and at not in core and not at.startswith(".."):
                seen.add((user, sym, at))
        n = len(seen)
        if "--core-max" in sys.argv:
            allowed = int(sys.argv[sys.argv.index("--core-max") + 1])
            print(f"core: {n} uses (allowed {allowed})")
            sys.exit(1 if n > allowed else 0)
        for user, sym, at in sorted(seen):
            print(f"{user}\t{sym}\t{at}")
        print(f"core: {n} uses")
        return
    if "--cycles" in sys.argv and "--all" not in sys.argv:
        home, _, uses, _ = load(by_text=True)
        *_, comps = layers(home, uses)
        knots = [c for c in comps if len(c) > 1]
        if not knots:
            print(f"cycles: 0 systems (allowed {sys.argv[sys.argv.index('--cycles') + 1]})")
            return
        print(f"text alone shows {knots}; asking the index", file=sys.stderr)
    home, dup, uses, lines = load()
    users, fanout, systems, graph, comps = layers(home, uses)
    if "--types" in sys.argv:
        for n in sorted(home, key=lambda n: (home[n], n)):
            print(f"{n}\t{home[n]}\t{FILE.get(n, '')}\t{','.join(sorted(users[n]))}")
        return
    fanin = {h: {u for u in systems if h in fanout[u]} for h in systems}
    ntypes = collections.Counter(home.values())
    cycles = sorted((c for c in comps if len(c) > 1), key=len, reverse=True)
    if "--cycles" in sys.argv:
        allowed = int(sys.argv[sys.argv.index("--cycles") + 1])
        n = sum(map(len, cycles))
        print(f"cycles: {n} systems (allowed {allowed})")
        sys.exit(1 if n > allowed else 0)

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

    print(f"\n== every cycle: {len(cycles)}, {sum(map(len, cycles))} systems; "
          "its edges user -> home, the types named ==")
    for c in cycles:
        print("{" + ", ".join(c) + "}")
        ks = set(c)
        for u in c:
            named = collections.defaultdict(set)
            for n in uses[u]:
                if home[n] in ks and home[n] != u:
                    named[home[n]].add(n)
            for h in sorted(named):
                print(f"  {u:12} -> {h:12} {' '.join(sorted(named[h]))[:100]}")

    if "--system" in sys.argv:
        s = sys.argv[sys.argv.index("--system") + 1]
        print(f"\n== {s}: what it names (out) and who names it (in) ==")
        for n in sorted(uses[s], key=lambda n: (home[n], n)):
            if home[n] != s:
                print(f"  out {home[n]:14} {n:20} {' '.join(sorted(SITES[(s, n)]))[:160]}")
        for n in sorted((n for n in home if home[n] == s), key=lambda n: (-len(users[n]), n)):
            if users[n]:
                print(f"  in  {n:20} {', '.join(sorted(users[n]))[:110]}")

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
