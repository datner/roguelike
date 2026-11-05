# Roguelike — Caves of Qud-inspired, Rust, terminal-looking window

## Commands

Tooling comes from the nix flake's dev shell, which direnv loads; the session
already runs in it, so commands need no `nix develop` prefix.

- **Before saying you're done:** `scripts/check.sh` — fmt, code-map freshness,
  crate-boundary check, plan format, skills' pointers, clippy `-D warnings`,
  tests. Quiet on success; runs every
  step and prints the output of each that failed.
- Code map: `scripts/map.sh` regenerates the module index `docs/MAP.md`;
  `check.sh` rewrites a stale one itself and says so (commit it with the
  change). `scripts/map.sh --sigs <file or dir>...` prints `pub` signatures.
- One test: `cargo test -p game <test_name>`
- Look at the gui (needs the GPU; not in `check.sh`):
  `scripts/shots.sh <scratch dir> [shot...] [--crop map|side|bottom]` renders
  PNGs to Read; `fx` is one strip of an animation's frames.
  `scripts/shots.sh --check` compares every shot with its reference in
  `gui/tests/snapshots/` and names the diff image on a mismatch;
  `--update` rewrites changed references, committed with the drawing change.
  Run `--check` after any drawing change.
- Test content: game tests load `data/` through `testkit::data()` and must not
  pin its numbers (`scripts/nudge.sh`, in `check.sh`, runs them on a copy with
  the numbers moved). `front`/`gui` tests and shots load the frozen
  `fixtures/data/`; `scripts/fixtures.sh` refreshes it, only when the data's
  format changes. A balance change touches no test and no shot.
- `nix flake check` only sees files git tracks: `git add -N` new files first.
- Balance bench: `cargo balance` (~20 s, every core) rewrites `bench/report.md` and `.json` (builds
  in `bench/builds/` against training dolls and through dives, in the real game) and says on stderr
  which rows moved; `--check` compares instead and fails if any did. Run it after changing numbers
  in content, combat, skills or techniques, and commit the report with the change: a moved number
  is a balance change to mention, not an error. A question needs less: `--build NAME`,
  `--scenario NAME`, `--dive NAME` (repeatable), `--dolls`, `--dives`, `--seeds N` narrow a run,
  which then only prints. `--page FILE` writes the readable page; the `/balance-report` skill
  publishes it. `--calibrate [FILE]` reads real play (`playtime.csv` beside the saves) as
  keypresses an hour, the figure `bench/targets.ron` converts with.
- Play (humans only): `cargo run -p gui -- --seed 42`

`gui` opens a window. **Never run it**: it hangs your shell and you can't see
it. Verify behaviour with tests in `game`, flows (keys → modes → turns) by
driving a `front::Session` with inputs, and drawing with `scripts/shots.sh`.

## Tool usage

- Read files with Read (offset/limit for ranges). Search text with `rg` and
  find files with `fd` in Bash (there are no Grep/Glob tools); one call can run
  several searches. Bash is also for building, testing, running and git;
  piping _command output_ into `head`/`tail` is fine.
- A PreToolUse hook rejects `cat`/`head`/`tail`/`sed`/`awk`/`less` on files. If
  it fires, switch tools; don't hunt for another shell workaround. This holds
  even when the harness suggests Bash for reading: the hook and Read's line
  cap are what keep reads small here.
- Change code with Edit/Write: the PostToolUse hook formats each Rust file
  as it's written. Scripts that rewrite files (Python, `sed -i`) skip it;
  keep them for one-off mechanical changes with no simpler tool.
- Compile errors: the IDE's diagnostics first; a build only to run something.
- Pipe test and build output through `grep`/`tail`; never read it whole.
- For "where is this defined / who uses it", prefer the LSP tool
  (`goToDefinition`, `findReferences`, `incomingCalls`) over `rg`: exact, no
  same-name noise. It runs the devShell's rust-analyzer through the project
  plugin in `.claude/skills/rust-lsp/`; the first query after start waits for
  indexing.

## Reading policy

- Orient from the module index `docs/MAP.md` (each module's purpose and rough
  size), one crate at a time: `scripts/doc.sh docs/MAP.md game` (or `front`,
  `gui`, `bench`). It isn't preloaded, so a session that doesn't touch code
  doesn't pay for it. For a module's API, run `scripts/map.sh --sigs <path>`
  instead of opening the file just to learn what it contains.
- To find something, `rg -n` first (LSP for a symbol), then Read with
  offset/limit around the hit.
- Read a whole file only if you're editing it.
- Read an ADR only when touching its area; `docs/decisions/README.md` has the
  one-line index.
- Plans: `scripts/plans.sh` (every plan, status, open slices), `plans.sh NAME`
  (outline), `plans.sh NAME PART...` (a section or slice), never the whole file.
- Other long docs (`docs/vision.md`, a long ADR or CLAUDE.md): `scripts/doc.sh
  FILE` outlines it (headings, sizes, opening words), `doc.sh FILE PART...`
  prints the parts a task touches by words of their heading.
- An image costs about width × height / 750 tokens: render only the shots a
  change touches, cropped to the region it touched; after `--check` fails,
  read the diff image, not the shot.

## Sessions

Every turn re-sends the whole context, so a long session costs far more than
the same work split up. The plans and commits carry state between sessions.

- One job per session: a design discussion that ends in a plan, or one slice.
  Design ends with the plan written to `docs/plans/`; it isn't executed in
  the same session.
- Execute a planned slice by handing it to the `slice` agent (Sonnet) with the
  plan name and slice. Review its report and the commit (`git show --stat`,
  then the parts that matter), and fix only what it got wrong. If it fails
  `check.sh` twice on a slice, do that slice yourself.
- Questions that need a lot of reading (bench output, a sweep over many
  files, "why does X happen") go to an `Explore` subagent with
  `model: "haiku"` (or `"sonnet"` when it needs judgement); bring back only
  the conclusion.
- After a slice's commit, end the report with `Next: /clear` so the next slice
  starts fresh.

## Layout

- `game/` — library: all simulation and logic. See `game/CLAUDE.md`.
- `front/` — library shared by every frontend: `Session` (keyboard flows),
  title menu, save files; no drawing, no key bindings. See `front/CLAUDE.md`.
- `gui/` — binary: eframe/egui windowed frontend. See `gui/CLAUDE.md`.
- `bench/` — binary: the balance bench, a tool (not the game); builds and scenarios as RON.
- `data/` — RON content (`data/entities/<PascalName>.ron` blueprints).
- `docs/vision.md` — where the game is going (pillars, character systems, camp,
  legacy). Read its outline (`scripts/doc.sh docs/vision.md`) and the parts a new
  system touches before designing it; `docs/plans/` hold build plans
  in the format and under the connections rule of `docs/plans/README.md`.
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
  `.workspace = true`. Justify any new crate; prefer std. **Check the current
  API on docs.rs or in `~/.cargo/registry` instead of trusting memory** — e.g.
  rand 0.10 uses `rand::rng()`, `RngExt::random_range`; egui 0.37 uses
  `egui::Panel` and `App::ui`; hecs 0.11 changed its query iterator API.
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

The user reads the code and asks when something is unclear. Keep reports short and factual.

- Structure: **Changed** (one line per file or area), **Left out** (only if something was deliberately skipped), **Follow-ups** (only if there are any), and **Check** (`scripts/check.sh` result). Leave out empty sections.
- One line per item. No prose paragraphs, no story of how you got there, no restating the task.
- Mention a problem you hit only if it's still unresolved or it affects a later decision.
- Don't explain Rust, the architecture, or the reasoning behind a choice unless it departs from an ADR or from what was asked.
- No closing summary and no offers of more help.
