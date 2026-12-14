---
permalink: roguelike/plans/log-reading
title: log-reading
type: plan
status: done
open_slices: 0
---

# Plan: log-reading — a log that says what caused what in words, with who and how in the gutter

Summary: The gui draws in JuliaMono; the rail is gone and each log line opens with two cells, the actor glyph (who) and a source mark (how: melee, ranged, spell, lasting, ground, speech, growth, hint); lines of one chain merge into one sentence that names the cause, a lasting effect's lines name the effect, repeats fold to a count, the log groups by player turn with older turns dimmed, and a turn that cost the player health ends on a quiet HP chip.
Read first: `docs/plans/log-colour.md` (Decisions), `front/CLAUDE.md`, `gui/CLAUDE.md`, `docs/look.md` (Rules of the look, Rulings), `docs/words.md`, ADR 0037.

## Goal

The owner, after `log-colour` was built: the git-tree rail "doesn't work as well as I thought". Read in the `log-colour` shot, three faults:

- **Joins point off the window.** With four rows shown, `┤` and `└` point at lines already scrolled away; the trigger case (where did the bleed come from) still can't be read.
- **The gutter glyph is ambiguous.** A `g` there means "g started this chain"; it reads as "g says this" or "this is about g". `•`, `┤`, `╰`, `┆` are notation the log never teaches.
- **The words stay mute.** "You take 1 damage." named no source; the cause lived in the symbols, which a reader skims. Slice 4 makes harm lines name their source.

So the cause moves into the words, and the gutter shows two plain facts per line: who, and how. Three signals, none repeating another: the actor glyph is who, the source mark is how, the class colour and band are what it did.

The trigger case then reads:

```
─────────────────────────────────────────────
g⚔ The goblin brute staggers and starts reeling.
g⚔ The goblin brute's knife cuts you for 1. You're bleeding.
─────────────────────────────────────────────
g∿ You bleed for 1.                      −2 HP (22→20)
```

## Decisions

**The font.**

- [decision] **JuliaMono replaces DejaVu Sans Mono.** The gui bundles `JuliaMono-Regular.ttf` (OFL) in `gui/assets/` with its licence, as its only font; DejaVu and its licence go. The owner accepted the move (2026-12-13).
- [why] The source marks want exotic glyphs, and DejaVu lacks most of the Misc Symbols, Dingbats and Misc Technical blocks; a missing glyph draws as an empty box. JuliaMono covers them on the mono grid, so a mark sits in its cell as a letter does, where a fallback symbol font's glyphs would overhang.
- [decision] **Every shot reference is redrawn and the look rulings re-checked.** The font sets every cell: `scripts/shots.sh --update` across the set, and `docs/look.md`'s lines on row height and box glyphs (the 20 px row, box glyphs at 1.16 em) are re-measured against JuliaMono and corrected. ADR 0044 records the font.
- [decision] **A font coverage test.** A gui unit test parses the bundled font (`ttf-parser`, already in the lock through egui) and asserts every source mark, every rail-less gutter glyph and every glyph a blueprint in `fixtures/data/` draws has a glyph in it. A pick the font lacks fails the check, never the screen.

**The gutter.**

- [decision] **Two cells and a space, the rail gone.** `Rail`, `LogRow::rail`, `rail_rows` and the lanes go from `front`; `LogRow` gets `who: Option<(char, Rgb)>` and `how: Option<Source>`. The rail's 4 cells become 3.
- [decision] **Who.** The glyph of the line's root actor, in its colour, on every line (not only a chain's first): a line's who is never inferred from the line above, so a scrolled window never loses it. No actor (a tick of an orphaned effect, bookkeeping): blank. Ground lines show the tile's glyph in its colour.
- [why] The rail's ambiguity came from a glyph that meant "started this chain" on some lines and nothing on others.
- [decision] **How: `game::Source`, decided at push time like the class.** `mark_for` reads it from the stamp's verb and the line kind. Marks are the gui's (`theme.rs`), as colours are; `game` and `front` carry the enum. First picks, all outside any map glyph; the slice may swap one the coverage test or the side-by-side shot rejects, and records the swap here:

| Source | Mark | Pushed under |
| --- | --- | --- |
| `Melee` | `⚔` | `Attack`, `Strike`, `FreeBlow` and their `Damage`/`ApplyEffect`, not from a missile |
| `Ranged` | `➶` | `Fire`, `Throw`, and a `Strike` a missile resolves |
| `Spell` | `✦` | `Cast`, `Burst`, `Pay`, `Resist`, `Perform` (techniques) |
| `Lasting` | `∿` | a line with a `lasting` mark (`BleedTick`, `ExpireEffect`) |
| `Ground` | `⌁` | `Land`, `ClimbDown`, and harm no actor caused (rubble, a fall, fire) |
| `Speech` | `❝` | said and scene lines |
| `Growth` | `⁂` | `LineKind::Growth` |
| `Hint` | `⌖` | `LineKind::Hint` |
| none | blank | `Move`, `Wait`, `Eat`, bookkeeping |
  A line found under the wrong source through this table fixes the table here, not the site.
- [decision] **Built as:** harm names its own source (`push_sourced`; a fall is `Ground`), the damage verb is data (`verb` in `data/damage.ron`), a lasting effect's verb is its `Verb` part (`Bleeding`), clauses merge through `MessageLog::push_clause`, `Speech` draws on a faint umber band (the palette test needs a band or 30 luma, and the unbanded classes fill every luma), and the rail's `reaction`, `glyph` and `lasting` fields are gone. Tests read `Source`, class and count, not the words.
- [decision] **The mark is chrome.** It draws `DIM`, never in a class colour (look rule 9); only the who glyph carries a colour.
- [decision] **Marks are distinct shapes, not recognisable ones.** The owner: a reader need not know them, only tell them apart. The slice judges the set by a cropped shot of all eight side by side at cell size, in greyscale.
- [decision] **Taught, not guessed.** The help screen gets one legend row (each mark and its word); `?` (why) appends the source's word to a line's why row ("melee", "lasting").

**The words.**

- [decision] **A chain merges into one line.** At push time, a line merges into the line it would have had as `parent` when both are under one root action, one subject, and the parent is the newest line: its text is joined on ("staggers" + "starts reeling" → "staggers and starts reeling"; a different clause: ". "), its class becomes the higher of the two by `Death > Hurt > Opening > Struck > Status > Missed > Plain`, its why rows concatenate. The merge is in `MessageLog`, not at push sites.
- [why] The owner accepted the merge rule (2026-12-13). Fewer lines with the cause in them beat more lines joined by symbols.
- [decision] **A merge needs words that join.** A push site that should merge gives its line's subject and predicate apart (`Subject::sentence` already builds them); the log joins predicates under one subject ("The goblin brute staggers and starts reeling.") and clauses with a full stop. A line pushed as a plain string never merges. The wording each merge makes is checked against `docs/words.md` in the slice that adds it.
- [decision] **Harm names its source.** A `Damage` under a blow reads "<attacker>'s <weapon> cuts you for N" (the weapon's damage verb), not "You take N damage."; under a lasting effect "You bleed for N" (the effect's own verb from its blueprint's display entry); a `Damage` with no source keeps today's line.
- [decision] **Repeats fold.** A line equal in text, class and source to the newest line, with nothing between, is not pushed again; the newest line's count goes up and draws as ` ×N` after its text, quiet.
- [decision] **Turns, not threads.** A `Mark` carries the player turn it was pushed in (`MessageLog::turn`, bumped where `end_turn` is called for the player's input). `front` puts a quiet rule row between player turns in the window and marks lines from turns before the newest `old`; the gui draws old lines at reduced contrast (their band too). The fresh lift stays.
- [decision] **The HP chip.** When a player turn's lines changed the player's health, its last row ends on `−N HP (a→b)` (or `+N`), right-aligned, in the `Hurt` text colour. `game` records health at each turn's start on the log (unsaved); `front` builds the chip. No chip when health did not move.
- [decision] **Speech is its own class.** `LineClass::Speech` for said and scene lines: no band, a warm text colour distinct by the luma rule from every other class.

**What stays from `log-colour`.** Classes, bands, the palette test, wrapping and no cut lines, the lift, the stamp, `by_action` (merging reads it) and the lasting threads (the source and the "You bleed" wording read them). Saves: everything here is unsaved; a loaded log reads `Plain`, no who, no how. No `SAVE_VERSION` bump.

## Slices

### 1. JuliaMono — done (development)

Needs: none
Scout: `scripts/item.sh --range fonts gui/src/theme.rs`; `rg -n "DejaVu|1.16 em|20 px" docs/look.md gui/src README.md`; `rg -n "ttf-parser" Cargo.lock`
Writes: `gui/assets/JuliaMono-Regular.ttf`, `gui/assets/JuliaMono-LICENSE.txt`, `gui/src/theme.rs`, `gui/Cargo.toml`, `Cargo.toml`, `docs/look.md`, `docs/decisions/0044-the-gui-font.md`, `gui/tests/snapshots/*.png`, `README.md` if it names the font.

- Fetch JuliaMono's latest release (github.com/cormullion/juliamono); put `JuliaMono-Regular.ttf` and its `LICENSE` in `gui/assets/`; delete DejaVu and its licence.
  Why: the release archive is untrusted: unpack it in its own empty directory, copy the two files out.
- Load it in `theme.rs` in DejaVu's place, for both families.
- Add `ttf-parser` to `[workspace.dependencies]` at the lock's version, as a gui dev-dependency; write the coverage test (Decisions, The font) over a `SOURCE_MARKS` const the test reads (slice 3 fills it; here it holds the eight picks).
- Run `scripts/shots.sh --update`; open three cropped shots (the map, a panel, the log) and re-measure the row and box rulings in `docs/look.md`; correct them.
- If a box rule no longer meets between rows, or a map glyph draws wider than its cell, stop and report with the crop: that is a look ruling, not this slice's.
- Write ADR 0044: JuliaMono, why (coverage on the mono grid), what was measured.

Done when: the coverage test passes for the eight picks, `scripts/shots.sh --check` passes on the updated references, ADR 0044 and the look corrections are committed, `scripts/check.sh --changed` is green.

### 2. Who, how, turns in `game` — done (development)

Needs: none
Scout: `scripts/item.sh --range LineClass Mark Stamp mark_for push_line end_turn game/src/state/log.rs`; `rust_lsp_references` on `MessageLog::end_turn` and `Mark`; `rg -n '"Strike"|"Damage"' game/src/state/log.rs`
Writes: `game/src/state/log.rs`, `game/src/state/mod.rs`, `game/src/lib.rs`, `game/src/state/tests.rs`, the bracket's stamp site (`rust_lsp_references` on `MessageLog::stamp`).

- Add `pub enum Source { Melee, Ranged, Spell, Lasting, Ground, Speech, Growth, Hint }`; `Mark` gets `source: Option<Source>`, `who: Option<(char, Rgb)>` (the root actor's, on every line), `turn: u64`, `count: u32` (1 at push). Keep `glyph`, `parent`, `reaction` only while slice 4 still reads them.
- Set `source` in `mark_for` by the table; `Stamp` gets `missile: bool` (set where a missile's strike brackets) for `Ranged`, and `ground: Option<(char, Rgb)>` for harm no actor caused.
- Add `LineClass::Speech`; a `LineKind::Speech` for the said and scene push sites (`rust_lsp_references` on the scene and say pushers).
- Add `turn` and health-at-turn-start to `MessageLog` (unsaved), bumped where the player's turn ends.
- Fold repeats in `push_line` (Decisions, Repeats fold).
- Test: a bleed tick's line has `Lasting` and the bleeder's who; a missile's miss `Ranged`; a melee blow's damage `Melee`; a rubble fall `Ground` with the tile glyph; three equal waits fold to one line with count 3; lines of two player turns carry turns n and n+1.

Done when: those tests pass, `scripts/check.sh --changed` is green.

### 3. Gutter and turns in `front` and `gui` — done (development)

Needs: 1, 2
Scout: `scripts/item.sh --range Rail LogRow log_rows rail_rows log_blocks RAIL_CELLS front/src/text.rs`; `rg -n "Rail::|rail" gui/src/panels.rs front/src/session/tests.rs`; `scripts/item.sh --range fresh_lift gui/src/panels.rs`
Writes: `front/src/text.rs`, `front/src/session/tests.rs`, `front/src/overlay.rs` (help legend), `gui/src/panels.rs`, `gui/src/theme.rs`, `gui/src/app/shots.rs`, `gui/tests/snapshots/log-*.png`, `docs/glossary.md`, `docs/plans/log-colour.md` (a superseded note on its rail decisions).

- Remove `Rail`, `rail_rows` and `LogRow::rail`; add `who`, `how`, `old: bool`, and a rule row variant between player turns; `RAIL_CELLS` becomes `GUTTER_CELLS = 3`.
- Build the HP chip from slice 2's health record onto the turn's last row.
- `theme.rs`: `SOURCE_MARKS`, one char per `Source`; the coverage test reads it. Draw `who` in its colour, `how` `DIM`, `old` rows at reduced contrast, ` ×N` quiet, the chip right-aligned in the `Hurt` text colour, `Speech` warm with no band; extend the palette test to `Speech`.
- Add the legend row to help; append the source's word to the why row.
- Add a shot `log-marks`: all eight sources one per line, cropped to the log; judge the marks side by side in greyscale; swap any two that read alike and record the swap in Decisions' table.
- Update `log-colour` and `log-back` shots to the new trigger reading (Goal).
- Glossary: retire **rail** and **lasting thread** (point to this plan); add **source mark**, **who glyph**, **HP chip**.

Done when: front tests show the trigger window with who and how on every line and a rule row between turns, the coverage and palette tests pass, `scripts/shots.sh --check` passes on updated references, `scripts/check.sh --changed` is green.

### 4. Merged lines and harm that names its source — done (design)

Needs: 2
Scout: `rust_lsp_references` on `Subject::sentence`; `scripts/item.sh --range push_line mark_for game/src/state/log.rs`; `rg -n "You take|damage\.\"" game/src`; `cargo rq has Display`
Writes: `game/src/state/log.rs`, `game/src/damage.rs`, `game/src/effect.rs`, `game/src/technique/perform.rs`, `game/src/combat.rs`, `game/src/telling/words.rs` if the join lives there, `game/src/state/tests.rs`, `docs/words.md`.

- Give `MessageLog` a push that takes subject and predicate apart; merge into the newest line by the rule in Decisions.
- Move the stagger, reeling and status-start push sites onto it.
- Write the harm lines: a blow's damage names attacker and weapon verb; a lasting effect's names the effect's verb from its display entry; add the verb to the effects that lack one.
- Drop `Mark::parent`, `reaction`, `glyph` once nothing reads them.
- Test: the trigger case logs the two merged lines of the Goal; a killing blow merges into a `Death` line; a plain-string push never merges.
- Add each new wording to `docs/words.md`.
  Why `design`: the wording is player-facing (bible voice), and the join must read right across every subject the game has.

Done when: those tests pass, `docs/words.md` lists the new lines, `scripts/check.sh --changed` is green; the main session runs `cargo test -p game` content tests through `scripts/check.sh full`.

## Out of scope

- A toggle for the gutter, the turn rules or the chip (options, 0.2).
- Filtering the log by source.
- Icons drawn as sprites rather than glyphs.
- Saving marks; a loaded log stays plain.

## Connections

Exempt: a frontend change to built systems, plus log wording; it reads the action bracket, effects and health, and changes what no system does.

## Relations

- part_of [[Plans]]
- builds_on [[log-colour]]
- builds_on [[Art direction]]
- builds_on [[Word list]]
- builds_on [[0037-every-action-is-bracketed]]
- relates_to [[log-scroll]]
- relates_to [[legibility]]
