---
title: research
type: note
permalink: roguelike/research
---

# Research notes

What [[roadmap]] stands on: an audit of the game as it was on 2026-11-15 (historical: its counts are that day's; the GDD's Now lines are current), and what other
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
| Skills | 44 (45 now) | no social skills, no tongues; 3 of 7 life skills |
| Recipes / properties | 5 / 7 | |
| Origins / phases | 4 / 5 | the four leaning phases are one element and one rule each |
| Terrain | 11 tiles | Castle has only doors and rubble |
| Camp | one 30×8 room | a workbench, two entrances, three ruin slots; nobody lives there |
| Endings | none | `Ending` is `Died` or `Abandoned` |

Absent from the GDD's list: endings, retiring, mentors, heirs, judgement, settlers, places,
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
- **Next Fest**: three a year (February, June, October); the next are 2027-02-22 to 03-01 and
  2027-06-14 to 06-21. A game enters once, ever. The demo is due about 5 weeks ahead for the
  press preview. — https://partner.steamgames.com/doc/marketing/upcoming_events,
  https://nextwishlist.com/guides/steam-next-fest
- **What a fest gives** (Chris Zukowski's survey of the February 2026 fest): wishlists gained were
  382 at the 30th percentile, 806 at the median, 1,839 at the 70th. By wishlists going in, the
  median gain is 322 (under 1,000), 1,006 (1,000–9,999), 5,215 (10,000–99,999). Of the ten games
  that gained 15,000 or more, nine had a demo out a month or more before; demos out early "did
  much better". The "2.5×" some sites quote is not on his pages. —
  https://howtomarketagame.com/2026/04/13/making-sense-of-the-february-2026-steam-next-fest/ and
  https://howtomarketagame.com/2025/03/26/benchmarks-how-many-wishlists-can-i-get-from-steam-next-fest
- **Wishlists at launch** (Zukowski, updated June 2026): 5,000 / 8,000 / 50,000 / 90,000 are the
  low ends of the ranges that place a game in the top 250 / 100 / 50 / 10 of Steam's calendar of
  upcoming games; they are not earnings promises. Popular Upcoming's bar rose in June 2026: a
  one-day sample of games on it had 8,470 wishlists at the 30th percentile and 13,270 at the
  median, though some were under 7,000. Wishlists convert to first-week sales at about 15% for
  launches under 5,000 wishlists and 20% for 5,000–39,999 (a 2020 study). —
  https://howtomarketagame.com/benchmarks and
  https://howtomarketagame.com/2022/09/26/how-many-wishlists-should-i-have-when-i-launch-my-game
- **What the genre earns**: Cogmind grossed $62k in its first year on sale (2015–16); its maker
  estimated comparable traditional roguelikes at 20–25k players each (2017). Shattered Pixel
  Dungeon, open source and a full-time job, reports about 150k sales and 5 million downloads over
  ten years. Dwarf Fortress is the outlier ($7.2M in its first Steam month). —
  https://www.gamedeveloper.com/business/cogmind-year-1-sales-and-dev-time-data-ea-,
  https://www.gridsagegames.com/blog/2017/01/pricing-roguelike,
  https://shatteredpixel.com/blog/ten-years-of-shattered-pixel-dungeon.html
- **What patrons give**: Cogmind's Patreon shows 617 members and $781 a month, and its maker
  credits it with sustaining development as sales fell; Tales of Maj'Eyal's donations average
  about €876 a month; a CDDA developer's GitHub Sponsors page has 3 sponsors. — 
  https://www.patreon.com/kyzrati, https://te4.org, https://github.com/sponsors/KorGgenT
- **Open source and selling**: Shattered Pixel Dungeon (GPLv3), KeeperRL (GPL, with a free
  build without graphics) and Barony (source GPL, assets proprietary) are all sold on Steam. No
  maker's statement on what opening the source did to sales was found. —
  https://keeperrl.com, https://github.com/turningwheel/barony
- **Steam Deck Verified** needs a controller by default, glyphs, 1280×800 and text of at least 9 px
  there (12 recommended). A terminal look risks "Playable" only.
  — https://partner.steamgames.com/doc/steamdeck/compat
- **AI disclosure, the rule**: Steam's content survey says "Efficiency gains through the use of
  these tools is not the focus of this section. Instead, it is concerned with the use of AI in
  creating content that ships with your game, and is consumed by players. This includes content
  such as artwork, sound, narrative, localization, etc." Pre-generated content is "any kind of
  content that ships with your game and is consumed by players that is created with the help of
  AI tools during development". So text an agent wrote in `data/` or `front` is covered; code is
  not named and falls outside the stated scope, though the page never says so outright.
  — https://partner.steamgames.com/doc/gettingstarted/contentsurvey
- **AI disclosure, the reaction**: the rule is not what players apply. On 2026-11-10 Big Walk was
  review-bombed (3 negative reviews one day, 366 the next) after its makers said an LLM had
  touched "well under 0.1%" of its code, about ten lines, which Steam did not require them to
  disclose. One observational study found games disclosing AI had 53% fewer reviews a month after
  release than similar games, cause unknown. —
  https://arstechnica.com/gaming/2026/11/big-walk-used-ai-to-fix-a-bug-now-the-indie-gaming-world-is-having-a-reckoning,
  https://www.dexerto.com/gaming/big-walk-review-bombed-after-house-house-admits-ai-touched-well-under-0-1-of-code-3427480,
  https://www.game-oracle.com/blog/ai-part2
- **Precedents**: Caves of Qud, Early Access 2015-07 to 1.0 2024-12, $29.99, a patch every Friday,
  1.0 only once the main quest ended. Cogmind, Early Access since 2017, $19.99, sold direct first.
  Path of Achra, Early Access 2023-05 to 1.0 2024-05. Both recent ones carry the "Traditional
  Roguelike" tag beside "Roguelike". — https://store.steampowered.com/app/333640/Caves_of_Qud,
  https://www.gridsagegames.com/blog/2017/01/pricing-roguelike,
  https://store.steampowered.com/app/2128270/Path_of_Achra
- **itch.io**: the seller sets the cut (default 10%); any price is pay-what-you-want above a
  minimum, which may be zero. — https://itch.io/docs/general/about
- **After 1.0, what others did**: Caves of Qud shipped a small paid DLC with 1.0 and in October
  2026 put a paid expansion (Diaspora) into Early Access, saying expansions come paired with free
  updates to the base game. Tales of Maj'Eyal sold three expansions (2014, 2016, 2018), each
  built as an addon in the format mods use. Shattered Pixel Dungeon updates free about every three
  months. — https://www.gamedeveloper.com/pc/caves-of-qud-diaspora-breaks-new-ground-by-being-the-first-early-access-dlc-release-on-steam,
  https://en.wikipedia.org/wiki/Tales_of_Maj%27Eyal
- **Roguelike Celebration** is each October, online; its call for talks closed in July in 2026.
  — https://www.roguelike.club/event2026.html
- **Burnout**: a solo maker answering every request full-time for three years, then collapse.
  — https://www.pcgamer.com/games/survival-crafting/please-give-novus-one-more-chance-an-11-year-old-early-access-survival-game-just-got-its-first-update-since-2018

## Engineering facts

What shipping and supporting a Rust desktop game takes, each with the option this project should
take. Checked on 2026-11-15.

- **Releases**: `cargo-dist` 0.34 writes the GitHub Actions release matrix.
  — https://github.com/axodotdev/cargo-dist/releases
- **macOS**: Apple's programme is $99 a year; notarization needs its API key; `rcodesign` signs
  from any host. — https://developer.apple.com/programs/whats-included
- **Windows**: Azure Artifact Signing is $9.99 a month, but individuals qualify only in the US
  and Canada, and organizations in the US, Canada, EU and UK. SmartScreen trust builds over
  releases signed with one identity; nothing buys it at once. Take: ship unsigned on itch and
  Steam at first (both launchers start the game themselves), sign when a direct download matters.
  — https://learn.microsoft.com/en-us/windows/apps/package-and-deploy/code-signing-options
- **Linux**: Valve says new native games should target Steam Linux Runtime 4.0. A binary built by
  Nix points into `/nix/store` and will not run elsewhere without patching. Take: the release
  binary is built by plain cargo in CI (inside Valve's SDK container for Steam), not by the flake;
  a tarball for itch. — https://github.com/ValveSoftware/steam-runtime,
  https://github.com/nix-community/nix-bundle/pull/76
- **Steam from Rust**: `steamworks` 0.13 (SDK 1.64) covers achievements and Workshop and needs
  Steam's library beside the binary. No egui game on Steam was found to copy from. Take: cloud
  saves through Steam's Auto-Cloud, which needs no code. — https://docs.rs/steamworks
- **Shots in CI**: Linux runners have Mesa's software Vulkan (lavapipe); `egui_kittest` documents
  that CI can render different pixels and offers a threshold as the last resort. Take: references
  rendered on one platform only, the CI one, or shots stay a local check.
  — https://docs.rs/egui_kittest, https://github.com/gfx-rs/wgpu/issues/3622
- **Nix in CI**: `DeterminateSystems/determinate-nix-action` is the maintained installer; the
  free Magic Nix Cache ended and came back with FlakeHub Cache recommended; Cachix is free only
  for open source. Take: the plain Actions cache until it hurts.
  — https://determinate.systems/blog/bringing-back-magic-nix-cache-action
- **Replays**: Factorio's desync report is both saves and a log; Cogmind derives every seed from
  one world seed, and its seeded maps once diverged because player actions leaked into
  generation. This game's per-subsystem streams already prevent that; `egui_kittest` warns
  against relying on NaN or denormal floats across machines, which is the remaining risk for a
  replay shared between platforms. Take: a replay is seed, inputs and the version; CI plays a
  library of them on every commit. — https://wiki.factorio.com/Desynchronization,
  https://www.gridsagegames.com/blog/2018/11/debugging-mapgen-seed-divergence
- **Saves**: the usual Rust pattern is a version tag and one type per old version, each
  converting to the next. Qud promised save compatibility only between large feature arcs.
  Take: a hand-written chain over RON, no crate; promise the lineage file always, a character
  save within an edition.
  — https://users.rust-lang.org/t/tools-for-supporting-version-migration-of-serialization-format/76292
- **Crash reports**: an IP address is personal data, and reading from a player's device needs
  consent unless strictly necessary. Sentry's free plan is 5k errors a month; GlitchTip speaks the
  same protocol, hosts in the EU, and is free to 1k events. Take: opt-in, off by default, the
  `sentry` crate pointed at GlitchTip. — https://sentry.io/pricing, https://glitchtip.com/pricing
- **Android and web**: eframe builds for both, but Android text input is poor (`NativeActivity`
  will never have full keyboard support; `GameActivity` has input bugs). On the web, using glow in
  place of wgpu shrinks the download. Take: no Android before 2.0; a web demo is worth one
  afternoon's trial at 0.3. — https://github.com/rust-mobile/android-activity/issues/44,
  https://docs.rs/eframe
- **Localization**: Simplified Chinese costs about $0.10–0.15 a word and was 22–31% of Steam
  users in autumn 2026 against English at 39%; `fluent-rs` is alive but slow. Take: nothing
  before 1.0 except keeping player-facing text out of `game`'s logic.
  — https://allcorrectgames.com/insights/localization-pricing,
  https://store.steampowered.com/hwsurvey/Steam-Hardware-Software-Survey-Welcome-to-Steam
- **Audio**: `kira` 0.12 (mixer tracks, tweens, made for games) and `rodio` 0.22 (simpler,
  twenty times the downloads) are both maintained. Take: decide in the `sound` plan from their
  docs. — https://arewegameyet.rs/ecosystem/audio

## Design lessons, second pass

What the plans of 0.1 and 0.2 should read before they are written.

- **Finds are a choice, not a drop.** Brogue's vaults offer one of several items behind a task;
  its "bosses" are four kinds of key-holder, and the structure is keys, vaults and allies.
  — `https://brogue.wiki/wiki/Boss_monster`
- **Unknown items need four things to be worth having**: bad items exist, bad items are useful
  somewhere, variety is high enough that it isn't solved early, and the game is hard enough to
  force using unknowns in desperation. DCSS and Brogue have both cut identification back release
  after release. For this game: finds have fixed, shown properties (pillar 7); lore, which already
  carries across a lineage, is where knowing lives. —
  https://www.goldenkronehotel.com/wp/2017/06/25/things-i-hate-about-roguelikes-part-2-identification,
  https://crawl.chaosforge.org/Identification
- **A guardian shown in advance is a planning problem.** Slay the Spire shows each act's boss on
  the map; DCSS puts a rune at each branch's hand-made end. For this game: the phase chooser names
  what waits at the bottom, so the rest budget is spent with it in mind.
  — https://slaythespire.wiki.gg/wiki/Bosses *(unconfirmed, snippet)*
- **Numbers lie without context.** Slay the Spire's makers logged every game; one card looked
  dominant in winning decks for reasons that were not strength, and two heavy testers skewed the
  averages. For this game: a dominated or dominant flag in the bench starts a question; the
  bench's bots are its "two heavy testers", so builds are judged by more than one bot.
  — Anthony Giovannetti, GDC 2019, https://www.youtube.com/watch?v=7rqfbvnO_H0
- **Teach one thing at a time, in the log, once.** Cogmind's tutorial is a fixed map where things
  appear in order; its hints are shown once, triggered by context, in the log and never in a
  window. DCSS found a long tutorial dull and a normal game with hints better. Qud added "a
  little tutorial" only at 1.0. —
  https://www.gridsagegames.com/blog/2016/07/tutorials-help
- **Sound replaces log lines and reports what is out of sight.** Cogmind has 80–100 interface
  sounds and 400+ for combat; instant animation makes event sound chaotic, which is why many
  roguelikes are silent. For this game: one sound per kind of event, heard through walls where the
  GDD already says "You hear fighting to the east".
  — https://www.gridsagegames.com/blog/2014/04/sound-roguelikes
- **Animation length follows importance, with a ceiling.** Cogmind gives a weak shot 100–200 ms
  and an explosion up to 1.5 s, and caps a batch at a second however many things move.
  — https://www.gridsagegames.com/blog/2015/04/cogmind-roguelike
- **A telegraph must show target and kind together**, and that constraint cut designs from Into
  the Breach. — Matthew Davis, GDC 2019, https://www.youtube.com/watch?v=s_I07Iq_2XM
- **Reputation that is not one number**: in Qud each faction likes or dislikes you for whom you
  killed, whom you shared water with and what gossip you carry, and reputation is spent in the
  water ritual. — https://wiki.cavesofqud.com/wiki/Reputation
- **Named things passed down.** Massive Chalice's backers wanted named weapons handed from hero
  to hero, not anonymous relics, and its makers worked against breeding the best bloodline.
  NetHack's bones leave a named ghost and the dead character's things, and players meet their own.
  — https://www.gamedeveloper.com/design/multigenerational-mayhem-exploring-i-massive-chalice-i-s-bloodline-system,
  https://nethackwiki.com/wiki/Bones
- **Mods bring players.** Slay the Spire's makers "did everything we could to encourage modders"
  and credit one mod with renewed attention and sales; Tales of Maj'Eyal's paid expansions are
  addons in the mod format. —
  https://justingarydesign.substack.com/p/anthony-giovannetti-crafting-slay

## Lineage precedents

The games nearest the bet, and what went wrong in each. A claim marked *(snippet)* was not read
on its page.

- **Unexplored 2: The Wayfarer's Legacy** is the closest: when a hero dies, years pass, clans
  settle or are overrun, the Empire spreads, and a new character starts in the same world. A
  reviewer praised that it "cares less about inheritance and more about how history layers
  itself". It scored 69 on Metacritic and 59 from PC Gamer; the complaints were combat, bugs that
  ended long games, dense lore and a slow start, not the legacy. The legacy did not save a dive
  that was not fun. — https://www.rockpapershotgun.com/unexplored-2-the-wayfarers-legacy-review,
  https://en.wikipedia.org/wiki/Unexplored_2:_The_Wayfarer%27s_Legacy
- **Sunless Sea to Sunless Skies**: Failbetter's own account is that in Sea "death was too
  punishing". Skies passes on half the money and experience, the map as a floor, and some quests
  that stay done ("the High Wilderness remembers"). —
  https://www.failbettergames.com/news/sunless-sea-vs-sunless-skies-death-legacies-and-repetition
- **Rogue Legacy**: "The whole point of Rogue Legacy was you didn't have to grind… but a lot of
  people felt like grinding was mandatory." The sequel's answer was a trade-off on everything
  inherited; the hardest trait became the most picked. — https://www.siliconera.com/rogue-legacy-2-interview,
  https://www.nintendo.com/us/whatsnew/indie-world-interview-rogue-legacy-2-game-designer-teddy-lee-talks-about-the-newly-available-heir
- **Rift Wizard and Path of Achra** are replayed with nothing inherited at all: the build tools
  are all there from the first minute and a death costs little time. This is what a lineage game
  is compared with. — https://rogueliker.com/rift-wizard-3-announcement-interview,
  https://www.gamedatapodcast.com/p/ulfsire-path-of-achra-roguelike-godot
- **Dwarf Fortress**: Tarn Adams calls generated history "a record" that needs "post-processing
  or investigation to find any good moments"; its book-writing code had to keep only the hundred
  most important events *(snippet)*. —
  https://www.gamedeveloper.com/design/q-a-dissecting-the-development-of-i-dwarf-fortress-i-with-creator-tarn-adams
- **Shadow of Mordor's Nemesis system**: the game remembers what the player did and says so, death
  is framed as a reason for revenge, and the designers' rule was never to switch off what a player
  caused. ZombiU made the last survivor a zombie carrying your pack, which reviewers found tense
  because the pack mattered *(snippet)*; its port was faulted because people greeted the new
  survivor as the old one *(snippet)*. —
  https://www.gamedeveloper.com/design/designing-i-shadow-of-mordor-i-s-nemesis-system

Five ways a lineage system fails, and the roadmap's answer to each:

| Failure | Shown by | Answer |
| --- | --- | --- |
| The dive under it is not fun | Unexplored 2 | 0.1 comes first and its gate is a dive worth repeating with no lineage at all |
| The next life repeats the early game | Sunless Sea | inheritance is a floor (lore, the camp, a mentor), and the second life's first dive must differ from the first life's: a gate of 0.2 |
| Inheritance is a grind, or flattens the game | Rogue Legacy | a lineage gains options and knowledge, never flat power; `lineage-bot` reports whether the tenth life is easier than the first |
| History nobody finds | Dwarf Fortress | few remembered things, ranked: a life leaves at most a handful of remains, chosen by renown |
| The past is only commentary, or the world forgets who you are | ZombiU, Nemesis | every remain has a stake (something to take, lose or avenge), and everyone at camp knows the new character is not the old |

## Early growth

Asked on 2026-12-10, from the bench (starting builds die on floors 1–2 whatever the bot's tier;
Arcana 5 takes ~17 floors against 3–12): how other games make the first hours of growth fast and
felt, and what replaces practice (`p`). Four agents searched; many wikis refused them, so a claim
marked *(unverified)* is from memory and must be checked before a plan leans on it.

The owner's ruling: sparks (1) and scars (2) below are the direction, to be chewed on before a
plan; the guaranteed-gain floor was not taken. Rejected before the search: practice's numbers
tweaked, camp sparring with dolls, practice folded into rest, a flatter XP curve, front-loaded
novelty XP, a guaranteed early cache, earlier way-landings.

**Taken**

1. **Sparks** (SaGa's glimmer, *unverified*; Final Fantasy's Blue Mage): in a fight against
   something stronger, a use may *spark*: a technique, a principle or a level learned on the spot,
   seen as it happens; the further the foe is above the user, the likelier. Known failure: luck
   alone gives long dry spells, and its odds are opaque to players. —
   https://en.wikipedia.org/wiki/SaGa_(series), https://en.wikipedia.org/wiki/Blue_Mage
2. **Scars** (Kenshi, Wildermyth, Darkest Dungeon's virtues; the first two *unverified*):
   surviving a new kind of attack, or a near death, teaches the answer to it (a charge lived
   through teaches dodging); Wildermyth turns an injury into a lasting trait with an ability of
   its own. Known failure: Kenshi players get beaten on purpose to train. —
   https://en.wikipedia.org/wiki/Kenshi_(video_game), https://en.wikipedia.org/wiki/Darkest_Dungeon

**Against drilling**

- **Ultima Online**: gain per use of a trivial action bred macroing, answered with caps and gain
  curves; it also has a pity timer, a guaranteed +0.1 when no gain came in a window set by the
  skill's band, and accelerated gain up to 50% in training areas for new characters. —
  https://uo.com/wiki/ultima-online-wiki/gameplay/skill-gain/
- **DCSS** trains skills from a pool of kill XP the player points, not by use *(unverified:
  why use-training went)*; its automatic mode spreads XP thin. — https://crawl.chaosforge.org/Skill
- **Returnal**: an IGN review called raising weapon proficiency by use a forced grind. —
  https://en.wikipedia.org/wiki/Returnal
- **Final Fantasy II**: growth by use, farmed by hitting the party's own members *(unverified)*. —
  https://en.wikipedia.org/wiki/Final_Fantasy_II

**Other mechanisms found**

- **Caves of Qud**: a first visit to a village or historic site pays 250 × the zone's tier in XP;
  kills more than two tiers below give none; the water ritual spends a faction's reputation on a
  skill its teacher knows. — https://wiki.cavesofqud.com/wiki/Experience,
  https://wiki.cavesofqud.com/wiki/Skills
- **Sil-Q**: XP for first sightings, first kills and first uses, little for repeats *(unverified)*.
- **Brogue**: no XP; enchantment and potions placed on a schedule that corrects for what has been
  found *(unverified)*.
- **Skyrim**: trainers sell up to 5 levels per character level, never past 90, priced by the
  skill's level. — https://en.uesp.net/wiki/Skyrim:Trainers
- **Project Zomboid**: a skill book multiplies later XP in its level band instead of granting any
  *(unverified)*; the nearest precedent to the GDD's rule that a predecessor's lesson quickens.
- **Dwarf Fortress**: unused skills rust and lose levels, but rust comes off fast with use. —
  https://dwarffortresswiki.org/index.php/Skill
- **Oblivion**: a world that scales with the player's level cancels growth the sheet shows. —
  https://en.wikipedia.org/wiki/The_Elder_Scrolls_IV:_Oblivion
- **Hades, Slay the Spire, Rogue Legacy**: a chosen identity in a run's first minute (a boon of
  three, Neow's blessing, an heir of three); Hades' God Mode adds resistance after each death. —
  https://en.wikipedia.org/wiki/Hades_(video_game), https://en.wikipedia.org/wiki/Slay_the_Spire,
  https://en.wikipedia.org/wiki/Rogue_Legacy
- **Into the Breach**: every enemy's intent shown, so a loss is the player's own. —
  https://en.wikipedia.org/wiki/Into_the_Breach

The owner's rulings on sparks and scars are now rules in the GDD (Sparks, Tempering); floor tuning
(`longer-floors` slice 6) is not a prerequisite for them.

## Not found

Looked for in two passes and not confirmed: anything Unexplored 2's maker said afterwards about
its legacy, or its sales; what opening the source does to sales; how much
r/roguelikes (about 100k members), r/roguelikedev and video makers bring a new traditional
roguelike; sales figures for Rift Wizard, Path of Achra or Jupiter Hell; Steam's own rules on
what a game may collect; Brogue's colour and lighting in its maker's words; Qud's account of
designing its ending. None of these blocks an edition before 0.3; the channel question is
answered by the project's own devlog numbers sooner than by a search.

## Relations
- relates_to [[roadmap]]
- relates_to [[gdd]]
