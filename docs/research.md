---
title: research
type: note
permalink: roguelike/research
---

# Research notes

What [[roadmap]] stands on: an audit of the game as it was on 2026-11-15, and what other
roguelikes' makers say about fun, release and staying alive. Each section opens with what it holds.
Sourced claims carry their URL; a claim marked *(unconfirmed)* came from a search snippet or a
secondary site and must be re-read before money or a date depends on it.

## Audit: what is built

Counts taken from `data/` and the code on 2026-11-15, after 7 weeks and 28 finished plans.

| Thing | Count | Note |
| --- | --- | --- |
| Code | ~45k lines of Rust, 740 tests | game 35k, front 4.8k, gui 2.7k, bench 2.4k |
| Dungeons | 2 (Caves 9 floors, Castle 12) | the same goblin roster in both; no bottom reward, no guardian, no vault |
| Hostile creatures | 10 | 6 goblin-kin and rats, plus one native per phase |
| AI tactics | ~7 | chase, sleep, roam, skirmish, morale, quarry, one telegraphed swing |
| Finds | pool of 19 | 6 weapons, 7 worn, 3 thrown, 6 materials, 6 books, 1 scroll; nothing rare, nothing one-use |
| Spells / techniques / abilities | 7 / 12 / 1 | `ChainLightning` is given by nothing |
| Styles / proficiencies / discoveries | 3 / 2 / 7 | no advanced style |
| Skills | 44 | no social skills, no tongues; 3 of 7 life skills |
| Recipes / properties | 5 / 7 | |
| Origins / phases | 4 / 5 | the four leaning phases are one element and one rule each |
| Terrain | 11 tiles | Castle has only doors and rubble |
| Camp | one 30×8 room | a workbench, two entrances, three ruin slots; nobody lives there |
| Endings | none | `Ending` is `Died` or `Abandoned` |

Absent from the vision's list: endings, retiring, mentors, heirs, judgement, settlers, places,
factions (`side.rs` is the two-sides stand-in), situations, talking, recall, darkness, cooking,
scribing, alchemy, tinkering, the maker's mark, strange phases.

Absent from the product: sound, a help screen, a tutorial, options, key rebinding, a finished
tileset (six placeholder sprites), CI, packaging, a licence, a save migration path (an old version
is refused, not upgraded), a mod folder, localization.

## Audit: what the bench says

From `bench/report.md` on the same day.

- Floors are short: 41–130 keypresses against a target of 150–300.
- Early lives are too lethal: the duelist reaches floor 3 in 10% of runs (target 60–90%).
- Nobody reaches a bottom: the best build reaches floor 6 in 7 of 20 runs.
- Melee dominates: arcanist, pyromancer, fletcher, wanderer and the level-10 archer are each worse
  than a melee build at everything (15 dominated rows).
- Hedge mage reaches Magic 15 after ~126 floors; the martial skills take 30–36.

## Why it is lackluster

Six causes, in the order they hurt.

1. **Nothing to reach.** A life ends only by dying. No bottom is worth arriving at.
2. **Finds are flat.** Nothing found changes what the character is, and nothing is saved for a bad
   moment, so a floor holds no "oh yes" and no narrow escape.
3. **Every floor is the same floor.** Two dungeons share one roster; the Castle has no terrain;
   a phase swaps an element.
4. **Most builds are traps.** Magic and bows lose to melee everywhere the bench looks.
5. **The world is empty of people.** No one to meet, spare, pay, anger or come home to.
6. **It is silent and unexplained.** No sound, placeholder art, no help, no first-life guidance.

The systems that make this game unlike others (lineage, judgement, factions) are the unbuilt ones.
The ones built are a good tactical base with too little on it.

## Design lessons

What makers of long-lived roguelikes say, each with its source.

- **Ban no-brainers.** A strictly better option is wasted design; no clear-cut best items; no
  low-risk, slow, rewarding loop, because players will bore themselves if it is optimal. Handmade
  vaults give a safety-or-greed choice that generators can't. — DCSS manual, "Philosophy",
  https://mitjafelicijan.com/assets/notes/dcss_manual.pdf
- **Found things are the character.** Brogue's advancement is items, not classes; reward rooms
  offer one of several; terrain players can predict (dry grass burns) lets them plan and watch the
  plan play out. — Brian Walker, Roguelike Celebration 2016,
  https://www.youtube.com/watch?v=PdCQ56UxVVE and https://www.youtube.com/watch?v=Uo9-IcHhq_w
- **Hook every feature into the rest; let UI cost veto a feature.** A few simple interactions
  driving many behaviours beat many features. Immediate feedback is how players build mastery.
  — Josh Ge, https://www.gridsagegames.com/blog/2022/05/kyzratis-game-design-philosophy and
  https://www.gridsagegames.com/blog/2025/08/designing-for-mastery-in-roguelikes-w-roguelike-radio
- **Never show raw history; make it change the world.** Qud generates five sultans and shows them
  only through shrines, murals and relics; a journal orders the fragments; a sultan's places become
  real sites. Scoped small on purpose. — Grinblat and Bucklew,
  https://www.pcgworkshop.com/archive/grinblat2017subverting.pdf and
  https://www.youtube.com/watch?v=ClGAApZYIvI
- **Events targeted by condition, fired once, over a written spine.** Wildermyth's random events
  began to make sense once a cohesive plot stood under them; content is its makers' largest cost.
  — Nate Austin, https://www.youtube.com/watch?v=A5BGDbLFRrE
- **Legacy must reward living and choosing, never dying.** Wildermyth players killed their own
  heroes for a reward tied to injury. — https://austinkucera.com/blog/Wildermyth-Legacy.html
- **Between-lives growth is the "one more" pull, and it is contentious.** — Rogue Legacy
  postmortem, GDC 2014, https://www.youtube.com/watch?v=apfNODay1_s
- **Death should move the story.** — Greg Kasavin on Hades,
  https://www.gamedeveloper.com/design/how-supergiant-weaves-narrative-rewards-into-i-hades-i-cycle-of-perpetual-death
- **Challenge modes are cheap replay.** A pool of small rule changes combined at the start; shared
  as a daily seed they give players one thing to talk about. — Josh Ge,
  https://www.gridsagegames.com/blog/2019/05/special-game-modes-roguelike-context
- **The base game in the mod format.** CDDA's content is the JSON its mods use; mods break when
  the core moves, so its makers prefer content upstream. — https://docs.cataclysmdda.org/MODDING.html

## Release facts

Checked on 2026-11-15; re-check each before acting on it.

- **Steam Direct**: $100 per game, returned after $1,000 of revenue; 21 days from paying to
  releasing; the store page up at least 2 weeks before release; Valve keeps 30%.
  — https://partner.steamgames.com/steamdirect
- **Next Fest**: three a year (February, June, October); the next is 2027-02-22. A game enters
  once, ever. The demo is due about 5 weeks ahead for the press preview.
  — https://nextwishlist.com/guides/steam-next-fest
- **What a fest gives** *(unconfirmed, a survey of 182 developers)*: a median of +806 wishlists;
  +322 for games entering under 1,000 and about +1,000 for games entering with 1,000–9,999;
  wishlists going in predict wishlists gained (r = 0.83); a demo out months earlier earned about
  2.5× one released for the fest. — https://ziva.sh/blogs/steam-next-fest-2026
- **Wishlists at launch** *(unconfirmed, secondary summaries of Chris Zukowski's 2026 figures)*:
  about 5k for a launch that earns up to $10k, 8k for $10k–250k, 50k for $250k–1M; about 12%
  convert on day one. — https://www.steampageanalyzer.com/blog/how-many-wishlists-before-launch
- **Steam Deck Verified** needs a controller by default, glyphs, 1280×800 and text of at least 9 px
  there (12 recommended). A terminal look risks "Playable" only.
  — https://partner.steamgames.com/doc/steamdeck/compat
- **AI disclosure**: since 2026-01-16 the survey asks about AI-made content that "ships with your
  game, and is consumed by players", store assets included; tools used behind the scenes are "not
  the focus". Whether agent-written code counts is not stated anywhere found: read the live survey.
  Players have punished disclosed AI content *(unconfirmed reports)*. —
  https://www.pcgamer.com/software/ai/steam-updates-ai-disclosure-form-to-specify-that-its-focused-on-ai-generated-content-that-is-consumed-by-players-not-efficiency-tools-used-behind-the-scenes
- **Precedents**: Caves of Qud, Early Access 2015-07 to 1.0 2024-12, $29.99, a patch every Friday,
  1.0 only once the main quest ended. Cogmind, Early Access since 2017, $19.99, sold direct first.
  Path of Achra, Early Access 2023-05 to 1.0 2024-05. Both recent ones carry the "Traditional
  Roguelike" tag beside "Roguelike". — https://store.steampowered.com/app/333640/Caves_of_Qud,
  https://www.gridsagegames.com/blog/2017/01/pricing-roguelike,
  https://store.steampowered.com/app/2128270/Path_of_Achra
- **itch.io**: the seller sets the cut (default 10%); any price is pay-what-you-want above a
  minimum, which may be zero. — https://itch.io/docs/general/about
- **Building and shipping Rust**: `cargo-dist` 0.34 writes the GitHub Actions release matrix;
  `steamworks` 0.13 wraps the Steam SDK, Workshop included, and needs Steam's library beside the
  binary; Apple's programme is $99 a year and notarization needs its API key (`rcodesign` signs
  from any host); `sentry` 0.49 reports native crashes; eframe has Android and web targets;
  `DeterminateSystems/determinate-nix-action` is the maintained Nix installer for CI.
  — https://github.com/axodotdev/cargo-dist/releases, https://docs.rs/steamworks,
  https://developer.apple.com/programs/whats-included,
  https://sentry.io/changelog/rust-sdk-0493-native-crash-reporting-minidumps
- **Roguelike Celebration** is each October, online; its call for talks closed in July in 2026.
  — https://www.roguelike.club/event2026.html
- **Burnout**: a solo maker answering every request full-time for three years, then collapse.
  — https://www.pcgamer.com/games/survival-crafting/please-give-novus-one-more-chance-an-11-year-old-early-access-survival-game-just-got-its-first-update-since-2018

## Not found

Looked for and not confirmed: what Patreon or sponsorship pays roguelike makers; what opening the
source does to sales; how much r/roguelikes, r/roguelikedev and video makers bring; telemetry and
GDPR norms; AppImage or Flatpak practice; localization costs; paid expansions after 1.0 beyond
Qud's one example; Qud's own account of its endgame.

## Relations
- relates_to [[roadmap]]
- relates_to [[vision]]
