---
title: roadmap
type: note
permalink: roguelike/roadmap
---

# Roadmap

The order of everything from 2026-11-15 to a stable edition (1.0) and after: what is built when,
what proves it, and when the game meets people. [[gdd]] says what the game is; this says in what
order and to what bar. The evidence behind it is in [[research]]. Each section opens with what it
holds, so `scripts/doc.sh docs/roadmap.md` is the way in.

How to use it: the current edition's **Plans** list is the queue. A job takes the next plan on it,
designs it, and builds its slices. An edition ends at its **Gate**, not at a date. When a plan and
this document disagree, the owner says which one moves, as with the GDD.

## The bet

What this game is that no other is, in a form short enough to put on a store page.

> **A roguelike where the history you dig up is your own.** You become what you do; you die or
> retire; and the next of your line walks into a world that remembers the last one, rightly or
> wrongly: a shrine where a hero fell, a revenant with your old techniques, a mentor growing frail,
> a village that thinks your grandmother was wicked.

Caves of Qud generates the history of five sultans and lets you find it in pieces. Here the
history is made by play, and found the same way. That is the hook, and none of it is built yet:
what exists is the tactical base under it.

So the strategy has three rules.

1. **Inside out.** The GDD's three loops close in order: the dive, then the life, then the
   lineage. "Everything else stands on dives being fun in themselves": no lineage system is built
   on a dive that is dull.
2. **Every edition closes a loop and is given to players.** An edition is a thing someone outside
   can play and answer one question about, never a pile of systems.
3. **Width follows depth.** One dungeon made excellent before a third is added. A new kind of
   thing still earns its place by the GDD's tests (a creature asks a question, a system reaches
   into the others); the content floors below only say how many must pass them.

## Where it stands

A summary of [[research]] as of its 2026-11-15 audit (historical: the GDD's Now lines have today's counts; `bottoms`, `finds`, `vaults` and `dungeon-identity` have since built what this section lists as missing).

Built and sound: the simulation and its invariants, fights with terrain and telegraphs, skills by
use, discovery, three styles, spells and techniques, phases as element leans, crafting from
materials, dives with way-landings, a legacy of ruins and memoirs, a legible gui, a balance bench
with a floor bot, and agent tooling that lets all of it be checked without a human.

Missing, in the order it hurts: a reason to reach the bottom; finds that matter; floors that
differ; builds other than melee that work; anyone to meet; sound, art and a first hour that
explains itself. And every system that makes the bet above true.

Under all of that sit three things no list of systems supplies, and the first draft of this
roadmap took them as given. They are not: a minute of play has little in it, the game has no
world of its own (a "hero" in "the caves" killing goblins), and it has no look beyond white
glyphs in boxes. Nothing built on top repairs these, so they come first, as edition 0.0, and
each has a bar below.

## The three bars

What must be true of any minute of the game, whatever systems exist. Every later plan is checked
against these, and an edition's gate includes them.

### The turn: a minute has decisions in it

The rules for a good fight are in the GDD (a creature asks a question, telegraphs, terrain,
retreat) and thirteen techniques exist, yet the bench's winning line is to walk and bump. The
substance is there and nothing makes a player reach for it. Four changes, in order:

1. **Measure it.** The bench reports, per fight a build wins, how many kinds of action it used
   and what share of its turns were plain bumps. Target, first draft: at par, the winning line
   uses three kinds or more, and no kind is over 60% of turns. Today's number is the baseline;
   every fight plan moves it.
2. **The bump is a choice.** What a plain attack does depends on what is wielded and where you
   stand, with no extra key: a spear strikes two tiles deep, an axe everyone adjacent, a rapier
   lunges across a gap, a mace knocks back. Brogue's whole weapon game is this. Position then
   matters on every step, including the ones before the fight.
3. **Openings are the currency.** `OffBalance` exists; make it the centre. Some actions make an
   opening (shove, trip, a blocked blow, an ambush, a foe stepping onto rubble), others spend one
   (the heavy techniques hit far harder into it). A style is then a way of making and spending
   openings, which is what makes two styles play differently minute to minute.
4. **You can see what they will do.** Every hostile shows its next action where it can be known
   (who the archer is drawing on, where the wolf will land, that the shaman is mid-chant), not
   only the brute's wind-up. A turn is a decision when the board states a problem.

And one rule that no number replaces: **the owner plays twenty minutes a week** and writes down
the moment it was dull and the moment it was not. The bench cannot tell fun, and neither can the
agents; this is the only instrument that can, before playtesters exist.

### The world: it is somewhere

A setting does three jobs: it names things, it says what belongs and what does not, and it gives
the look and the sound their brief. It lives in [[bible]], which the owner is still correcting:
a place that does not care, visitors who come by chance, phases nobody can explain, and a
chronicle's voice. The Long Year proposed here earlier is withdrawn; it made the phases weather
and the visitors a family, and both were wrong.

What the `setting` plan does: settles the bible's open questions that block 0.0 (names, what the
first floor's creatures are to the place, the voice), then passes over every word a player reads
on that floor.

### The look: glyphs, made beautiful

The terminal look stays, as chrome and as constraint. What changes is that it gets an art
direction, in the `look` plan, written before anything is drawn:

- **The phase is the palette.** Each phase recolours the whole world: ember-lit ochres and
  soot, the Rime's blue-white on slate, the Tempest's bruised green and sudden white, the Mire's
  browns and sick yellows, the Stillness nearly without colour. A shot should name its phase
  without a caption. Brogue is the proof that glyphs and colour alone can be beautiful.
- **Light is the actor.** Torches flicker, fire throws moving light, lightning shows the room for
  a frame, darkness is black and not grey.
- **Nothing teleports.** Creatures slide between tiles; an attack leans into its target and the
  struck recoils; a heavy blow holds the frame for a moment before it lands; the dead fall apart
  into their colour; a shove shows the whole flight. Length follows importance, and input never
  waits more than a second.
- **The ground is alive.** Water shimmers, grass moves and bends where something hides in it,
  embers drift up in the Embers and snow comes down in the Rime.
- **The page is an almanac.** Panels keep their thin rules and one typeface, but get ornament
  from the same box characters, a title and death screen with ceremony, and words in the
  setting's voice ("Wanderer, of the third fire" over "hero").
- **It sounds like the phase.** Wind, drip, fire; then event sounds; music last.

All of it is drawn with egui's `Painter` on eframe: the owner decided against an engine move
(ADR 0031), which gives up only effects computed per pixel over the whole window.

## Editions

Seven editions to stable. Dates are estimates from the pace so far (28 plans in 7 weeks) slowed
for content, art and playtests, which agents speed up less than code; the gates are what bind.

| Edition | Name | Closes | Who plays it | Estimate |
| --- | --- | --- | --- | --- |
| 0.0 | One floor | nothing: it sets the bars | the owner, then three friends | Jan 2027 |
| 0.1 | A dive worth taking | the dive | friends, r/roguelikedev; free on itch | Apr 2027 |
| 0.2 | A life with an end | the life | itch alpha; Steam page goes up | Jun 2027 |
| 0.3 | A world with sides | (widens the dive) | public demo | Sep 2027 |
| 0.4 | A lineage remembered | the lineage | Next Fest, then Early Access | early 2028 |
| 0.5 | The turning world | the game (true ending) | Early Access, fortnightly | late 2028 |
| 1.0 | Stable | nothing new: the promise | everyone | 2029 |

Factions come before judgement on purpose. Judgement reads deeds through beliefs; without
factions, truces and creatures that are not hostile there are few deeds worth judging, and a
judgement system built first would be tuned on thin input. Retiring and the mentor still arrive
in 0.2, so the lineage has its first reward early.

### 0.0 — One floor

One floor of the Caves, in one phase, finished: as good to play and to look at as the game
will ever be. No new systems and no new content beyond what the floor needs. It exists so that
everything after it is widening something known to be good, and so there is a thing to show.

**Plans**, in order:

1. `setting` — built: the bible's blocking questions settled, and the words of this one floor
   rewritten. Not code; the owner's, with drafts to react to.
2. `turn-feel` — built: the bench's action-variety measure and its baseline; then weapon shapes for the
   bump, and openings made and spent, over the weapons and techniques that exist.
3. `intents` — built: every hostile in view states its next action, in a side-panel box, the Look
   box and a map tint.
4. `look` — built: the art direction as a document with mock shots (`docs/look.md`), then the
   Stillness's palette (Ash), the flickering light and the page, title and death screen built
   on eframe (ADR 0031) and shown beside their mocks.
5. `motion` — built: slides, leans, recoil, the held frame, deaths, the living ground, one weather,
   with a way to turn it all off and a thirty-second capture for the 0.0 gate.
6. `sound` — built: the Stillness's air (a room tone and far drips), a cue per kind of event timed
   to its motion, and a fight out of sight heard and said in the log; every sound a stand-in from a
   recipe in data, F4 mutes, the thirty-second capture carries the sound (`kira`, ADR 0034).

The owner's first live play before the gate found rough edges; five plans answer them, in order:

7. `play-fixes` — built: forms are chains, `f f` fires, every manual step heard, auto-explore notes
   sleepers, picks up everything reachable and explores by value in two passes (the first leaves
   the nooks once the stairs are known, 30% fewer steps).
8. `hostiles` — built: a shove only when it pays, fleeing as a remembered state (rally, last
   stand, calm), doors that matter (hands open them, opening costs more, a doorway catches).
9. `ranged` — built: the draw, cover behind boulders (missile spells too) and archers that aim
   and take cover.
10. `growth-felt` — built: a skill's rise is seen, and an idea's missing requirement has a thought.
11. `salvage` — built: taking apart a Salvage item from the inventory (`x`).

The arrival's traces of goblins are built (`telling`, slice 5b and 5c).

**Gate**

- A thirty-second capture of a fight on this floor, shown without comment to three people who
  play games, makes at least two ask what it is.
- The owner's weekly twenty minutes ends later than planned, twice running.
- Bench: the action-variety target holds for every origin on this floor.
- A shot of the floor is recognisably this game and no other glyph roguelike.

If the gate fails twice, the answer is not 0.1: it is another pass here, or the stop rule.

### 0.1 — A dive worth taking

One dive is fun for its own sake, in every origin, for someone who has never seen the game.
Every plan here is held to the three bars: a new creature arrives with its intent, its motion,
its sound and its name in the setting, or it does not arrive.

**Plans**, in order:

1. `finds` — built: things found change the dive. Three kinds: **tools** used once for a bad moment
   (smoke, a fire flask, caltrops, a rope down a chasm; never plain healing, which would undo the
   rest budget), **signature finds** that change how a build plays (a staff, a charm, a weapon with
   a property, rolled by the crafting rules over materials so one rule gives many), and a
   **cache**: a room offering one of three, the dive's visible "which character am I" choice.
   Every find shows what it does; nothing is identified by use. Knowing is lore's job, which
   already carries across a lineage.
2. `bottoms` — every dungeon's bottom has a guardian and something to bring home, different by
   phase. This is the first thing in the game worth reaching. The phase chooser names the
   guardian, so the dive is planned against it.
3. `longer-floors` — built: floors reach the 150–300 action target and early lives the survival target,
   by size, vaults and encounter density rather than by more HP. With `bottoms`, it makes the
   first way-landing a choice (bank, or push on into floors that cost something), which the
   owner's floors showed it never was.
4. `dungeon-identity` — built (`docs/plans/dungeon-identity.md`; darkness split into `darkness`, built): the Caves and the Castle stop sharing a roster. The Castle gets the
   restless dead and its own terrain (darkness as a trade, the GDD's last unbuilt fight piece;
   portcullises, arrow slits); the Caves keep goblins and gain beasts. Six to eight new creatures,
   each with its question and its bench scenario.
5. `vaults` — built: handmade set pieces placed by the generators: a safety-or-greed room, a guarded
   cache, a sleeping war party round something worth having. Data, like encounters.
6. `terrain-reactions` — elements meet terrain in ways a player can predict: water carries
   lightning and freezes to a floor in the Rime, mud holds, fire spreads and leaves ash. Each phase
   then changes what the ground lets you do, which makes a phase more than a damage type.
7. `telling` — built (`docs/plans/telling.md`; the proof is `docs/telling/proof.md`): the
   death's account, a ruin's epitaph, the arrival line and every line a person says are built from recorded facts by a speaker who picks an
   angle, worded from fragments by fact and role. Here because the account is where a first
   life learns what to do differently, and before `first-hour` so its people can speak.
8. `first-hour` — built: a help screen, key hints in the status line, and a first life that is guided by
   the world and not by pop-ups: the Stillness is already "where the game loop is learned", so the
   first dive is fixed to it and to the Caves, and other phases and the Castle open on coming home.
   Hints are log lines shown once, when the thing they explain first happens; never a window.
9. `seasons-seen` — what 0.0 did for one floor in one phase, for both dungeons in all five:
   each phase its palette, weather, ambience and ground.
10. `fair-builds` — no dominated build. Use the bench's dominated flag as the test: magic and bows
   get answers melee lacks (range that matters, areas, control) until the flag is empty, and
   `ChainLightning` and anything else no content gives is given or cut. Last, by the owner's call
   (2026-12-02): balance does not make a flat dive fun, and the owner's floors showed dives flat
   after two or three (most floors cost no HP, every dive banked at the first way-landing), so
   the plans that add finds, danger and a reason to go down come first; balance is tuned once
   they exist.

**Gate**

- Bench: no dominated build; floors and early survival on target; at least one build reaches each
  bottom in 20 runs; every creature's scenario passes naive-loses, answer-wins.
- Five people who have not seen the game play a first life unaided. Asked "what would you do
  differently next time?", at least four name a choice of their own (a find, a fight, a route),
  not a confusion.
  How to run it: a fresh lineage, the window, and the player alone with it. Say nothing, answer
  nothing. Write down each question asked aloud and where it was asked, and at the end the
  answer to "what would you do differently next time?" word for word.
- You want to play another dive after finishing one. If not, the edition is not done. The
  nearest game to the bet, Unexplored 2, had a praised legacy over a dive reviewers did not enjoy
  ([[research]], Lineage precedents); no later edition repairs this one.

### 0.2 — A life with an end

A life has an arc and a way to end other than dying, and the next life starts in a camp that the
last one changed.

**Plans**:

1. `endings` — the first ending, and the language of conditions endings are written in (the
   GDD's "one language of conditions", built here because endings need it first and
   judgement, settlers and talking reuse it). Recommended first ending: bring home what lies at
   any dungeon's bottom. Simple, reachable within three lives, and it makes `bottoms` matter.
2. `retiring` — retire at an ending; the retired character is a **mentor** at camp who teaches
   above a memoir's cap and ages by lives. A retirement is worth what the life was.
3. `names-and-marks` — the game knows the character's name: the maker's mark, "Ana's blade",
   relics.
4. `camp-places` — the camp is built, not drawn: a stash and banked materials, a fire, a cooking
   pot, each a place the camp's data lists, so settlers' places slot in later.
5. `cooking` — the meal before a dive, a choice like the phase.
6. `recall` — the crafted way home, and the scribing skill that makes it.
7. `advanced-styles` — the prestige layer: two advanced styles reachable mid-life, and styles
   inventing at milestones. Six more styles so each origin has two directions.
8. `life-bot` — the bench plays whole lives (dive, bank or push on, die or retire) so the
   GDD's life targets stop being design-review only.
9. `saves-that-last` — save and lineage files migrate between versions, with a fixture save from
   every edition in the tests. From here on a player's lineage is never thrown away. A
   hand-written chain of versions, each converting to the next; the promise is the lineage file
   always, a character's save within an edition.
10. `options` — an options screen: key rebinding, text size, volume, colour choices safe for
    colour-blind players.

**Gate**

- Bench: a full life is 8–15 dives; the first ending comes within three lives for the floor bot's
  careful twin; an advanced style by mid-life.
- A playtester retires a character and starts the next without being told to.
- The second life's first dive differs from the first life's in what the player can choose (a
  mentor's teaching, a phase, a dungeon), not only in numbers. Sunless Sea's makers were told its
  deaths were too punishing, and its sequel passed more on.
- A save from 0.1 loads.

### 0.3 — A world with sides

The dungeon has people in it: groups that fight each other, can be talked to, and remember.

**Plans**: `factions` (relations as data replace the two sides; beasts are territorial),
`situations` (skirmishes, aftermaths, captives; the scene wakes whole), `talking` (parley at a
distance, hailing, truces, lies), `social-skills` and `tongues`, `deeds` (facts with tags,
recorded as they happen; the first with moral weight are breaking a truce, killing what was not
threatening you, and robbing a grave, your own ancestors' included), `third-dungeon` (one whose
two factions are at war, so situations have a home), `alchemy` and `tinkering` (the remaining
tools and traps become craftable).

**Gate**

- Bench: the GDD's "not every fight is mandatory" is measured: a build that talks or goes
  round finishes a floor with more rest budget and fewer finds than one that fights.
- In playtests, at least half of the stories people tell afterwards involve someone other than
  themselves ("the goblins were losing so they let me pass").
- The demo (see Reaching players) is cut from this edition.

### 0.4 — A lineage remembered

The bet becomes true: lives are judged, the camp fills with people who hold opinions, and the
dungeon holds what earlier lives left.

**Plans**: `judgement` (renown and repute from deeds read through beliefs), `tellers` (who tells
the tale, chosen before a dive), `settlers` (people who come for reasons, places that outlast
them, succession across the gap, "Since Ana's time…"), `creeds` (the factions above ground;
standing as perception), `remains` (what repute leaves below: shrines, relics, haunted ruins, the
revenant built from a legacy record), `heirs` (recognized origins), `understandings` (lineage
knowledge that splits a belief), `scribing-legacy` (writing your own manuals), `lineage-bot`
(the bench plays several lives in a row and reports what the third one finds).

The rule from Wildermyth holds throughout: what a lineage gains comes from living and choosing,
never from dying. The bench's `lineage-bot` reports whether dying early is ever the best line.

Four more rules, one per way the precedents failed ([[research]], Lineage precedents):

- A lineage gains options and knowledge, never flat power. `lineage-bot` compares the tenth
  life's odds with the first's; if the tenth is plainly easier, the inheritance is a grind.
- Few things are remembered, and they are ranked. A life leaves at most a handful of remains,
  chosen by renown; the rest is a line in the Fallen list.
- Every remain has a stake: something to take, to lose or to answer for. A named blade, like
  Massive Chalice's backers asked for, over an anonymous relic.
- Nobody mistakes the new character for the old. What people at camp say is written from who
  the character is to them: an heir, a stranger, the pupil of someone they knew.

**Gate**

- A playtester's third life meets something their first life caused, and they say so unprompted.
- Dying on purpose is never the best line in the bench, and a tenth life is not plainly easier
  than a first.
- Every system in the GDD's legibility table has its place on screen and its shot.
- The three loops close. This is the Early Access edition.

### 0.5 — The turning world

The game can be finished.

**Plans**: `phase-turning` (how a phase is reached, the GDD's largest open question, behind
its seam), `strange-phases` (three that lean something other than an element: say Lush,
Forgotten, Hungry), `the-stillness` (what it is, and its opposite), `world-endings` and the true
ending, `fourth-dungeon`, `conducts` (challenge rules chosen at the start, and a daily seed:
determinism makes both nearly free), `mods` (a mod folder read after `data/`, with the blueprint
format documented; the base game stays in the format mods use), `touch-and-pad` (controller
support for the Steam Deck through the same `front` flows).

**Gate**

- Someone outside reaches the true ending without the source.
- All content floors below are met.
- A mod made by someone else loads.

### 1.0 — Stable

No new systems. Stable is a promise, and each line of it is checkable.

- **Complete**: the three loops close; every dungeon has a bottom per phase; at least one
  character ending per dungeon, two world endings, one true ending.
- **Fair**: the bench shows no dominated build, every origin reaches a first ending, and every
  pacing target in the GDD is on target or its row has been deliberately moved.
- **Legible**: every system has its place and its shot; a first life needs no wiki.
- **Durable**: saves and lineages from every 0.x and 1.x edition load. A replay recorded on 1.0
  plays back identically on every 1.0.x.
- **Solid**: a week of soak (below) without a crash or a determinism break; the crash-free rate in
  Early Access above 99.5% of sessions.
- **Open to change**: the mod folder and its documented format; options, rebinding, a controller.
- **Content floors** (first draft, like the GDD's pacing targets; a moved floor is a decision):

  | Thing | Now | 0.1 | 1.0 |
  | --- | --- | --- | --- |
  | Dungeons | 2 | 2 | 4 |
  | Factions below | 1 | 2 | 6 |
  | Creatures, each with a question | 21 | 18 | 45 |
  | Phases | 5 | 5 | 8 |
  | Origins (base; heirs beside them) | 4 | 4 | 8 |
  | Styles (advanced among them) | 3 (0) | 3 (0) | 20 (6) |
  | Discoveries | 7 | 12 | 60 |
  | Tools and signature finds | 7 | 20 | 80 |
  | Vaults | 12 | 12 | 60 |
  | Situations | 0 | 0 | 60 |
  | Recipes (rules; authored) | 5 | 8 | 15; 30 |
  | Creeds and settler roles | 0 | 0 | 5; 8 |

## Tracks

Work that runs across editions and is easy to drop when a system plan is more interesting. Each
edition takes the listed step of each track; a track's step is part of that edition's gate.

### Feel

| Edition | Step |
| --- | --- |
| 0.0 | The look, motion and sound of one floor, to the bar in "The three bars" |
| 0.1 | Every phase and both dungeons to that bar; a help screen; the log groups and colours what matters |
| 0.2 | Options; a title and death screen with ceremony; the camp reads as a home |
| 0.3 | Each faction has its colours, its sound and its way of moving; music |
| 0.4 | The lineage has screens worth looking at: the Fallen list, "Since Ana's time…", a family line |
| 0.5 | Controller and Steam Deck layout; text at 12 px on 1280×800 |
| 1.0 | A pass over every screen by someone who draws |

Josh Ge's rule applies to every plan: if a system's place on screen can't be made simple, the
system is cut down until it can. His rule for animation applies too: its length follows what the
event matters (a fifth of a second for a weak hit, up to a second and a half for the rare big
one), and a batch never holds input for more than a second. Check gui work against ADR 0031's two lines as the effects grow.

### Automation

The project's unusual strength is that agents can check almost everything. Each of these turns a
class of human testing into a command. In order of value:

1. **CI** (now): GitHub Actions running `nix flake check` and `scripts/check.sh` on every push,
   with the plain Actions cache; the bench's `--check` nightly. Shots need a GPU: Linux runners
   have a software one, but it draws different pixels from a Mac, so either the references are
   rendered in CI only or shots stay a local check; decide in the plan.
2. **Replays** (0.1): a front session records its seed, its inputs and the version that made it;
   `--replay FILE` plays it back.
   Determinism makes this small. It is the bug report format, the regression test (a library of
   replays must end in the same state on every commit, which detects determinism breaks no unit
   test would), and later the daily seed's proof and a way to share a death.
3. **Soak** (0.1): random and bot-driven input through `front::Session` for hours, looking for
   panics, stuck states and invariant breaks. Extends the property tests that exist.
4. **Content checks** (0.1): every creature has a bench scenario; everything in `data/` is
   reachable (nothing like `ChainLightning`); every skill is read by a system; every vault can be
   placed and exited. Part of `scripts/check.sh`.
5. **Content skills** (0.1): `.claude/skills/` recipes for adding a creature with its scenario, a
   vault, a find, a situation, so content at the floors above is slice work and not design work.
6. **Life and lineage bots** (0.2, 0.4): listed under their editions.
7. **Releases** (0.1): one tag makes binaries for macOS (signed and notarized), Windows and
   Linux with `cargo-dist` and pushes them to itch with `butler`; Steam depots from 0.3. The
   shipped binaries are built by plain cargo in CI, not by the flake: a Nix-built binary does not
   run off Nix. Linux is a tarball, built in Valve's runtime container for Steam. Windows goes
   unsigned until a direct download matters (the signing service is closed to individuals outside
   the US and Canada). A nightly channel from `main`, a stable channel from tags.
8. **A reading player** (0.2, an experiment): an agent plays through `front::Session` reading the
   grid as text and writes where it was confused or bored. It will not replace people; it may find
   the obvious before they have to.
9. **Crash reports** (0.3): opt-in, off by default, with the replay attached, sent by the
   `sentry` crate to GlitchTip (same protocol, hosted in the EU, free at this size). Until then
   the game writes a crash file the player can send.
10. **The bench page public** (0.2): `bench/page.html` published with each release; balance
    changes become readable patch notes for free.

One caution from Slay the Spire's makers, who balanced from logged games: numbers lie without
context. A flag in the bench report starts a question and does not answer it, and a build is
judged by more than one bot (the floor bot and its careful twin today), because a single bot's
habits skew every average the way two heavy testers skewed theirs.

### Reaching players

The ladder, with the condition for each rung. Numbers are from [[research]], Release facts, read
on their sources on 2026-11-15; they move, so re-read them before each rung.

| Rung | When | Condition to step up |
| --- | --- | --- |
| A name, a one-line pitch, a licence | now | see Decisions |
| Weekly devlog: r/roguelikedev Sharing Saturday, and a page of its own | from now | a habit, fed by commits, bench deltas and shot strips; costs an hour a week |
| Free alpha on itch.io, nightly and stable channels | 0.1 | the 0.1 gate |
| A place to talk (Discord) | 0.1 | opened with the alpha, not before; there is nothing to say sooner |
| Steam page, with a trailer | 0.2 | a name, a capsule, the look of 0.0 across every phase; wishlists compound, so as early as it looks right |
| Public demo: one origin's first life to the first ending | 0.3 | months before the fest (nine of the ten best fest results in February 2026 had a demo out a month or more before) |
| A talk at Roguelike Celebration (October 2027) | call closes about July 2027 | a subject only this game has: the balance bench, or lineage as generated history |
| Steam Next Fest, October 2027 or February 2028 | 0.3–0.4 | at least 2,000 wishlists going in (the median fest adds about 1,000 to a game with 1,000–9,999, and 300 to one with fewer); under that, wait for February 2028. One entry, ever |
| Early Access | 0.4 | the three loops close; 8,000+ wishlists, the low end of Popular Upcoming since its bar rose in June 2026; if short, keep the demo out and wait |
| 1.0 | after 0.5 | the Stable list |

Positioning: tag "Traditional Roguelike" beside "Roguelike", and say turn-based and permadeath
in the first line. The lineage is the pitch; the bench and the determinism are the devlog's
subject matter, because other developers are the first audience and they share what is novel.

**How it was made, said plainly.** Agents write most of the code. Steam's survey asks about
content that ships and is read, seen or heard by players, and the game's text in `data/` and in
`front` counts if agents wrote it. Recommended: art and sound made by people (commissioned or
licensed), the game's words written or rewritten by the owner before Early Access, and the store
page saying exactly what is true. Steam's wording leaves code out, but players do not: in
November 2026 Big Walk went from 3 negative reviews to 366 in a day after its makers said an LLM
had touched about ten lines. A game whose code is mostly agent-written will meet that reaction
at any size worth having, so it is said first, by the owner, in the devlog from the start, as
the subject (a bench, determinism, 740 tests) and not as a confession; an audience that arrives
knowing cannot be surprised. Hiding it is not an option. Read the live survey before filing.

### Staying alive

What keeps the project going past the first year.

- **Money out**: Steam $100; Apple $99 a year; sound and music, and a tileset if one is ever
  wanted (the only large cost, a few thousand dollars); a domain. Nothing else is needed before Early Access.
- **Money in**: premium, about $15 in Early Access rising to $20 at 1.0, on Steam and itch (see
  Decisions). A launch at about 8k wishlists is the realistic target; at the 20% that converts
  in the first week that is some 1,600 sales, and the genre's own figures agree (Cogmind grossed
  $62k in its first year; its Patreon gives $781 a month). Tens of thousands, not a salary. Plan
  the work as if it pays nothing; treat more as a decision point. A patron page is worth opening
  with Early Access and not before.
- **Cadence**: from Early Access, a release every second Friday from the nightly channel, small
  by default. Qud did it weekly for nine years; fortnightly is what one person with a bench can
  hold.
- **Load**: bug reports arrive as replay files, which agents can reproduce and bisect unattended.
  Requests go to a public list voted on, read weekly, never answered one by one. The mod folder is
  where "can you add" goes after 0.5.
- **The cut list**, in the order things go if an edition runs long: Android; localization;
  tinkering; tongues; the fourth dungeon; Steam Workshop (the mod folder stays); the count of
  world endings (to one). Never cut: the gates, saves that last, the lineage systems of 0.4.
- **Stop rule**: if two editions in a row miss their playtest gate after a second attempt, stop
  adding and re-read the bet with the playtest notes. More systems will not fix a dive nobody
  wants to repeat.

## After stable

How the game grows once the promise is made.

- **1.x: a phase revealed per release.** The GDD already says of phases that "more are revealed
  as time goes on". Make that the release model: each free update reveals one phase, with its
  natives, finds, bottoms and what it leans, announced in the world's own terms. Three or four a
  year. It is the game's own fiction as a content calendar, and each one is a reason to return.
- **Expansions, paid**: a dungeon with its factions and a creed, sized like 0.3's `third-dungeon`.
  Only if 1.0 sold enough to say people want one. Each ships with a free update to the base
  game, as Qud's does, and is built in the mod format, as Tales of Maj'Eyal's are.
- **Platforms**: Steam Deck Verified, then Android through the seam the GDD describes, as its
  own edition (2.0) because touch changes `front`'s flows and eframe's Android text input is
  poor today. A web build as a demo if eframe's web target holds up; try it at 0.3.
- **Languages**: Simplified Chinese first (a quarter or more of Steam's users), at about $0.10–0.15
  a word, so the cost is the word count: another reason for few, good words.
- **Mods**: Steam Workshop over the mod folder once mods exist to put in it.
- **Words**: text moves out of Rust into data when the first translator asks, not before.
- **The source**: decide at 1.0 whether the engine (`game` without `data/`) is opened. Shattered
  Pixel Dungeon, KeeperRL and Barony are open and sold; no maker was found saying what it did to
  sales either way.
- **The end of support** is a version too: a last release that says it is the last, with the
  source and tools in a state a community could carry.

## Decisions

The owner's calls. Each has a recommendation, taken as the plan until changed.

| Decision | Recommended | By |
| --- | --- | --- |
| The setting | `docs/bible.md`, under correction with the owner; its Proposed lines are the open calls | now, before `setting` |
| The look | glyphs with an art direction: phase palettes, light, motion, weather; no tileset needed | now, before `look` |
| The engine | decided: stay on eframe/egui, no engine move (ADR 0031) | `look` |
| A name | picked: _Those Who Came_ (`setting`) | 0.0 |
| Commercial or free | premium on Steam and itch; the alpha free on itch until the Steam page | 0.1 |
| A licence for the repository | all rights reserved while private; decide on opening at 1.0 | 0.1 |
| A tileset | not now; revisit at 0.3 only if playtesters bounce off glyphs | 0.3 |
| Who writes the game's words | the owner, at least a rewrite pass, before Early Access | 0.4 |
| The first ending | bring home what lies at a dungeon's bottom | `endings` |
| Deeds with moral weight first | breaking a truce, killing the unthreatening, robbing a grave | `deeds` |
| How a phase is reached | open; designed in `phase-turning`, nothing earlier assumes it | 0.5 |
| Easier modes (Qud offers one without permadeath) | no: the origin is the difficulty choice, per the GDD | — |

## Next

**First, jumping the queue (owner, 2026-12-18):** `camp-growth` (`docs/plans/camp-growth.md`, spec `docs/specs/camp-generation.md`): the camp becomes a stored layout on a 160×60 hand-drawn site where households settle on lots. Slices 1, 4, 5, 7 `design`, 2, 3, 6 `development`; 1 first, 2 and 3 after 1, 4 after 3, 5 after 2 and 4, 6 and 7 after 5. Then `prosperity` (`docs/plans/prosperity.md`: who comes and why; it calls camp-growth's `settle`), then `lineage-first` (being written from `docs/briefs/lineage-first.md`). Prosperity's `Scout:` lines are rewritten once camp-growth lands.

`game-split` (`docs/plans/game-split.md`, 2026-12-19: a one-line `game` change costs about 59 s of rustc front end over one unit): built up to 13d; its open tail (13e on) is replaced by `core-free` (`docs/plans/core-free.md`, 2026-12-22): the files of `scripts/core.txt` (kernel, closed lists with `Command`, verb payloads, body/space/words vocabulary) stop naming anything outside them, checked by `systems.py --core`. Slices 1, 2, 8 `mechanical`, 3, 4, 5, 7 `development`, 6 `design`; 1 first, then 2, 3 and 5 in any order, 4 after 3, 6 after 3 and 5, 7 after 6, 8 last. Its slices touch `base/`, so run them when no other slice does. Built (2026-12-22). Then `core-lift` (`docs/plans/core-lift.md`, 2026-12-22, written from a compile probe at `aab4c641`): `core.txt`'s files move into a `game-core` crate (layer 0) that `game` sits on. Slice 2 `mechanical`, the rest `development`; 1, 2 and 3 in any order, 4 after 1, 5 after 1 and 4 (done unbuilt if slice 1 measures no seam errors), 6 after 1 and 2, 7 last (it applies the owner-approved budgets: `game-core` 25k, `game` 70k). Its slices touch `base/`, so run them when no other slice does.

Then `base-lift` (`docs/plans/base-lift.md`, 2026-12-23, owner: "iterate fast"): the base systems (ADR 0046's tiers, amended 2026-12-23) move into one `game-base` crate (layer 1). Slice 1 `development` (phase and dungeon, the pattern), slice 2 `design` (probe the rest of base, write its slices from the errors). Primary and auxiliary crates get their own plans after it.

Then `board` (`docs/plans/board.md`, 2026-12-25, from `docs/briefs/space-api.md`): a tile's things in `SpawnSeq` order with a drift check, area questions through `Here`, the `Stands` index on the board, the view rebuilt instead of saved, place questions on the board. Slices 1–4 `development`, 5 `design`; 1 and 4 first, 2 and 3 after 1, 5 after 3. Before `area-sweep` and `sight-reads`, which ask the board's area and view questions; beside `camp-growth`, `prosperity` and `lineage-first`, which reach the board only through `Floor` and `Board::enter`. Its slices touch `base/`, so run them when no other slice does.

Then `area-sweep` (to write from `docs/briefs/area-sweep.md`, owner 2026-12-24: commands generic, reused across systems; its design session also settles `docs/briefs/verb-plumbing.md` question 1, one declaration per verb): one area verb with `Area` (where, who) and a `Payload` (what each caught creature takes) replaces the rune's `Burst`, the telegraph's landing and the area cast's own loop. An ended effect's parts hear `Done<ExpireEffect>`, which removes base-lift slice 9's interim `land` and `detonate` hooks. It changes order, so it is not exempt and runs `balance`. `design` session.

After game-split's lift (slice 13), two design plans to write with the owner (2026-12-21: "I *despise* how equipment and sight are accessed and checked"), under one ADR: a relation or perception is read through named questions its owner answers, never through raw storage each caller re-filters.

- `holding-reads`: equipment and styles. Today "what is in hand" is `equipped()` sorted by body-part index and searched for a `Weapon` (`combat::blow_strike`); the shield, the grip and the off hand are each another scan of the same list; `equipped` has about 53 references in 22 files. Styles reuse item holding (followed = attached with a `Style` part, known = attached or carried), so every read filters by part. Game-split 11j adds `equipment::wielded` as the first named seam.
- `sight-reads`: perception. The kernel hands out `visible`, `los` and `lit` grids (`fov::Sight`) and callers build predicates: two `in_view`s with different meanings (`ai::sight`, `technique::aim`), about ten inline `visible[at]` checks, the tall-grass rule re-added by hand at about eight sites (and missed in `telling/ledger::foes_in_view`), the player special-cased inside `perceives` and `in_line`, two circles (`fov::within`, `area::within`), and per-source FOV recomputed on the render path (`light.rs`). ADR 0015 (no view per actor) and ADR 0041 (the player seeing X differs from X seeing the player) stay or are superseded explicitly.

Edition 0.0's plan queue is built up to `sound`; the playtest plans (`play-fixes`, `hostiles`, `ranged`, `growth-felt`, `salvage`) are built too. What remains is the owner's next play and the gate; the goblins' arrival traces are built with `telling`.

`log-colour` (Feel, 0.1's "the log groups and colours what matters", pulled forward on the owner's ask): line classes, bands, the causal rail, wrapped lines; slices 1–3 `development`, in order. Built.

From the owner's 2026-12-13 ruling ("the git-tree display doesn't work as well as I thought"): `log-reading` is written (`docs/plans/log-reading.md`: the gui moves to JuliaMono, the rail gives way to a who glyph and a source mark, chains merge into one sentence that names its cause, turns group and an HP chip closes a costly one; slices 1–3 `development`, 4 `design`; 1 and 2 in any order, 3 after both, 4 after 2). It touches only the log, `front` and `gui`, so it runs beside `darkness` and `pack`; slice 1 redraws every shot reference, so land it when no other shot slice is open.

CI (Automation, step 1) is agent work that runs beside these and waits on none of them.

From the 2026-11-28 balance report, two plans, dispatched on a Sonnet main session:

1. `opportunity` (combat: leaving a foe's reach or shooting inside it gives a free blow): built, slices 1–6.
2. `bot-bracket` (naive, careful and competent bots; "after N dives" builds; the owner's floors recorded): slices 1–3 `development`, any time; 4–6 `development` after `opportunity` slice 2; 7 `development`, gated on the owner's recorded runs (5 of two origins). Slice 3 first, so the owner's next play is recorded.

From the owner's 2026-11-30 play of a Duelist (Cecile), after the two bug fixes it found (a second copy of a style; journals and memoirs not offering Study): `self-explaining` (Feel, pulled forward: growth says what it does, a style shows whether the grip meets it, writing is never dead). Slice 1 `design` (the explanations' words), 2–7 `development`; 1→2→3→4→5 in order, 6 any time, 7 after the bug fixes land.

From the owner's floors as of 2026-12-02 (44 floors, five characters: 33 cost no HP, every dive but one banked at the first way-landing, the game flat after two or three dives): `finds`, 0.1's first, is written (`docs/plans/finds.md`: slices 1–3 and 5–9 `development`, 4 `design`; 1 first, dispatched on a Sonnet main session); `bottoms` and `longer-floors` followed; `fair-builds` moved to 0.1's last (see its entry). All three of `finds`, `bottoms` and `longer-floors` are built. The owner's next play (two dives, two origins) is its acceptance and feeds `bot-bracket` slice 7.

From the owner's 2026-12-05 ask ("the first hour, with the one-armed man, shows up as some logs and that's it; it should be a bit of a cutscene"): `first-scene`, pulled forward. Built.

From the owner's 2026-12-12 ask ("ideas and signs are often missed, they should be more visible"): `notices` is written (`docs/plans/notices.md`: slice 1 `design`, 2 `development`, 3 `mechanical`; 2 and 3 after 1). The owner ruled a notice stops play (2026-12-12); dispatch slice 1.

From the owner's 2026-12-14 ask ("the caves feel static while going down them … a clone of the first floor all the way down"): `strata` is written (`docs/plans/strata.md`: every per-floor number becomes a curve over depth; the Caves go natural, goblin-worked, deep, gradually; figures, the deep's too-regular rock, from floor 5; a load check that every floor changes its kinds). Slices 1, 3, 4 `development`, 2 `design`; 1 any time, 2 after 1, 3 after 1, 2 and `dungeon-identity` slice 4, 4 last (it takes the Caves half of `dungeon-identity` slice 6).

`dungeon-identity` (0.1, plan 4) is written (`docs/plans/dungeon-identity.md`: slices 1 and 3–6 `development`, 2 `design`; 1, 2 and 3 in any order, 4 after 1, 5 after 1–3, 6 last); dispatch it on a Sonnet main session. Darkness as a trade is split from it into `darkness`, written (`docs/plans/darkness.md`: slices 1 and 3 `design`, 2, 4 and 5 `development`; 2, 3 and 4 after 1, 5 last; the owner, 2026-12-13: eyes differ by creature, 1–2 tiles to 8 in the dark; a glimpsed light draws, repels or is ignored by kind, goblins taking a far light for their scout's; a douse/light action; very dark).

From the owner's 2026-12-13 ask ("the giant list is not working": not knowing what is carried, scrolling to the bottom for what was crafted, not seeing what a thing can do): `pack` is done (`docs/plans/pack.md`, built 2026-12-13): stacks under ruled sections, `new` tags, each row's verbs, details beside a wider list.

## Relations
- builds_on [[gdd]]
- builds_on [[bible]]
- builds_on [[research]]
- relates_to [[Plans]]
- relates_to [[Decisions]]
- relates_to [[Glossary]]
- relates_to [[0020-windowed-frontend-egui]]
