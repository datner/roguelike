# Roguelike — Caves of Qud-inspired, Rust, terminal-looking window

## Commands

Tooling comes from the nix flake's dev shell, which direnv loads; the session
already runs in it, so commands need no `nix develop` prefix.

- **Before saying you're done:** `scripts/check.sh` (fmt, code map, crate
  boundary, plan format, glossary, skills' pointers, clippy `-D warnings`,
  tests). Quiet on success; prints each failed step. `scripts/check.sh
  --changed` runs only what the changed files can break (a `gui/` change:
  the docs checks, fmt, clippy and tests of `gui`; `game/` or `data/`:
  everything) and is what a slice runs; the whole runs at a plan's last
  slice. `nudge` (game's tests again on moved numbers, the slowest step by
  far) runs only when named, `scripts/check.sh nudge` or `full`: after
  adding or changing game tests that read content, and at a gate. Each step
  prints its seconds. Or narrow by hand with `docs`, `lint`, `tests`, or a
  step name.
- Code map: `scripts/map.sh` regenerates `docs/MAP.md`; `check.sh` rewrites a
  stale one and says so (commit it with the change).
- One test: `cargo test -p game <test_name>`
- Look at the gui (GPU; not in `check.sh`): `scripts/shots.sh`, usage in its
  header. Run `--check` after any drawing change; commit `--update`d
  references with it. An image costs about width × height / 750 tokens:
  render only the shots a change touches, cropped; on a failed `--check`
  read the diff image.
- Test content: game tests load `data/` through `testkit::data()` and must not
  pin its numbers (`scripts/nudge.sh` moves them). `front`/`gui` tests and
  shots load the frozen `fixtures/data/` (`scripts/fixtures.sh`, only when the
  data's format changes). A balance change touches no test and no shot.
- `nix flake check` only sees files git tracks: `git add -N` new files first.
- Balance bench: after changing numbers in content, combat, skills or
  techniques, run `cargo balance` (~20 s) and commit `bench/report.*` with the
  change; a moved number is a balance change to mention, not an error.
  Narrowed runs, `--check`, `--page`, `--calibrate`: the header of
  `bench/src/main.rs`.
- Play (humans only): `cargo run -p gui -- --seed 42`

`gui` opens a window. **Never run it**: it hangs your shell and you can't see
it. Verify behaviour with tests in `game`, flows (keys → modes → turns) by
driving a `front::Session` with inputs, and drawing with `scripts/shots.sh`.

## Tool usage

The SessionStart hook prints the tool checklist (LSP for symbols and compile
errors, map --sigs, rg/fd, Read, Edit); these are the rest.

- A PreToolUse hook rejects `cat`/`head`/`tail`/`sed`/`awk`/`less` on files,
  even when the harness suggests Bash for reading. If it fires, switch tools;
  don't hunt for another shell workaround. Piping _command output_ into
  `head`/`tail` is fine; never read test or build output whole.
- Scripts that rewrite files (`sed -i`) skip the rustfmt hook; keep them for
  one-off mechanical changes.
- The LSP is the devShell's rust-analyzer (`.claude/skills/rust-lsp/`); the
  first query waits for indexing. Its diagnostics after an edit are where
  compile errors come from, whether or not the IDE is connected.

## Reading policy

- Know before you read: a question about how the game works, why it is
  built so, or where something is decided starts with `bm_search` (project
  `roguelike`), and the answer comes from the hits' sections. The tools below
  are for reading what a search pointed at, and code is for checking or
  filling a gap; a gap or a contradiction found there is fixed in the doc
  the same turn. A hook (`kb-first.sh`) blocks reading `docs/` until the
  session has searched.
- Orient from `docs/MAP.md` one crate at a time: `scripts/doc.sh docs/MAP.md
  game` (or `front`, `gui`, `bench`).
- Read a whole file only if you're editing it.
- Read an ADR only when touching its area; `docs/decisions/README.md` has the
  one-line index.
- Plans: `scripts/plans.sh` (every plan, status, open slices), `plans.sh NAME`
  (outline), `plans.sh NAME PART...` (a section or slice), never the whole file.
- Other long docs (`docs/gdd.md`, a long ADR or CLAUDE.md): `scripts/doc.sh
  FILE` outlines it (headings, sizes, opening words), `doc.sh FILE PART...`
  prints the parts a task touches by words of their heading.

## Knowledge base

`docs/` is the basic-memory project `roguelike`. Searching and reading need
no skill: `bm_search`/`bm_read` with `project: "roguelike"`. Load the
`knowledge-base` skill before writing to it (`bm_write`, `bm_edit`, a memory
note) or for its search filters. Memory: what the user
has taught about working here, one note each in `docs/memory/`, indexed
below; save a correction or confirmed approach there (auto-memory is off).

@docs/memory/README.md

## Sessions

The global session rules apply; here the plans in `docs/plans/` carry state.

- A job is a design discussion that ends in a plan, or one slice of one.
- Slices go to the `Slice` agent, not `Execute`, on the model of the slice's
  tier (`docs/plans/README.md`, Tiers): pass `model: "haiku"` for
  `mechanical`, `"sonnet"` for `development`, `"opus"` for `design`.
- Tag every slice with its tier when writing a plan.
- If a slice comes back `blocked: tier`, judge it for the next tier up and
  send it there with the report; if it trips out of `design`, split it in the
  plan. Don't build a slice in the main session.
- A `Slice` brief is the plan name and slice, plus what the plan can't
  know: earlier slices that departed from it, what was tried, the worktree
  path. Briefs, plans and reports follow the global "Writing for agents";
  slices follow `docs/plans/README.md` (A slice).
- `docs/glossary.md` fixes the words for the game's concepts. Use them in
  briefs, plans, reports, commits and code. A new concept gets its entry when
  its plan is written.
- Bench output is the usual reading-heavy question for an `Explore`
  subagent.

## Layout

- `game/` — library: all simulation and logic. See `game/CLAUDE.md`.
- `front/` — library shared by every frontend: `Session` (keyboard flows),
  title menu, save files; no drawing, no key bindings. See `front/CLAUDE.md`.
- `gui/` — binary: eframe/egui windowed frontend. See `gui/CLAUDE.md`.
- `bench/` — binary: the balance bench, a tool (not the game); builds and scenarios as RON.
- `data/` — RON content (`data/entities/<PascalName>.ron` blueprints).
- `docs/gdd.md` — the game design document: how the game works, by system
  (pillars, tests for what earns a place, each system's rules, how the systems
  feed each other). It replaced the vision. Read its outline (`scripts/doc.sh
  docs/gdd.md`) and the parts a new system touches before designing it; its
  `[Claude]` lines are not yet the owner's, so build nothing costly on them.
  `docs/plans/` hold build plans in the format and under the connections rule
  of `docs/plans/README.md`.
- `docs/bible.md` — what the world is and how it feels: themes, tone, how the
  game's text sounds, the place, the phases, the people, history. Read the
  parts any content, player-facing text, look or sound touches
  (`scripts/doc.sh docs/bible.md`); its `[Claude]` lines are not yet the
  owner's either.
- `docs/look.md` — the art direction: the rules of the look and, for the Caves in the
  Stillness, the mock shots (`scripts/mocks.sh`, scenes in `docs/look/scenes/`) the owner
  rules on. Read it before drawing anything; the palettes and ornament it rules are law
  for `gui`.
- `docs/roadmap.md` — the order of everything to 1.0 and after: editions, their
  plan queues and gates, the feel, automation and release tracks. The next plan
  to write is the first unwritten one in the current edition
  (`scripts/doc.sh docs/roadmap.md Next`); `docs/research.md` holds the audit
  and sources behind it.
- `docs/events.md` — how events, handlers and commands resolve an action (dispatch, set_off,
  questions, the queue, the three strike paths). Read it before touching resolution code;
  `docs/modularity.md` holds the findings on how contained a new part can be.
- `docs/decisions/` — short ADRs explaining _why_ things are the way they are.
  Read the relevant one before changing an invariant below.

## Invariants — do not break; if a task seems to require it, stop and ask

1. **Rendering seam.** `game` never depends on a terminal or graphics crate. It
   outputs `Grid<Cell>` and consumes `InputEvent`. `front` draws nothing
   either; frontends only map keys and draw. (ADR 0001, 0020, checked by
   `scripts/check.sh`.)
2. **Mutation through the command queue.** Input and systems push `Command`s
   onto `GameState.commands`; `apply_commands` drains and applies them. Don't
   mutate the world while iterating a query. (ADR 0002)
3. **Determinism.** Same seed + same inputs = same state. All randomness comes
   from `GameState.rngs`, one stream per subsystem (map, spawn, combat; ids in
   `game/src/rng.rs`). No `rand::rng()`, no clock, no `HashMap`/`HashSet` in
   `game` — clippy enforces this via `game/clippy.toml`. (ADR 0005,
   superseding 0003)
4. **Content is data.** New kinds of things are RON blueprints composed from
   reusable parts, not hardcoded spawns. (ADR 0004)
5. **Time is relative and timestamp-checked.** Timed state stores `start` +
   `duration` against `GameState.now`; never countdowns or stored end ticks.
   "Is it active" is read from timestamps, never from timers; timers are
   idempotent checks. Durations change only via `ModifyDuration`. Scheduling
   ties break on `SpawnSeq`, never `Entity` order. (ADR 0006)

## Conventions

- Edition 2024; toolchain pinned in `rust-toolchain.toml`.
- Dependencies go in root `[workspace.dependencies]` and are referenced with
  `.workspace = true`. Justify any new crate; prefer std. APIs moved recently
  (check `~/.cargo/registry`): rand 0.10 uses `rand::rng()`,
  `RngExt::random_range`; egui 0.37 uses `egui::Panel` and `App::ui`; hecs
  0.11 changed its query iterator API.
- No `unwrap`/`expect` in library code outside tests; return `Result` or handle
  `None` (out-of-bounds `Grid::get` = treat as wall).
- Unit tests sit in `#[cfg(test)] mod tests` next to the code. Tests reading
  `data/` build the path from `env!("CARGO_MANIFEST_DIR")`.
- Doc-comment the _why_, not the what.
- Commits: conventional, scoped by crate — `feat(game): …`, `fix(gui): …`,
  `docs: …`. One logical change per commit.

## Scope discipline

- Do the task as scoped. Don't build systems "for later"; the part/event system
  grows one slice at a time.
- A prompt's "Out of scope" list is a hard boundary. Mention follow-ups instead
  of doing them.
- If a design fights the borrow checker, stop and propose the idiomatic
  alternative (collect-then-apply, emit commands, split borrows) rather than
  papering over it with `Rc<RefCell<_>>` or clones.

## Finishing a task

1. `scripts/check.sh` passes.
2. README's Structure/Controls updated if user-visible behaviour changed.
3. New architectural decision? Add an ADR in `docs/decisions/`.
4. Commit, without asking (this project overrides the global rule; pushing
   still needs asking). In a planned task, commit at every slice end and mark
   the slice done in its `docs/plans/` file first. A commit may not build
   only when isolating it would take a huge or tangled change.
5. Report, following the rules below.

## Reporting

To the user (a spawned agent uses the agent report format instead):
**Changed** (one line per file or area), **Left out**, **Follow-ups**,
**Check** (`scripts/check.sh` result); leave out empty sections. One line per
item, no story of how you got there. Mention a problem only if it's unresolved
or affects a later decision. Explain a choice only if it departs from an ADR
or from what was asked.
