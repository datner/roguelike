---
permalink: roguelike/plans/log-scroll
title: log-scroll
type: note
status: done
open_slices: 0
---

# Plan: log-scroll — scroll back through the log
Summary: The bottom strip's log scrolls back through everything the game kept, by PageUp/PageDown or the mouse wheel over it, says how many lines are older than the ones shown, and snaps to the newest on any other key, so a fight can be read again.
Read first: `front/CLAUDE.md`, `gui/CLAUDE.md`, the `add-ui` skill, `docs/plans/legibility.md` (slice 2, the log's why), `docs/look.md` (the log's box).

## Goal

The log shows five lines (`LOG_LINES` in `gui/src/panels.rs`), so a fast fight scrolls past before it
can be read: the owner was tripping a goblin brute, took a hit and a bleed, and could not follow what
happened in what order. The player can look back through the log without leaving the game.

## Decisions

- [decision] **Scroll state is the session's, not the game's.** `Session.log_back: usize`, lines back from the newest, a frontend thing like `why`; never saved, never in `GameState`. Any key other than the two scroll keys sets it to 0 (the newest), as `why` goes away on the next key. A new line while scrolled back also snaps to 0: the player is acting, so they want the latest.
- [why] A new line snaps the scroll to the newest: a log that stays scrolled while the world moves hides the danger.
- [decision] **Keys.** `PageUp` scrolls back one page (the box's rows minus one, so one line overlaps), `PageDown` forward, both clamped to the kept log. They are `InputEvent::LogBack` and `LogForward`, which cost no turn. The mouse wheel over the log box sends the same inputs (keyboard-first: the wheel only complements). `Home`/`End` are not bound.
- [decision] **What is shown.** `text::log` takes the offset: its last `rows` rows ending `back` lines before the newest, `why` rows counted as now. The offset is clamped so a full page is always shown.
- [decision] **The cue.** While `log_back > 0` the box title reads `Log  ↑ n older` where n is how many lines lie before the first one shown, drawn quiet; at the newest it reads `Log`. Words come from `front`.
- [decision] **Retention.** Scroll-back reaches what `MessageLog` keeps. If `push_line` caps it below 500 lines, raise the cap to 500 (a saved log is a list of strings, so no format change; check `SAVE_VERSION` needs no bump and say so in the report).
- [decision] **Not done:** a taller log, a full-screen log overlay, search, saving what is scrolled to.

## Slices

### 1. The scrolled log in `front` — done (development)
- In `game/src/state.rs`, make `MessageLog::recent_with_kind` (or a sibling) take an offset from the
  newest; apply the Retention decision.
- In `front/src/text.rs`, give `log` a `back` argument and add `log_title(back, older)`; callers pass 0
  until slice 2.
- Add `InputEvent::LogBack` and `LogForward` and `Session.log_back` with the snap rules (Decisions);
  the page size is a `LOG_PAGE` constant in `front` that `gui` keeps in step with `LOG_LINES`
  (`gui` asserts it equal).
- Expose `Session::log_back()` and the older count to the frontend.
- Tests: driving a `Session` with 20 pushed lines: PageUp moves the rows back one page and clamps at the
  oldest; PageDown returns; any other key and a new line snap to 0; `why` rows count; the title says the
  right n; a short log never scrolls.
Done when: `scripts/check.sh --changed` passes and the tests above exist.

### 2. Keys, wheel and cue in `gui` — done (development)
- In `gui/src/input.rs` map `Key::PageUp`/`PageDown` to new `Press` variants bound to the two inputs;
  README "Controls" lists them.
- In `gui/src/panels.rs` pass `session.log_back()` to `text::log`, draw the title from `log_title`, and
  turn a wheel scroll over the log box into the same inputs (a step of three lines is one input each).
- A shot in `app/shots.rs` of the scrolled log; `scripts/shots.sh --check`, `--update` the reference,
  cropped to the strip.
Done when: `scripts/check.sh` passes, the new shot is committed, and README's Controls name the keys.

## Out of scope

A bigger log box or full-screen log; search; saving the scroll; scrolling any other panel.

## Connections

Exempt: a frontend change to a built system; it reads the log and changes no rule.

## Relations
- part_of [[Plans]]
- relates_to [[legibility]]
- relates_to [[gui]]
