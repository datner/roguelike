---
permalink: roguelike/plans/pack
title: pack
type: plan
status: done
open_slices: 0
---

# Plan: pack — an inventory you can read at a glance
Summary: The Inventory tab shows what is carried as stacked rows under ruled section headings (Gear, Ammunition, Reading, Tools, Materials, Other), what was gained since it was last opened tagged `new` and first in its section, each row's verbs beside its name, and the focused row's details beside the list, so the player knows what they have and what they can do with it without scrolling or selecting.
Read first: `docs/gdd.md` (Interface), `front/CLAUDE.md`, `docs/look.md` (Rules of the look 8 and 9; Rulings, the log's colour), ADR 0010, ADR 0021, ADR 0032, `docs/plans/salvage.md` (Decisions: The key), the `add-ui` skill.

## Goal

The owner, in play: "the giant list is not working". Three failures:

- **"I don't always know what I have."** `game::inventory_view` gives one row per carried item in
  pickup order, and `item_lines` (`front/src/overlay.rs`) draws them as they come: four saplings are
  four rows, and a bow, a memoir and loose arrows sit side by side.
- **"I need to scroll all the way down to interact with things I've crafted."** A made thing is
  spawned last, so it is the last row.
- **"I don't immediately know what I can do with every item."** What a row allows is only in the hint
  line and the Enter menu (`Overlay::actions`), both for the focused row alone.

This plan changes how the carried list is shown, in `front`. `game`, saves and the rules stay as
they are, apart from one flag on `ItemView`.

## Decisions

- [decision] **A pack row** is what the Inventory tab lists: one or more carried items shown as one line. `front/src/pack.rs` builds them from `Contents.inventory` and the overlay's set of new items: `pub fn rows(items: &[ItemView], new: &BTreeSet<ItemRef>) -> Vec<PackRow>`, `pub struct PackRow { pub items: Vec<ItemRef>, pub view: ItemView, pub section: Section, pub new: bool }` (`view` is the first item's; `items.len()` is the count).
- [decision] **Stacking**: two items share a row when their `ItemView`s are equal in every field but `item`, and both are new or both are not. A quiver with 12 arrows and one with 20 differ in `note`, so they stay apart; that is right, because they are different things to pick.
- [why] Stacks are built from the view, not from game state: the world keeps one entity per item (ADR 0010), so saves, commands and determinism are untouched, and a row acts on its first `ItemRef`.
- [decision] **Acting on a stack acts on one item**, the row's first (`items[0]`): `d` drops one sapling, `x` takes one bow apart. Equip, study, use, nock, quiver and take apart already take one item.
- [decision] **Sections**, in this order, each under a `LineKind::Heading` line, with empty ones left out: `Gear`, `Ammunition`, `Reading`, `Tools`, `Materials`, `Other`. A row's section is the first that matches: `Ammunition` if `ammo`; `Gear` if `fits` is some; `Reading` if `lesson`; `Tools` if `usable`; `Materials` if `material`; otherwise `Other`. Ammunition comes before Gear, so arrows are never counted as gear. Inside a section, new rows come first, then pickup order (the order of their first item in `inventory_view`).
- [why] A section comes from the parts an item already has, so new content sorts itself (ADR 0004), and the headings answer "what do I have" without the player reading every row.
- [decision] **`ItemView.material: bool`** (the item has a `Material` part), its own field beside `salvage` (one concern per field, as salvage ruled). It is the only change to `game`.
- [decision] **New** means gained since the Inventory tab was last shown. `Session` keeps `pack_seen: BTreeSet<ItemRef>`, filled with everything carried when the session is made or loaded, so a loaded game shows nothing as new. When the Inventory tab is shown, the session hands over `new = carried − pack_seen` (`Overlay::take_new_items`, beside `take_new_ideas`) and sets `pack_seen = carried`. This is not saved; it is the same kind of state as `grown`.
- [decision] **New is a tag, not a section** (the owner, on the first shot: "`new` should be a tag added to a list item, not a category by itself"): a new row stays in its own section, first in it, its name followed by `new` in the growth green. A new item never stacks with an old one, so the tag marks exactly what was gained.
- [why] Listing a gained thing first in its section fixes "scroll to what I crafted" at its cause, for picked-up finds as well, without hiding what kind of thing it is. It needs no new key, and the tag clears itself the next time the tab is opened.
- [decision] **The row**: indented two cells under its heading; glyph, name, `×N` (quiet) when the stack holds more than one, the note as today, the `new` tag, then the row's verbs in a quiet column. Every row in the panel starts its verb column at the same place: `text::VERB_GAP` (four) spaces after the longest name part. The verbs are `Overlay::actions` for that row, without `Drop` (every row has it), lowercased and joined with ` · `, e.g. `) crude bow ×2   equip · take apart`. A row with no verb but Drop shows none. Equip is offered only on a thing that fits and is not ammunition, so a row never names an action the game would refuse.
- [why] The verbs are the same words as the Enter menu and the hint line, from the same function, so the three can't disagree. Keys stay on the hint line (it already shows the focused row's) so the rows stay short.
- [decision] **Headings read as dividers, never as rows** (the owner, on the first shot: the headings "read exactly like an inventory line"): a heading is a rule of box characters in its section's tone, `── Gear ──────`, spanning the name and verb columns, with a blank line before every heading but the first.
- [decision] **Air between rows** (the owner: "vertical breathing room"): the Inventory tab's lines are drawn half a cell apart (`PanelView.wide`, `gui/src/modes.rs`).
- [decision] **Details beside the list** (the owner: "move the description part to the right side … you can make the panel wider"): with `PanelView.wide`, the panel is `WIDE` (92) cells, the list `LIST` (54) of them, and the focused row's details fill a column right of it as tall as the list; a stack's details add `carrying N`. Every other tab, the chooser and help keep the 56-cell panel with details below.
- [decision] **Colour** (the owner, 2026-12-13: "add a bit of colour"). Three places, and no more: (a) each section heading in its own tone; (b) a row's glyph in the item's own colour (`ItemView.fg`, already graded by the phase, ADR 0032), its name plain, so colour on a row never makes it read as a heading; (c) a new row's `new` tag in the growth green the log already uses. The count, the note and the verbs stay quiet; the box, its title and the hint line stay chrome (look rule 9). The selected row keeps drawing as every selected row does.
- [decision] **Tones are named in `front`, coloured in `gui`**: `front::text::Seg` gains `Tone(String, Tone)` (a word whose meaning picks its colour) and `Coloured(String, Rgb)` (a name in its thing's own colour, as `Glyph` is for one char), and `front::text::Tone` has one variant per `pack::Section` (`Gear`, `Ammunition`, `Reading`, `Tools`, `Materials`, `Other`) and `New` for the tag. `gui/src/theme.rs` gains `pub const fn tone(tone: Tone) -> Color32`. Hues: New the growth green; Gear iron grey-blue; Ammunition rust; Reading parchment; Tools olive; Materials clay; Other `FG`. Every tone is muted (no channel above 220) and readable on black.
- [why] Front decides what a word means, gui how it looks, as with `Marked` and `Styled` (ADR 0021). The headings are what the player reads to know what they have, so colour on them is the game speaking, which rule 8 allows, not decoration; the glyph's own colour ties a row to the thing on the map.
- [decision] **`Overlay::actions` takes the row, not an index into `contents.inventory`**: `fn item_actions(view: &ItemView) -> Vec<(&'static str, OverlayInput)>`, used by `actions` for the focused row and by the row builder for each row.
- [decision] **Moving between sections**: `[` and `]` move the focus to the first row of the previous or next section (`OverlayInput::PreviousSection` / `NextSection`), staying put at either end. The hint line on the Inventory tab gains `[ ] section` as its own segment.
- [decision] **What stays**: the Equipment tab's "Equip on …" chooser keeps one row per fitting item (`fitting`, no stacking), and the details pane shows the focused row's `view` as it does now.

## Slices

### 1. Pack rows — done (development)
Needs: none
Scout: `scripts/item.sh --range ItemView inventory_view game/src/view.rs`; `scripts/item.sh --range actions item_lines front/src/overlay.rs`

- Add `material: bool` to `game::ItemView` (`game/src/view.rs`), set in `ItemView::of` from `world.satisfies::<&crate::entity::Material>(item)`, with a doc line like its neighbours'. Fix every struct literal the compiler then names.
- Add `front/src/pack.rs` (and its `mod` line in `front/src/lib.rs`) with `Section` (the seven variants of Decisions, Sections, in order, deriving `Ord`, with `fn name(self) -> &'static str`), `PackRow` and `rows` as in Decisions. Move the per-item match of `Overlay::actions`'s `Tab::Inventory` arm into `pub fn item_actions(view: &ItemView)` there, and have `actions` call it.
- Tests in `pack.rs`, on hand-built `ItemView`s:
  - `equal_items_stack_and_keep_pickup_order`: three saplings and a bow, interleaved, give two rows, the saplings' with three refs, ordered by their first item;
  - `a_new_item_does_not_stack_with_an_old_one`;
  - `sections_follow_the_first_matching_part`: ammo that also fits gives Ammunition, a salvageable lesson gives Reading, a material gives Materials, and a new bow gives New;
  - `quivers_with_different_loads_stay_apart`.

Done when: `cargo test -p front pack` passes, `scripts/check.sh --changed` is green, the slice is marked done and committed.

### 2. The Inventory tab shows pack rows — done (design)
Needs: 1
Scout: `scripts/item.sh --range Overlay handle_inventory run_inventory view details actions item_lines move_selection front/src/overlay.rs`; `scripts/item.sh --range item front/src/text.rs`; `rg -n "Overlay::new" front/src`; `rg -n "grown" front/src/session/mod.rs`

- `Overlay` gains `new: BTreeSet<ItemRef>` and `fn with_new(self, new) -> Self`. `Session` gains `pack_seen` as in Decisions, New, and every place that makes an `Overlay` goes through `with_new`.
- On the Inventory tab, `selected` indexes `pack::rows(contents.inventory, &self.new)`, never `contents.inventory`: in `handle_inventory`, `run_inventory` (acting on `items[0]`), `actions`, `details` and the notices that name an item. The lines are a heading per section, then its rows (as `skill_lines` does). `view` returns the focused row's line index as `focus`, so the gui's `scroll_to_me` keeps it in view.
- The row text as in Decisions, The row: build it in `front/src/text.rs` next to `item`, padded to a column computed over all rows.
- `[` / `]`: add `OverlayInput::PreviousSection` / `NextSection` (`front/src/input.rs`), map them in the gui's overlay keys (`gui/src/input.rs`), and make each frontend match that breaks name them. The `add-ui` skill lists the arms.
- Session tests (`front/src/session/tests.rs`): `crafted_things_show_first_in_its_section` (craft an arrow, open the inventory: the focused row is the arrow, tagged `new`, first under Ammunition); `nothing_is_new_after_a_load`; `dropping_from_a_stack_drops_one` (three saplings, `d`, the row says `×2`); `brackets_jump_between_sections`; `every_row_names_its_verbs` (a crude bow's line ends `equip · take apart`).
- README, Controls, Inventory line: add "`[` and `]` jump between sections; what you gained since you last looked is listed first in its section, tagged `new`."
- GDD, Interface, Each system's place: add the row `| Carried things | Inventory tab: sections, stacks, New first, each row's verbs |`.
- Run `scripts/shots.sh --check`. The inventory, craft and hint shots move. Check the inventory shot by eye (headings, `×N`, the verb column), then `--update` and commit them.

Done when: the session tests above pass, `scripts/shots.sh --check` passes with the updated references committed, `scripts/check.sh --changed` is green, the slice is marked done and committed.

### 3. Colour — done (development)

Built with slices 1 and 2 in the main session at the owner's ask ("implement the whole thing right here right now"); the shots were judged by the owner, and Decisions record the four rulings they gave (New as a tag, headings as rules, air between rows, details beside the list).
Needs: 2
Scout: `scripts/item.sh --range Seg flat item front/src/text.rs`; `scripts/item.sh --range job gui/src/panels.rs`; `scripts/item.sh --range class_style gui/src/theme.rs`; `rg -n "LineKind::Heading" gui/src/modes.rs`; `rg -n "Seg::Styled" front/src gui/src`

- Add `Tone`, `Seg::Tone(String, Tone)` and `Seg::Coloured(String, Rgb)` to `front/src/text.rs` as in Decisions, Tones; fix every `Seg` match the compiler names (the Scout's last query lists them).
- Add `pub const fn tone(tone: Tone) -> Color32` to `gui/src/theme.rs` with the hues of Decisions, Tones, and draw `Seg::Tone` with it in `gui/src/panels.rs`'s `job`. In `gui/src/modes.rs` a heading line's `BRIGHT` base stays for its plain segments; a `Tone` segment keeps its own colour.
- In the pack lines (slice 2): each section heading is `Seg::Tone(name, tone)`; a row's name is `Seg::Coloured(name, item.fg)`, drawn with `color(fg)` as `Glyph` is; a New row ends with a quiet-spaced `new` in `Tone::New`.
- In `gui/src/theme.rs`'s tests, add `tones_tell_sections_apart` beside `class_palette_tells_classes_apart`: any two tones differ by at least 40 in the sum of channel differences, and no tone has a channel above 220.
- `docs/look.md`, Rulings: add "**The inventory may carry colour** (the owner's ask, 2026-12-13, plan `pack`): section headings in their tone, names in the item's colour, New in the growth green; the box, title and hint stay plain (rule 9)."
- Run `scripts/shots.sh --check`; the inventory shot moves. Check it by eye (each heading in its tone, names in their item's colour, the selected row as every selected row), then `--update` and commit it.

Done when: `tones_tell_sections_apart` passes, `scripts/shots.sh --check` passes with the updated reference committed, `scripts/check.sh --changed` is green, the slice is marked done and committed.

## Out of scope

- A carrying limit or weight (GDD, Open questions; "no weight juggling").
- Stacking in the world: one entity per item stays (ADR 0010).
- The Equipment tab's chooser, the recipe list, the stash at camp.
- Filtering or sorting by the player, and acting on a whole stack at once (drop all).
- Worth, once valuables exist: a future plan adds it to the row or the section.

## Connections

Exempt: frontend only; it builds no game system and changes no rule.

## Relations

- part_of [[Plans]]
- builds_on [[gdd]]
- builds_on [[look]]
- relates_to [[log-colour]]
- builds_on [[0010-inventory-equipment-body-parts]]
- builds_on [[0021-shared-front-crate]]
- builds_on [[salvage]]
- relates_to [[gui]]
