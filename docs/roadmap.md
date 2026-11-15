---
title: roadmap
type: note
permalink: roguelike/roadmap
---

# Roadmap

The order of everything from 2026-11-15 to a stable edition (1.0) and after: what is built when,
what proves it, and when the game meets people. [[vision]] says what the game is; this says in what
order and to what bar. The evidence behind it is in [[research]]. Each section opens with what it
holds, so `scripts/doc.sh docs/roadmap.md` is the way in.

How to use it: the current edition's **Plans** list is the queue. A job takes the next plan on it,
designs it, and builds its slices. An edition ends at its **Gate**, not at a date. When a plan and
this document disagree, the owner says which one moves, as with the vision.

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

1. **Inside out.** The vision's three loops close in order: the dive, then the life, then the
   lineage. "Everything else stands on dives being fun in themselves": no lineage system is built
   on a dive that is dull.
2. **Every edition closes a loop and is given to players.** An edition is a thing someone outside
   can play and answer one question about, never a pile of systems.
3. **Width follows depth.** One dungeon made excellent before a third is added. A new kind of
   thing still earns its place by the vision's tests (a creature asks a question, a system reaches
   into the others); the content floors below only say how many must pass them.

## Where it stands

A summary of [[research]] (its two audit sections have the counts).

Built and sound: the simulation and its invariants, fights with terrain and telegraphs, skills by
use, discovery, three styles, spells and techniques, phases as element leans, crafting from
materials, dives with way-landings, a legacy of ruins and memoirs, a legible gui, a balance bench
with a floor bot, and agent tooling that lets all of it be checked without a human.

Missing, in the order it hurts: a reason to reach the bottom; finds that matter; floors that
differ; builds other than melee that work; anyone to meet; sound, art and a first hour that
explains itself. And every system that makes the bet above true.

## Editions

Six editions to stable. Dates are estimates from the pace so far (28 plans in 7 weeks) slowed for
content, art and playtests, which agents speed up less than code; the gates are what bind.

| Edition | Name | Closes | Who plays it | Estimate |
| --- | --- | --- | --- | --- |
| 0.1 | A dive worth taking | the dive | friends, r/roguelikedev; free on itch | Feb 2027 |
| 0.2 | A life with an end | the life | itch alpha; Steam page goes up | Apr 2027 |
| 0.3 | A world with sides | (widens the dive) | public demo | Jul 2027 |
| 0.4 | A lineage remembered | the lineage | Next Fest, then Early Access | Nov 2027 |
| 0.5 | The turning world | the game (true ending) | Early Access, fortnightly | mid 2028 |
| 1.0 | Stable | nothing new: the promise | everyone | late 2028 |

Factions come before judgement on purpose. Judgement reads deeds through beliefs; without
factions, truces and creatures that are not hostile there are few deeds worth judging, and a
judgement system built first would be tuned on thin input. Retiring and the mentor still arrive
in 0.2, so the lineage has its first reward early.

### 0.1 — A dive worth taking

One dive is fun for its own sake, in every origin, for someone who has never seen the game.

**Plans**, in order:

1. `fair-builds` — no dominated build. Use the bench's dominated flag as the test: magic and bows
   get answers melee lacks (range that matters, areas, control) until the flag is empty, and
   `ChainLightning` and anything else no content gives is given or cut. First because every later
   number is tuned against these.
2. `finds` — things found change the dive. Three kinds: **tools** used once for a bad moment
   (smoke, a fire flask, caltrops, a rope down a chasm; never plain healing, which would undo the
   rest budget), **signature finds** that change how a build plays (a staff, a charm, a weapon with
   a property, rolled by the crafting rules over materials so one rule gives many), and a
   **cache**: a room offering one of three, the dive's visible "which character am I" choice.
   Every find shows what it does; nothing is identified by use. Knowing is lore's job, which
   already carries across a lineage.
3. `dungeon-identity` — the Caves and the Castle stop sharing a roster. The Castle gets the
   restless dead and its own terrain (darkness as a trade, the vision's last unbuilt fight piece;
   portcullises, arrow slits); the Caves keep goblins and gain beasts. Six to eight new creatures,
   each with its question and its bench scenario.
4. `vaults` — handmade set pieces placed by the generators: a safety-or-greed room, a guarded
   cache, a sleeping war party round something worth having. Data, like encounters.
5. `terrain-reactions` — elements meet terrain in ways a player can predict: water carries
   lightning and freezes to a floor in the Rime, mud holds, fire spreads and leaves ash. Each phase
   then changes what the ground lets you do, which makes a phase more than a damage type.
6. `bottoms` — every dungeon's bottom has a guardian and something to bring home, different by
   phase. This is the first thing in the game worth reaching. The phase chooser names the
   guardian, so the dive is planned against it.
7. `longer-floors` — floors reach the 150–300 action target and early lives the survival target,
   by size, vaults and encounter density rather than by more HP.
8. `first-hour` — a help screen, key hints in the status line, and a first life that is guided by
   the world and not by pop-ups: the Stillness is already "where the game loop is learned", so the
   first dive is fixed to it and to the Caves, and other phases and the Castle open on coming home.
   Hints are log lines shown once, when the thing they explain first happens; never a window.
9. `sound` — the first audio: a small set of sounds keyed to events the gui already animates, and
   one ambience per dungeon. Sound is information before it is atmosphere: one sound per kind of
   event, and what happens out of sight is heard. Needs an audio crate (justify it in the plan;
   `kira` or `rodio`).

**Gate**

- Bench: no dominated build; floors and early survival on target; at least one build reaches each
  bottom in 20 runs; every creature's scenario passes naive-loses, answer-wins.
- Five people who have not seen the game play a first life unaided. Asked "what would you do
  differently next time?", at least four name a choice of their own (a find, a fight, a route),
  not a confusion.
- You want to play another dive after finishing one. If not, the edition is not done. The
  nearest game to the bet, Unexplored 2, had a praised legacy over a dive reviewers did not enjoy
  ([[research]], Lineage precedents); no later edition repairs this one.

### 0.2 — A life with an end

A life has an arc and a way to end other than dying, and the next life starts in a camp that the
last one changed.

**Plans**:

1. `endings` — the first ending, and the language of conditions endings are written in (the
   vision's "one language of conditions", built here because endings need it first and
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
   vision's life targets stop being design-review only.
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

- Bench: the vision's "not every fight is mandatory" is measured: a build that talks or goes
  round finishes a floor with more rest budget and less loot than one that fights.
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
- Every system in the vision's legibility table has its place on screen and its shot.
- The three loops close. This is the Early Access edition.

### 0.5 — The turning world

The game can be finished.

**Plans**: `phase-turning` (how a phase is reached, the vision's largest open question, behind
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
  pacing target in the vision is on target or its row has been deliberately moved.
- **Legible**: every system has its place and its shot; a first life needs no wiki.
- **Durable**: saves and lineages from every 0.x and 1.x edition load. A replay recorded on 1.0
  plays back identically on every 1.0.x.
- **Solid**: a week of soak (below) without a crash or a determinism break; the crash-free rate in
  Early Access above 99.5% of sessions.
- **Open to change**: the mod folder and its documented format; options, rebinding, a controller.
- **Content floors** (first draft, like the vision's pacing targets; a moved floor is a decision):

  | Thing | Now | 0.1 | 1.0 |
  | --- | --- | --- | --- |
  | Dungeons | 2 | 2 | 4 |
  | Factions below | 1 | 2 | 6 |
  | Creatures, each with a question | 10 | 18 | 45 |
  | Phases | 5 | 5 | 8 |
  | Origins (base; heirs beside them) | 4 | 4 | 8 |
  | Styles (advanced among them) | 3 (0) | 3 (0) | 20 (6) |
  | Discoveries | 7 | 12 | 60 |
  | Tools and signature finds | 1 | 20 | 80 |
  | Vaults and situations | 0 | 12 | 60 |
  | Recipes (rules; authored) | 5 | 8 | 15; 30 |
  | Creeds and settler roles | 0 | 0 | 5; 8 |

## Tracks

Work that runs across editions and is easy to drop when a system plan is more interesting. Each
edition takes the listed step of each track; a track's step is part of that edition's gate.

### Feel

| Edition | Step |
| --- | --- |
| 0.1 | Sound for every animated event; a help screen; the log groups and colours what matters |
| 0.2 | Options; a title and death screen with some ceremony; the camp reads as a place |
| 0.3 | A finished tileset (commissioned, see Decisions) beside the glyph mode; lighting that makes darkness a look as well as a rule; music |
| 0.4 | The lineage has screens worth looking at: the Fallen list, "Since Ana's time…", a family line |
| 0.5 | Controller and Steam Deck layout; text at 12 px on 1280×800 |
| 1.0 | A pass over every screen by someone who draws |

Josh Ge's rule applies to every plan: if a system's place on screen can't be made simple, the
system is cut down until it can. His rule for animation applies too: its length follows what the
event matters (a fifth of a second for a weak hit, up to a second and a half for the rare big
one), and a batch never holds input for more than a second. Check gui work against ADR 0020's triggers for the bevy_egui move
as the effects grow.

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
   vault, a find, a situation, so content at the floors above is `Slice` work and not design work.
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
| Steam page, with a trailer | 0.2 | a name, a capsule, the tileset in progress; wishlists compound, so as early as it looks right |
| Public demo: one origin's first life to the first ending | 0.3 | months before the fest (nine of the ten best fest results in February 2026 had a demo out a month or more before) |
| A talk at Roguelike Celebration (October 2027) | call closes about July 2027 | a subject only this game has: the balance bench, or lineage as generated history |
| Steam Next Fest, October 2027 | 0.3–0.4 | at least 2,000 wishlists going in (the median fest adds about 1,000 to a game with 1,000–9,999, and 300 to one with fewer); under that, wait for February 2028. One entry, ever |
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

- **Money out**: Steam $100; Apple $99 a year; a tileset and sound (the only large cost, a few
  thousand dollars, at 0.3); a domain. Nothing else is needed before Early Access.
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

- **1.x: a phase revealed per release.** The vision already says of phases that "more are revealed
  as time goes on". Make that the release model: each free update reveals one phase, with its
  natives, finds, bottoms and what it leans, announced in the world's own terms. Three or four a
  year. It is the game's own fiction as a content calendar, and each one is a reason to return.
- **Expansions, paid**: a dungeon with its factions and a creed, sized like 0.3's `third-dungeon`.
  Only if 1.0 sold enough to say people want one. Each ships with a free update to the base
  game, as Qud's does, and is built in the mod format, as Tales of Maj'Eyal's are.
- **Platforms**: Steam Deck Verified, then Android through the seam the vision describes, as its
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
| A name | pick before the first devlog post; nothing public can start without it | now |
| Commercial or free | premium on Steam and itch; the alpha free on itch until the Steam page | 0.1 |
| A licence for the repository | all rights reserved while private; decide on opening at 1.0 | 0.1 |
| Art | commission one tileset from a pixel artist; keep glyphs as a full mode | 0.2 |
| Who writes the game's words | the owner, at least a rewrite pass, before Early Access | 0.4 |
| The first ending | bring home what lies at a dungeon's bottom | `endings` |
| Deeds with moral weight first | breaking a truce, killing the unthreatening, robbing a grave | `deeds` |
| How a phase is reached | open; designed in `phase-turning`, nothing earlier assumes it | 0.5 |
| Easier modes (Qud offers one without permadeath) | no: the origin is the difficulty choice, per the vision | — |

## Next

The first three jobs.

1. CI, as the Automation track describes (a tool plan, exempt from connections).
2. `fair-builds`.
3. `finds`.

## Relations
- builds_on [[vision]]
- builds_on [[research]]
- relates_to [[Plans]]
- relates_to [[Decisions]]
- relates_to [[Glossary]]
- relates_to [[0020-windowed-frontend-egui]]
