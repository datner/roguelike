//! Crafting (docs/plans/crafting.md): materials with properties, what
//! creatures yield, and recipes over properties. Properties are listed in
//! `data/properties.ron`, recipes in `data/recipes.ron`; a material names its
//! own properties, and a product takes those of what went in.

use hecs::Entity;
use rand::RngExt;
use serde::Deserialize;

use crate::base::action::{Action, Asked, On, Rules};
use crate::base::blueprint::{BlueprintError, BlueprintId};
use crate::base::blueprints::{Blueprints, ComponentDef};
use crate::base::components::{Name, School};
use crate::base::damage_type::{Armor, DamageTypeId};
use crate::base::entity::{
    Focus, Found, Made, Material, OnHit, OnHitEntry, Position, Projectile, Quality, Recipes,
    Salvage, SpawnSeq, Weapon, Yields,
};
use crate::base::grammar::Subject;
use crate::base::reason::ReasonId;
use crate::base::resolve::{Mutate, Resolve};
use crate::base::spawn::Spawn;
use crate::base::state::GameState;
use crate::base::verbs::{Craft, Salvage as SalvageVerb};
use crate::base::view::ItemRef;
use crate::holding;

pub use crate::base::input::MAX_SLOTS;

/// One property a material can have.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PropertyDef {
    pub name: String,
    /// What it means, in a few words, for looking at a material.
    pub note: String,
    /// What it gives a product made with it.
    #[serde(default)]
    pub gives: Vec<Give>,
}

/// One shape a material comes in (docs/plans/stock.md), from `data/stocks.ron`.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StockDef {
    pub name: String,
    /// What it means, in a few words, for looking at a material.
    pub note: String,
}

/// What a property does to a product: small edits to the product's own
/// parts, so a crafted thing is an ordinary weapon or arrow to everything
/// that reads it. An edit to a part the product lacks does nothing.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub enum Give {
    /// Added to a weapon's or a missile's damage, both ends.
    Damage(i32),
    /// A kind of damage its blows carry as well.
    Kind(DamageTypeId),
    /// An effect (a blueprint name, checked at load) its melee blows that
    /// deal damage also apply, at `RIDER_BP`: a weapon's `OnHit` entry.
    Rider(String),
    /// Added to an armor's resistance to a kind of damage.
    Resist(DamageTypeId, i32),
    /// The school a focus is for.
    School(School),
}

/// The chance, out of `effect::BASIS_POINTS`, of a property's rider: a
/// bleeding cut's own, so a barbed edge is no better than a rusty knife at it
/// (`[Claude] draft`).
pub(crate) const RIDER_BP: u32 = 2500;

/// A recipe: what it makes from materials filling its slots.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RecipeDef {
    pub name: String,
    /// The product's blueprint, which the inputs' properties then edit; empty
    /// for a working.
    #[serde(default)]
    pub makes: String,
    /// A working's, in place of `makes`.
    #[serde(default)]
    pub shapes: Option<Shaping>,
    /// The role of the slot whose material names the product ("head": a flint
    /// arrow); none, the first slot.
    #[serde(default)]
    pub named_by: Option<String>,
    /// Can be made anywhere, not only at a workbench.
    #[serde(default)]
    pub field: bool,
    pub slots: Vec<Slot>,
    /// The skills it uses, by name: trained by it, and their level against
    /// `difficulty` decides how well it turns out.
    #[serde(default)]
    pub skills: Vec<String>,
    /// The level at which it comes out plain most of the time.
    #[serde(default)]
    pub difficulty: u32,
}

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

/// In percent, from the craft's level less the recipe's difficulty: crude
/// below it more often, fine above it sometimes.
fn quality(over: i64, roll: i64) -> Quality {
    let crude = (30 - 10 * over).clamp(0, 90);
    let fine = (5 * over).clamp(0, 50);
    if roll < crude {
        Quality::Crude
    } else if roll >= 100 - fine {
        Quality::Fine
    } else {
        Quality::Plain
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Slot {
    /// What the material is for ("edge"), for reading.
    pub role: String,
    /// The stocks it takes (data/stocks.ron), at least one.
    pub stocks: Vec<String>,
    /// The properties a material needs besides.
    #[serde(default)]
    pub needs: Vec<String>,
}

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
    /// The methods its material can be worked by, with their difficulty.
    pub workable: Vec<(String, u32)>,
}

impl Fitting {
    pub(crate) fn of_thing(reads: crate::base::state::Reads<'_>, thing: Entity) -> Self {
        Self {
            stock: reads
                .part::<crate::base::entity::Stock>(thing)
                .map(|s| s.0.clone()),
            properties: reads
                .part::<Material>(thing)
                .map(|m| m.0.clone())
                .unwrap_or_default(),
            workable: reads
                .part::<crate::base::entity::Workable>(thing)
                .map(|w| w.0.clone())
                .unwrap_or_default(),
        }
    }

    pub(crate) fn of_blueprint(blueprint: &crate::base::blueprints::ResolvedBlueprint) -> Self {
        let mut fitting = Self::default();
        for part in &blueprint.components {
            match part {
                ComponentDef::Stock(stock) => fitting.stock = Some(stock.0.clone()),
                ComponentDef::Material(material) => fitting.properties = material.0.clone(),
                ComponentDef::Workable(workable) => fitting.workable = workable.0.clone(),
                _ => {}
            }
        }
        fitting
    }
}

/// Whether a thing fills `slot` of `recipe`: its stock is one the slot takes,
/// it has every property the slot needs, and a working's method can work it.
/// The one test (docs/plans/stock.md).
pub(crate) fn fits(recipe: &RecipeDef, slot: &Slot, thing: &Fitting) -> bool {
    thing
        .stock
        .as_ref()
        .is_some_and(|stock| slot.stocks.contains(stock))
        && slot
            .needs
            .iter()
            .all(|need| thing.properties.contains(need))
        && recipe.shapes.as_ref().is_none_or(|shaping| {
            thing
                .workable
                .iter()
                .any(|(method, _)| method == &shaping.method)
        })
}

/// The name of the one resolved blueprint that is `input` made into `into`:
/// what a working produces (docs/plans/stock.md).
pub(crate) fn shaped(
    blueprints: &crate::base::blueprints::Blueprints,
    input: &str,
    into: &str,
) -> Option<String> {
    blueprints.all().find_map(|(_, blueprint)| {
        (blueprint.inherits.as_deref() == Some(input)
            && blueprint
                .components
                .iter()
                .any(|def| matches!(def, ComponentDef::Stock(s) if s.0 == into)))
        .then(|| blueprint.name.clone())
    })
}

/// Every recipe slot and the material blueprints that fit it, a line each
/// (`Arrow.shaft (flexible rod): Sapling`; `-` for none), in
/// recipe and slot order, materials by name: `data/fits.txt`, so a content
/// change that widens a slot shows in its diff (docs/plans/stock.md).
#[cfg(test)]
pub(crate) fn fit_table(blueprints: &crate::base::blueprints::Blueprints) -> String {
    let mut table = String::new();
    for recipe in crate::base::craft::recipe_defs(blueprints) {
        for slot in &recipe.slots {
            let mut names: Vec<&str> = blueprints
                .all()
                .filter(|(_, blueprint)| {
                    blueprint
                        .components
                        .iter()
                        .any(|part| matches!(part, ComponentDef::Material(_)))
                        && fits(recipe, slot, &Fitting::of_blueprint(blueprint))
                })
                .map(|(_, blueprint)| blueprint.name.as_str())
                .collect();
            names.sort_unstable();
            let names = if names.is_empty() {
                "-".to_string()
            } else {
                names.join(", ")
            };
            table.push_str(&format!(
                "{}.{} ({}): {names}\n",
                recipe.name,
                slot.role,
                slot.takes()
            ));
        }
    }
    table
}

/// "a flexible rod", "an iron bar".
fn a(words: &str) -> String {
    let article = if words.starts_with(['a', 'e', 'i', 'o', 'u']) {
        "an"
    } else {
        "a"
    };
    format!("{article} {words}")
}

/// What crafting reads from the content.
#[derive(Debug, Clone, Default)]
pub struct Crafting {
    pub stocks: Vec<StockDef>,
    pub properties: Vec<PropertyDef>,
    pub recipes: Vec<RecipeDef>,
}

/// `stocks.ron`, `properties.ron` and `recipes.ron`, each absent for none:
/// content without crafting needs none.
impl crate::content::Table for Crafting {
    const NAME: &'static str = "crafting";

    fn needs() -> Vec<std::any::TypeId> {
        crate::content::after_damage_types()
    }

    fn build(
        src: &dyn crate::content::Source,
        _: &crate::content::Content,
    ) -> Result<Self, BlueprintError> {
        let stocks: Vec<StockDef> = read_list(src, "stocks.ron")?;
        let properties: Vec<PropertyDef> = read_list(src, "properties.ron")?;
        let recipes: Vec<RecipeDef> = read_list(src, "recipes.ron")?;
        let twice = |names: Vec<&String>, what: &str| {
            names
                .iter()
                .enumerate()
                .find(|(i, name)| names[..*i].contains(name))
                .map(|(_, name)| BlueprintError::BadCraft(format!("{what} {name:?} listed twice")))
        };
        if let Some(err) = twice(stocks.iter().map(|s| &s.name).collect(), "stock") {
            return Err(err);
        }
        if let Some(err) = twice(properties.iter().map(|p| &p.name).collect(), "property") {
            return Err(err);
        }
        if let Some(err) = twice(recipes.iter().map(|r| &r.name).collect(), "recipe") {
            return Err(err);
        }
        Ok(Crafting {
            stocks,
            properties,
            recipes,
        })
    }
}

/// The properties, in `data/properties.ron`'s order; empty without crafting.
pub fn property_defs(blueprints: &Blueprints) -> &[PropertyDef] {
    blueprints
        .table::<Crafting>()
        .map_or(&[], |crafting| &crafting.properties)
}

pub fn stock_defs(blueprints: &Blueprints) -> &[StockDef] {
    blueprints
        .table::<Crafting>()
        .map_or(&[], |crafting| &crafting.stocks)
}

/// The recipes, in `data/recipes.ron`'s order; a craft names one by index.
pub fn recipe_defs(blueprints: &Blueprints) -> &[RecipeDef] {
    blueprints
        .table::<Crafting>()
        .map_or(&[], |crafting| &crafting.recipes)
}

/// The assembly's load step for crafting: checked against `blueprints`
/// (with their discoveries and sparks already set), then kept in their
/// tables.
pub(crate) fn check(
    blueprints: &mut Blueprints,
    content: &crate::content::Content,
) -> Result<(), BlueprintError> {
    let crafting = content.require::<Crafting>()?.clone();
    validate(blueprints, &crafting)?;
    blueprints.insert_table(crafting);
    Ok(())
}

/// `blueprints` with `crafting`, checked as a load checks it.
pub fn with_crafting(
    mut blueprints: Blueprints,
    crafting: Crafting,
) -> Result<Blueprints, BlueprintError> {
    validate(&blueprints, &crafting)?;
    blueprints.insert_table(crafting);
    Ok(blueprints)
}

/// `crafting`, unchecked: for tests that build recipes inline.
#[cfg(test)]
pub(crate) fn with_crafting_unchecked(
    mut blueprints: Blueprints,
    crafting: Crafting,
) -> Blueprints {
    blueprints.insert_table(crafting);
    blueprints
}

/// Every name crafting uses exists: a material's properties, a yield's
/// blueprint (at a chance no more than certain), a recipe's product and
/// the properties its slots need, and the recipes a creature knows; and
/// no recipe has more than `MAX_SLOTS` slots. So none fails during
/// play.
fn validate(blueprints: &Blueprints, crafting: &Crafting) -> Result<(), BlueprintError> {
    let resolved = || blueprints.all().map(|(_, blueprint)| blueprint);
    let bad = |why: String| Err(BlueprintError::BadCraft(why));
    let properties = &crafting.properties;
    let property = |name: &String| properties.iter().any(|known| &known.name == name);
    for give in properties.iter().flat_map(|p| &p.gives) {
        if let Give::Rider(effect) = give
            && blueprints.id(effect).is_none()
        {
            return bad(format!("a property's rider is unknown {effect:?}"));
        }
    }
    for recipe in &crafting.recipes {
        if let Some(shaping) = &recipe.shapes {
            if !recipe.makes.is_empty() {
                return bad(format!("recipe {:?} both makes and shapes", recipe.name));
            }
            if recipe.slots.len() != 1 {
                return bad(format!(
                    "recipe {:?} works one thing, not {}",
                    recipe.name,
                    recipe.slots.len()
                ));
            }
            if !crafting
                .stocks
                .iter()
                .any(|known| known.name == shaping.into)
            {
                return bad(format!(
                    "recipe {:?} shapes into unknown stock {:?}",
                    recipe.name, shaping.into
                ));
            }
            if shaping.yields.0 == 0 || shaping.yields.0 > shaping.yields.1 {
                return bad(format!(
                    "recipe {:?} yields {} to {}",
                    recipe.name, shaping.yields.0, shaping.yields.1
                ));
            }
            for blueprint in resolved() {
                let material = blueprint
                    .components
                    .iter()
                    .any(|def| matches!(def, ComponentDef::Material(_)));
                if material
                    && fits(recipe, &recipe.slots[0], &Fitting::of_blueprint(blueprint))
                    && shaped(blueprints, &blueprint.name, &shaping.into).is_none()
                {
                    return bad(format!(
                        "{:?} has no {:?} to be worked into",
                        blueprint.name, shaping.into
                    ));
                }
            }
        } else if blueprints.id(&recipe.makes).is_none() {
            return bad(format!(
                "recipe {:?} makes unknown {:?}",
                recipe.name, recipe.makes
            ));
        }
        if recipe.slots.is_empty() || recipe.slots.len() > MAX_SLOTS {
            return bad(format!(
                "recipe {:?} has {} slots, not 1 to {}",
                recipe.name,
                recipe.slots.len(),
                MAX_SLOTS
            ));
        }
        if let Some(skill) = recipe
            .skills
            .iter()
            .find(|s| blueprints.skills().id(s).is_none())
        {
            return bad(format!(
                "recipe {:?} uses unknown skill {skill:?}",
                recipe.name
            ));
        }
        if let Some(need) = recipe
            .slots
            .iter()
            .flat_map(|s| &s.needs)
            .find(|n| !property(n))
        {
            return bad(format!(
                "recipe {:?} needs unknown property {need:?}",
                recipe.name
            ));
        }
        if let Some(role) = &recipe.named_by
            && !recipe.slots.iter().any(|s| &s.role == role)
        {
            return bad(format!(
                "recipe {:?} is named by unknown slot {role:?}",
                recipe.name
            ));
        }
        if recipe.slots.iter().any(|s| s.stocks.is_empty()) {
            return bad(format!(
                "recipe {:?} has a slot that takes no stock",
                recipe.name
            ));
        }
        if let Some(stock) = recipe
            .slots
            .iter()
            .flat_map(|s| &s.stocks)
            .find(|s| !crafting.stocks.iter().any(|known| &known.name == *s))
        {
            return bad(format!(
                "recipe {:?} takes unknown stock {stock:?}",
                recipe.name
            ));
        }
    }
    let recipe_known = |name: &String| crafting.recipes.iter().any(|recipe| &recipe.name == name);
    for blueprint in resolved() {
        for def in &blueprint.components {
            if let ComponentDef::Workable(workable) = def
                && let Some((method, _)) = workable.0.iter().find(|(method, _)| {
                    !crafting.recipes.iter().any(|recipe| {
                        recipe
                            .shapes
                            .as_ref()
                            .is_some_and(|shaping| &shaping.method == method)
                    })
                })
            {
                return bad(format!(
                    "{:?} is workable by unknown method {method:?}",
                    blueprint.name
                ));
            }
        }
    }
    for recipe in &crafting.recipes {
        if let Some(shaping) = &recipe.shapes {
            let named = resolved().any(|blueprint| {
                blueprint.components.iter().any(|def| {
                    matches!(def, ComponentDef::Workable(w)
                        if w.0.iter().any(|(m, _)| m == &shaping.method))
                })
            });
            if !named {
                return bad(format!(
                    "recipe {:?} works by {:?}, which nothing is workable by",
                    recipe.name, shaping.method
                ));
            }
        }
    }
    if let Some(name) = crate::base::spark::sparks(blueprints)
        .values()
        .flatten()
        .filter_map(crate::base::spark::Gift::recipe)
        .find(|name| !recipe_known(name))
    {
        return bad(format!("a spark grants unknown recipe {name:?}"));
    }
    for discovery in crate::base::discovery::discoveries(blueprints) {
        if let crate::base::discovery::Granted::Recipe(name) = &discovery.grants
            && !recipe_known(name)
        {
            return bad(format!(
                "discovery {:?} grants unknown recipe {name:?}",
                discovery.name
            ));
        }
    }
    for blueprint in resolved() {
        for def in &blueprint.components {
            match def {
                ComponentDef::Salvage(salvage) => {
                    if let Some(recipe) = salvage.recipe.as_ref().filter(|r| !recipe_known(r)) {
                        return bad(format!(
                            "{:?} teaches unknown recipe {recipe:?}",
                            blueprint.name
                        ));
                    }
                    if let Some(part) = salvage.returns.iter().find(|p| blueprints.id(p).is_none())
                    {
                        return bad(format!("{:?} returns unknown {part:?}", blueprint.name));
                    }
                }
                ComponentDef::Recipes(known) => {
                    for name in &known.0 {
                        if !crafting.recipes.iter().any(|recipe| &recipe.name == name) {
                            return bad(format!(
                                "{:?} knows unknown recipe {name:?}",
                                blueprint.name
                            ));
                        }
                    }
                }
                ComponentDef::Material(material) => {
                    for property in &material.0 {
                        if !properties.iter().any(|known| &known.name == property) {
                            return bad(format!(
                                "{:?} has unknown property {property:?}",
                                blueprint.name
                            ));
                        }
                    }
                    if !blueprint
                        .components
                        .iter()
                        .any(|def| matches!(def, ComponentDef::Stock(_)))
                    {
                        return bad(format!("{:?} is a material with no stock", blueprint.name));
                    }
                }
                ComponentDef::Stock(stock) => {
                    if !crafting.stocks.iter().any(|known| known.name == stock.0) {
                        return bad(format!(
                            "{:?} has unknown stock {:?}",
                            blueprint.name, stock.0
                        ));
                    }
                }
                ComponentDef::Yields(yields) => {
                    for entry in &yields.0 {
                        if blueprints.id(&entry.blueprint).is_none() {
                            return bad(format!(
                                "{:?} yields unknown {:?}",
                                blueprint.name, entry.blueprint
                            ));
                        }
                        if entry.chance_bp > 10_000 {
                            return bad(format!(
                                "{:?} yields {:?} at over 10000 bp",
                                blueprint.name, entry.blueprint
                            ));
                        }
                    }
                }
                _ => {}
            }
        }
    }
    Ok(())
}

fn read_list<T: serde::de::DeserializeOwned>(
    src: &dyn crate::content::Source,
    path: &str,
) -> Result<Vec<T>, BlueprintError> {
    Ok(crate::content::optional(src, path)?.unwrap_or_default())
}

/// A craft that can go ahead: the recipe and the material filling each slot.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Ready {
    pub recipe: u32,
    pub inputs: Vec<Entity>,
}

/// Whether `actor` can make recipe `recipe` now, and from what: the one
/// check, shared by the command, refused input and the recipe list. A slot
/// with a chosen material takes it; an empty one takes the first carried
/// material, by `SpawnSeq`, that fits and is not already used.
pub(crate) fn ready(
    state: &GameState,
    actor: Entity,
    recipe: u32,
    chosen: [Option<Entity>; MAX_SLOTS],
) -> Result<Ready, String> {
    let recipes = crate::base::craft::recipe_defs(&state.blueprints);
    let Some(def) = usize::try_from(recipe).ok().and_then(|i| recipes.get(i)) else {
        return Err("There is no such recipe.".into());
    };
    let known = state
        .part::<Recipes>(actor)
        .is_some_and(|known| known.0.contains(&def.name));
    if !known {
        return Err(format!(
            "You don't know how to make {}.",
            def.name.to_lowercase()
        ));
    }
    if !def.field && !at_workbench(state, actor) {
        return Err("You need a workbench for that.".into());
    }
    let mut carried: Vec<(SpawnSeq, Entity)> = holding::carried(state.reads(), actor)
        .into_iter()
        .filter_map(|thing| Some((*state.part::<SpawnSeq>(thing)?, thing)))
        .collect();
    carried.sort();
    let fits =
        |thing: Entity, slot: &Slot| fits(def, slot, &Fitting::of_thing(state.reads(), thing));
    let mut inputs: Vec<Entity> = Vec::with_capacity(def.slots.len());
    for (slot, choice) in def.slots.iter().zip(chosen) {
        let input = match choice {
            Some(thing) => {
                let noun = Subject::of(state.reads(), thing).noun().to_string();
                if !carried.iter().any(|&(_, c)| c == thing) {
                    return Err(format!("You do not carry {noun}."));
                }
                if inputs.contains(&thing) {
                    return Err(format!(
                        "{} already goes into another part.",
                        crate::base::grammar::capitalize(&noun)
                    ));
                }
                if !fits(thing, slot) {
                    return Err(format!(
                        "{} won't do for the {}: it takes {}.",
                        crate::base::grammar::capitalize(&noun),
                        slot.role,
                        a(&slot.takes())
                    ));
                }
                thing
            }
            None => carried
                .iter()
                .map(|&(_, thing)| thing)
                .find(|&thing| !inputs.contains(&thing) && fits(thing, slot))
                .ok_or_else(|| format!("You have no {} for the {}.", slot.takes(), slot.role))?,
        };
        inputs.push(input);
    }
    Ok(Ready { recipe, inputs })
}

/// A recipe as a frontend shows it: what it makes, and for each slot what
/// fits and what would be used.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RecipeView {
    /// What `PlayerAction::Craft` names it by.
    pub recipe: u32,
    pub name: String,
    /// The product's noun ("arrow").
    pub makes: String,
    /// Made anywhere, not only at a workbench.
    pub field: bool,
    pub slots: Vec<SlotView>,
    /// Why it can't be made now, as `craft::ready` says; `None` if it can.
    pub blocked: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SlotView {
    pub role: String,
    /// What fills it, in words (`Slot::takes`).
    pub takes: String,
    /// Every carried material that fits, oldest first, with its noun.
    pub fits: Vec<(ItemRef, String)>,
    /// What would fill it, if the craft can go ahead.
    pub uses: Option<String>,
}

/// Every known recipe, those that can be made now first (then in list
/// order), each with nothing chosen by hand.
pub fn recipes(state: &GameState) -> Vec<RecipeView> {
    let known = state
        .part::<Recipes>(state.player())
        .map(|known| known.0.clone())
        .unwrap_or_default();
    let mut views: Vec<RecipeView> = (0..)
        .zip(crate::base::craft::recipe_defs(&state.blueprints))
        .filter(|(_, def)| known.contains(&def.name))
        .filter_map(|(index, _)| recipe(state, index, [None; MAX_SLOTS]))
        .collect();
    views.sort_by_key(|view| view.blocked.is_some());
    views
}

/// Recipe `index` with `chosen` materials for its slots, as it would go.
pub fn recipe(
    state: &GameState,
    index: u32,
    chosen: [Option<ItemRef>; MAX_SLOTS],
) -> Option<RecipeView> {
    let def =
        crate::base::craft::recipe_defs(&state.blueprints).get(usize::try_from(index).ok()?)?;

    let player = state.player();
    let carried = holding::carried(state.reads(), player);
    let mut found = [None; MAX_SLOTS];
    for (slot, choice) in found.iter_mut().zip(chosen) {
        *slot = choice.and_then(|choice| choice.find(state.reads(), &carried));
    }
    let ready = ready(state, player, index, found);
    let noun = |thing: Entity| Subject::of(state.reads(), thing).noun().to_string();
    let mut materials: Vec<(SpawnSeq, Entity)> = carried
        .iter()
        .filter_map(|&thing| Some((*state.part::<SpawnSeq>(thing)?, thing)))
        .collect();
    materials.sort();
    let slots = def
        .slots
        .iter()
        .enumerate()
        .map(|(i, slot)| SlotView {
            role: slot.role.clone(),
            takes: slot.takes(),
            fits: materials
                .iter()
                .filter(|&&(_, thing)| fits(def, slot, &Fitting::of_thing(state.reads(), thing)))
                .map(|&(seq, thing)| (ItemRef(seq), noun(thing)))
                .collect(),
            uses: ready
                .as_ref()
                .ok()
                .and_then(|r| r.inputs.get(i))
                .map(|&t| noun(t)),
        })
        .collect();
    let makes = match &def.shapes {
        Some(shaping) => shaping.into.clone(),
        None => state
            .blueprints
            .get(&def.makes)
            .and_then(|b| b.noun())
            .unwrap_or(&def.makes)
            .to_string(),
    };
    Some(RecipeView {
        recipe: index,
        name: def.name.clone(),
        makes,
        field: def.field,
        slots,
        blocked: ready.err(),
    })
}

/// `learn` through an applier's mutation capability.
pub(crate) fn learn_resolve(r: &mut Resolve<'_>, learner: Entity, recipe: &str) {
    let mut known = r
        .reads()
        .part::<Recipes>(learner)
        .map(|known| (*known).clone())
        .unwrap_or_default();
    if known.0.iter().any(|name| name == recipe) {
        return;
    }
    known.0.push(recipe.to_string());
    r.give(learner, known);
    let message = Subject::of(r.reads(), learner)
        .sentence("learn", &format!("to make {}", recipe.to_lowercase()));
    r.beside().log.push(message);
}

/// `learner` comes to know `recipe`, by name, unless it already does.
pub(crate) fn learn(on: &mut impl Mutate, learner: Entity, recipe: &str) {
    let mut known = on
        .reads()
        .part::<Recipes>(learner)
        .map(|known| (*known).clone())
        .unwrap_or_default();
    if known.0.iter().any(|name| name == recipe) {
        return;
    }
    known.0.push(recipe.to_string());
    on.give(learner, known);
    let message = Subject::of(on.reads(), learner)
        .sentence("learn", &format!("to make {}", recipe.to_lowercase()));
    on.beside().log.push(message);
}

/// Why `item` can't be taken apart by `actor` now, shared by the applier and
/// `reject_input` so a refusal logs its reason and costs no time. A thing
/// with nothing to return whose recipe is known is refused: taking it apart
/// would only destroy it.
pub(crate) fn salvageable(
    state: &GameState,
    actor: Entity,
    item: Entity,
) -> Result<(), &'static str> {
    if !holding::carried(state.reads(), actor).contains(&item) {
        return Err("You do not carry that.");
    }
    let Some(salvage) = state.part::<Salvage>(item) else {
        return Err("You cannot take that apart.");
    };
    let Some(recipe) = &salvage.recipe else {
        if salvage.returns.is_empty() {
            return Err("There is nothing worth keeping in it.");
        }
        return Ok(());
    };
    let knows = state
        .part::<Recipes>(actor)
        .is_some_and(|known| known.0.contains(recipe));
    if salvage.returns.is_empty() && knows {
        return Err("It is scrap already. Apart, it would be smaller scrap.");
    }
    Ok(())
}

/// What taking a thing apart gives, as a fact: each return's noun, then
/// the recipe as `learn` words it ("sapling, how to make shortbow").
pub(crate) fn salvage_gives(state: &GameState, salvage: &Salvage) -> String {
    let mut parts: Vec<String> = salvage
        .returns
        .iter()
        .map(|part| {
            let noun = state.blueprints.get(part).and_then(|b| b.noun());
            noun.unwrap_or(part).to_string()
        })
        .collect();
    if let Some(recipe) = &salvage.recipe {
        parts.push(format!("how to make {}", recipe.to_lowercase()));
    }
    parts.join(", ")
}

/// "a sapling", "an arrow".
fn with_article(noun: &str) -> String {
    let article = if noun.starts_with(['a', 'e', 'i', 'o', 'u']) {
        "an"
    } else {
        "a"
    };
    format!("{article} {noun}")
}

/// `salvage` through the applier's capability.
pub(crate) fn salvage_resolve(r: &mut Resolve<'_>, actor: Entity, item: Entity) {
    if salvageable(r.state(), actor, item).is_err() {
        return;
    }
    let Some(salvage) = r.state().part::<Salvage>(item).map(|s| (*s).clone()) else {
        return;
    };
    let who = Subject::of(r.state().reads(), actor);
    let message = who.sentence(
        "take",
        &format!("{} apart", Subject::of(r.state().reads(), item).noun()),
    );
    r.beside().log.push(message);
    r.unstow(actor, item);
    crate::holding::drop_with_holdings(r, item);
    let mut kept = Vec::new();
    for part in &salvage.returns {
        if r.spawn(Spawn::blueprint(part).carried_by(actor)).is_ok() {
            let noun = r.state().blueprints.get(part).and_then(|b| b.noun());
            kept.push(with_article(noun.unwrap_or(part)));
        }
    }
    if let Some((last, rest)) = kept.split_last() {
        let list = if rest.is_empty() {
            last.clone()
        } else {
            format!("{} and {last}", rest.join(", "))
        };
        r.beside().log.push(who.sentence("keep", &list));
    }
    if let Some(recipe) = &salvage.recipe {
        learn(r, actor, recipe);
    }
}

/// `Salvage`'s rules: everything but the Do is the verb's own (the `plain!` price and
/// participants). The Do still runs on the whole state: its helpers (`skill::grow`,
/// `hint::fire`, `holding`) belong to other pieces and move with them (slice 12).
pub(crate) struct SalvageRules;

impl Rules<SalvageVerb> for SalvageRules {
    fn on(verb: &SalvageVerb, state: &GameState) -> On {
        verb.on(state)
    }
    fn cost(verb: &SalvageVerb, state: &GameState) -> Option<i64> {
        verb.cost(state)
    }
    fn ask(verb: &SalvageVerb, state: &GameState) {
        verb.ask(state);
    }
    fn settle(_verb: &SalvageVerb, _state: &GameState, _ask: ()) {}
    fn unreachable(
        _verb: &SalvageVerb,
        _state: &GameState,
        _action: &Action,
        _ask: &(),
    ) -> Option<ReasonId> {
        None
    }
    fn provokes(
        _verb: &SalvageVerb,
        _state: &GameState,
        _ask: &(),
    ) -> Option<crate::base::provoked::Provoked> {
        None
    }

    fn act(verb: SalvageVerb, r: &mut Resolve<'_>, _action: &Action, _asked: Asked<()>) {
        salvage_resolve(r, verb.actor, verb.item);
    }
}

/// On or beside a workbench.
fn at_workbench(state: &GameState, actor: Entity) -> bool {
    let Some(at) = state.part::<Position>(actor).map(|at| *at) else {
        return false;
    };
    (-1..=1).any(|dy| {
        (-1..=1).any(|dx| {
            state.board.terrain.get(at.x + dx, at.y + dy) == Some(&crate::map::Tile::Workbench)
        })
    })
}

/// `craft` through the applier's capability.
pub(crate) fn craft_resolve(
    r: &mut Resolve<'_>,
    actor: Entity,
    recipe: u32,
    chosen: [Option<Entity>; MAX_SLOTS],
) {
    let ready = match ready(r.state(), actor, recipe, chosen) {
        Ok(ready) => ready,
        Err(why) => {
            r.beside().log.push(why);
            return;
        }
    };
    let Some(def) = usize::try_from(ready.recipe)
        .ok()
        .and_then(|i| crate::base::craft::recipe_defs(&r.state().blueprints).get(i))
        .cloned()
    else {
        return;
    };
    let materials: Vec<BlueprintId> = ready
        .inputs
        .iter()
        .filter_map(|&input| {
            let made = r.state().part::<Made>(input)?;
            r.state().blueprints.id(&made.0)
        })
        .collect();
    let properties = properties_of(r.state(), &materials);
    let book = r.state().blueprints.skills().clone();
    let skills: Vec<_> = def.skills.iter().filter_map(|name| book.id(name)).collect();
    let level = crate::base::skill_book::effective(r.state().reads(), &book, actor, &skills);
    let hardness = def
        .shapes
        .as_ref()
        .and_then(|shaping| {
            let input = *ready.inputs.first()?;
            Fitting::of_thing(r.state().reads(), input)
                .workable
                .into_iter()
                .find_map(|(method, number)| (method == shaping.method).then_some(number))
        })
        .unwrap_or(0);
    let over = i64::from(level) - i64::from(def.difficulty + hardness);
    let made = quality(over, r.beside().rngs.craft.random_range(0..100));
    let share =
        (crate::base::skill_book::BASE_XP / u32::try_from(ready.inputs.len()).unwrap_or(1)).max(1);
    for &input in &ready.inputs {
        crate::base::skill_book::grow_resolve(r, actor, &skills, input, share);
    }
    for &input in &ready.inputs {
        r.unstow(actor, input);
        crate::holding::drop_with_holdings(r, input);
    }
    let (count, quality) = match &def.shapes {
        None => (1, made),
        Some(shaping) => (
            match made {
                Quality::Crude => shaping.yields.0,
                Quality::Plain => (shaping.yields.0 + shaping.yields.1) / 2,
                Quality::Fine => shaping.yields.1,
            },
            Quality::Plain,
        ),
    };
    let Some(first) = make_resolve(r, &def, &materials, quality, Some(actor)) else {
        return;
    };
    for _ in 1..count {
        make_resolve(r, &def, &materials, quality, Some(actor));
    }
    let thing = Subject::of(r.state().reads(), first);
    let mut line = Subject::of(r.state().reads(), actor).sentence("make", thing.noun());
    if count > 1 {
        let stem = line.strip_suffix('.').unwrap_or(&line).to_string();
        line = format!("{stem} ({count} in all).");
    }
    r.beside().log.push(line);
    let fresh = crate::base::hint::fresh(r.state(), crate::base::hint::Trigger::Workbench);
    let beside = r.beside();
    crate::base::hint::keep(beside.log, beside.kept, fresh);
    if properties.iter().any(|property| property == "rare") {
        crate::base::discovery::inspire_resolve(r, actor);
    }
}

/// `Craft`'s rules: everything but the Do is the verb's own (the `plain!` price and
/// participants). The Do still runs on the whole state: its helpers (`skill::grow`,
/// `hint::fire`, `holding`) belong to other pieces and move with them (slice 12).
pub(crate) struct CraftRules;

impl Rules<Craft> for CraftRules {
    fn on(verb: &Craft, state: &GameState) -> On {
        verb.on(state)
    }
    fn cost(verb: &Craft, state: &GameState) -> Option<i64> {
        verb.cost(state)
    }
    fn ask(verb: &Craft, state: &GameState) {
        verb.ask(state);
    }
    fn settle(_verb: &Craft, _state: &GameState, _ask: ()) {}
    fn unreachable(
        _verb: &Craft,
        _state: &GameState,
        _action: &Action,
        _ask: &(),
    ) -> Option<ReasonId> {
        None
    }
    fn provokes(
        _verb: &Craft,
        _state: &GameState,
        _ask: &(),
    ) -> Option<crate::base::provoked::Provoked> {
        None
    }

    fn act(verb: Craft, r: &mut Resolve<'_>, _action: &Action, _asked: Asked<()>) {
        craft_resolve(r, verb.actor, verb.recipe, verb.inputs);
    }
}

/// The properties of `materials`, each once, in name order.
fn properties_of(state: &GameState, materials: &[BlueprintId]) -> Vec<String> {
    let mut properties: Vec<String> = materials
        .iter()
        .filter_map(|&id| state.blueprints.by_id(id))
        .flat_map(|blueprint| &blueprint.components)
        .filter_map(|part| match part {
            ComponentDef::Material(material) => Some(material.0.clone()),
            _ => None,
        })
        .flatten()
        .collect();
    properties.sort();
    properties.dedup();
    properties
}

/// `name` with `called` before it, unless it already has that word: a jerkin
/// of hides is not "hide hide jerkin".
fn called_name(name: &str, called: &str) -> String {
    if name.split_whitespace().any(|word| word == called) {
        name.to_string()
    } else {
        format!("{called} {name}")
    }
}

/// The blueprint `recipe` makes from `materials`: its `makes`, or for a
/// working the first material's child in the stock it works into.
fn product(state: &GameState, recipe: &RecipeDef, materials: &[BlueprintId]) -> Option<String> {
    match &recipe.shapes {
        None => Some(recipe.makes.clone()),
        Some(shaping) => {
            let input = state.blueprints.by_id(*materials.first()?)?;
            shaped(&state.blueprints, &input.name, &shaping.into)
        }
    }
}

/// Makes what `recipe` makes from `materials`, one per slot in order: spawns
/// the product (carried by `carrier`, else nowhere, for a find to place),
/// names it by the `named_by` slot's material's `Called` (else the first's),
/// sets its quality and applies every property's gives. `craft` calls it
/// after using its inputs up, with the quality it rolled; a rolled find calls
/// it with no carrier and `Plain`.
pub(crate) fn make(
    state: &mut GameState,
    recipe: &RecipeDef,
    materials: &[BlueprintId],
    quality: Quality,
    carrier: Option<Entity>,
) -> Option<Entity> {
    let name = product(state, recipe, materials)?;
    let mut spawn = Spawn::blueprint(&name);
    if let Some(carrier) = carrier {
        spawn = spawn.carried_by(carrier);
    }
    let product = state.spawn(spawn).ok()?;
    if recipe.shapes.is_some() {
        // A working's child is a whole blueprint: no renaming, no gives.
        set_quality(state, product, quality);
        return Some(product);
    }
    let at = recipe
        .named_by
        .as_ref()
        .and_then(|role| recipe.slots.iter().position(|s| &s.role == role))
        .unwrap_or(0);
    let called = materials
        .get(at)
        .and_then(|&id| state.blueprints.by_id(id))
        .and_then(|blueprint| {
            blueprint.components.iter().find_map(|part| match part {
                ComponentDef::Called(called) => Some(called.0.clone()),
                _ => None,
            })
        });
    if let Some(called) = called {
        rename(state, product, |name| called_name(name, &called));
    }
    set_quality(state, product, quality);
    let gives: Vec<Give> = properties_of(state, materials)
        .iter()
        .filter_map(|name| {
            crate::base::craft::property_defs(&state.blueprints)
                .iter()
                .find(|p| &p.name == name)
        })
        .flat_map(|property| property.gives.clone())
        .collect();
    for give in gives {
        apply(state, product, give);
    }
    Some(product)
}

/// `make` through the applier's capability.
pub(crate) fn make_resolve(
    r: &mut Resolve<'_>,
    recipe: &RecipeDef,
    materials: &[BlueprintId],
    quality: Quality,
    carrier: Option<Entity>,
) -> Option<Entity> {
    let name = product(r.state(), recipe, materials)?;
    let mut spawn = Spawn::blueprint(&name);
    if let Some(carrier) = carrier {
        spawn = spawn.carried_by(carrier);
    }
    let product = r.spawn(spawn).ok()?;
    if recipe.shapes.is_some() {
        set_quality(r, product, quality);
        return Some(product);
    }
    let at = recipe
        .named_by
        .as_ref()
        .and_then(|role| recipe.slots.iter().position(|s| &s.role == role))
        .unwrap_or(0);
    let called = materials
        .get(at)
        .and_then(|&id| r.state().blueprints.by_id(id))
        .and_then(|blueprint| {
            blueprint.components.iter().find_map(|part| match part {
                ComponentDef::Called(called) => Some(called.0.clone()),
                _ => None,
            })
        });
    if let Some(called) = called {
        rename(r, product, |name| called_name(name, &called));
    }
    set_quality(r, product, quality);
    let gives: Vec<Give> = properties_of(r.state(), materials)
        .iter()
        .filter_map(|name| {
            crate::base::craft::property_defs(&r.state().blueprints)
                .iter()
                .find(|p| &p.name == name)
        })
        .flat_map(|property| property.gives.clone())
        .collect();
    for give in gives {
        apply_resolve(r, product, give);
    }
    Some(product)
}

/// Marks `product` with how it turned out: one off its damage or armor, and
/// its name says so unless it is plain.
fn set_quality(on: &mut impl Mutate, product: Entity, made: Quality) {
    let (shift, word) = match made {
        Quality::Crude => (-1, Some("crude")),
        Quality::Plain => (0, None),
        Quality::Fine => (1, Some("fine")),
    };
    restat(on, product, |w| w.shifted(shift), |m| m.shifted(shift));
    if let Some(armor) = on.reads().part::<Armor>(product).map(|a| *a) {
        on.give(product, armor.shifted_physical(shift));
    }
    if let Some(word) = word {
        rename(on, product, |name| format!("{word} {name}"));
    }
    on.give(product, made);
}

/// Replaces `product`'s weapon and missile parts, whichever it has, with what
/// `weapon` and `missile` make of them. Crafting changes a part only through
/// that part's own methods, so the rules for a sane damage range stay with
/// the part (`entity.rs`), not here.
fn restat(
    on: &mut impl Mutate,
    product: Entity,
    weapon: impl FnOnce(Weapon) -> Weapon,
    missile: impl FnOnce(Projectile) -> Projectile,
) {
    if let Some(w) = on.reads().part::<Weapon>(product).map(|w| *w) {
        on.give(product, weapon(w));
    }
    if let Some(m) = on.reads().part::<Projectile>(product).map(|m| *m) {
        on.give(product, missile(m));
    }
}

fn rename(on: &mut impl Mutate, product: Entity, to: impl FnOnce(&str) -> String) {
    if let Some(name) = on.reads().part::<Name>(product).map(|n| to(&n.0)) {
        on.give(product, Name(name));
    }
}

fn apply(state: &mut GameState, product: Entity, give: Give) {
    match give {
        Give::Damage(more) => restat(state, product, |w| w.plus(more), |m| m.plus(more)),
        Give::Kind(kind) => restat(state, product, |w| w.dealing(kind), |m| m.dealing(kind)),
        Give::Rider(name) => {
            let Some(effect) = state.blueprints.id(&name) else {
                return;
            };
            let entry = OnHitEntry {
                effect,
                chance_bp: RIDER_BP,
                on_graze: false,
            };
            if !state.reads().part::<Weapon>(product).is_some() {
                return;
            }
            let mut riders = state
                .part::<OnHit>(product)
                .map_or_else(Vec::new, |on_hit| on_hit.0.clone());
            if !riders.contains(&entry) {
                riders.push(entry);
            }
            state.give(product, OnHit(riders));
        }
        Give::Resist(kind, more) => {
            if let Some(armor) = state.part::<Armor>(product).map(|a| *a) {
                state.give(product, armor.plus(Armor::only(kind, more)));
            }
        }
        Give::School(school) => {
            if let Some(focus) = state.part::<Focus>(product).map(|f| *f) {
                state.give(product, Focus { school, ..focus });
            }
        }
    }
}

fn apply_resolve(r: &mut Resolve<'_>, product: Entity, give: Give) {
    match give {
        Give::Damage(more) => restat(r, product, |w| w.plus(more), |m| m.plus(more)),
        Give::Kind(kind) => restat(r, product, |w| w.dealing(kind), |m| m.dealing(kind)),
        Give::Rider(name) => {
            let Some(effect) = r.state().blueprints.id(&name) else {
                return;
            };
            let entry = OnHitEntry {
                effect,
                chance_bp: RIDER_BP,
                on_graze: false,
            };
            if !r.state().reads().part::<Weapon>(product).is_some() {
                return;
            }
            let mut riders = r
                .state()
                .part::<OnHit>(product)
                .map_or_else(Vec::new, |on_hit| on_hit.0.clone());
            if !riders.contains(&entry) {
                riders.push(entry);
            }
            r.give(product, OnHit(riders));
        }
        Give::Resist(kind, more) => {
            if let Some(armor) = r.state().part::<Armor>(product).map(|a| *a) {
                r.give(product, armor.plus(Armor::only(kind, more)));
            }
        }
        Give::School(school) => {
            if let Some(focus) = r.state().part::<Focus>(product).map(|f| *f) {
                r.give(product, Focus { school, ..focus });
            }
        }
    }
}

/// Basis points: 10000 is certain.
const CERTAIN_BP: u32 = 10_000;

/// `dead` leaves what its `Yields` lists on its tile, each at its chance.
/// Called by `die` before the body is gone.
pub(crate) fn leave_yields(r: &mut Resolve<'_>, dead: Entity) {
    let Some(at) = r.state().part::<Position>(dead).map(|position| *position) else {
        return;
    };
    let Some(yields) = r.state().part::<Yields>(dead).map(|y| y.0.clone()) else {
        return;
    };
    let seen = r.state().board.memory.visible.get(at.x, at.y) == Some(&true);
    let player = r.state().player();
    let scavenging = r
        .state()
        .blueprints
        .skills()
        .core()
        .map(|core| core.scavenging);
    let level = scavenging.map_or(0, |skill| {
        crate::base::skill_book::level(crate::base::skill_book::xp(r.reads(), player, skill))
    });
    for entry in yields {
        let chance = entry.chance_bp + level * SCAVENGING_BP_PER_LEVEL;
        if r.beside().rngs.craft.random_range(0..CERTAIN_BP) >= chance {
            continue;
        }
        let Ok(thing) = r.spawn(Spawn::blueprint(&entry.blueprint).at(at.x, at.y)) else {
            continue;
        };
        if seen {
            // Seen falling, so it is found, like a dropped item.
            r.give(thing, Found);
            let left = Subject::of(r.reads(), thing);
            let line = Subject::of(r.reads(), dead).sentence("leave", left.noun());
            r.beside().log.push(line);
            // Picking over what a fight left trains Scavenging, by the kind
            // of creature (ADR 0017).
            if let Some(skill) = scavenging {
                crate::base::skill_book::train_resolve(
                    r,
                    player,
                    &[skill],
                    dead,
                    crate::base::skill_book::BASE_XP / 2,
                );
            }
        }
    }
}

/// What a level of Scavenging adds to every yield's chance.
const SCAVENGING_BP_PER_LEVEL: u32 = 250;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::blueprint::ComponentDef;
    use crate::entity::{Item, Name, Yield};
    use crate::testkit::Kit;
    use crate::testkit::bare_state;
    use crate::testkit::thing;
    use crate::verbs::Die;

    fn bones_at(state: &GameState, at: (i32, i32)) -> usize {
        state
            .reads()
            .select::<(&Name, &Position)>()
            .iter()
            .filter(|(name, pos)| name.0 == "bone" && (pos.x, pos.y) == at)
            .count()
    }

    fn yielder(state: &mut GameState, chance_bp: u32) -> Entity {
        thing("goblin")
            .at(2, 1)
            .health(1)
            .hostile()
            .with(Yields(vec![Yield {
                blueprint: "Bone".into(),
                chance_bp,
            }]))
            .make(state)
    }

    #[test]
    fn a_death_leaves_what_it_yields_where_it_fell() {
        let mut state = bare_state();
        let goblin = yielder(&mut state, CERTAIN_BP);
        state.run(Die { entity: goblin }.into());
        assert_eq!(bones_at(&state, (2, 1)), 1);
        let never = yielder(&mut state, 0);
        state.run(Die { entity: never }.into());
        assert_eq!(bones_at(&state, (2, 1)), 1, "a zero chance never yields");
        let bone = state
            .reads()
            .select::<(Entity, &Name)>()
            .iter()
            .find(|(_, name)| name.0 == "bone")
            .map(|(entity, _)| entity)
            .unwrap();
        assert!(state.reads().part::<Item>(bone).is_some());
    }

    #[test]
    fn scavenging_grows_on_what_kills_leave_and_makes_them_leave_more() {
        let left = |level: u32| {
            let mut total = 0;
            for seed in 0..100 {
                let mut state = bare_state();
                crate::testkit::see_everything(&mut state);
                state.rngs.craft = rand_pcg::Pcg64::new(seed, crate::rng::stream::CRAFT);
                let core = state.blueprints.skills().core().unwrap();
                let mut skills = crate::entity::Skills::default();
                skills.set(core.scavenging, crate::skill::xp_for(level));
                let player = state.player();
                state.give_all(player, (crate::entity::Learner, skills));
                let goblin = yielder(&mut state, 2500);
                state.run(Die { entity: goblin }.into());
                total += bones_at(&state, (2, 1));
                if total > 0 && level == 0 && bones_at(&state, (2, 1)) > 0 {
                    let xp = crate::skill::xp(state.reads(), player, core.scavenging);
                    assert!(xp > 0, "a yield seen trains Scavenging");
                }
            }
            total
        };
        assert!(left(10) > left(0));
    }

    /// The real data, the player a learner in the bare room.
    fn learner() -> GameState {
        let data = crate::testkit::blueprints();
        let mut state = crate::testkit::bare_state_with(data);
        let player = state.player();
        state.give(player, crate::entity::Learner);
        state
    }

    fn knows(state: &GameState, recipe: &str) -> bool {
        state
            .part::<Recipes>(state.player())
            .is_some_and(|known| known.0.iter().any(|name| name == recipe))
    }

    /// Blueprints in the data with a `Salvage` part: (name, what it gives).
    fn salvage_kinds(state: &GameState) -> Vec<(String, Salvage)> {
        state
            .blueprints
            .items()
            .into_iter()
            .filter_map(|id| {
                let bp = state.blueprints.by_id(id)?;
                bp.components.iter().find_map(|def| match def {
                    ComponentDef::Salvage(s) => Some((bp.name.clone(), s.clone())),
                    _ => None,
                })
            })
            .collect()
    }

    fn made(state: &GameState) -> Vec<String> {
        holding::carried(state.reads(), state.player())
            .into_iter()
            .filter_map(|thing| {
                state
                    .part::<crate::entity::Made>(thing)
                    .map(|m| m.0.clone())
            })
            .collect()
    }

    /// Spawns `name` into the pack and takes it apart through the keyboard's action.
    fn take_apart(state: &mut GameState, name: &str) -> Entity {
        let player = state.player();
        let thing = state
            .spawn(Spawn::blueprint(name).carried_by(player))
            .unwrap();
        crate::time::take_turn(
            state,
            crate::input::PlayerAction::Salvage(ItemRef::of(state.reads(), thing).unwrap()),
        );
        thing
    }

    #[test]
    fn taking_a_thing_apart_uses_it_up_returns_its_parts_and_teaches_its_recipe() {
        let mut state = learner();
        let (name, salvage) = salvage_kinds(&state)
            .into_iter()
            .find(|(_, s)| !s.returns.is_empty() && s.recipe.is_some())
            .expect("something in the data returns parts");
        let before = state.now;
        let first = take_apart(&mut state, &name);
        assert!(state.reads().entity(first).is_none(), "taken apart");
        assert!(state.now > before, "it takes time");
        assert!(knows(&state, salvage.recipe.as_deref().unwrap()));
        assert_eq!(made(&state), salvage.returns);
        let keep = state
            .log
            .recent(3)
            .any(|line| line.starts_with("You keep "));
        assert!(keep, "the returns are logged");
        // Every copy: a second of the kind goes the same way and returns again.
        let second = take_apart(&mut state, &name);
        assert!(state.reads().entity(second).is_none(), "every copy");
        let twice: Vec<String> = salvage
            .returns
            .iter()
            .chain(&salvage.returns)
            .cloned()
            .collect();
        assert_eq!(made(&state), twice);
    }

    #[test]
    fn a_crafts_name_never_says_a_word_twice() {
        assert_eq!(called_name("knife", "flint"), "flint knife");
        assert_eq!(called_name("hide jerkin", "hide"), "hide jerkin");
        assert_eq!(called_name("arrow", "flint"), "flint arrow");
    }

    #[test]
    fn a_thing_with_nothing_to_return_is_refused_once_its_recipe_is_known() {
        let mut state = learner();
        let Some((name, salvage)) = salvage_kinds(&state)
            .into_iter()
            .find(|(_, s)| s.returns.is_empty() && s.recipe.is_some())
        else {
            return;
        };
        let first = take_apart(&mut state, &name);
        assert!(state.reads().entity(first).is_none(), "the first teaches");
        assert!(knows(&state, salvage.recipe.as_deref().unwrap()));
        let before = state.now;
        let second = take_apart(&mut state, &name);
        assert!(state.reads().entity(second).is_some(), "refused");
        assert_eq!(state.now, before, "no time spent");
        assert_eq!(
            crate::testkit::last_log(&state),
            "It is scrap already. Apart, it would be smaller scrap."
        );
    }

    #[test]
    fn a_thing_that_cannot_be_taken_apart_or_is_worn_is_refused_at_no_cost() {
        let mut state = learner();
        let plain = state
            .blueprints
            .items()
            .into_iter()
            .filter_map(|id| state.blueprints.by_id(id))
            .find(|bp| {
                !bp.components
                    .iter()
                    .any(|def| matches!(def, ComponentDef::Salvage(_)))
            })
            .map(|bp| bp.name.clone())
            .expect("something has no Salvage part");
        let before = state.now;
        let thing = take_apart(&mut state, &plain);
        assert!(state.reads().entity(thing).is_some());
        assert_eq!(state.now, before);
        assert_eq!(
            crate::testkit::last_log(&state),
            "You cannot take that apart."
        );
        // Worn: not in the pack, so not carried.
        let (name, _) = salvage_kinds(&state).remove(0);
        let player = state.player();
        let worn = state
            .spawn(Spawn::blueprint(&name).carried_by(player))
            .unwrap();
        let item = ItemRef::of(state.reads(), worn).unwrap();
        crate::time::take_turn(
            &mut state,
            crate::input::PlayerAction::Equip { item, part: None },
        );
        if !holding::carried(state.reads(), player).contains(&worn) {
            let before = state.now;
            crate::time::take_turn(&mut state, crate::input::PlayerAction::Salvage(item));
            assert!(state.reads().entity(worn).is_some());
            assert_eq!(state.now, before);
            assert_eq!(crate::testkit::last_log(&state), "You do not carry that.");
        }
    }

    #[test]
    fn study_leaves_a_thing_with_only_salvage_whole() {
        let mut state = learner();
        let (name, _) = salvage_kinds(&state)
            .into_iter()
            .find(|(_, s)| s.recipe.is_some())
            .expect("something salvages a recipe");
        let player = state.player();
        let thing = state
            .spawn(Spawn::blueprint(&name).carried_by(player))
            .unwrap();
        let item = ItemRef::of(state.reads(), thing).unwrap();
        crate::time::take_turn(&mut state, crate::input::PlayerAction::Study(item));
        assert!(state.reads().entity(thing).is_some());
        assert!(crate::testkit::last_log(&state).contains("nothing to learn"));
    }

    #[test]
    fn the_view_says_what_taking_apart_gives() {
        let mut state = learner();
        let (name, salvage) = salvage_kinds(&state)
            .into_iter()
            .find(|(_, s)| s.recipe.is_some())
            .expect("something salvages a recipe");
        let player = state.player();
        let _ = state
            .spawn(Spawn::blueprint(&name).carried_by(player))
            .unwrap();
        let view = crate::view::inventory_view(&state).remove(0);
        assert!(view.salvage);
        let line = view
            .facts
            .iter()
            .find(|fact| fact.starts_with("take apart: "))
            .expect("a fact line");
        let recipe = salvage.recipe.unwrap().to_lowercase();
        assert!(line.ends_with(&format!("how to make {recipe}")));
    }

    /// Writing: a `Salvage` with no recipe. Every lesson book is one.
    fn writing_kinds(state: &GameState) -> Vec<(String, Salvage)> {
        salvage_kinds(state)
            .into_iter()
            .filter(|(_, s)| s.recipe.is_none() && !s.returns.is_empty())
            .collect()
    }

    #[test]
    fn taking_writing_apart_returns_vellum_and_teaches_no_recipe_every_copy() {
        let mut state = learner();
        let (name, salvage) = writing_kinds(&state)
            .into_iter()
            .next()
            .expect("something in the data is writing");
        let known = state
            .part::<Recipes>(state.player())
            .map_or(0, |r| r.0.len());
        let first = take_apart(&mut state, &name);
        assert!(state.reads().entity(first).is_none());
        assert_eq!(made(&state), salvage.returns);
        let second = take_apart(&mut state, &name);
        assert!(
            state.reads().entity(second).is_none(),
            "a second copy goes too"
        );
        assert_eq!(made(&state).len(), 2 * salvage.returns.len());
        let after = state
            .part::<Recipes>(state.player())
            .map_or(0, |r| r.0.len());
        assert_eq!(known, after, "no recipe learned");
        let view_line = salvage_gives(
            &state,
            &Salvage {
                recipe: None,
                returns: salvage.returns.clone(),
            },
        );
        assert!(!view_line.contains("how to make"));
        let vellum = Salvage {
            recipe: None,
            returns: vec!["Vellum".into()],
        };
        assert_eq!(salvage_gives(&state, &vellum), "vellum");
    }

    #[test]
    fn every_kind_of_writing_in_the_data_returns_vellum_and_no_recipe() {
        let state = learner();
        for name in [
            "EdgeManual",
            "LungeTreatise",
            "KickingPrimer",
            "FencingManual",
            "TriSwordScroll",
            "Journal",
            "Memoir",
        ] {
            let salvage = state
                .blueprints
                .get(name)
                .and_then(|bp| {
                    bp.components.iter().find_map(|def| match def {
                        ComponentDef::Salvage(s) => Some(s),
                        _ => None,
                    })
                })
                .unwrap_or_else(|| panic!("{name} has no Salvage"));
            assert_eq!(salvage.recipe, None, "{name}");
            assert_eq!(salvage.returns, ["Vellum"], "{name}");
        }
    }

    #[test]
    fn a_salvage_with_no_recipe_and_no_returns_is_refused() {
        let mut state = learner();
        let bare = Salvage {
            recipe: None,
            returns: vec![],
        };
        let player = state.player();
        let thing = state
            .spawn(Spawn::blueprint("Knife").carried_by(player).with(bare))
            .unwrap();
        assert_eq!(
            salvageable(&state, player, thing),
            Err("There is nothing worth keeping in it.")
        );
    }

    #[test]
    fn a_discovery_can_grant_a_recipe() {
        let mut state = learner();
        let Some(discovery) = crate::base::discovery::discoveries(&state.blueprints)
            .iter()
            .find_map(|d| match &d.grants {
                crate::discovery::Granted::Recipe(recipe) => {
                    Some((d.requires.clone(), recipe.clone()))
                }
                _ => None,
            })
        else {
            return;
        };
        let (requires, recipe) = discovery;
        let player = state.player();
        let mut skills = crate::entity::Skills::default();
        for &(skill, level) in &requires {
            skills.set(skill, crate::skill::xp_for(level));
        }
        state.give(player, skills);
        crate::discovery::inspire(&mut state, player);
        assert!(knows(&state, &recipe));
        assert!(crate::testkit::last_log(&state).starts_with("Inspiration."));
    }

    #[test]
    fn a_save_keeps_the_recipes_known() {
        let mut state = learner();
        let player = state.player();
        learn(&mut state, player, "Knife");
        let blueprints = state.blueprints.clone();
        let saved = crate::save::to_ron(&state).unwrap();
        let loaded = crate::save::from_ron(&saved, blueprints).unwrap();
        assert!(knows(&loaded, "Knife"));
    }

    #[test]
    fn looking_at_a_material_names_its_properties() {
        let mut state = bare_state();
        crate::testkit::see_everything(&mut state);
        state.spawn(Spawn::blueprint("Bone").at(3, 1)).unwrap();
        let seen = crate::lore::inspect(&state, (3, 1)).unwrap();
        assert_eq!(
            (seen.name.as_str(), seen.lines.as_slice()),
            ("bone", &["chunk, hard".to_string()][..])
        );
    }

    #[test]
    fn a_name_crafting_uses_that_names_nothing_fails_to_load() {
        let data = crate::testkit::data();
        let blueprints = crate::testkit::load(&data).unwrap();
        let shipped = Crafting {
            stocks: crate::base::craft::stock_defs(&blueprints).to_vec(),
            properties: crate::base::craft::property_defs(&blueprints).to_vec(),
            recipes: crate::base::craft::recipe_defs(&blueprints).to_vec(),
        };
        assert!(crate::base::craft::with_crafting(blueprints.clone(), shipped.clone()).is_ok());
        let no_properties = Crafting {
            properties: Vec::new(),
            ..shipped.clone()
        };
        assert!(
            matches!(
                crate::base::craft::with_crafting(blueprints.clone(), no_properties),
                Err(BlueprintError::BadCraft(_))
            ),
            "materials and recipes name properties no longer listed"
        );
        let no_recipes = Crafting {
            recipes: Vec::new(),
            ..shipped
        };
        let knows_one = crate::base::origin::defs(&blueprints)
            .iter()
            .filter_map(|origin| blueprints.get(&origin.blueprint))
            .any(|b| {
                b.components
                    .iter()
                    .any(|def| matches!(def, ComponentDef::Recipes(r) if !r.0.is_empty()))
            });
        if knows_one {
            assert!(
                crate::base::craft::with_crafting(blueprints.clone(), no_recipes).is_err(),
                "an origin knows a recipe no longer listed"
            );
        }
    }

    #[test]
    fn a_material_without_a_stock_is_refused() {
        let data = crate::testkit::data();
        let blueprints = crate::testkit::load(&data).unwrap();
        let shipped = Crafting {
            stocks: crate::base::craft::stock_defs(&blueprints).to_vec(),
            properties: crate::base::craft::property_defs(&blueprints).to_vec(),
            recipes: crate::base::craft::recipe_defs(&blueprints).to_vec(),
        };
        let ore = blueprints.clone().with_unchecked(
            "Ore",
            vec![
                ComponentDef::Name(crate::entity::Name("ore".into())),
                ComponentDef::Item,
                ComponentDef::Material(Material(vec!["hard".into()])),
            ],
        );
        assert!(
            matches!(
                crate::base::craft::with_crafting(ore, shipped),
                Err(BlueprintError::BadCraft(_))
            ),
            "a material with no stock"
        );
    }

    #[test]
    fn an_unknown_stock_is_refused() {
        let data = crate::testkit::data();
        let blueprints = crate::testkit::load(&data).unwrap();
        let shipped = Crafting {
            stocks: crate::base::craft::stock_defs(&blueprints).to_vec(),
            properties: crate::base::craft::property_defs(&blueprints).to_vec(),
            recipes: crate::base::craft::recipe_defs(&blueprints).to_vec(),
        };
        let ore = blueprints.clone().with_unchecked(
            "Ore",
            vec![
                ComponentDef::Name(crate::entity::Name("ore".into())),
                ComponentDef::Item,
                ComponentDef::Material(Material(vec!["hard".into()])),
                ComponentDef::Stock(crate::entity::Stock("nonsense".into())),
            ],
        );
        assert!(
            matches!(
                crate::base::craft::with_crafting(ore, shipped),
                Err(BlueprintError::BadCraft(_))
            ),
            "an unknown stock"
        );
    }

    fn working_recipe() -> RecipeDef {
        RecipeDef {
            name: "Knap".into(),
            makes: String::new(),
            shapes: Some(Shaping {
                into: "point".into(),
                method: "knap".into(),
                yields: (2, 4),
            }),
            named_by: None,
            field: true,
            slots: vec![Slot {
                role: "stone".into(),
                stocks: vec!["chunk".into()],
                needs: Vec::new(),
            }],
            skills: Vec::new(),
            difficulty: 0,
        }
    }

    /// The shipped blueprints plus a `Chunk` workable by `methods` and, if
    /// `child`, the `Point` it is worked into.
    fn worked(methods: Vec<(String, u32)>, child: bool) -> crate::blueprint::Blueprints {
        let data = crate::testkit::data();
        let base = crate::testkit::load(&data).unwrap();
        let base = base.with_unchecked(
            "Chunk",
            vec![
                ComponentDef::Name(crate::entity::Name("chunk".into())),
                ComponentDef::Item,
                ComponentDef::Material(Material(vec!["hard".into()])),
                ComponentDef::Stock(crate::entity::Stock("chunk".into())),
                ComponentDef::Workable(crate::entity::Workable(methods)),
            ],
        );
        if child {
            base.with_unchecked_inheriting(
                "Point",
                vec![
                    ComponentDef::Name(crate::entity::Name("point".into())),
                    ComponentDef::Item,
                    ComponentDef::Material(Material(vec!["hard".into()])),
                    ComponentDef::Stock(crate::entity::Stock("point".into())),
                ],
                Some("Chunk"),
            )
        } else {
            base
        }
    }

    /// The shipped crafting with `working_recipe` added last.
    fn working_crafting(blueprints: &crate::blueprint::Blueprints) -> Crafting {
        let mut recipes = crate::base::craft::recipe_defs(blueprints).to_vec();
        recipes.push(working_recipe());
        Crafting {
            stocks: crate::base::craft::stock_defs(blueprints).to_vec(),
            properties: crate::base::craft::property_defs(blueprints).to_vec(),
            recipes,
        }
    }

    /// The bare room, the player knowing the knap working (it trains Dagger,
    /// as a stand-in skill), skilled to `level`, carrying a `Chunk` workable
    /// by `methods`, with the craft stream seeded `seed`.
    fn knapper(methods: Vec<(String, u32)>, level: u32, seed: u128) -> GameState {
        let blueprints = worked(methods, true);
        let mut recipe = working_recipe();
        recipe.skills = vec!["Dagger".into()];
        let crafting = Crafting {
            stocks: crate::base::craft::stock_defs(&blueprints).to_vec(),
            properties: crate::base::craft::property_defs(&blueprints).to_vec(),
            recipes: vec![recipe],
        };
        let mut state = bare_state();
        state.blueprints = crate::base::craft::with_crafting_unchecked(blueprints, crafting);
        state.rngs.craft = rand_pcg::Pcg64::new(seed, crate::rng::stream::CRAFT);
        let player = state.player();
        state.give(player, Recipes(vec!["Knap".into()]));
        let dagger = state.blueprints.skills().id("Dagger").unwrap();
        let mut skills = crate::entity::Skills::default();
        skills.set(dagger, crate::skill::xp_for(level));
        state.give(player, skills);
        state
            .spawn(Spawn::blueprint("Chunk").carried_by(player))
            .expect("a chunk spawns");
        state
    }

    /// What the player carries that was made from blueprint `name`.
    fn carried_of(state: &GameState, name: &str) -> usize {
        holding::carried(state.reads(), state.player())
            .into_iter()
            .filter(|&thing| state.part::<Made>(thing).is_some_and(|m| m.0 == name))
            .count()
    }

    #[test]
    fn a_working_makes_the_child_in_the_new_stock() {
        let mut state = knapper(vec![("knap".into(), 1)], 2, 1);
        assert!(craft_now(&mut state, [None; MAX_SLOTS]));
        assert_eq!(carried_of(&state, "Chunk"), 0, "the input is used up");
        assert!(
            carried_of(&state, "Point") >= 2,
            "yields are 2..=4, got {}",
            carried_of(&state, "Point")
        );
        let made: usize = holding::carried(state.reads(), state.player())
            .into_iter()
            .filter(|&thing| state.part::<Made>(thing).is_some())
            .count();
        assert_eq!(made, carried_of(&state, "Point"), "nothing else was made");
    }

    #[test]
    fn quality_sets_how_many_a_working_makes() {
        let mut counts = Vec::new();
        // Until every quality has come up: the seeds only have to reach each once.
        for seed in 0..400u128 {
            let mut state = knapper(vec![("knap".into(), 1)], 2, seed);
            assert!(craft_now(&mut state, [None; MAX_SLOTS]));
            counts.push(carried_of(&state, "Point"));
            if [2, 3, 4].iter().all(|count| counts.contains(count)) {
                break;
            }
        }
        for &count in &counts {
            assert!((2..=4).contains(&count), "a count in 2..=4, got {count}");
        }
        assert!(counts.contains(&2), "crude gives yields.0");
        assert!(counts.contains(&3), "plain gives the middle");
        assert!(counts.contains(&4), "fine gives yields.1");
    }

    #[test]
    fn a_harder_material_is_worked_worse() {
        let seeds = crate::testkit::seeds(40, 100);
        let mean = |number: u32| {
            // One knapper, a fresh chunk each time.
            let mut state = knapper(vec![("knap".into(), number)], 2, 0);
            for seed in seeds.clone() {
                if seed > 0 {
                    let player = state.player();
                    state
                        .spawn(Spawn::blueprint("Chunk").carried_by(player))
                        .expect("a chunk spawns");
                }
                assert!(craft_now(&mut state, [None; MAX_SLOTS]));
            }
            carried_of(&state, "Point") as f64 / seeds.end as f64
        };
        let (hard, soft) = (mean(9), mean(1));
        assert!(hard < soft, "{hard} against {soft}");
    }

    #[test]
    fn a_material_with_no_entry_for_the_method_cannot_be_worked() {
        let state = knapper(Vec::new(), 2, 1);
        let err = ready(&state, state.player(), 0, [None; MAX_SLOTS]).unwrap_err();
        assert_eq!(err, "You have no chunk for the stone.");
    }

    #[test]
    fn a_working_logs_how_many_it_made() {
        let mut state = knapper(vec![("knap".into(), 1)], 2, 1);
        assert!(craft_now(&mut state, [None; MAX_SLOTS]));
        let line = crate::testkit::last_log(&state);
        assert!(line.starts_with("You make the "), "{line}");
        assert!(line.ends_with(" in all)."), "{line}");
    }

    #[test]
    fn a_working_with_a_child_loads() {
        let blueprints = worked(vec![("knap".into(), 1)], true);
        let crafting = working_crafting(&blueprints);
        assert!(crate::base::craft::with_crafting(blueprints, crafting).is_ok());
    }

    #[test]
    fn a_working_whose_material_has_no_child_is_refused() {
        let blueprints = worked(vec![("knap".into(), 1)], false);
        let crafting = working_crafting(&blueprints);
        assert!(
            matches!(
                crate::base::craft::with_crafting(blueprints, crafting),
                Err(BlueprintError::BadCraft(_))
            ),
            "a material with no child to be worked into"
        );
    }

    #[test]
    fn a_recipe_that_makes_and_shapes_is_refused() {
        let blueprints = worked(vec![("knap".into(), 1)], true);
        let mut crafting = working_crafting(&blueprints);
        crafting.recipes.last_mut().unwrap().makes = "Knife".into();
        assert!(
            matches!(
                crate::base::craft::with_crafting(blueprints, crafting),
                Err(BlueprintError::BadCraft(_))
            ),
            "a recipe that both makes and shapes"
        );
    }

    #[test]
    fn a_working_by_a_method_nothing_names_is_refused() {
        let blueprints = worked(Vec::new(), true);
        let mut crafting = working_crafting(&blueprints);
        // The shipped `Flint` is workable by `knap`, so this needs its own name.
        crafting
            .recipes
            .last_mut()
            .unwrap()
            .shapes
            .as_mut()
            .unwrap()
            .method = "grind".into();
        assert!(
            matches!(
                crate::base::craft::with_crafting(blueprints, crafting),
                Err(BlueprintError::BadCraft(_))
            ),
            "a working nothing is workable by"
        );
    }

    #[test]
    fn a_workable_naming_no_working_is_refused() {
        let blueprints = worked(vec![("chip".into(), 1)], true);
        let crafting = working_crafting(&blueprints);
        assert!(
            matches!(
                crate::base::craft::with_crafting(blueprints, crafting),
                Err(BlueprintError::BadCraft(_))
            ),
            "a material workable by a method no recipe names"
        );
    }

    #[test]
    fn a_working_into_an_unknown_stock_is_refused() {
        let blueprints = worked(vec![("knap".into(), 1)], true);
        let mut crafting = working_crafting(&blueprints);
        crafting.recipes.last_mut().unwrap().shapes = Some(Shaping {
            into: "nonsense".into(),
            method: "knap".into(),
            yields: (2, 4),
        });
        assert!(
            matches!(
                crate::base::craft::with_crafting(blueprints, crafting),
                Err(BlueprintError::BadCraft(_))
            ),
            "a working into a stock no stock list has"
        );
    }

    #[test]
    fn a_material_not_workable_by_the_method_does_not_fit() {
        let recipe = working_recipe();
        let slot = &recipe.slots[0];
        let fitting = Fitting {
            stock: Some("chunk".into()),
            properties: vec!["hard".into()],
            workable: Vec::new(),
        };
        assert!(!fits(&recipe, slot, &fitting), "no method names knap");
        let fitting = Fitting {
            workable: vec![("knap".into(), 1)],
            ..fitting
        };
        assert!(fits(&recipe, slot, &fitting), "workable by knap");
    }

    #[test]
    fn a_material_of_another_stock_does_not_fill_the_slot() {
        let mut shiv = shiv();
        shiv.slots[0].stocks = vec!["rod".into()];
        let (state, _) = crafter(vec![shiv], &[&["hard"]]);
        let refusal = ready(&state, state.player(), 0, [None; MAX_SLOTS]).unwrap_err();
        assert_eq!(refusal, "You have no hard rod for the edge.");
    }

    #[test]
    fn a_slot_names_its_needs_then_its_stocks() {
        let head = Slot {
            role: "head".into(),
            stocks: vec!["chunk".into(), "point".into()],
            needs: vec!["hard".into()],
        };
        assert_eq!(head.takes(), "hard chunk or point");
        let cord = Slot {
            role: "cord".into(),
            stocks: vec!["sheet".into()],
            needs: Vec::new(),
        };
        assert_eq!(cord.takes(), "sheet");
    }

    #[test]
    fn a_slot_with_no_stock_is_refused() {
        let data = crate::testkit::data();
        let blueprints = crate::testkit::load(&data).unwrap();
        let mut shiv = shiv();
        shiv.makes = "Knife".into();
        shiv.slots[0].stocks = Vec::new();
        let crafting = Crafting {
            stocks: crate::base::craft::stock_defs(&blueprints).to_vec(),
            properties: crate::base::craft::property_defs(&blueprints).to_vec(),
            recipes: vec![shiv],
        };
        assert!(
            matches!(
                crate::base::craft::with_crafting(blueprints, crafting),
                Err(BlueprintError::BadCraft(_))
            ),
            "a slot with no stock"
        );
    }

    #[test]
    fn a_slot_with_an_unknown_stock_is_refused() {
        let data = crate::testkit::data();
        let blueprints = crate::testkit::load(&data).unwrap();
        let mut shiv = shiv();
        shiv.makes = "Knife".into();
        shiv.slots[0].stocks = vec!["nonsense".into()];
        let crafting = Crafting {
            stocks: crate::base::craft::stock_defs(&blueprints).to_vec(),
            properties: crate::base::craft::property_defs(&blueprints).to_vec(),
            recipes: vec![shiv],
        };
        assert!(
            matches!(
                crate::base::craft::with_crafting(blueprints, crafting),
                Err(BlueprintError::BadCraft(_))
            ),
            "an unknown slot stock"
        );
    }

    /// The bare room, the player knowing `recipes` (index order), carrying
    /// one each of `materials`, by property lists.
    fn crafter(recipes: Vec<RecipeDef>, materials: &[&[&str]]) -> (GameState, Vec<Entity>) {
        let mut state = bare_state();
        let properties = ["hard", "flexible", "cold"]
            .map(|name| PropertyDef {
                name: name.into(),
                note: String::new(),
                gives: match name {
                    "hard" => vec![Give::Damage(1)],
                    "cold" => vec![Give::Kind(DamageTypeId::COLD)],
                    _ => Vec::new(),
                },
            })
            .to_vec();
        let known = Recipes(recipes.iter().map(|r| r.name.clone()).collect());
        state.blueprints = crate::base::craft::with_crafting_unchecked(
            state.blueprints.clone(),
            Crafting {
                stocks: Vec::new(),
                properties,
                recipes,
            },
        );
        let player = state.player();
        state.give(player, known);
        let held = materials
            .iter()
            .map(|props| scrap(&mut state, props, player))
            .collect();
        (state, held)
    }

    /// A scrap of `props` carried by `carrier`, spawned from a blueprint of
    /// its own (`craft` reads a material's properties from its blueprint).
    fn scrap(state: &mut GameState, props: &[&str], carrier: Entity) -> Entity {
        let name = format!("Scrap-{}", props.join("-"));
        state.blueprints = state.blueprints.clone().with_unchecked(
            &name,
            vec![
                ComponentDef::Name(crate::entity::Name("scrap".into())),
                ComponentDef::Item,
                ComponentDef::Material(Material(props.iter().map(|p| p.to_string()).collect())),
                ComponentDef::Stock(crate::entity::Stock("chunk".into())),
            ],
        );
        state
            .spawn(Spawn::blueprint(&name).carried_by(carrier))
            .expect("a scrap spawns")
    }

    fn shiv() -> RecipeDef {
        RecipeDef {
            name: "Shiv".into(),
            makes: "Shiv".into(),
            shapes: None,
            named_by: None,
            field: true,
            slots: vec![
                Slot {
                    role: "edge".into(),
                    stocks: vec!["chunk".into()],
                    needs: vec!["hard".into()],
                },
                Slot {
                    role: "grip".into(),
                    stocks: vec!["chunk".into()],
                    needs: vec!["flexible".into()],
                },
            ],
            skills: Vec::new(),
            difficulty: 0,
        }
    }

    fn weapon_carried(state: &GameState) -> Option<Weapon> {
        holding::carried(state.reads(), state.player())
            .into_iter()
            .find_map(|thing| state.part::<Weapon>(thing).map(|w| *w))
    }

    fn craft_now(state: &mut GameState, chosen: [Option<Entity>; MAX_SLOTS]) -> bool {
        let player = state.player();
        crate::time::submit(
            state,
            crate::base::command::Command::from(crate::verbs::Craft {
                actor: player,
                recipe: 0,
                inputs: chosen,
            }),
        )
    }

    #[test]
    fn the_first_thing_made_fires_the_bench_hint_once() {
        let (mut state, _) = crafter(
            vec![shiv()],
            &[&["flexible"], &["hard"], &["hard"], &["flexible"]],
        );
        crate::hint::teach(&mut state, &[crate::hint::Trigger::Workbench]);
        assert!(craft_now(&mut state, [None; MAX_SLOTS]));
        assert!(craft_now(&mut state, [None; MAX_SLOTS]));
        assert_eq!(
            crate::hint::shown(&state, crate::hint::Trigger::Workbench),
            1
        );
    }

    #[test]
    fn a_craft_uses_up_its_inputs_and_the_product_takes_their_properties() {
        let (mut state, held) =
            crafter(vec![shiv()], &[&["flexible"], &["hard", "cold"], &["hard"]]);
        assert!(craft_now(&mut state, [None; MAX_SLOTS]));
        let carried = holding::carried(state.reads(), state.player());
        assert!(
            !carried.contains(&held[0]) && !carried.contains(&held[1]),
            "the first that fit"
        );
        assert!(carried.contains(&held[2]), "the rest is kept");
        let made = holding::carried(state.reads(), state.player())
            .into_iter()
            .find(|&thing| state.reads().part::<Weapon>(thing).is_some())
            .unwrap();
        let shift = match *state.part::<Quality>(made).unwrap() {
            Quality::Crude => -1,
            Quality::Plain => 0,
            Quality::Fine => 1,
        };
        let shiv = weapon_carried(&state).unwrap();
        // The shiv is 1-2; hard adds one, then the quality shifts it.
        assert_eq!(
            (shiv.min, shiv.max),
            (2 + shift, 3 + shift),
            "hard: one more damage"
        );
        assert!(shiv.types.contains(DamageTypeId::COLD), "a cold edge");
        assert!(crate::testkit::last_log(&state).starts_with("You make the "));
    }

    #[test]
    fn a_skilled_hand_makes_crude_things_less_often_and_fine_ones_more() {
        let count = |level: u32| {
            let mut crude_fine = (0, 0);
            for seed in 0..200 {
                let mut recipe = shiv();
                recipe.skills = vec!["Dagger".into()];
                recipe.difficulty = 3;
                let (mut state, _) = crafter(vec![recipe], &[&["hard"], &["flexible"]]);
                state.rngs.craft = rand_pcg::Pcg64::new(seed, crate::rng::stream::CRAFT);
                let dagger = state.blueprints.skills().id("Dagger").unwrap();
                let mut skills = crate::entity::Skills::default();
                skills.set(dagger, crate::skill::xp_for(level));
                let player = state.player();
                state.give(player, skills);
                assert!(craft_now(&mut state, [None; MAX_SLOTS]));
                let made = holding::carried(state.reads(), player)
                    .into_iter()
                    .find_map(|thing| state.part::<Quality>(thing).map(|q| *q))
                    .unwrap();
                match made {
                    Quality::Crude => crude_fine.0 += 1,
                    Quality::Fine => crude_fine.1 += 1,
                    Quality::Plain => {}
                }
            }
            crude_fine
        };
        let (novice, master) = (count(0), count(9));
        assert!(novice.0 > master.0, "crude: {novice:?} against {master:?}");
        assert!(novice.1 < master.1, "fine: {novice:?} against {master:?}");
    }

    #[test]
    fn a_new_material_teaches_more_than_a_known_one() {
        let mut recipe = shiv();
        recipe.skills = vec!["Dagger".into()];
        let materials: &[&[&str]] = &[&["hard"], &["flexible"], &["hard"], &["flexible"]];
        let (mut state, held) = crafter(vec![recipe], materials);
        let player = state.player();
        state.give(player, crate::entity::Learner);
        let dagger = state.blueprints.skills().id("Dagger").unwrap();
        let xp = |state: &GameState| crate::skill::xp(state.reads(), player, dagger);
        // The second pair is named differently: new kinds of material.
        for &thing in &held[2..] {
            state.give(thing, Name("rag".into()));
        }
        assert!(craft_now(&mut state, [Some(held[0]), Some(held[1]), None]));
        let first = xp(&state);
        assert!(craft_now(&mut state, [None; MAX_SLOTS]));
        let fresh = xp(&state) - first;
        let (mut again, held) = crafter(
            vec![RecipeDef {
                skills: vec!["Dagger".into()],
                ..shiv()
            }],
            materials,
        );
        again.give(player, crate::entity::Learner);
        assert!(craft_now(&mut again, [Some(held[0]), Some(held[1]), None]));
        let first_again = xp(&again);
        assert!(craft_now(&mut again, [None; MAX_SLOTS]));
        let repeated = xp(&again) - first_again;
        assert!(
            fresh > repeated,
            "new material {fresh}, the same again {repeated}"
        );
    }

    #[test]
    fn working_a_rare_material_can_inspire_and_a_common_one_never_does() {
        // A discovery from the real data whose skill requirements are met.
        let data = crate::testkit::blueprints();
        let Some(discovery) = crate::base::discovery::discoveries(&data)
            .iter()
            .find(|d| d.phase.is_none())
        else {
            return;
        };
        let (name, requires) = (discovery.name.clone(), discovery.requires.clone());
        let ready_to_be_inspired = |rare: bool| {
            let mut state = crate::testkit::bare_state_with(data.clone());
            let player = state.player();
            let mut skills = crate::entity::Skills::default();
            for &(skill, level) in &requires {
                skills.set(skill, crate::skill::xp_for(level));
            }
            state.give_all(player, (crate::entity::Learner, skills));
            let recipe = RecipeDef {
                makes: "Knife".into(),
                ..shiv()
            };
            let properties = ["hard", "flexible", "rare"]
                .map(|name| PropertyDef {
                    name: name.into(),
                    note: String::new(),
                    gives: Vec::new(),
                })
                .to_vec();
            state.blueprints = crate::base::craft::with_crafting_unchecked(
                state.blueprints.clone(),
                Crafting {
                    stocks: Vec::new(),
                    properties,
                    recipes: vec![recipe],
                },
            );
            state.give(player, Recipes(vec!["Shiv".into()]));
            let edge: &[&str] = if rare { &["hard", "rare"] } else { &["hard"] };
            for props in [edge, &["flexible"][..]] {
                scrap(&mut state, props, player);
            }
            assert!(craft_now(&mut state, [None; MAX_SLOTS]));
            crate::discovery::made(&state, player).contains(&name)
        };
        assert!(
            !ready_to_be_inspired(false),
            "common materials never inspire"
        );
        assert!(ready_to_be_inspired(true), "a rare one can");
    }

    #[test]
    fn a_chosen_material_fills_its_slot_and_the_rest_fill_themselves() {
        let (mut state, held) =
            crafter(vec![shiv()], &[&["hard", "cold"], &["hard"], &["flexible"]]);
        assert!(craft_now(&mut state, [Some(held[1]), None, None]));
        let carried = holding::carried(state.reads(), state.player());
        assert!(carried.contains(&held[0]), "the cold one was spared");
        assert!(
            !weapon_carried(&state)
                .unwrap()
                .types
                .contains(DamageTypeId::COLD)
        );
    }

    #[test]
    fn only_a_field_recipe_is_made_away_from_a_workbench() {
        let bench = RecipeDef {
            field: false,
            ..shiv()
        };
        let (mut state, _) = crafter(vec![bench], &[&["hard"], &["flexible"]]);
        assert!(!craft_now(&mut state, [None; MAX_SLOTS]));
        assert_eq!(
            crate::testkit::last_log(&state),
            "You need a workbench for that."
        );
        // The player stands at (1, 1); a bench beside them will do.
        state.board.terrain.set(2, 2, crate::map::Tile::Workbench);
        assert!(craft_now(&mut state, [None; MAX_SLOTS]));
    }

    #[test]
    fn a_craft_that_cannot_go_ahead_is_refused_and_takes_no_time() {
        // Carried materials (by properties), which of them each slot gets, the refusal.
        type Case<'a> = (&'a [&'a [&'a str]], [Option<usize>; MAX_SLOTS], &'a str);
        let cases: [Case; 3] = [
            (
                &[&["hard"]],
                [None; MAX_SLOTS],
                "You have no flexible chunk for the grip.",
            ),
            (
                &[&["flexible"], &["hard"]],
                [Some(0), None, None],
                "The scrap won't do for the edge: it takes a hard chunk.",
            ),
            (
                &[&["hard"], &["flexible"]],
                [Some(0), Some(0), None],
                "The scrap already goes into another part.",
            ),
        ];
        for (materials, chosen, why) in cases {
            let (mut state, held) = crafter(vec![shiv()], materials);
            let before = (state.now, holding::carried(state.reads(), state.player()));
            let chosen = chosen.map(|index| index.map(|i| held[i]));
            assert!(!craft_now(&mut state, chosen), "{why}");
            assert_eq!(crate::testkit::last_log(&state), why);
            assert_eq!(
                (state.now, holding::carried(state.reads(), state.player())),
                before
            );
        }
        let (mut state, _) = crafter(vec![shiv()], &[&["hard"], &["flexible"]]);
        let player = state.player();
        state.give(player, Recipes(Vec::new()));
        assert!(!craft_now(&mut state, [None; MAX_SLOTS]));
        assert_eq!(
            crate::testkit::last_log(&state),
            "You don't know how to make shiv."
        );
    }

    #[test]
    fn no_material_is_a_random_find() {
        let blueprints = crate::testkit::blueprints();
        let material = |id| {
            blueprints
                .by_id(id)
                .unwrap()
                .components
                .iter()
                .any(|def| matches!(def, crate::blueprint::ComponentDef::Material(_)))
        };
        assert!(!blueprints.items().into_iter().any(material));
    }

    /// The bare room, the player holding the product's hand, with properties
    /// `barbed` (a bleed rider), `heavy` (an opening rider), `cold` (resists
    /// cold) and `hot` (a pyromancy focus), a scrap blueprint of each of
    /// `materials` (ids in order), and `Charm`, `Staff` and `Reeling` beside
    /// the test blueprints' `Shiv` and `Bleeding`.
    fn maker(materials: &[(&str, &[&str])]) -> (GameState, Vec<BlueprintId>) {
        let mut state = bare_state();
        let gives = |name: &str| match name {
            "barbed" => vec![Give::Rider("Bleeding".into())],
            "heavy" => vec![Give::Rider("Reeling".into())],
            "cold" => vec![Give::Resist(DamageTypeId::COLD, 2)],
            "hot" => vec![Give::School(School::Pyromancy)],
            _ => Vec::new(),
        };
        let properties = ["hard", "flexible", "barbed", "heavy", "cold", "hot"]
            .map(|name| PropertyDef {
                name: name.into(),
                note: String::new(),
                gives: gives(name),
            })
            .to_vec();
        let name = |n: &str| ComponentDef::Name(Name(n.into()));
        state.blueprints = crate::base::craft::with_crafting_unchecked(
            state.blueprints.clone(),
            Crafting {
                stocks: Vec::new(),
                properties,
                recipes: Vec::new(),
            },
        )
        .with_unchecked(
            "Reeling",
            vec![
                name("reeling"),
                ComponentDef::OffBalance(crate::entity::OffBalance { bonus_pct: 50 }),
                ComponentDef::Duration(crate::entity::Duration(300)),
            ],
        )
        .with_unchecked(
            "Charm",
            vec![
                name("charm"),
                ComponentDef::Item,
                ComponentDef::Armor(Armor::default()),
            ],
        )
        .with_unchecked(
            "Staff",
            vec![
                name("staff"),
                ComponentDef::Item,
                ComponentDef::Focus(Focus {
                    school: School::Arcane,
                    range: 0,
                    power: 0,
                    damage: 0,
                }),
            ],
        );
        let ids = materials
            .iter()
            .map(|&(called, props)| {
                let blueprint = format!("Scrap-{}", props.join("-"));
                let mut parts = vec![
                    name("scrap"),
                    ComponentDef::Item,
                    ComponentDef::Material(Material(props.iter().map(|p| p.to_string()).collect())),
                    ComponentDef::Stock(crate::entity::Stock("chunk".into())),
                ];
                if !called.is_empty() {
                    parts.push(ComponentDef::Called(crate::entity::Called(called.into())));
                }
                state.blueprints = state.blueprints.clone().with_unchecked(&blueprint, parts);
                state.blueprints.id(&blueprint).unwrap()
            })
            .collect();
        (state, ids)
    }

    fn makes(name: &str) -> RecipeDef {
        RecipeDef {
            name: name.into(),
            makes: name.into(),
            ..shiv()
        }
    }

    /// The player, sure to hit, wields `weapon` and strikes a sturdy dummy
    /// beside them until `shows` holds of it (at most a hundred blows).
    fn strike_until(
        state: &mut GameState,
        weapon: Entity,
        shows: impl Fn(&GameState, Entity) -> bool,
    ) -> bool {
        let player = state.player();
        crate::testkit::sure_hits(state, player);
        state.put_on(player, weapon, 2);
        let dummy = thing("dummy").health(10_000).at(2, 1).make(state);
        (0..100).any(|_| {
            let target = dummy;
            state.run(
                crate::command::Attack {
                    attacker: player,
                    target,
                }
                .into(),
            );
            shows(state, dummy)
        })
    }

    fn bears<T: hecs::Component>(state: &GameState, creature: Entity) -> bool {
        holding::attached(state.reads(), creature)
            .into_iter()
            .any(|effect| state.reads().part::<T>(effect).is_some())
    }

    #[test]
    fn a_barbed_edge_makes_its_victim_bleed_on_a_damaging_hit() {
        let (mut state, ids) = maker(&[("", &["hard", "barbed"]), ("", &["flexible"])]);
        let knife = make(&mut state, &shiv(), &ids, Quality::Plain, None).unwrap();
        let bleeding = state.blueprints.id("Bleeding").unwrap();
        assert!(
            state
                .reads()
                .part::<OnHit>(knife)
                .is_some_and(|on_hit| on_hit.0.iter().any(|e| e.effect == bleeding))
        );
        assert!(strike_until(&mut state, knife, |state, dummy| {
            bears::<crate::entity::Bleeding>(state, dummy)
        }));
    }

    #[test]
    fn a_heavy_edge_opens_its_victim() {
        let (mut state, ids) = maker(&[("", &["hard", "heavy"]), ("", &["flexible"])]);
        let knife = make(&mut state, &shiv(), &ids, Quality::Plain, None).unwrap();
        assert!(strike_until(&mut state, knife, |state, dummy| {
            bears::<crate::entity::OffBalance>(state, dummy)
        }));
    }

    #[test]
    fn a_rider_on_what_is_no_weapon_does_nothing() {
        let (mut state, ids) = maker(&[("", &["hard", "barbed"]), ("", &["flexible"])]);
        let charm = make(&mut state, &makes("Charm"), &ids, Quality::Plain, None).unwrap();
        assert!(state.reads().part::<OnHit>(charm).is_none());
    }

    #[test]
    fn a_charm_of_a_cold_bead_resists_cold() {
        let (mut state, ids) = maker(&[("", &["hard", "cold"]), ("", &["flexible"])]);
        let charm = make(&mut state, &makes("Charm"), &ids, Quality::Plain, None).unwrap();
        let armor = *state.part::<Armor>(charm).unwrap();
        assert_eq!(armor.of(DamageTypeId::COLD), 2);
        assert_eq!(armor.of(DamageTypeId::FIRE), 0);
    }

    #[test]
    fn a_staff_with_a_hot_core_is_a_pyromancy_focus() {
        let (mut state, ids) = maker(&[("", &["hard", "hot"]), ("", &["flexible"])]);
        let staff = make(&mut state, &makes("Staff"), &ids, Quality::Plain, None).unwrap();
        assert_eq!(
            state.reads().part::<Focus>(staff).unwrap().school,
            School::Pyromancy
        );
        let (mut plain, ids) = maker(&[("", &["hard"]), ("", &["flexible"])]);
        let staff = make(&mut plain, &makes("Staff"), &ids, Quality::Plain, None).unwrap();
        assert_eq!(
            plain.reads().part::<Focus>(staff).unwrap().school,
            School::Arcane
        );
    }

    #[test]
    fn a_product_is_named_by_its_first_slots_material() {
        let (mut state, ids) = maker(&[("slag", &["hard"]), ("hide", &["flexible"])]);
        let knife = make(&mut state, &shiv(), &ids, Quality::Plain, None).unwrap();
        assert_eq!(state.reads().part::<Name>(knife).unwrap().0, "slag shiv");
        let (mut state, ids) = maker(&[("", &["hard"]), ("hide", &["flexible"])]);
        let knife = make(&mut state, &shiv(), &ids, Quality::Plain, None).unwrap();
        assert_eq!(
            state.reads().part::<Name>(knife).unwrap().0,
            "shiv",
            "no word, no change"
        );
    }

    #[test]
    fn a_product_is_named_by_its_named_slot() {
        let recipe = RecipeDef {
            named_by: Some("grip".into()),
            ..shiv()
        };
        let (mut state, ids) = maker(&[("flint", &["hard"]), ("hide", &["flexible"])]);
        let knife = make(&mut state, &recipe, &ids, Quality::Plain, None).unwrap();
        assert!(
            state
                .reads()
                .part::<Name>(knife)
                .unwrap()
                .0
                .starts_with("hide "),
            "{:?}",
            state.reads().part::<Name>(knife).unwrap().0
        );
    }

    #[test]
    fn naming_by_an_unknown_slot_is_refused() {
        let data = crate::testkit::data();
        let blueprints = crate::testkit::load(&data).unwrap();
        let shipped = Crafting {
            stocks: crate::base::craft::stock_defs(&blueprints).to_vec(),
            properties: crate::base::craft::property_defs(&blueprints).to_vec(),
            recipes: crate::base::craft::recipe_defs(&blueprints).to_vec(),
        };
        let mut recipe = crate::base::craft::recipe_defs(&blueprints)[0].clone();
        recipe.named_by = Some("nonsense".into());
        assert!(
            matches!(
                crate::base::craft::with_crafting(
                    blueprints,
                    Crafting {
                        recipes: vec![recipe],
                        ..shipped
                    }
                ),
                Err(BlueprintError::BadCraft(_))
            ),
            "a recipe named by a slot it lacks"
        );
    }

    #[test]
    fn the_fit_table_is_current() {
        let blueprints = crate::testkit::blueprints();
        let table = fit_table(&blueprints);
        let path = crate::testkit::data().join("fits.txt");
        if std::env::var_os("UPDATE_FITS").is_some() {
            std::fs::write(&path, &table).unwrap();
        }
        let current = std::fs::read_to_string(&path).unwrap();
        assert_eq!(
            table, current,
            "data/fits.txt is stale: UPDATE_FITS=1 cargo test -p game the_fit_table_is_current"
        );
    }
}
