---
permalink: roguelike/plans/stock
title: stock
type: plan
status: open
open_slices: 4
---

# Plan: stock

Summary: Every material comes as a **stock** (rod, sheet, chunk, point) and a recipe's slot names the stocks it takes, so a hide can no longer be an arrow's shaft; a **working** recipe turns one stock of a stuff into another (flint knapped into 2–4 flint points), easy or hard by what the material says of that **method**.
Read first: `docs/plans/crafting.md` (Decisions), `docs/plans/finds.md` (signature finds, `craft::make`), ADR 0004 (content is data), ADR 0008 (saves), ADR 0017 (skills), `game/CLAUDE.md` (`craft.rs`, `find.rs`).

## Goal

A slot today takes any material with its properties, and properties do two jobs: what a material is
like (what it gives the product) and what kind of thing it is. A slot that wants a kind asks for
qualities, so every new flexible material slips into every slot asking for `flexible` (a hide
arrow, a vellum bow). Split the jobs: a material has one stock, the shape it comes in, and a slot
lists the stocks it takes plus the properties it still needs. Properties go back to being
qualities only.

Then let crafting change a stock without changing the stuff: a working recipe makes a material's
child in another stock, as many as its quality says, at a difficulty the material sets per method.
Flint is knapped easily into points anywhere; another material is knapped not at all (no entry) or
only with skill (a high number). Arrows then take a point for a head.

## Decisions

- [decision] **The word is stock, not form**: "form" is already a technique chain (glossary). A stock is the shape a material comes in, as in bar stock or sheet stock.
- [decision] **Stock is its own part**, `Stock(String)` beside `Material(Vec<String>)`, not a field of it (one concern per part): `Material` stays as it is, so no blueprint, test or save that builds one changes. Stocks are data, `data/stocks.ron` (`name`, `note`), read by `craft::read` with properties and recipes. Every blueprint with `Material` must have a `Stock` of a known name, checked at load (`Blueprints::with_crafting`).
- [decision] **The stocks of today** ([Claude] draft names; they are data, renamed in one place): rod (Sapling, GoblinBone), sheet (RatHide, Vellum), chunk (Flint, Ironstone, EmberSlag, RimeShard), point (RatTooth).
- [decision] **A slot is `(role, stocks, needs)`**: `stocks` required and non-empty, `needs` (properties) defaults to none. A material fits only if its stock is listed **and** it has every property needed. Checked at load: every stock named is known. The `wood` property (`e8053e5`, the stopgap for arrows) goes: a stock does its job.
- [decision] **One fit test**: `craft::fits(recipe, slot, &Fitting)`, where `Fitting` is what decides it read from an entity (`Fitting::of_thing`) or a blueprint (`Fitting::of_blueprint`). `craft::ready`, `craft::recipe` and `find::make` all call it; today the test is written three times.
- [decision] **A slot's words** are `Slot::takes()`: its needs then its stocks, `"flexible rod"`, `"hard chunk or point"`, `"sheet"`. The refusals say `"{Noun} won't do for the {role}: it takes a {takes}."` and `"You have no {takes} for the {role}."` (`a` becomes `an` before a vowel); `SlotView.takes` replaces `SlotView.needs`, so `front` shows the same words.
- [decision] **The slots of today**: Arrow and BroadheadArrow shaft `rod` + flexible, head `chunk|point` + hard (slice 7 makes it `point`); Knife edge `chunk|point` + hard, grip `sheet|rod`; Jerkin front and back `sheet`; ShortBow stave `rod` + flexible, string `sheet`; Staff core `chunk` + hard, haft `rod`; Charm bead `chunk|point` + hard, cord `sheet`.
- [decision] **Looking at a material** says its stock first: `"chunk, hard"` (`lore::inspect`, where it now says `"hard"`).
- [decision] **A recipe may name the slot that names its product**: `named_by: Some("head")`, a slot's role, checked at load; none keeps the first slot. Arrows are named by their head ("flint arrow", "rat-tooth arrow"), not their shaft.
- [decision] **The fit table**: `craft::fit_table(&Blueprints)` writes, for every recipe slot, the material blueprints that fit it. `data/fits.txt` holds it, beside the content it describes, and the game test `the_fit_table_is_current` fails when it is stale (`UPDATE_FITS=1` rewrites it). So a content change that widens a slot shows in its diff. Its one line per slot: `Arrow.shaft (flexible rod): GoblinBone, Sapling`, materials in name order, `-` for none.
- [decision] **A working recipe** has `shapes: Some((into: "point", method: "knap", yields: (2, 4)))` in place of `makes` (`makes` defaults to empty; exactly one of the two, checked at load), and exactly one slot. Its product is the child of the input's blueprint (the blueprint whose `inherits` is the input's) whose `Stock` is `into`: data only, nothing new on an entity. Checked at load: every material blueprint that fits the working's slot has exactly one such child, `into` is a known stock, `1 <= yields.0 <= yields.1`.
- [decision] **How workable a material is belongs to the material**: `Workable(Vec<(String, u32)>)`, a method and its difficulty (`Workable([("knap", 1)])`). A material fits a working's slot only if its `Workable` names the working's method (part of `fits`). A working's difficulty is its recipe's `difficulty` plus the input's number for the method. Methods have no file: checked at load, every method a `Workable` names is some working's and every working's method is named by some `Workable`.
- [decision] **What quality does to a working**: the craft rolls quality as any craft does (`craft::quality`); it sets how many are made, crude `yields.0`, plain the middle (`(lo + hi) / 2`), fine `yields.1`, and each product is made `Plain`. Ruining the input on a bad roll is out of scope.
- [decision] **A working's log line** is the usual one for the first product with the count after it: `"You make the flint point (3 in all)."` when more than one ([Claude] draft wording).
- [decision] **No forge yet**: a hard method is a high `Workable` number; a station for a method is out of scope.
- [decision] **Knapping trains Fletching**: the Knap recipe names `skills: ["Fletching"]` (an arrowhead is a fletcher's work), `field: true`, `difficulty: 0`. The Wanderer knows it with Arrow. Arrow and BroadheadArrow heads take `point` only, so a fletcher knaps first; the rat tooth is a point as it comes.
- [decision] **Fixtures get format changes, never content changes**: slices 1 and 2 apply their data edits to `fixtures/data/` by hand (only the files that exist there; `scripts/fixtures.sh` would carry every balance change since the freeze into the shots). Slices 3 and 7 change content only and leave fixtures alone.
- [decision] **Saves**: `Stock` and `Workable` are plain parts on entities; each slice adding one bumps `SAVE_VERSION` (ADR 0008), since an old save's materials would lack it and never fit.

## Slices

### 1. Stock — done (mechanical)

Needs: none
Scout: `scripts/item.sh --range Material Crafting read Blueprints::with_crafting Blueprints::properties game/src/entity.rs game/src/craft.rs game/src/blueprint.rs`; `rg -n "OffBalance, Material, Yields" game/src/entity.rs`; `rg -n "SAVE_VERSION: u32" game/src/save.rs`; `rg -n "Crafting \{" game/src`; `rg -n "Material\((vec|Material)" game/src`; `rg -n "A material says what it is" game/src/lore.rs`; `rg -ln "^\s+Material\(" data/entities fixtures/data/entities`; `rg -n "^- \[term\] \*\*s" docs/glossary.md`

- In `game/src/entity.rs`, add after `Material`:
  ```rust
  /// The shape a material comes in (docs/plans/stock.md): a name from
  /// `data/stocks.ron`, which decides with its properties what slots it fits.
  #[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
  pub struct Stock(pub String);
  ```
  and add `Stock` to `with_components!`'s `plain:` list right after `Material`.
- In `game/src/craft.rs`, add `pub struct StockDef { pub name: String, pub note: String }` (derives and `#[serde(deny_unknown_fields)]` as `PropertyDef`), a field `pub stocks: Vec<StockDef>` first in `Crafting`, and in `read`: `let stocks: Vec<StockDef> = read_list(&data.join("stocks.ron"))?;`, a `twice(.., "stock")` check like the property one, and `stocks` in the returned `Crafting`.
- Fix every `Crafting { .. }` literal the new field breaks by adding `stocks: Vec::new(),` (sites: `craft.rs` tests near 1145, 1150, 1161, 1198, 1408, 1540; `find.rs` near 505). Where a test reads the shipped crafting (`shipped`, near 1145), leave what `read` returns.
- In `Blueprints::with_crafting` (`game/src/blueprint.rs`), in the `ComponentDef::Material(material)` arm, after the property loop: if `blueprint.components` has no `ComponentDef::Stock(_)`, return `bad(format!("{:?} is a material with no stock", blueprint.name))`. Add an arm `ComponentDef::Stock(stock)`: if no `crafting.stocks` entry has `name == stock.0`, return `bad(format!("{:?} has unknown stock {:?}", blueprint.name, stock.0))`. Add a `pub fn stocks(&self) -> &[crate::craft::StockDef]` beside `properties()`.
- Create `data/stocks.ron`, a header comment like `properties.ron`'s, then:
  ```ron
  [
      (name: "rod", note: "long and thin: a stick, a shaft"),
      (name: "sheet", note: "flat and soft: a hide, a page"),
      (name: "chunk", note: "a lump of hard stuff"),
      (name: "point", note: "small and sharp, ready to tip a shaft"),
  ]
  ```
- Add `Stock("…")` after `Material(...)` in each material: `Sapling`, `GoblinBone` `"rod"`; `RatHide`, `Vellum` `"sheet"`; `Flint`, `Ironstone`, `EmberSlag`, `RimeShard` `"chunk"`; `RatTooth` `"point"` (all `data/entities/<Name>.ron`). Make the same edit in each of these that exists in `fixtures/data/entities/`, and copy `data/stocks.ron` to `fixtures/data/stocks.ron`.
- In `lore.rs` (the `// A material says what it is` block, near 238): when the thing also has a `Stock`, push `format!("{}, {}", stock.0, material.0.join(", "))` (only `stock.0` when the material has no properties); otherwise push what it pushes now.
- If a test fails to load because a test blueprint has `Material` and no `Stock` (`craft.rs` test helpers `scrap` near 1213 and near 1577, `find.rs`'s `material` near 473, `state/tests.rs` near 98, `hint.rs` near 335), add `ComponentDef::Stock(crate::entity::Stock("chunk".into()))` beside its `Material`; only a check that runs `with_crafting` can fail so.
- Bump `SAVE_VERSION` in `game/src/save.rs` by one.
- Add tests in `craft.rs`'s tests: `a_material_without_a_stock_is_refused` (shipped crafting, one blueprint with `Material(["hard"])` and no `Stock` through `with_crafting`: `Err(BlueprintError::BadCraft(_))`) and `an_unknown_stock_is_refused` (a `Stock("nonsense")`: the same).
- Add to `docs/glossary.md`, in alphabetical place: `- [term] **stock** — the shape a material comes in (`Stock`, `data/stocks.ron`: rod, sheet, chunk, point), which with its properties decides the slots it fits (the `stock` plan). Say: not "form" (a technique chain) or "shape" (a weapon's or spell's).`

Done when: the two new tests pass, `cargo test -p game` and `cargo test -p front` pass, `scripts/check.sh --changed` is green, the slice is marked done and committed.

### 2. Slots take stocks — done (mechanical)

Needs: 1
Scout: `scripts/item.sh --range Slot SlotView ready recipe make recipe_text slot_rows game/src/craft.rs game/src/find.rs front/src/crafting.rs` (`recipe` and `make` find two items each: the ones in `craft.rs` and `find.rs` are the sites); `rg -n "needs unknown property" game/src/blueprint.rs`; `rg -n "slots:" data/recipes.ron fixtures/data/recipes.ron`; `rg -n "Slot \{" game/src/craft.rs game/src/find.rs`; `rg -n "Material\((vec|Material)" game/src`; `rg -n "won't do for the|You have nothing [a-z]+ (and [a-z]+ )?for the" game/src front/src`; `rg -n "wood" data/properties.ron data/entities/Sapling.ron fixtures/data/properties.ron fixtures/data/entities/Sapling.ron`; `rg -n "\*\*Recipes\*\* are mostly" docs/gdd.md`

- In `game/src/craft.rs`, give `Slot` a field after `role`: `/// The stocks it takes (data/stocks.ron), at least one. pub stocks: Vec<String>,` and mark `needs` `#[serde(default)]`, its doc `The properties a material needs besides.`
- Add to `craft.rs`, after `Slot`:
  ```rust
  impl Slot {
      /// What fills it, in words: its needs, then its stocks ("flexible rod",
      /// "hard chunk or point"); shared by refusals and the recipe list.
      pub fn takes(&self) -> String {
          let stocks = self.stocks.join(" or ");
          if self.needs.is_empty() {
              stocks
          } else {
              format!("{} {stocks}", self.needs.join(" "))
          }
      }
  }

  /// What decides whether a thing fills a slot, read from an entity or a
  /// blueprint alike, so a craft and a find judge the same way.
  #[derive(Debug, Clone, Default, PartialEq, Eq)]
  pub(crate) struct Fitting {
      pub stock: Option<String>,
      pub properties: Vec<String>,
  }

  impl Fitting {
      pub(crate) fn of_thing(world: &hecs::World, thing: Entity) -> Self {
          Self {
              stock: world.get::<&crate::entity::Stock>(thing).ok().map(|s| s.0.clone()),
              properties: world.get::<&Material>(thing).map(|m| m.0.clone()).unwrap_or_default(),
          }
      }

      pub(crate) fn of_blueprint(blueprint: &crate::blueprint::ResolvedBlueprint) -> Self {
          let mut fitting = Self::default();
          for part in &blueprint.components {
              match part {
                  ComponentDef::Stock(stock) => fitting.stock = Some(stock.0.clone()),
                  ComponentDef::Material(material) => fitting.properties = material.0.clone(),
                  _ => {}
              }
          }
          fitting
      }
  }

  /// Whether a thing fills `slot` of `recipe`: its stock is one the slot takes
  /// and it has every property the slot needs. The one test (docs/plans/stock.md).
  pub(crate) fn fits(_recipe: &RecipeDef, slot: &Slot, thing: &Fitting) -> bool {
      thing.stock.as_ref().is_some_and(|stock| slot.stocks.contains(stock))
          && slot.needs.iter().all(|need| thing.properties.contains(need))
  }

  /// "a flexible rod", "an iron bar".
  fn a(words: &str) -> String {
      let article = if words.starts_with(['a', 'e', 'i', 'o', 'u']) { "an" } else { "a" };
      format!("{article} {words}")
  }
  ```
  `_recipe` is used by slice 5.
- In `ready`, replace the `fits` closure's body with `fits(def, slot, &Fitting::of_thing(world, thing))`; change the refusal for a chosen thing to `format!("{} won't do for the {}: it takes {}.", crate::grammar::capitalize(&noun), slot.role, a(&slot.takes()))` and the one for none to `format!("You have no {} for the {}.", slot.takes(), slot.role)`.
- In `SlotView`, replace `pub needs: Vec<String>` with `/// What fills it, in words (`Slot::takes`). pub takes: String`; in `recipe`, set `takes: slot.takes()` and make the `fits` filter `fits(def, slot, &Fitting::of_thing(world, thing))`.
- In `front/src/crafting.rs`: in `recipe_text`, `format!("{} ({})", slot.role, slot.takes)`; in `slot_rows`, `|| format!("no {}", slot.takes)`.
- In `find::make` (`game/src/find.rs`, the `fits` filter near 193), replace the `found.components.iter().any(..)` with `crate::craft::fits(&recipe, slot, &crate::craft::Fitting::of_blueprint(found))`; drop imports that go unused.
- In `Blueprints::with_crafting`, beside the unknown-property check: a slot with empty `stocks` is `bad(format!("recipe {:?} has a slot that takes no stock", recipe.name))`; a slot stock not in `crafting.stocks` is `bad(format!("recipe {:?} takes unknown stock {stock:?}", recipe.name))`.
- Rewrite the `slots:` of `data/recipes.ron`, keeping every other field:
  - Arrow, BroadheadArrow: `[(role: "shaft", stocks: ["rod"], needs: ["flexible"]), (role: "head", stocks: ["chunk", "point"], needs: ["hard"])]`
  - Knife: `[(role: "edge", stocks: ["chunk", "point"], needs: ["hard"]), (role: "grip", stocks: ["sheet", "rod"])]`
  - Jerkin: `[(role: "front", stocks: ["sheet"]), (role: "back", stocks: ["sheet"])]`
  - ShortBow: `[(role: "stave", stocks: ["rod"], needs: ["flexible"]), (role: "string", stocks: ["sheet"])]`
  - Staff: `[(role: "core", stocks: ["chunk"], needs: ["hard"]), (role: "haft", stocks: ["rod"])]`
  - Charm: `[(role: "bead", stocks: ["chunk", "point"], needs: ["hard"]), (role: "cord", stocks: ["sheet"])]`
  (this also drops the `"wood"` the arrows' shafts need today), and the header comment's second sentence to: `Each slot is filled by any carried material of a stock it takes (data/stocks.ron) with every property it needs;`. Make the same slot edits in `fixtures/data/recipes.ron` for the recipes it has.
- Remove the `wood` property: its line in `data/properties.ron` and `fixtures/data/properties.ron`, and `"wood"` from `Material([...])` in `data/entities/Sapling.ron` and `fixtures/data/entities/Sapling.ron` (back to `Material(["flexible"])`).
- In the tests, add `stocks: vec!["chunk".into()],` to every `Slot { .. }` literal (`craft.rs` `shiv` near 1234 and 1238; `find.rs` near 516 and 520). Test materials already got `Stock("chunk")` in slice 1 where a load check needed it; give every test material that a craft or find test puts in a slot `Stock("chunk")` (`craft.rs` `scrap` near 1213 and near 1577, `find.rs` `material` near 473).
- Fix test expectations that quote the old words: `rg -n "won't do for the|You have nothing" game/src front/src gui/src` and change each to the new sentence for its slot (front's `m_lists_the_recipes_and_enter_makes_one_with_what_fits` expects `"You have no flexible rod for the shaft."`).
- Add tests in `craft.rs`'s tests:
  - `a_material_of_another_stock_does_not_fill_the_slot`: a shiv whose edge takes `["rod"]` + hard, a carried hard `chunk` scrap: `ready` is `Err` with `"You have no hard rod for the edge."`.
  - `a_slot_names_its_needs_then_its_stocks`: `Slot { role: "head".into(), stocks: vec!["chunk".into(), "point".into()], needs: vec!["hard".into()] }.takes() == "hard chunk or point"`, and with no needs and `["sheet"]`, `"sheet"`.
  - `a_slot_with_no_stock_is_refused` and `a_slot_with_an_unknown_stock_is_refused`: `with_crafting` gives `Err(BlueprintError::BadCraft(_))`.
- Add one `[Claude]` line after the GDD's Recipes rule (`docs/gdd.md`, `**Recipes** are mostly rules over properties`): `- [rule] [Claude] **A slot also names the stocks it takes** (rod, sheet, chunk, point): properties say what a material is like, its stock what it is, so a hide is never a shaft (docs/plans/stock.md).`
- If `scripts/shots.sh --check` reports `craft` moved, look at it with a cropped render, then `scripts/shots.sh --update craft` and commit the reference with the slice.

Done when: the four new tests pass, `cargo test -p game` and `cargo test -p front` pass, `scripts/shots.sh --check` passes, `scripts/check.sh --changed` is green, the slice is marked done and committed.

### 3. A product named by its slot — done (mechanical)

Needs: 2
Scout: `scripts/item.sh --range RecipeDef make Blueprints::with_crafting game/src/craft.rs game/src/blueprint.rs`; `rg -n "RecipeDef \{" game/src`; `rg -n "fn makes|Called\(crate::entity::Called" game/src/craft.rs`; `rg -n 'name: "(Broadhead)?Arrow"' data/recipes.ron`; `rg -n "\*\*signature find\*\*" docs/glossary.md`

- In `RecipeDef` (`game/src/craft.rs`), add after `makes`: `/// The role of the slot whose material names the product ("head": a flint arrow); none, the first slot. #[serde(default)] pub named_by: Option<String>,`. Add `named_by: None,` to the two `RecipeDef { .. }` literals that list every field (`craft.rs` `shiv`, `find.rs` near 511).
- In `craft::make`, choose the naming material by `recipe.named_by`: `let at = recipe.named_by.as_ref().and_then(|role| recipe.slots.iter().position(|s| &s.role == role)).unwrap_or(0);` and use `materials.get(at)` where it uses `materials.first()`; change its doc's "names it by the first material's `Called`" to "names it by the `named_by` slot's material's `Called` (else the first's)".
- In `Blueprints::with_crafting`, per recipe: if `named_by` is `Some(role)` and no slot has that `role`, `bad(format!("recipe {:?} is named by unknown slot {role:?}", recipe.name))`.
- In `data/recipes.ron`, add `named_by: Some("head"),` after `makes` to Arrow and BroadheadArrow.
- Add tests in `craft.rs`'s tests: `a_product_is_named_by_its_named_slot` (`makes("Shiv")` with `named_by: Some("grip".into())`, two materials with `Called` "flint" and "hide" in slot order: the product's `Name` starts `"hide "`), and `naming_by_an_unknown_slot_is_refused` (`with_crafting`: `Err(BlueprintError::BadCraft(_))`). Model them on the test using the helper near 1577 that builds materials with `Called`.
- Update the glossary's **signature find** entry: "Named by its first material" becomes "Named by its naming slot's material (its first unless the recipe says)".

Done when: the two new tests pass, `cargo test -p game` passes, `scripts/check.sh --changed` is green, the slice is marked done and committed.

### 4. The fit table — open (mechanical)

Needs: 3
Scout: `scripts/item.sh --range fits Fitting Slot::takes Blueprints::all game/src/craft.rs game/src/blueprint.rs`; `rg -n "let shipped = Crafting" game/src/craft.rs`; `rg -n "^- \`craft.rs\`" game/CLAUDE.md`

- Add to `game/src/craft.rs`:
  ```rust
  /// Every recipe slot and the material blueprints that fit it, a line each
  /// (`Arrow.shaft (flexible rod): GoblinBone, Sapling`; `-` for none), in
  /// recipe and slot order, materials by name: `data/fits.txt`, so a content
  /// change that widens a slot shows in its diff (docs/plans/stock.md).
  pub(crate) fn fit_table(blueprints: &crate::blueprint::Blueprints) -> String
  ```
  Body: for each recipe in `blueprints.recipes()`, each slot: the names of every blueprint in `blueprints.all()` that has a `ComponentDef::Material` and `fits(recipe, slot, &Fitting::of_blueprint(b))`, sorted; the line `format!("{}.{} ({}): {}\n", recipe.name, slot.role, slot.takes(), names.join(", "))` with `-` for an empty list.
- Add the test `the_fit_table_is_current` to `craft.rs`'s tests: load the shipped content the way the test holding `shipped` (near 1145) does; `let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../data/fits.txt");`; if `std::env::var_os("UPDATE_FITS").is_some()`, write `fit_table(..)` there; else assert it equals the file's text, the message `"data/fits.txt is stale: UPDATE_FITS=1 cargo test -p game the_fit_table_is_current"`.
- Run `UPDATE_FITS=1 cargo test -p game the_fit_table_is_current`, then read `data/fits.txt`: no `RatHide` or `Vellum` under any `shaft` or `stave`. If one is, stop and report: slice 2's slots are wrong.
- Add a line to `game/CLAUDE.md`'s `craft.rs` rule: "`data/fits.txt` is `fit_table`'s, checked by `the_fit_table_is_current`; rewrite it with `UPDATE_FITS=1` when content changes what fits, and read its diff."

Done when: `cargo test -p game the_fit_table_is_current` passes without `UPDATE_FITS`, `scripts/check.sh --changed` is green, the slice is marked done and committed with `data/fits.txt`.

### 5. Working: its data and checks — open (mechanical)

Needs: 4
Scout: `scripts/item.sh --range Stock RecipeDef Fitting fits check Blueprints::with_crafting Blueprints::with_unchecked game/src/entity.rs game/src/craft.rs game/src/find.rs game/src/blueprint.rs` (`check` in `find.rs` is the site); `rg -n "Material, Stock" game/src/entity.rs`; `rg -n "SAVE_VERSION: u32" game/src/save.rs`; `rg -n "RecipeDef \{" game/src`; `rg -n "^- \[term\] \*\*(means|method|working|wound)" docs/glossary.md`

- In `game/src/entity.rs`, add after `Stock`:
  ```rust
  /// How a material can be worked (docs/plans/stock.md): each method a
  /// working recipe names, with the difficulty it adds; a method it does not
  /// list cannot work it.
  #[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
  pub struct Workable(pub Vec<(String, u32)>);
  ```
  and add `Workable` to `with_components!`'s `plain:` list after `Stock`. Bump `SAVE_VERSION`.
- In `craft.rs`, add:
  ```rust
  /// A working: the same stuff made into another stock.
  #[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
  #[serde(deny_unknown_fields)]
  pub struct Shaping {
      /// The stock it makes (data/stocks.ron).
      pub into: String,
      /// What a material's `Workable` must name.
      pub method: String,
      /// How many it makes: crude the first, fine the second, plain between.
      pub yields: (u32, u32),
  }
  ```
  In `RecipeDef`, mark `makes` `#[serde(default)]` (doc: "The product's blueprint; empty for a working.") and add `/// A working's, in place of `makes`. #[serde(default)] pub shapes: Option<Shaping>,`. Add `shapes: None,` to the two full `RecipeDef` literals (`shiv`, `find.rs` near 511).
- Give `Fitting` a field `pub workable: Vec<(String, u32)>`, filled from `Workable` in `of_thing` (`world.get::<&crate::entity::Workable>`) and `of_blueprint` (a `ComponentDef::Workable(w)` arm). In `fits`, rename `_recipe` to `recipe` and add `&& recipe.shapes.as_ref().is_none_or(|shaping| thing.workable.iter().any(|(m, _)| m == &shaping.method))`.
- Add `pub(crate) fn shaped(blueprints: &Blueprints, input: &str, into: &str) -> Option<String>`: the name of the one resolved blueprint whose `inherits` is `Some(input)` and whose components hold `ComponentDef::Stock(s)` with `s.0 == into`.
- In `Blueprints::with_crafting`, per recipe (the `makes` check moves inside the first case):
  - If `shapes` is `None`: the current unknown-`makes` check (an empty `makes` is unknown).
  - If `shapes` is `Some` and `makes` is not empty: `bad(format!("recipe {:?} both makes and shapes", recipe.name))`.
  - If `shapes` is `Some(s)`: `recipe.slots.len() != 1` is `bad("recipe {:?} works one thing, not {n}")`; `s.into` not a known stock is `bad("recipe {:?} shapes into unknown stock {into:?}")`; `s.yields.0 == 0 || s.yields.0 > s.yields.1` is `bad("recipe {:?} yields {lo} to {hi}")`; for every resolved blueprint with `Material` that `fits` the slot, `shaped(self, &b.name, &s.into)` is `None` is `bad("{:?} has no {into} to be worked into")`.
  - After the recipe loop: every method named in any `ComponentDef::Workable` must be some recipe's `shapes.method` (`bad("{:?} is workable by unknown method {m:?}")`), and every working's method must be named by some `Workable` (`bad("recipe {:?} works by {m:?}, which nothing is workable by")`).
- In `find::check` (`game/src/find.rs`), refuse a `recipe` entry naming a working: `bad(format!("find {:?} names a working recipe", name))` (the message shape of its neighbours).
- Add tests in `craft.rs`'s tests, each building a working inline (`shapes: Some(Shaping { into: "point".into(), method: "knap".into(), yields: (2, 4) })`, `makes: String::new()`, one slot taking `["chunk"]`), a chunk material blueprint with `Workable(vec![("knap".into(), 1)])` and its child (`inherits` the chunk's name, `Stock("point")`) through `with_unchecked`, each through `with_crafting`:
  - `a_working_with_a_child_loads`: `Ok`.
  - `a_working_whose_material_has_no_child_is_refused`, `a_recipe_that_makes_and_shapes_is_refused`, `a_working_by_a_method_nothing_names_is_refused`, `a_workable_naming_no_working_is_refused`: `Err(BlueprintError::BadCraft(_))`.
  - `a_material_not_workable_by_the_method_does_not_fit`: `fits` is false for a chunk `Fitting` with an empty `workable`, true with `("knap", 1)`.
  If `with_unchecked` cannot set `inherits`, give the child blueprint the same components by hand and set `inherits` on its `ResolvedBlueprint` the way `with_unchecked` builds one; if neither can, stop and report.
- Add to `docs/glossary.md`: `- [term] **working** — a recipe that makes a material into another stock of the same stuff (`RecipeDef.shapes`: flint knapped into points), its product the material's child blueprint in that stock, as many as its quality says (the `stock` plan). Say: not "crafting" alone; its verb is the method's ("knap").` and `- [term] **method** — how a working works a material ("knap"), named by the recipe and by the material's `Workable`, which says how hard it is; a material that does not name it cannot be worked so. Say: not "means" (what an action is).`

Done when: the seven new tests pass, `cargo test -p game` passes, `scripts/check.sh --changed` is green, the slice is marked done and committed.

### 6. Working in the craft — open (development)

Needs: 5

- In `craft::make`, take the product's blueprint from a new `fn product(state: &GameState, recipe: &RecipeDef, materials: &[BlueprintId]) -> Option<String>`: `recipe.makes` for a recipe that makes; for a working, `shaped(&state.blueprints, <name of materials[0]>, &shaping.into)`.
- In `craft::craft`, for a working:
  - The difficulty is `def.difficulty` plus the input's `Workable` number for the method (read from `Fitting::of_thing` of `ready.inputs[0]` before it is used up).
  - The count is `yields.0` for `Quality::Crude`, `(yields.0 + yields.1) / 2` for `Plain`, `yields.1` for `Fine`; call `make` that many times with `Quality::Plain`.
  - The log line is the usual one for the first product, then `format!(" ({n} in all)")` before its full stop when `n > 1`.
  - A recipe that makes is unchanged.
- In `craft::recipe` (the view), `makes` for a working is its `into` (the stock's name).
- Tests in `craft.rs`, on the slice 5 fixtures (the knap working, a `Workable` chunk, its point child):
  - `a_working_makes_the_child_in_the_new_stock`: after the craft the chunk is gone and every carried new thing was made from the child blueprint (`Made`).
  - `quality_sets_how_many_a_working_makes`: one craft each at a level far below and far above the difficulty gives `yields.0` and `yields.1` things.
  - `a_harder_material_is_worked_worse`: with skill level 2, a material `Workable(("knap", 1))` and one `("knap", 9)` over many crafts (fixed seeds): the second's mean count is lower.
  - `a_material_with_no_entry_for_the_method_cannot_be_worked`: `ready` refuses with the slot's "You have no … for the …" line.
  - `a_working_logs_how_many_it_made`: the log line ends `" in all)."` when more than one.
- Add to `game/CLAUDE.md`'s `craft.rs` rule: a working's product is `shaped` (the input's child in the new stock), its difficulty adds the input's `Workable` number, its quality sets the count.

Done when: the five new tests pass, `cargo test -p game` passes, `scripts/check.sh --changed` is green, the slice is marked done and committed.

### 7. Knapping flint — open (mechanical)

Needs: 6
Scout: `rg -n 'name: "(Broadhead)?Arrow"|role: "head"' data/recipes.ron`; `rg -n "Stock\(" data/entities/Flint.ron`; `rg -n "Recipes\(" data/entities/Wanderer.ron`; `rg -n "Craft \{|recipe: [0-9]" game/src front/src bench/src`

- Create `data/entities/FlintPoint.ron`:
  ```ron
  // Flint knapped to a point (docs/plans/stock.md): an arrow's head.
  (
      inherits: "Flint",
      components: [
          Name("flint point"),
          Appearance(glyph: '\'', fg: (140, 140, 150), bg: (0, 0, 0)),
          Stock("point"),
      ],
  )
  ```
  Add `Workable([("knap", 1)]),` after `Stock("chunk"),` in `data/entities/Flint.ron`.
- Add to `data/recipes.ron`, after Arrow:
  ```ron
  (
      name: "Knap",
      shapes: Some((into: "point", method: "knap", yields: (2, 4))),
      field: true,
      skills: ["Fletching"],
      difficulty: 0,
      slots: [(role: "core", stocks: ["chunk"])],
  ),
  ```
  Why after Arrow: a craft names a recipe by its index; put it last instead if any test or save names a recipe by number (`rg -n "Craft \{|recipe: [0-9]" game/src front/src bench/src`).
- Change Arrow's and BroadheadArrow's head to `stocks: ["point"]`.
- In `data/entities/Wanderer.ron`, `Recipes(["Arrow", "Knap"])`.
- Leave `fixtures/data/` as it is (Decisions: content changes never go there).
- Run `UPDATE_FITS=1 cargo test -p game the_fit_table_is_current` and commit `data/fits.txt`; check it lists `Flint` under `Knap.core` and only `FlintPoint` and `RatTooth` under the arrows' heads.
- Run `cargo balance`; commit `bench/report.*` with the slice and name the numbers that moved in the report (arrows now need knapping).
- Run the whole `scripts/check.sh full`.

Done when: `scripts/check.sh full` is green, the balance report is committed with its moved numbers named, the slice is marked done and committed.

## Out of scope

- Ruining the input on a crude working, and a working that yields 0.
- A forge or any station a method needs; iron or any other new material.
- Stocks for products (a knife is not a chunk); taking apart into another stock.
- Showing a material's stock or workability in the inventory panel beyond `lore::inspect`'s line.
- The bench bot choosing to knap: it crafts what `craft::recipes` says is ready, as it does today.

## Connections

Exempt: extends crafting; its mechanisms (materials read by recipes, finds made through `craft::make`, skills trained by crafts) are listed in `docs/plans/crafting.md`.

## Relations

- part_of [[Plans]]
- builds_on [[crafting]]
- builds_on [[finds]]
- builds_on [[gdd]]
- builds_on [[0004-data-driven-blueprints]]
- builds_on [[0008-save-games]]
- builds_on [[0017-skills]]
- relates_to [[salvage]]
