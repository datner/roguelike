---
permalink: roguelike/plans/rq
title: rq
type: plan
status: open
open_slices: 4
---

# Plan: rq, a query tool for the RON content

Summary: `cargo rq` (and the pi tool `rq`) answers what agents now ask `rg`, `ls` and `cat` about `data/`: show an entry by a fuzzy name, list what has a part, follow inheritance, compare a field across entries, find a text, list who references an id, and diff against `fixtures/data`, each hit with the `path:line` an edit needs.
Read first: `docs/decisions/` on content as data (ADR 0004), `game/src/blueprint.rs` (`Blueprint`, `ron_options`, the inheritance rule), `.pi/extensions/project-check.ts` (the shape of a pi tool around a command), `scripts/item.sh` (the CLI conventions).

## Goal

Session logs (27k tool calls, mined 2026-12-12) show RON lookups cost calls, not tokens: 1,621 calls touched `data/`, a Read averages 1.2 KB, but 35 of 50 lookup chains began with an empty hit (a guessed file name, a glob that matched nothing, `2>/dev/null` hiding a miss), one inheritance question took 7 calls, and one text hunt in `telling/angles.ron` took 7. What agents ask, by frequency: show blueprint X (often several); who references id Y, in data and Rust together (268 of 454 lookups); list names (134 `ls`/`fd`); which entities have part X; resolved inheritance; the `fixtures/data` twin (95 lookups, 25 hand-mirrored edits); which row of a list file holds a text; a part's fields (no query today, agents read an example). One call of `rq` answers each, and never answers empty without saying what is near.

## Decisions

**Shape:**
- [decision] **A Rust binary in a new workspace member `rq/`, run as `cargo rq` (an alias in `.cargo/config.toml`, like `cargo balance`).**
- [why] `item.sh` and friends are bash over `ast-grep`; RON needs a real parser with spans, which bash can't give, and a cargo alias is the precedent `cargo balance` set.
- [decision] **A pi tool `rq` (`.pi/extensions/rq.ts`) wraps the binary, built in release once and run directly after.**
- [why] The guards count calls, not output: a tool callable from `codemode` lets one call run many queries; Claude Code sessions use `cargo rq` from bash.
- [decision] **`rq` depends on `ron` only, never on `game`; `game` is a dev-dependency for the test that pins its resolution.**
- [why] The tool must work while `game` is broken mid-slice or the data fails to load, which is when it is needed most; the pin test keeps it from drifting.

**Parsing:**
- [decision] **`rq` parses each file into its own syntax tree with line spans and comments (`rq/src/tree.rs`), not `ron::Value`.**
- [why] `ron::Value` drops spans and comments, and every hit must carry `path:line` and keep `// [Claude]` draft markers visible.
- [decision] **A test parses every file under `data/` and `fixtures/data/` both ways and asserts the tree, with comments and spans dropped, equals `ron::Value` under `game`'s `ron_options()` extensions (`IMPLICIT_SOME | UNWRAP_VARIANT_NEWTYPES`).**
- [why] It proves the hand parser reads what the game reads, on the real content.

**Addressing:**
- [decision] **An entry's address is `group/key`: entities, vaults and dungeons are keyed by file stem (bare `Goblin` means `entities/Goblin`); a list file's entry by its `name`, else `blueprint`, `recipe` or `trigger` field, else `#index`; a map's entry by its key.**
- [why] These are the identities the loader uses (`blueprint.rs`: a blueprint's name is its file stem; list files are keyed by `name:`).
- [decision] **A name resolves exact, then case-insensitive, then substring; no match prints the five nearest names by edit distance and exits 1.**
- [why] Guessed names were the main cause of failed chains; a miss must teach the right name.

**Resolution:**
- [decision] **`rq` resolves inheritance on its own tree by `game`'s rule: a child's component replaces the parent's of the same variant, `equipment`/`spells`/`techniques` absent inherits, present replaces; each resolved component says which file it came from.**
- [why] An edit to an inherited part belongs in the parent, so the origin is the site an agent needs.
- [decision] **A test pins it: for every entity, the variant names `rq` resolves equal those of `game`'s `Blueprints::load` (`ResolvedBlueprint.components` plus its split-out `on_hit`, `summon`, `skills`, `trains`, `style`, `lesson`), and the equipment, spell and technique names match.**
- [why] The rule lives in `game`; the test fails the day it changes.

**Output:**
- [decision] **One line per hit, `path:line` first; a part prints on one line, cut at 160 characters with `…`; a whole entry prints numbered like `read`, comments kept; `--range` prints `path offset=N limit=M` as `item.sh` does.**
- [why] It matches the tools agents already read and lets an `edit` follow without another Read.
- [decision] **`data/` is the default tree; `--fixtures` reads `fixtures/data/` instead.**
- [why] Game tests and the bench read `data/`; the twin is asked about through `twin`, not by doubling every query.

**Commands:**

| Command | Answers | Replaces |
| --- | --- | --- |
| `rq show NAME... [--resolved] [--range]` | the entries, whole | `cat`/`head` loops, guessed paths |
| `rq names [GROUP]` | groups, or a group's keys | `ls`, `fd` |
| `rq has PART [--written]` | each entity with the part, resolved by default, with its origin | `rg -l "Part\(" data/entities` |
| `rq values PART.FIELD` | the field's value per entity, sorted, with origin | bulk-read loops |
| `rq tree [NAME]` | the inheritance tree, or one entity's chain and children | walking `inherits` by hand |
| `rq find TEXT` | each entry, field and line whose string or comment holds the text | `rg` in list files, then Read |
| `rq refs NAME` | each data string equal to the name, then each Rust string literal `"NAME"` in `game`, `front`, `gui`, `bench` | the mixed data-and-Rust hunts |
| `rq fields PART` | the fields written in every use of the part, with counts and one example value each | reading an example file or the macro |
| `rq twin [NAME...]` | entries that differ between `data/` and `fixtures/data/`, by address | `diff -rq`, mirrored reads |

- [decision] **`rq` writes nothing: no edit or batch-edit command.**
- [why] A repeated multi-site edit is a design smell to fix (memory: Fix the need for batch edits); `rq` finds the sites and `edit` changes them.

## Slices

### 1. The crate and its tree — open (development)

Needs: none
Task: T24
Scout: `rg -n 'members|^ron' Cargo.toml`; `rg -n 'alias|balance' .cargo/config.toml`; `scripts/item.sh --range ron_options`; `rg -n 'fixtures/data' scripts/check.sh`
Writes: `Cargo.toml`, `.cargo/config.toml`, `rq/Cargo.toml`, `rq/src/main.rs`, `rq/src/tree.rs`, `rq/src/index.rs`, `rq/tests/parse.rs`, `CLAUDE.md` (Layout), `docs/MAP.md`

- Add `rq` to the workspace members with `ron` and `serde` from the workspace; add `game` as a dev-dependency only. Add the alias `rq = "run --quiet --release -p rq --"` beside `balance`.
- Write `tree.rs`: a tokenizer over RON (strings with escapes, chars, numbers, idents, `//` and `/* */` comments, brackets) and a tree of `Node { kind, span: (start_line, end_line), children }`, where a kind is a named or unnamed struct or tuple, list, map, or scalar, and fields keep their names. Attach each comment to the node it precedes or trails.
  Why: hits need lines and draft comments, which `ron::Value` drops.
- Write `index.rs`: walk the tree root (`data/` default, `--fixtures`), giving each entry its address per `## Decisions` (Addressing), and the name lookup: exact, case-insensitive, substring, then the five nearest by edit distance.
- Make `main.rs` parse `rq <command> [args]` by hand (no new crate) and implement `names` and `show NAME... [--range]`; a miss prints the nearest names and exits 1, bad usage prints the usage and exits 2.
- Test in `rq/tests/parse.rs`: every `.ron` under `data/` and `fixtures/data/` parses; with comments and spans dropped, each tree equals the file read as `ron::Value` with `game`'s extensions (`ron_options` is `pub(crate)`: build the same `ron::Options` in the test, with a comment naming it); `show Goblin` prints `data/entities/Goblin.ron` numbered; `show goblinbrute` finds `GoblinBrute`; `show Gobbo` exits 1 naming `Goblin`; `show skills/Melee` prints that one entry.
- Add `rq/` to `CLAUDE.md`'s Layout line.

Done when: the tests above pass, `cargo rq names` lists the groups, `scripts/check.sh` is green, the slice is marked done and committed.

### 2. Inheritance, parts and values — open (development)

Needs: 1
Task: T25
Scout: `scripts/item.sh --range Blueprint ResolvedBlueprint`; `rust_lsp_references` on `Blueprints::load`; `rg -n 'inherits' data/entities`
Writes: `rq/src/resolve.rs`, `rq/src/main.rs`, `rq/tests/resolve.rs`, `docs/MAP.md`

- Write `resolve.rs`: an entity's chain through `inherits`, and its resolved parts per `## Decisions` (Resolution), each tagged with the file and line it came from; a cycle or missing parent is reported as a hit, never a panic.
- Implement `show --resolved`, `tree [NAME]`, `has PART [--written]`, `values PART.FIELD` and `fields PART`, output per `## Decisions` (Output). `values` sorts numbers numerically and prints `-` where the part lacks the field.
- Test in `rq/tests/resolve.rs` the pin from `## Decisions` against `game::Blueprints::load` on `data/`; that `has` lists an entity whose part is only inherited, with the parent's path; that `tree Creature` names each of its children; that `values Health.max` has a line for every entity with `Health`.
  Why: the pin is what keeps `rq` honest when `game`'s rule moves.

Done when: the tests above pass, `scripts/check.sh` is green, the slice is marked done and committed.

### 3. Find, refs and twin — open (development)

Needs: 1
Task: T26
Scout: `rg -n 'fixtures' scripts/fixtures.sh`; `diff -rq data fixtures/data`
Writes: `rq/src/search.rs`, `rq/src/main.rs`, `rq/tests/search.rs`, `docs/MAP.md`

- Implement `find TEXT` (case-insensitive over strings and comments; each hit names its address and field path, like `telling/angles/Beyond .reading`), `refs NAME` (data strings equal to the name, then Rust string literals `"NAME"` under `game/src`, `front/src`, `gui/src`, `bench/src`, data hits first), and `twin [NAME...]` (entries whose trees differ between `data/` and `fixtures/data/`, with the first differing line of each side).
- Test: `find` finds a phrase from `data/telling/angles.ron` and names its entry; `refs Goblin` lists `data/entities/GoblinBrute.ron` (it inherits it) and a Rust hit; `twin` on two temp copies of a small tree, one entry changed, prints that entry's address only.
  Why: the real twin's drift changes as fixtures are refreshed, so the test builds its own.

Done when: the tests above pass, `scripts/check.sh` is green, the slice is marked done and committed.

### 4. The pi tool and the habits — open (development)

Needs: 2, 3
Task: T27
Scout: `rg -n 'registerTool|promptGuidelines' .pi/extensions/project-check.ts`; `rg -n 'lsp-for-symbols' .pi/extensions/guards.ts`; `rg -n 'item.sh' CLAUDE.md docs/plans/README.md .pi/skills/slice/SKILL.md`
Writes: `.pi/extensions/rq.ts`, `.pi/extensions/guards.ts`, `.claude/hooks/lsp-for-symbols.sh` or a new `.claude/hooks/rq-for-data.sh`, `CLAUDE.md`, `docs/plans/README.md`, `.pi/skills/slice/SKILL.md`, `README.md`, `docs/MAP.md`

- Write `.pi/extensions/rq.ts` on `project-check.ts`'s pattern: parameters `command` (enum of the commands) and `args` (string array) plus `fixtures` (boolean); it builds `target/release/rq` once per session with `cargo build --release -q -p rq` from the git root and runs it; non-zero exit 1 returns the nearest-names text as a normal result, exit 2 as an error. Give it a `promptGuidelines` line: use `rq` instead of `rg`, `ls` or Read on `data/`.
- Add a note, as `lsp-for-symbols` adds one, to the result of an `rg`, `fd` or `ls` whose path is under `data/` or `fixtures/data/`: name the `rq` command that answers it. A note, never a refusal.
  Why: a refusal would block the text searches `rq find` doesn't cover yet; the note changes the habit.
- In `CLAUDE.md` Finding things, add `rq` (pi tool, or `cargo rq` in bash) for content; in `docs/plans/README.md`'s `Scout:` grammar, `cargo rq has|refs|find …` for content sites in place of `rg` over `data/`; the same in the slice skill if it repeats the grammar. Add `rq` to README's Structure.

Done when: `cargo rq has Health` runs, the pi tool's file type-checks (`lsp` diagnostics clean), the whole `scripts/check.sh` is green, the slice is marked done and committed.

## Out of scope

- Writing RON: no edit, rename or batch command (see Decisions).
- Validating content: `game`'s load and tests already do it.
- Schema from Rust types (`fields` reports what the data writes; the type is an LSP lookup).
- Non-RON content (`fits.txt`, `names.txt`) and `bench/`'s RON: a later plan if the need shows.

## Connections

Exempt: a tool for agents; it builds no game system.

## Relations

- part_of [[Plans]]
- relates_to [[agent-tooling]]
- relates_to [[Fix the need for batch edits]]
