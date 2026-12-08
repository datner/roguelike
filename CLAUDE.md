# Roguelike — Caves of Qud-inspired, Rust, terminal-looking window

## Commands

The direnv dev shell is already loaded; commands need no `nix develop` prefix.

- `scripts/check.sh` before saying you're done (quiet on success, prints each
  failed step). A slice runs `--changed`; a plan's last slice runs it whole;
  `full` adds `nudge` (tests on moved numbers, slow): after changing game
  tests that read content, and at a gate. Narrow with `docs`, `lint`,
  `tests` or a step name.
- One test: `cargo test -p game <test_name>`.
- `docs/MAP.md` is generated (`scripts/map.sh`); `check.sh` rewrites a stale
  one: commit it with the change.
- Game tests load `data/` through `testkit::data()` and never pin its numbers;
  `front`/`gui` tests and shots load the frozen `fixtures/data/`
  (`scripts/fixtures.sh`, only when the data's format changes).
- After changing numbers in content, combat, skills or techniques: `cargo
  balance` (~20 s, the indicator run), commit `bench/report.*` with it,
  mention moved numbers. `--full` (minutes, writes the gitignored
  `bench/raw.json`) only for a balance report, never as a check. Options: the header of `bench/src/main.rs`.
- Drawing: `scripts/shots.sh --check` after any drawing change, commit
  `--update`d references with it; render only the shots a change touches,
  cropped (an image costs about width × height / 750 tokens).
- `nix flake check` sees only tracked files: `git add -N` new ones first.
- **Never run `gui`** (`cargo run -p gui`): it opens a window and hangs the
  shell. Verify with `game` tests, flows by driving a `front::Session`, and
  drawing with `scripts/shots.sh`.

## Finding things

The SessionStart checklist names the tools; hooks enforce the order.

- Know before you read: a question about how the game works, why it is built
  so, or where something is decided starts with `bm_search` (project
  `roguelike`), answered from the hits' sections. Code checks or fills a gap,
  and a gap or contradiction found there is fixed in the doc the same turn.
  `kb-first.sh` blocks reading `docs/` until the session has searched.
- Symbols go through the LSP (`workspaceSymbol`, `goToDefinition`,
  `findReferences`); `lsp-for-symbols.sh` blocks an `rg` for a definition.
  Compile errors come from its diagnostics.
- Read part of a file, never a whole one you aren't editing: plans with
  `scripts/plans.sh [NAME [PART...]]`, other long docs with `scripts/doc.sh
  FILE [PART...]`, a module's API with `scripts/map.sh --sigs <path>`, one
  item (fn, `Type::method`, struct, impl) with `scripts/item.sh NAME [PATH]`;
  before an Edit, Read only its `scripts/item.sh --range NAME`. Run
  `item.sh`/`map.sh` alone in their Bash call: chaining them with `rg`,
  `head` or `sed` is blocked.
- Never read test or build output whole; pipe it into `tail`.

## Knowledge base

`docs/` is the basic-memory project `roguelike`. The project's `.mcp.json`
loads a basic-memory server restricted to it upfront (`mcp__basic-memory__bm_*`);
use those, not the global plugin's deferred copies.
Load the `knowledge-base` skill before writing to it (`bm_write`, `bm_edit`)
or for its search filters. Memory is what the user has taught about working
here, one note each in `docs/memory/`, indexed below; save a correction or
confirmed approach there.

@docs/memory/README.md

## Sessions

Plans in `docs/plans/` carry the state; a job is a design discussion ending in
a plan, or one slice of one.

- Send a slice to the `Slice` agent on its tier's model (`docs/plans/README.md`,
  Tiers): `haiku` mechanical, `sonnet` development, `opus` design. Tag every
  slice with its tier when writing a plan. Never build a slice in the main
  session.
- On `blocked: tier`, settle the plan's open question, then send it one tier
  up with the report; split one that trips out of `design`.
- A brief is the plan name and slice plus what the plan can't know (earlier
  departures, what was tried, the worktree path); a `mechanical` slice's also
  carries its `Scout:` queries, which the child runs itself; the main session
  never scouts (`docs/plans/README.md`, Tiers).
- Pick the main session's model by the job. Dispatching a written plan's slices
  (send, review the report, audit, commit, re-tier) is Sonnet's; design talk,
  writing a plan, and a `blocked: tier` question the plan leaves open are
  Opus's. A Sonnet main session that meets an Opus job stops and hands off.
  Why: the main session is the biggest cost, and dispatching needs no design.
- Every handoff prompt (`Next: /clear`) starts with the model line to run it
  on: `/model sonnet` to dispatch, `/model opus` for design or plan writing.
- Use `docs/glossary.md`'s words everywhere; a new concept gets its entry when
  its plan is written.

## Layout

- `game/` simulation (see `game/CLAUDE.md`); `front/` shared frontend logic,
  no drawing (`front/CLAUDE.md`); `gui/` the eframe frontend
  (`gui/CLAUDE.md`); `bench/` the balance bench; `data/` RON content.
- `opencode.jsonc`, `.opencode/`: what OpenCode needs on top of `.claude/`.
- `docs/gdd.md` how the game works, `docs/bible.md` how the world feels: read
  the parts a system or any player-facing text touches. Their `[Claude]`
  lines are not yet the owner's; build nothing costly on them.
- `docs/look.md` the art direction: law for `gui`; read it before drawing.
- `docs/roadmap.md` the order of plans; the next plan to write is under `Next`.
- `docs/events.md` how an action resolves; read it before touching resolution.
- `docs/decisions/` ADRs: read the relevant one before changing an invariant.

## Invariants — do not break; if a task seems to require it, stop and ask

1. **Rendering seam.** `game` never depends on a terminal or graphics crate. It
   outputs `Grid<Cell>` and consumes `InputEvent`. `front` draws nothing
   either; frontends only map keys and draw. (ADR 0001, 0020)
2. **Mutation through the command queue.** Only commands change the world, and
   every action runs through the bracket. Don't mutate the world while
   iterating a query. (ADR 0002, 0037)
3. **Determinism.** Same seed + same inputs = same state. All randomness comes
   from `GameState.rngs`, one stream per subsystem. No `rand::rng()`, no clock,
   no `HashMap`/`HashSet` in `game` (clippy enforces it). (ADR 0005)
4. **Content is data.** New kinds of things are RON blueprints composed from
   reusable parts, not hardcoded spawns. (ADR 0004)
5. **Time is relative and timestamp-checked.** Timed state stores `start` +
   `duration` against `GameState.now`; "is it active" is read from timestamps;
   durations change only via `ModifyDuration`; ties break on `SpawnSeq`, never
   `Entity` order. (ADR 0006)

## Conventions

- Dependencies go in root `[workspace.dependencies]`, used with `.workspace =
  true`; justify any new crate. APIs that moved (check `~/.cargo/registry`):
  rand 0.10 `rand::rng()`, `RngExt::random_range`; egui 0.37 `egui::Panel`,
  `App::ui`; hecs 0.11's query iterators.
- No `unwrap`/`expect` in library code outside tests.
- Doc-comment the _why_, not the what.
- A prompt's "Out of scope" is a hard boundary: mention follow-ups instead.
- If a design fights the borrow checker, propose the idiomatic alternative
  (collect-then-apply, emit commands, split borrows), never `Rc<RefCell<_>>`.
- Commits: conventional, scoped by crate (`feat(game): …`, `docs: …`), one
  logical change each.

## Finishing a task

1. `scripts/check.sh` passes.
2. README's Structure/Controls updated if user-visible behaviour changed; a new
   architectural decision gets an ADR.
3. Commit without asking (never push). In a plan, mark the slice done first.
4. Report: **Changed** (one line per file or area), **Left out**,
   **Follow-ups**, **Check**; leave out empty sections, no story. Explain a
   choice only if it departs from an ADR or from what was asked.
