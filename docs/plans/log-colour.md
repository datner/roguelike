---
permalink: roguelike/plans/log-colour
title: log-colour
type: plan
status: done
open_slices: 0
---

# Plan: log-colour — a log that is read: colour, bands, the rail, and no cut lines
Summary: Each log line gets a line class (hurt, struck, missed, opening, status, death, growth, hint) that the gui draws in its own colour and, for the ones that matter most, on a background band; a three-lane rail in the strip's left gutter draws what caused what, git-history style, with the actor's glyph where a chain starts; new lines lift and settle; and a long line wraps instead of ending in `...`.
Read first: `front/CLAUDE.md`, `gui/CLAUDE.md`, the `add-ui` skill, `docs/plans/log-scroll.md` (Decisions), `docs/plans/legibility.md` (slice 2), ADR 0037 and 0038 (Action, Cause, `Turn`), `docs/look.md` (Rules of the look, Ash, Motion).

> Superseded in part by `log-reading`: the rail, its lanes and the lasting thread are gone from `front` and `gui`; the classes, bands, palette, wrapping and lift stay.

## Goal

The owner: "a splash of colour to the logs, and some relational connection, maybe inspired by git
history drawings", with line backgrounds and effects, so players don't learn to ignore the log. The
trigger: a trip on a goblin brute logged "The goblin brute staggers. / starts reeling. / You take 1
damage. / You start bleeding. / You take 1 damage.", and the owner couldn't tell that the bleed came
from the brute's own knife hit after the stagger, not from the broken wind-up. Every line was
plain, and nothing said where one chain ended and the next began or who started it.

Second: a line longer than the strip ends in `...` (`egui::Label::truncate` in `gui/src/panels.rs`),
and nothing shows the rest. That text is lost.

Roadmap, Feel, 0.1: "the log groups and colours what matters". This is that step.

## Decisions

- [decision] **Classes, not kinds.** `game::LineClass` is what a line is about, decided in `game` at push time; colours are the gui's only (`theme.rs`), never in `game` or `front`. `LineKind` stays as the explicit input a push site gives (`Event`, `Growth`, `Hint`); the class is derived. Classes: `Plain`, `Hurt` (harm to the player), `Struck` (harm to anyone else), `Missed` (a blow that did not land, either side: miss, graze-less dodge, deflection), `Opening` (an opening made: stagger, reeling, off-balance), `Status` (an effect starts or ends), `Death`, `Growth`, `Hint`.
- [decision] **Which verb pushes which class.** No push site changes: `bracket` stamps the log with the action that is resolving (it already stamps what a Do pushes, ADR 0037), and `push_line` reads the class from the stamp's verb and participants. `Growth` and `Hint` kinds win over the stamp.

| Pushed under | Class |
| --- | --- |
| `Damage`, on the player | `Hurt` |
| `Damage`, on anyone else | `Struck` |
| `Strike` (a hit says nothing; what it logs is a miss, dodge or deflection) | `Missed` |
| `ApplyEffect` of an opening blueprint, and `technique::stagger`'s lines | `Opening` |
| `ApplyEffect` otherwise, `ExpireEffect` | `Status` |
| `Die` | `Death` |
| anything else, or no action (bookkeeping) | `Plain` |
  A slice that finds a line in the wrong class through this table fixes the table here, not the site.
- [decision] **The stamp.** `MessageLog` gets an unsaved `during: Option<Stamp>` that `bracket` sets for the whole of an action (Consider to Done) and restores after, so a nested bracket (`strike::run`) stamps its own lines and hands back. `Stamp` is the action's verb class, whether it is on or by the player, its `ActionId`, its cause, and its root actor's glyph and colour (read at stamp time from the actor's render part, so a dead actor still has one). Nothing else in `game` reads it.
- [decision] **Each line's thread.** `MessageLog` keeps, aligned like `whys` and never saved, a `Mark` per line: its `class`, its `parent` (the `pushed` number of the line it follows from, if any), whether it is a `reaction`, the root actor's `glyph` when it starts a chain, and `lasting` (the line that opened the effect it comes from). `parent` is found at push time: the latest line pushed under this action, else under its nearest ancestor in the cause chain, else none (a new chain). The log keeps an unsaved action-to-last-line list for this, cleared where `Turn` is (`apply_commands`), since an `ActionId` never outlives its turn. Why at push time: `Turn` is gone by the time anything draws.
- [decision] **Lasting threads.** A cause that outlives the turn is data on what lasts (ADR 0037): an effect is an entity with a `SpawnSeq`, so `apply_effect` records the effect's seq against its "start" line in an unsaved map on the log; `BleedTick` and `ExpireEffect` stamp their lines with `lasting` from it. The map drops entries whose line has left the 500 kept. In the trigger: "You start bleeding." opens a lasting thread and the later "You take 1 damage." joins it.
- [decision] **The rail.** Three one-cell lanes and a space, left of the text, drawn from the window shown: lane 1 the lasting thread, lane 2 the chain, lane 3 reactions. A line that starts a chain shows its root actor's glyph in lane 2, in that actor's colour (no actor, e.g. a tick: `•`); a line that follows in the same chain `│`/`├`/`└`; a reaction branches into lane 3 with `╰` and its reactor's glyph, and returns. Lane 1 shows the newest lasting thread in the window: `╭` at its opening line, `│` through, `┤` at each line that joins it, `╯` at the last; ticks of other threads draw a lone `┆`. Only one lasting thread: two lanes for it would cost the text a cell for a rare case. Rail glyphs are quiet (`DIM`), the actor glyphs are a thing's glyph in its colour (as `Seg::Glyph` already is). The trigger then reads:

```
 @ The goblin brute staggers.
 └ It starts reeling.
 g You take 1 damage.
╭└ You start bleeding.
┤• You take 1 damage.
```
- [decision] **The rail and scroll-back.** The rail is built from the window, not the whole log: a parent above the first row enters from the top edge (`│` on row 1), a child below the last leaves through it. It moves with `log_back`; no state of its own.
- [decision] **The rail and `?`.** A why row and a wrapped row carry the lanes that pass through them (`│`) and no node; the why stays indented after the rail.
- [decision] **Width.** The rail takes 4 cells of the strip; the strip is the window's width, so at 1280 px the text keeps ~120 cells. On by default, no toggle: it is the answer to the trigger, and a toggle needs the options screen (0.2).
- [decision] **No cut lines.** `front::text::log` takes the width in cells and wraps by words; a wrapped line's rows indent under its text and carry its class. `log_back` stays in lines; the window holds as many lines as fit the rows; a line too long for the whole box shows its last rows (the rest above, by `PageUp`). The page step (`LogBack`) becomes the lines shown minus one, so a page of wrapped lines skips nothing: the gui tells the `Session` the log's width each frame (`Session::set_log_width`), the session computes steps and `log_older` from it. `.truncate()` goes from the log.
- [decision] **Bands and colour (gui only).** A band is a background fill behind the row's text, the full width after the rail. `Hurt`: text a dull red, band the blood colour dark; `Opening`: text amber, band the intent tint (it is the game speaking, look rule 8); `Death`: bright text, grey band; `Growth`: bright, a pale band; `Struck`: near-white; `Status`: a cool grey; `Missed` and `Hint`: `DIM`; `Plain`: `FG`. Values are the slice's to tune against the Ash shots; this order holds.
- [decision] **Not hue alone.** Every two classes differ by a band, or by at least 30 in text luma; a gui unit test checks the palette, so a colour-blind or greyscale reader still tells them apart. The rail's shapes (a new chain's glyph, the joins) carry no hue at all.
- [decision] **Effects.** Lines new since the player's last input (fresh: `pushed` above the count at that input) draw a lift (a faint background) that settles over 0.4 s on the frontend clock; a `Hurt` band arrives brighter and settles to its own over 0.6 s. Lengths follow the roadmap's animation rule (a fifth of a second up); nothing holds input. A scrolled-back window shows nothing fresh.
- [decision] **Look ruling.** Log lines are the game speaking (rule 8), so they may carry colour in the Stillness; the box, its title and the rail are chrome and stay plain (rule 9). `docs/look.md` gets this as a ruling (the owner's ask, 2026-11-29).
- [decision] **Saves.** Marks, the stamp and both maps are unsaved; a loaded log reads `Plain` with no rail, like its whys. No `SAVE_VERSION` bump.

## Slices

### 1. Marks in `game` — done (development)
As built: the class table held unchanged. `Stamp` carries `reaction_root` (the nearest of the action
and its causes set off as a reaction) and `reactor_glyph`: every line under a reaction is `reaction`,
and the first of them has the reactor's glyph. `by_action` records a line against the action and all
its causes, so a later sibling follows the latest line of the whole subtree. The opening class comes
from a `MessageLog::making_opening` flag `apply_effect` sets (it wraps the old body, `make_effect`),
so the stagger's lines and the start line are all `Opening`. A bleed tick's `Damage` is its own
chain (the scheduler pushes it with no cause); it joins the thread through its actor being the effect
(`EffectTarget`), as does `ExpireEffect`. Tests: the trip chain, the bleed thread, the loaded log,
Struck/Missed, and a riposte; the brute's own later hit is not tested (a tick's new chain is).
`front` reads `recent_with_mark` (a line's number is `pushed()` minus its place from the newest).
- `game/src/state.rs`: `LineClass`, `Mark`, `Stamp`; `MessageLog` gains the aligned `marks`, `during`,
  the action-to-line list and the lasting map, all `#[serde(skip)]`, trimmed with `messages` in
  `push_line`; `recent_with_mark` (or `recent_with_kind` returning the mark) for `front`.
- `game/src/command.rs` `bracket`: set and restore `log.during` around the action; clear the action
  list where `turn.clear()` runs.
- `game/src/effect.rs`: `apply_effect` records the effect's seq against its start line; the bleed
  tick and expiry stamp `lasting`.
- Re-export `LineClass` and `Mark` from `lib.rs`.
- Tests (`game`, against built-in blueprints, no content numbers): a miss is `Missed`; damage to the
  player `Hurt`, to a foe `Struck`; an opening `Opening`; a riposte's lines are a `reaction` with the
  reactor's glyph; the trigger chain: a trip's lines share a chain, the brute's later hit starts a
  new one with the brute's glyph, its bleed line follows it, the tick joins the bleed's lasting
  thread; a saved and loaded log has `Plain` marks.
Done when: those tests pass and `scripts/check.sh --changed` is quiet.

### 2. Rail and wrap in `front` — done (development)
As built: the plan's `log` is `text::log_rows(state, rows, width, why, back, seen)` and `Session::log_view`;
the old four-argument `text::log` stays (railless, unwrapped) so `gui` compiles until slice 3 switches
and deletes it. A line that does not fit the rows left is left off whole (only the newest, if taller than
the box, shows its last rows). `├` marks a chain line that more of its chain follows, else `└` (the
plan's sketch shows `├` on "You start bleeding.", but the tick starts its own chain). `╯` closes lane 1
at a last joiner that is a `Status` line (an expiry), else `┤`. A reaction's first line draws `╰` in
lane 2 and the reactor's glyph in lane 3; the rest of its run `│`, then `╯`. `MessageLog::push_marked`
(game) lets `front` tests draw a thread.
- `front/src/text.rs`: `log` takes `width` and returns `LogRow { rail: [Rail; 3], class, fresh,
  text: Row }` (a new type; `Rail` names the glyph or an actor glyph, never a colour); wraps by
  words; builds the rail from the window (entering and leaving edges, why rows, wrapped rows).
- `front`'s `Session`: `set_log_width`, page step as lines shown minus one, `log_older` by width,
  `fresh` from the pushed count at the last input.
- Tests: the rail of the trigger rows as drawn above; a parent above the window enters from the top;
  a 3-row line in a 2-row window shows its last two rows; `PageUp` over wrapped lines skips none;
  `?` rows carry lanes and no node.
Done when: those tests pass, `scripts/check.sh --changed` is quiet.

### 3. Colour, bands, rail and lift in `gui` — done (development)

As built: `Session::log_at_input` (the log's push count at the last input, so the frontend
times its lift from the frame it changes; `log_seen` was taken by a field) and `Session::log_mut`
(shots only, to lay marked lines a saved game keeps none of) in `front`. `panels::log_cells` is
the width of the strip's inner cells (box chrome 4, frame margins 6, plus `SIDE_WIDTH`), handed to
`set_log_width` each frame; `bottom` draws `Session::log_view` through `log_row`. The shot
`log-colour` shows the rail, bands and a wrapped line: the wrapping sits flush at the box's inner
edge, no constant needed changing. The palette (`theme::class_style`, `HURT_ARRIVES`) held as
first set (Hurt a red band, Status a cool blue-grey, hint dim with a quiet band) after the Ash
shots; the luma test passes. Every shot with a log changed by the rail's four-cell indent and its
dim bullets, `--update`d.
- `gui/src/theme.rs`: the class palette (text colour, band) and the luma test.
- `gui/src/panels.rs` `bottom`: pass the width, draw the rail (quiet; actor glyphs in colour), the
  bands, the wrapped rows, no `.truncate()`; the lift and the `Hurt` arrival on the frontend clock.
- Shots: `log-colour` (the trigger lines, rail and bands) and a wrapped long line; update
  `log-back` and every shot the strip changes (`scripts/shots.sh --check`, then `--update`).
- `docs/look.md`: the ruling (Decisions, Look ruling) under Rulings, and the log under "The built
  game, beside its mocks"; README Structure if it names the log's drawing.
Done when: `scripts/shots.sh --check` passes on the updated references, the luma test passes, and
`scripts/check.sh` (whole: the plan's last slice) is quiet.

## Out of scope

- A toggle for the rail or the colours (options, 0.2); a colour-blind palette beyond the luma rule.
- Rewording lines, or a new line for a hit that says nothing (the brute's hit shows by its glyph, not
  a sentence); grouping a fight's lines into one.
- More than one lasting thread drawn at once; threads that survive a save.
- A taller log, a full-screen log, search.
- Colour in any other panel.

## Connections

Exempt: a frontend change to built systems; it reads the log and the action bracket and changes no
rule. Glossary: **line class**, **rail**, **lasting thread**.

## Relations
- part_of [[Plans]]
- relates_to [[log-scroll]]
- relates_to [[legibility]]
- relates_to [[0037-every-action-is-bracketed]]
- relates_to [[gui]]
