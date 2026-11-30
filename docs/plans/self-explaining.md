---
permalink: roguelike/plans/self-explaining
title: self-explaining
type: plan
status: open
open_slices: 4
---

# Plan: self-explaining — growth that says what it does, and writing that is never dead
Summary: Every skill, proficiency, style and principle carries an explanation from `data/explanations.ron` (checked at load), shown in the Skills and Styles tabs; a style shows what it follows and whether what is in hand meets it right now, and why not; and every piece of writing has something left to do once read: a lesson book, journal or memoir is taken apart for vellum, and a ruined page holds one passage and crumbles when read.
Read first: `docs/gdd.md` (Rules every system shares, What earns a place, Growth, Crafting, Legacy), ADR 0017, ADR 0018, ADR 0019, `docs/plans/growth-felt.md` (thoughts: the load-time check this copies), `docs/plans/salvage.md`, `docs/plans/legacy.md`, `game/CLAUDE.md` (`style.rs`, `training.rs`, `legacy.rs`, `hint.rs`, the one-concern rule), `front/CLAUDE.md`, `docs/look.md` (rule 9), the `add-ui`, `add-part` and `knowledge-base` skills.

## Goal

The owner played a Duelist, Cecile (save of 2026-11-30), and found three things. Fencing stayed
"followed" while it trained nothing, because a buckler (later a second rapier) filled the off hand;
the rule is right (Fencing follows Pierce, One-handed and Empty offhand, ADR 0019), but nothing on
screen said what the style needs or that the grip did not meet it. Skills, proficiencies and styles
are listed by name only, saying nothing of what they do. And items pile up with nothing to do with
them: read journals and memoirs, second copies of manuals, ruined pages. In the owner's words, the
pile is the symptom; the problem is that there is nothing to *do* with the thing.

Done means: the Styles tab shows, for each style, what it does, what it follows, which of those the
hand meets now and the reason for each it does not, and each principle's explanation and level; the
side panel marks a followed style that is unmet; the Skills tab explains the selected skill; a
proficiency's details say what it does and its numbers; a hint fires the first time a followed style
goes unmet; content cannot load without an explanation for each of these; every lesson book,
journal and memoir can be taken apart, and no ruin leaves writing with nothing in it.

Prerequisites (other agents, in progress as this plan is written): the guard in `discovery::inspire`
against a second copy of a style, and `ItemView.lesson` counting `Memoir` and `Reveals`
(`game/src/view.rs`). Slices 3 and 7 edit `discovery.rs`, `view.rs` and `training.rs`; send them
only once both fixes are committed.

## Decisions

**Explanations.**

- [decision] **One data file, its own concern.** `data/explanations.ron` holds what each skill, proficiency, style and principle does, in three maps:

```ron
(
    skills: { "Melee": "…", … },            // every entry of skills.ron, by name
    blueprints: { "Footwork": "…", "Fencing": "…", … }, // every blueprint with `Proficiency` or `Style`
    principles: { Riposte: "…", … },        // every `Does` variant
)
```
  Why one file: the texts have three homes (skills in `skills.ron`, blueprints, `Does` variants in
  code, which have no data home at all), so words beside each would be three mechanisms with a
  check each; one file is one mechanism and one check. Picked over an `Explains` part per
  blueprint plus an entry per skill plus a map for principles.
- [decision] **An explanation never states what the view derives.** No numbers (a principle's `from_level`, a part's field, a skill's weight), and no skill a style follows or asks to wield (the readout lists them from data). It says only the gist: what the thing is for, which changes only when the design does.
- [why] The explanation states only the gist because the file sits apart from the blueprints, so an agent changing what Fencing follows will not open it; whatever the text does not state cannot go stale.
- [decision] **The load check** (`explain::resolve`, run from `Blueprints::load_content` after `with_thoughts`, as `BlueprintError::BadExplanations(String)`) checks structure only: every skill, every blueprint with `Proficiency` or `Style`, and every `Does` variant has one; no key names anything else (an unknown skill, a blueprint that is neither, a misspelt one); no text is empty.
- [decision] **The text rules are a test, not a load error** (`words_keep_their_rules`, in `explain.rs`, over `testkit::data()`): no digit, no `{` or `}`, no `!` or `?`, at most two sentences, each at most 20 words. `thoughts.ron`'s text rules (no digit, exclamation or question, no sentence over fifteen words, none naming its own skill) move out of `thought::resolve` into the same test.
- [why] The text rules are a test because they are rules of voice, not of whether content works; `check.sh` catches a broken one as surely, and content never refuses to load over a sentence's length.
- [decision] **Principles' words move to data.** `style::says` (seven strings in code) goes; its lines become the `principles` map verbatim. `Does` gains `PartialOrd, Ord` to key it.
- [decision] **Explanations say what a thing does, never what it is** (GDD, Rules every system shares): what raises the skill and what its level changes; for a style, the behaviour it asks for and gives. Every first draft is `[Claude]`, listed in `docs/words.md` for the owner.
- [decision] **Content without the file** (`test_blueprints`, inline test content) has empty explanations; the accessors return `Option<&str>` and views show nothing for `None`. Shipped `data/` and `fixtures/data/` must have it (`read` fails on a missing file, as `thought::read` does).
- [decision] **Where they are shown:**
  - Skills tab: the selected skill gets a details pane (today it has none): its name, its
    explanation, then `counts ×N in an action's level` (its `weight`), or for weight 0
    `a tag: counts toward no level`. The style skills (Fencing, Brawling, Bow dancing) have weight 1 but
    never count toward a use's level (ADR 0019): they get the tag line too, so `SkillView` carries
    whether a skill counts, not only its `weight`. Why not "weight": the glossary keeps that word for a blow.
  - Styles tab, a style: see the readout below.
  - Styles tab, a proficiency: its name, its explanation, then its facts, one per line, from
    `view::facts` (made `pub(crate)`), which gains a `Footwork` line:
    `perfect dodge chance +N%` (`perfect_bp / 100`, with one decimal place when `perfect_bp % 100 != 0`).
    `EmberHardened` already reads as `armor: fire 2` through its `Armor`.
  - The side panel, the item list and the log are unchanged.

**The style readout.**

- [decision] **Fit is judged by the use a bump would be now.** `style::fit(world, book, creature, style_entity) -> (Vec<Need>, Fit)` takes the skills `combat::blow_strike(.., &Default::default())` returns (the plain blow with what is in hand: the use most blows are) and the hand's skills, and judges every skill the style `follows` and every skill it asks to be `wielding`. `following` is rewritten to share its predicate (`fn meets(style, book, used, hand) -> bool`) so the readout and training can never disagree. Why the bump: a technique or shot has its own skills, but which techniques the player will use is unknowable; the bump is what the hand implies, and it is what the owner's buckler broke.
- [decision] **Types** (in `style.rs`, re-exported from `lib.rs`):

```rust
/// One thing a style asks of a use, and whether the use a bump would be now meets it.
pub struct Need { pub skill: String, pub in_hand: bool, pub met: bool }
/// Whether what is in hand meets a style right now.
pub enum Fit { Met, Unmet(Vec<Unmet>) }
/// Why a style is unmet, one per missing need, in `follows` then `wielding` order.
pub enum Unmet {
    /// `Empty offhand` is missing and another hand holds this item (its name, the first in SpawnSeq order).
    OffhandHolds(String),
    /// Nothing is wielded, so the bump is bare-handed (given once, for the first need it explains).
    NoWeapon,
    /// The blow with this weapon (its name) does not use this skill (its name).
    BlowLacks { with: String, skill: String },
    /// The style asks for this skill in hand (`wielding`) and the hand lacks it.
    NotWielding(String),
}
```
  `in_hand` is true for a `wielding` need. Domains are not judged: a bump is always martial, and
  every style today is martial; a non-martial style is a follow-up.
- [decision] **`StyleView` gains** `explains: Option<String>`, `needs: Vec<Need>`, `fit: Fit` (for every known style, followed or not); `principles` becomes `Vec<(u32, Option<String>)>` from the data.
- [decision] **The Styles tab's style details**, built in `front` (`style_details`), each a row:
  1. the name (Plain), then its explanation (Plain) if any;
  2. `follows` (Quiet heading), then one row per need: `  pierce` and, right of it, `met` (Plain)
     or `unmet` (Quiet); a `wielding` need reads `  short bow in hand`;
  3. `Right now: met.` or `Right now: unmet, because ` + the reasons joined with `; ` + `.`;
     each reason in words:
     - `OffhandHolds(x)` → `your other hand holds a {x}` (with `grammar`'s article),
     - `NoWeapon` → `you hold no weapon`,
     - `BlowLacks { with, skill }` → `a blow with your {with} uses no {skill}` (skill lowercased),
     - `NotWielding(skill)` → `it needs a {skill} in hand`;
  4. the principles as today (`level  5 (on)`), each with its explanation from the data.
  Why words, not marks or colour: `docs/look.md` rule 9 forbids colour on the chrome, and Plain
  against Quiet is the tab's existing contrast.
- [decision] **The list row** reads `fencing  4  following` when met and `fencing  4  following, unmet` when not (`unmet` Quiet). **The side panel's style row** (`text.rs`, `Style fencing 4`) gains a Quiet `  unmet` when the followed style is unmet.
- [decision] **A hint, once.** `Trigger::StyleUnmet`, key `style_unmet`, fired from `equipment::equip` and `equipment::unequip` (the Do of `Equip`/`Unequip`) when the actor is the player and a followed style's `fit` went from `Met` to `Unmet`, and from `style::follow` when the style taken up is `Unmet`. Text `[Claude]`: "A style grows only from blows that keep to it. What you hold now does not keep to yours."
- [why] The hint is a log line because the owner played many floors without opening the Styles tab; the log is where a change of grip is seen.

**Writing with nothing to do.**

Writing is a lesson book (`Lesson`, `Teaches`: the manuals, treatise, primer, tri-sword scroll), a journal, a memoir or a ruined page. Each, once read, had nothing left to do, and a ruined page had nothing from the start. One approach per kind:

- [decision] **Lesson books: take apart for vellum.** Each gets `Salvage(returns: ["Vellum"])`, no recipe. `Vellum` is a new material blueprint, `Material(["flexible", "light"])` (glyph `~`, a parchment colour; Name "vellum" `[Claude]`). Study stays once per kind (the GDD's Growth: "Lessons: once per kind of thing"), so a second copy of a studied manual is vellum and nothing else. Why this and not a lesser second reading: a copy that teaches again breaks the GDD's rule and is a slow, safe, rewarding loop ("What earns a place"); a material feeds the crafting that exists (any `flexible` slot: a jerkin, a bow, a shaft) and, later, scribing (GDD, Crafting), so no haul is worthless. Why not a use in camp: camp has no use for writing today and the camp's teachings are their own system (follow-ups).
- [decision] **Journals and memoirs: read, then take apart for vellum.** `Journal` and `Memoir` get the same `Salvage`. Reading first is the player's choice, not enforced: taking an unread one apart loses it, which is the stake a remain of a past life must have (GDD, What earns a place). Why not consume them when read: they are keepsakes the stash carries forward, and the next life may want the shelf; the choice to unmake them is the function.
- [decision] **Ruined pages: one passage, then dust.** A ruined page is spawned only when the record has a discovery; it is named `ruined page of {name}` (so each life's page is its own kind for study), carries `Reveals(vec![first discovery in the record's order])` and a new marker part `Crumbles`. Studying an item with `Crumbles` uses it up after its lesson, logging "It falls apart in your hands." `[Claude]`. Its `Note` becomes "Most of it is gone. One passage can still be read." `[Claude]`. No `LEGACY` draw is added (the first discovery, not a rolled one), so the same seed and records give the same ruins.
- [why] Ruined pages crumble after one passage because a page is what is left of a journal, so it should do a little of what a journal does; crumbling leaves nothing behind once it has.
- [decision] **No writing that carries nothing.** A journal is spawned only when `record.discoveries` is not empty (otherwise its tile is left as it is). The tile is still taken from `around`, so later remains keep their places.
- [decision] **`Salvage.recipe` becomes `Option<String>`** (`#[serde(default)]`; blueprints load with `IMPLICIT_SOME`, so `Salvage(recipe: "Knife")` still reads). `craft::salvage` learns a recipe only when there is one; `salvageable`'s "nothing worth keeping" refusal holds when `returns` is empty and the recipe is `None` or known; `salvage_gives` leaves out the `how to make` part when `None`. Saves write `Salvage` without `IMPLICIT_SOME`, so `SAVE_VERSION` moves (93 or the next free).

## Slices

### 1. The explanations, written — done (design)

- Write `data/explanations.ron` in the shape under Decisions, Explanations: one line for each of the
  45 skills in `data/skills.ron`, for `Footwork`, `EmberHardened`, `Fencing`, `Brawling`,
  `BowDancing`, and the seven `Does` variants (the last copied from `style::says`, verbatim).
- For each skill, find what reads it before writing its line (LSP `findReferences` on its use, or
  `rg` the name in `game/src` and `data/`): what raises it and what its level changes. A tag
  (weight 0, `Short bow`) says what it names.
  Why: an explanation must be true; a guess about Channeling or Scroll lore is not.
- Keep to the text rules (Decisions): no digit, no braces, no `!`/`?`, at most two sentences of at
  most 20 words; state nothing the view derives (no numbers, no skill a style follows or wields);
  mark every line `// [Claude]`. Use `docs/glossary.md`'s words and the bible's voice
  (plain, no "you will").
- Add a `## self-explaining: explanations` section to `docs/words.md` (After column only; Before is
  "—"), naming the file as the source.

Done when: the file holds one entry per skill, the five blueprints and the seven principles (count
them with `rg -c`), `docs/words.md` lists them, `scripts/check.sh --changed` is green, the slice is
marked done and committed.

### 2. Loading and checking them — done (development)

- Add `game/src/explain.rs`: `ExplanationsDef` (the three `BTreeMap`s, serde), `Explanations`
  (`skills: BTreeMap<SkillId, String>`, `blueprints: BTreeMap<BlueprintId, String>`, `principles:
  BTreeMap<Does, String>`) with `skill`, `blueprint`, `principle` accessors returning `Option<&str>`,
  `read(data)` and `resolve(def, &Blueprints)`, shaped like `thought.rs`.
- Derive `PartialOrd, Ord` on `Does`. Add `BlueprintError::BadExplanations(String)`, the
  `explanations` field on `Blueprints` (default empty), `with_explanations`, and the
  `.with_explanations(crate::explain::read(data)?)?` call after `with_thoughts` in `load_content`.
- Remove `style::says`; `StyleView.principles` reads `blueprints.explanations().principle(does)`
  (type `Vec<(u32, Option<String>)>`); fix `front`'s `style_details` to show `None` as nothing.
- Copy `data/explanations.ron` to `fixtures/data/explanations.ron` (by hand, not `fixtures.sh`:
  the rest of the fixtures must not move).
- Tests in `explain.rs`, each from a written `ExplanationsDef` against `testkit::data()`'s
  blueprints: the shipped file loads; a missing skill, a missing style, a missing principle, a
  stray key and an empty text fail with `BadExplanations` naming the entry.
- Move the text rules out of `thought::resolve` (keep its structure checks) into one pure
  function per file in `explain.rs` that returns the offending entries, and add the test
  `words_keep_their_rules`: over `testkit::data()`, no explanation and no thought breaks its rules
  (Decisions, The text rules). Unit-test each rule on a written entry (digit, brace, `?`, `!`,
  three sentences, a 21-word sentence; for a thought, a 16-word sentence and one naming its
  skill). Fix `thought.rs`'s tests that expected a load error for a text rule, and the header
  comment of `data/thoughts.ron` ("Checked by a test", not "at load").
- Add `explain.rs` to `game/CLAUDE.md`'s module rules (explanations are their own data; load
  checks structure, `words_keep_their_rules` the text; the text states nothing the view derives),
  fix `discovery.rs`'s line there if it says thoughts' text is checked at load, and update
  `docs/MAP.md` (`check.sh` rewrites it).

Done when: the tests above pass, `game` loads `data/` and `fixtures/data/`, `style::says` is gone,
`thought::resolve` holds no text rule, `scripts/check.sh --changed` is green, the slice is marked
done and committed.

### 3. The views — done (development)

Needs the two prerequisite fixes committed (it edits `discovery.rs` and `view.rs`).

- `SkillView` gains `explains: Option<String>` and `weight: u32` (from `SkillDef`), filled in
  `view::skills`.
- Replace `discovery::proficiencies -> Vec<String>` with `-> Vec<ProficiencyView>`, `pub struct
  ProficiencyView { pub name: String, pub explains: Option<String>, pub facts: Vec<String> }`
  (re-export it); `facts` from `view::facts` (make it `pub(crate)`), which gains the `Footwork`
  line (Decisions). Update `front::overlay::Views`/`Contents` and `way_lines` to the new type
  (row text unchanged: the name).
- Add `Need`, `Fit`, `Unmet` and `style::fit` as Decisions, The style readout, gives them; pull the
  predicate out of `following` into `meets` and call it from both. `StyleView` gains `explains`,
  `needs`, `fit`; re-export the three types from `lib.rs`.
- Tests (in `style.rs`, inline blueprints, a fencing-like style following `Pierce`,
  `One-handed`, `Empty offhand`): a rapier alone → `Met`, every need met; rapier and buckler →
  `Unmet([OffhandHolds("buckler")])`, the `Empty offhand` need unmet; two rapiers →
  `OffhandHolds("rapier")`; bare hands → `Unmet` starting `NoWeapon`; a slashing sword alone →
  `BlowLacks { with: "sword", skill: "Pierce" }`; a bow-dancing-like style with `wielding:
  ["Short bow"]` and a sabre → `NotWielding("Short bow")`; and for each case `following` trains the
  style exactly when `fit` is `Met` (one bump through `testkit`, compare the style skill's XP).
- Test `proficiencies` gives a `Footwork` proficiency its facts line and an `Armor` one its
  `armor:` line.
- Add an amendment to ADR 0019: a style's fit is judged by `style::fit` on the use a bump would be,
  sharing `following`'s predicate (`meets`); add `fit` to `game/CLAUDE.md`'s `style.rs` line.

Done when: the tests above pass, `scripts/check.sh --changed` is green, the slice is marked done and
committed.

### 4. Showing them — open (development)

Use the `add-ui` skill; all wording is in Decisions, so nothing here is judged.

- `front/src/overlay.rs`: in `Overlay::details`, the `Tab::Skills` arm returns
  `skill_details(skill)` for the selected skill (name; explanation; the weight line). Rewrite
  `style_details` to the four parts of Decisions, The style readout; the proficiency closure in
  `way_lines` shows name, explanation, facts; the style row adds `, unmet`.
- Word the `Unmet` reasons in one `front::text` function, `unmet_words(&Unmet) -> String`, used by
  the details and nowhere else.
- `front/src/text.rs` side panel: the followed style's row gains Quiet `  unmet` when its `fit` is
  `Unmet`.
- Tests in `overlay.rs` on `crate::tests::state()` (the fixtures): the Skills tab's details name the
  selected skill and hold its explanation; a style's details hold a `follows` row per need and a
  `Right now:` row; with a buckler equipped beside a fencing style (a `game::testing` helper if the
  fixture has none), the row reads `Right now: unmet, because your other hand holds a buckler.`;
  `unmet_words` for each `Unmet` variant.
- `scripts/shots.sh --check`; update `styles` and any shot showing the Skills tab or side panel
  that moved (`--update`), cropped renders only. If no shot shows the Skills tab's details, add
  `skills` beside `styles` in the shot list.
- README Controls/Structure: nothing new to press; update only if a line names the tabs' contents.

Done when: the tests above pass, `scripts/shots.sh --check` is green with the updated references
committed, `scripts/check.sh --changed` is green, the slice is marked done and committed.

### 5. The unmet hint — open (development)

- Add `Trigger::StyleUnmet` (`hint.rs`) and `(key: "style_unmet", trigger: StyleUnmet, text: …)` to
  `data/hints.ron` and `fixtures/data/hints.ron` (text in Decisions, marked `[Claude]`, and in
  `docs/words.md`).
- In `equipment::equip` and `equipment::unequip`: if the actor is the player, take each followed
  style's `fit` before the change and after; if any went `Met` → `Unmet`, `hint::fire`. In
  `style::follow`: if the style taken up is `Unmet`, `hint::fire`.
- Tests (`equipment.rs` or `style.rs`): equipping a buckler beside a followed fencing-like style
  logs the hint once, a second buckler swap logs nothing; equipping it with no followed style logs
  nothing; following the style while holding the buckler logs it.

Done when: the tests above pass, `scripts/check.sh --changed` is green, the slice is marked done and
committed.

### 6. Vellum from writing — open (development)

- `Salvage.recipe` → `Option<String>` with `#[serde(default)]`; fix `craft::salvage`,
  `craft::salvageable`, `craft::salvage_gives` and the load check of recipe names as Decisions,
  Writing with nothing to do, says; bump `SAVE_VERSION`.
- Add `data/entities/Vellum.ron` (`Name("vellum")`, `Appearance(glyph: '~', fg: (215, 200, 165),
  bg: (0, 0, 0))`, `Item`, `Material(["flexible", "light"])`, a `// [Claude]` comment line saying
  what it is).
- Add `Salvage(returns: ["Vellum"])` to `EdgeManual`, `LungeTreatise`, `KickingPrimer`,
  `FencingManual`, `TriSwordScroll`, `Journal`, `Memoir`.
- Tests (`craft.rs`): taking apart a lesson book returns vellum and teaches no recipe; taking it
  apart again (a second copy) still returns vellum; a `Salvage` with no recipe and no returns is
  refused "There is nothing worth keeping in it."; `salvage_gives` for vellum-only reads `vellum`.
  A save round trip with a `Salvage { recipe: None, .. }` item.
- `docs/gdd.md` Crafting "Now:" gains "writing taken apart for vellum"; `docs/glossary.md`'s
  **salvage** entry: "its recipe, if it has one, is learned the first time"; `docs/plans/salvage.md`
  Out of scope gets a line pointing here.

Done when: the tests above pass, `game` loads `data/` and `fixtures/data/`, `scripts/check.sh
--changed` is green, the slice is marked done and committed.

### 7. A ruined page holds a passage — open (development)

Needs the two prerequisite fixes committed (it edits `training.rs` and `legacy.rs`).

- Add the `Crumbles` marker part (`entity.rs`, a blueprint-declarable, saved list; the `add-part`
  skill); `RuinedPage.ron` gains it and the new `Note` (Decisions).
- `legacy::build_ruins`: spawn the journal only if `record.discoveries` is not empty; otherwise, if
  the gap has no journal and the record has a discovery, spawn `RuinedPage` with
  `Name(format!("ruined page of {}", record.name))` and `Reveals(vec![first])`; take the tile from
  `around` in every case.
- `training::study`: after a study that got past the `Studied` check, if the item has `Crumbles`,
  log "It falls apart in your hands." and use the item up the way `craft::salvage` does.
- Tests (`legacy.rs`): a record with discoveries and a no-journal gap leaves a ruined page that
  reveals the first; a record with none leaves no page and no journal; same seed and records give
  the same ruins as before for a record with a journal. (`training.rs`): studying a ruined page
  reveals its discovery, logs the line and leaves no item; a second page of another life is its own
  kind.
- `docs/plans/legacy.md` gets an "As built" line; `docs/gdd.md` Legacy "Now:" names the page.
- This is the plan's last slice: run the whole `scripts/check.sh`.

Done when: the tests above pass, the whole `scripts/check.sh` is green, the plan's status is done in
the roadmap, the slice is marked done and committed.

## Out of scope

- The two prerequisite bug fixes (another agent's).
- Explanations for techniques, spells, abilities and items (techniques have details already).
- Judging a style by uses other than the bump (a technique, a shot) or by domain.
- A stash of materials, worth and trade, bulk actions and a junk flag (the owner ruled them out as
  the fix); duplicate weapons and armour, which have a function.
- Scribing, camp teachings, and any recipe that names vellum.

## Follow-ups

- A non-martial style (magic, crafting) needs `fit` to judge domain and a use other than the bump.
- Test hardening left by the slices 1–3 audits (fold into slice 4's commit, small): add a weight-0
  assertion (`Short bow`, `counts == false`) to `a_style_skill_is_listed_but_does_not_count`; a test
  that every Style and Proficiency blueprint resolves in `explanation_of` (it matches the `Name`
  noun, so nouns must be unique); split the five fit cases in `style.rs` into separate tests; make
  the Footwork test in `discovery.rs` assert the `perfect dodge chance +` prefix, not re-derive the
  formula; `view::facts` truncates the Footwork percentage (5.25% prints 5.2%); a
  non-empty guard in `words_keep_their_rules`; a direct `thought_faults` test of the naming rule.
- Design gaps found writing the explanations, for the owner: Rune and Summoning are trained by
  nothing (`spell.rs`); the Embers attunement softens only hardships and the Embers' one rule
  (`LightReach`) is not one.
- Scribing (GDD, Crafting) reads vellum: a manual of your own techniques for the next life.
- Camp's "a teaching" before a dive (GDD, Camp) could read a lesson book in the stash.
- Materials pile up too (saplings, bones, hides in Cecile's save): the GDD's stash of materials and
  valuables.

## Connections

Exempt: extends skills (its explanations and the style readout are views of skills, styles and
discovery, and `style::fit` is `following`'s own predicate), crafting (vellum is a material its
recipes read through `craft::ready`) and legacy (the ruined page is a remain `build_ruins` already
leaves, read through `training::study`'s `Reveals`); it builds no system of its own.

## Relations

- part_of [[Plans]]
- builds_on [[gdd]]
- builds_on [[0017-skills]]
- builds_on [[0018-discovery]]
- builds_on [[0019-styles]]
- builds_on [[growth-felt]]
- builds_on [[salvage]]
- builds_on [[legacy]]
- relates_to [[skills]]
- relates_to [[crafting]]
