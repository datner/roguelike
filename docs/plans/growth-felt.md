---
title: growth-felt
permalink: roguelike/plans/growth-felt
type: plan
status: done
open_slices: 0
---

# Plan: growth-felt (progress you notice, ideas you can guess at)

Summary: A skill that rises is seen as it happens (its name and level rise over the visitor, the log line stands out, the Skills tab marks it until read), and every idea's hidden requirement comes with a thought, a line in the character's own words that points at what is missing without naming it.
Read first: `docs/bible.md` (Tone; How the game's text sounds), `docs/look.md` (Rules of the look), `docs/gdd.md` (Skills, Discovery), ADR 0018, ADR 0022, ADR 0033, `docs/plans/skills.md`, `game/CLAUDE.md` (`skill.rs`, `discovery.rs`, `style.rs`, `fx.rs`), `front/CLAUDE.md`, `gui/CLAUDE.md` (`fx.rs`, `sound.rs`).

## Goal

Progression by use only works if the player notices it and can guess where it leads. Two of
the owner's findings say it does not yet:

- "There's no indication when skills level up; it would be nice to have some visual
  affirmation of progress." A rise is one plain log line ("Your dodge skill rises to 3."),
  pushed in the middle of a fight's lines and gone two turns later.
- "The `ideas` segment is a bit too opaque: `Poise 2 + 1 more` is not enough information to
  guess what `1 more` could be." ADR 0018 hides an idea's unmet requirements so discovery keeps
  a surprise; hidden, they also give the player nothing to aim at.

When this plan is built, a rise is seen on the map, read apart in the log and found again in
the Skills tab; and each idea with a hidden requirement carries a thought that turns the
player's attention to it ("My feet are steady enough. I'm just still standing where the blows
land.") while the surprise of what it grants stays.

The third finding (the Caves' arrival line) is the `telling` plan's slice 5b, not this plan's.

## Decisions

- [decision] **A rise is three marks, none of them a window.** Nothing stops play (bible: found, not delivered).
  - *On the map:* the skill's name and new level ("dodge 4", lower case as the log has it)
    rises from the visitor's tile as a damage number does (`gui::fx::rise`), slower (1.2 s)
    and a row higher (lift 2.5) than a miss, in the plain foreground colour. It plays after
    the turn's blows, so it never covers a number the player needs; two rises in one turn
    play one after another, 300 ms apart. Why plain: the look's rule 5 allows one warmth in the
    Stillness besides the game speaking, and rule 10 and the bible say nothing is announced. A
    word that rises and fades is enough; a colour would make it a fanfare.
  - *In the log:* the line stays as the `setting` plan passed it ("Your dodge skill rises to
    3."), and the frontend draws it bright (`Seg::Bright`), as it draws a box's name. So do the
    other lines of growth: "Inspiration. You discover Footwork." and "Fencing teaches you
    something new: the lunge." Why keep the words: they are already in the voice and exact; the
    finding is that they are not seen, not that they are wrong.
  - *In the Skills tab:* a skill that rose since the tab was last shown has its row drawn
    bright with a quiet "  risen" after it, until the tab has been shown once. A fight's rises
    are then found when the fight is over.
- [decision] **The rise is an effect, `Fx::Grew { at, skill, level }`**, pushed in `skill::gain` for the player only, through `fx::at`, after the XP is set. `skill::gain` is the one place every rise passes (use, lessons, practice), so all three show. Like every effect it is never saved and no rule reads it (ADR 0022).
- [decision] **A log line has a kind.** `MessageLog` keeps a `LineKind` per line beside its whys (`Event` by default, `Growth`), not saved, as the whys are not: a loaded log draws plain. If the `first-hour` plan's hints slice has already given the log a kind, add `Growth` to that one instead of a second.
- [decision] **Which skills rose is the front session's.** `Session::take_fx` notes each `Fx::Grew`'s skill name in a `grown` set before handing the effects on; opening the Skills tab shows the set and clears it on the next tab change or close. Nothing about it reaches `game` or a save.
- [decision] **A rise has a cue.** The `sound` plan gives each kind of event one cue; `Fx::Grew` gets `skill-rises`, a quiet stand-in (two soft notes, a fifth apart, under the level of a light blow) in `gui/assets/sounds.ron`, played at the rise's start, unpanned.
- [decision] **An idea's hidden requirement comes with a thought.** A thought is the character's own words, first person, in quotes, one or two short sentences, that points at what the missing requirement is about and never names a skill or a number. Why first person while the log is second: a thought is something the character says to themself, so it is marked as theirs the way the bible marks what people say; the game's own voice still never says "you feel".
- [decision] **One thought per skill requirement of an idea**, not one per idea and not one per skill. Which requirement is missing changes as the character grows (Footwork's missing half is Dodge for one character and Poise for another), so one per idea would point at the wrong thing half the time; and the same skill missing from two ideas (Dodge, for Footwork and for Brawling) leads somewhere different, so one per skill would say nothing about the idea. A `Phase` requirement gets none: the row already names the phase.
- [decision] **The thought shown is the first unmet skill requirement's, in `requires` order.** When it is met, the next one's shows. An idea that was read of (its needs already named) shows none. A style's near-invention (`style::near_inventions`) has one thought for its invention, since what it lacks is always more of the style.
- [decision] **Thoughts are their own data, `data/thoughts.ron`**, keyed by discovery name and then by skill name, with a second map for inventions keyed by the invented technique's blueprint. Why not a field on `DiscoveryDef` or `Style`: how a thing reads is its own concern (memory, One concern per part; `game/CLAUDE.md`, Patterns). Checked at load: every skill requirement of every discovery and every style invention has a thought; none names a skill (as a whole word, any case) of its own requirement or holds a digit; none has an exclamation mark, a question mark or a sentence over fifteen words.
- [decision] **Footwork's thoughts, the sample** (the owner corrects words; the slice writes the rest to match):

| Idea | Missing | Thought |
| --- | --- | --- |
| Footwork | Dodge | "My feet are steady enough. I'm just still standing where the blows land." |
| Footwork | Poise | "I get out of the way often enough. I just never land where I meant to." |

  The first is the owner's case (`Poise 2 + 1 more`): Poise is met, so the feet are steady;
  what is missing is not being there. The second turns the same idea round.
- [decision] **Where a thought is shown.** In the Styles tab's Ideas, under the idea's row as quiet lines, wrapped to the tab's width and indented past the row's `? `; and in the focused idea's details, after "An idea, half-formed" and the row text. The row text itself stays.
- [decision] **Words.** Every thought and any changed line go into `docs/words.md` under a table for this plan, and the thoughts stay `// [Claude]`-marked in the data until the owner has read them.

## Slices

### 1. The rise in the game — done (development)

- Add `Fx::Grew { at, skill, level }` (`skill` the name as the log prints it, lower case)
  and push it from `skill::gain` for each risen skill when `learner` is the player, through
  `fx::at`, after the log line (Decisions, The rise is an effect).
- Add `LineKind` (`Event`, `Growth`) to `MessageLog` beside the whys, with `push_kind` and
  `recent_with_kind` (or one accessor giving line, why and kind), not saved (Decisions, A log
  line has a kind). If `first-hour` slice 3 already added a kind, add `Growth` there instead.
- Push the skill-rise line, both "Inspiration." lines in `discovery.rs` and the "teaches"
  line in `style.rs` with `Growth`.
- If a `match` on `Fx` elsewhere stops compiling, add an arm that does nothing for now and say
  so in the agent report. Why: slice 3 draws and sounds it; this slice must still build.
- Test: a use that raises a skill pushes one `Fx::Grew` per risen skill, with the player's
  tile and the new level; a creature's rise pushes none; a lesson's rise pushes one; the lines
  of growth have `Growth` and a blow's line has `Event`; a loaded log's lines are `Event`. Pin
  no number from `data/`.

Done when: the tests pass, `scripts/check.sh --changed` is green, the slice is marked done and
committed.

### 2. The rise in the front — done (development)

- Draw `Growth` log lines as `Seg::Bright` in `front::text::log`; leave the why rows as they
  are.
- Add `grown: BTreeSet<String>` to `Session`, filled in `take_fx` from each `Fx::Grew`
  (Decisions, Which skills rose is the front session's); in the Skills tab, draw a grown
  skill's row bright with `quiet("  risen")` after it; clear the set when the overlay leaves
  the Skills tab or closes after showing it.
- Test by driving a `Session`: a rise's log line is bright and a blow's is plain; after a rise,
  the Skills tab marks that skill and only it; opening it and closing it clears the mark; a
  second rise of another skill marks only that one.

Done when: the tests pass, `scripts/check.sh --changed` is green, the slice is marked done and
committed.

### 3. The rise on the map — done (development)

- Draw `Fx::Grew` in `gui::fx`: `rise` over its tile, text "{skill} {level}", lift 2.5,
  length `GROWTH` (1.2 s, a constant at the top with the others), the plain foreground colour;
  plan it after the turn's blows and their outcomes, two in one turn `GROWTH_GAP` (300 ms)
  apart (Decisions, A rise is three marks).
- Add the `skill-rises` cue: a `Cue` arm, its row in `gui/assets/sounds.ron` (Decisions, A
  rise has a cue), and the `sound.rs` arm from `Fx::Grew` at the rise's start, unpanned, on the
  near track.
- Add a strip shot `grow` in `gui/src/app/shots.rs` (a blow that raises Dodge: the blow, the
  rise at 0.2, 0.6 and 1.0 s) and add it to `SHOTS`; render it once, cropped, read it, and
  commit the reference. Run `scripts/shots.sh --check` for the rest; update only shots that
  show a growth line in the log, and say which.
- Test: `plan` puts a `Grew` after the turn's last blow's outcome; two `Grew`s are
  `GROWTH_GAP` apart; `soundings` gives one `skill-rises` per `Grew`.

Done when: the `grow` shot shows the word rising and fading over the visitor, the tests pass,
`scripts/shots.sh --check` passes, `scripts/check.sh --changed` is green, the slice is marked
done and committed.

### 4. Thoughts in the data — done (design)

- Add `data/thoughts.ron` (`discoveries: { idea: { skill: thought } }`, `inventions: {
  technique blueprint: thought }`), its reader and `Blueprints::with_thoughts` beside
  `with_discoveries`, with the load checks (Decisions, Thoughts are their own data).
- Write every thought: Footwork's two from Decisions word for word, and one for each other
  skill requirement of each discovery and each style invention, each read against the bible
  (Tone; The game's own voice; What people say) and marked `// [Claude]`. A thought points at
  what the skill is about in a fight or at the bench, from inside the character, as the sample
  does.
- Add `IdeaView.thought: Option<String>`, set in `discovery::ideas` (Decisions, The thought
  shown): the first unmet skill requirement's, the invention's for a near-invention, none when
  read of.
- Copy the new file into the frozen fixtures with `scripts/fixtures.sh`, since content gained
  a file.
- Put every thought in `docs/words.md` under "growth-felt: thoughts" (idea, missing skill,
  thought).
- Test: loading fails, naming the entry, on a missing thought, a thought naming its skill, a
  digit and a long sentence (each on content of the test's own); with `testkit::data()`, every
  discovery's thought for a missing requirement is the one in the file and follows the order of
  `requires`; a read-of idea has none.

Done when: the tests pass, `scripts/check.sh --changed` and `scripts/check.sh nudge` are green,
the slice is marked done and committed.

### 5. Thoughts in the Styles tab — done (development)

- Under each idea's row in the Styles tab, push the thought as quiet, non-focusable lines,
  wrapped to the tab's width and indented four columns. If `front` has no width for the
  tab, add `IDEA_WIDTH` beside `menu::DETAIL_WIDTH`, sized to the panel window's columns in
  `gui/src/modes.rs`, and share `menu::wrap` rather than writing a second wrapper.
- Add the thought to the focused idea's details, after the row text.
- Update the `styles` shot so its scene has a hidden idea with a thought (on the frozen
  fixtures); render it once, cropped, read it, and commit the reference.
- Test in `front`: an idea with a hidden requirement shows its thought under its row and in
  its details; a read-of idea shows none; the thought's lines are not counted as rows to move
  between.

Done when: the `styles` shot shows a thought under an idea, the tests pass,
`scripts/shots.sh --check` passes, `scripts/check.sh --changed` is green, the slice is marked
done and committed.

### 6. Proof — done (mechanical)

- Update `docs/gdd.md` (Skills and Discovery: a `Now:` line for the rise and the thoughts),
  README (Structure: `data/thoughts.ron`), `game/CLAUDE.md` (`discovery.rs`: thoughts are
  their own data, checked at load; `fx.rs`: `Fx::Grew`) and `gui/CLAUDE.md` (`fx.rs`: the
  rise).
- Run `scripts/plans.sh --sync`.

Done when: the docs are updated, `scripts/check.sh` (the whole) is green, the slice is marked
done and committed.

## Out of scope

- What a level gives, said on the rise ("Dodge 4: a blow misses you 2% more often"): each skill
  pays off in its own place, and saying it needs a per-skill description that does not exist.
  A follow-up if the owner wants it.
- Showing an idea's name, its grant or any number while it is hidden (ADR 0018 keeps the
  surprise).
- Thoughts for ideas not yet half met: an idea appears when half its requirements are, as now.
- The Caves' arrival line: `telling` slice 5b.
- A level-up screen, a sound sting louder than a blow, or any colour for growth.

## Connections

Exempt: extends skills and discovery; it shows a rise and points at an idea's missing half,
and no rule reads either.

## Open questions

Ruled (owner, 2026-11-17): quotes, first person, as planned; never "Ana thinks that …", which
reads crude there.

- **Quotes or not.** Recommended and planned: a thought is shown in quotes, first person,
  marked as the character's. Without quotes it reads as the game's own voice speaking in the
  first person, which the bible does not have.
- **Words for the rise.** Recommended and planned: keep "Your dodge skill rises to 3." and the
  map's "dodge 4". If the owner wants it quieter still, drop the log line's brightness and keep
  only the map and the tab.
- **A cue at all.** Recommended and planned: a quiet one, since every kind of event has one.
  If it reads as a game's fanfare, its row in `sounds.ron` is set to silence.

## Relations

- part_of [[Plans]]
- builds_on [[bible]]
- builds_on [[look]]
- builds_on [[gdd]]
- builds_on [[skills]]
- builds_on [[0018-discovery]]
- builds_on [[0022-effects-stream]]
- builds_on [[0033-motion-is-drawn-from-fx]]
- relates_to [[telling]]
- relates_to [[first-hour]]
- relates_to [[sound]]
- relates_to [[setting]]
