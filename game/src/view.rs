//! Read-only views of the player's state for frontends: plain data, no hecs
//! types, so frontends can draw panels without touching the world.

use hecs::Entity;

use crate::blueprint::ResolvedBlueprint;
use crate::cell::Rgb;
use crate::combat::{Dice, strike};
use crate::entity::{
    Ammo, Appearance, Armor, Body, Equippable, Health, Launcher, Lesson, Light, Name, Note,
    PartKind, Projectile, Quiver, Scroll, Shape, Skills, SpawnSeq, Speed, Spell, Stats, Style,
    Throwable, Weapon,
};
use crate::equipment::equipped;
use crate::holding;
use crate::skill::{self, Domain, SkillId};
use crate::spell;
use crate::state::{GameState, Reads};

/// What is true where the player stands, for the keys worth naming now
/// (the status line's prompts): the same checks the refused input makes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Underfoot {
    pub stairs_down: bool,
    pub stairs_up: bool,
    /// At camp, on a tile that leads into a dungeon.
    pub entrance: bool,
    /// Something on the floor here to pick up.
    pub item: bool,
    /// A hostile creature in view.
    pub hostile_in_view: bool,
    pub at_camp: bool,
}

/// Where the player stands and what is around them; see `Underfoot`.
pub fn underfoot(state: &GameState) -> Underfoot {
    let at = state
        .part::<crate::entity::Position>(state.player)
        .map(|pos| (pos.x, pos.y));
    let tile = at.and_then(|(x, y)| state.map.get(x, y));
    let at_camp = matches!(state.place, crate::dive::Place::Camp);
    Underfoot {
        stairs_down: tile == Some(&crate::map::Tile::StairsDown),
        stairs_up: matches!(
            tile,
            Some(crate::map::Tile::StairsUp | crate::map::Tile::Rope)
        ),
        entrance: at_camp
            && at
                .zip(state.blueprints.camp())
                .is_some_and(|(at, camp)| camp.entrance_at(at).is_some()),
        item: !crate::command::floor_items_under(state, state.player).is_empty(),
        hostile_in_view: !crate::ai::intents(state).is_empty(),
        at_camp,
    }
}

/// A frontend's handle on an item: its `SpawnSeq`, which is unique, stable
/// across saves, and says nothing about hecs ids. Public, since a made-up
/// one is harmless: `take_turn` only resolves refs to items the player holds.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct ItemRef(pub SpawnSeq);

impl ItemRef {
    pub(crate) fn of(reads: Reads<'_>, item: Entity) -> Option<Self> {
        reads.part::<SpawnSeq>(item).map(|seq| Self(*seq))
    }

    /// The entity among `candidates` this refers to.
    pub(crate) fn find(self, reads: Reads<'_>, candidates: &[Entity]) -> Option<Entity> {
        candidates.iter().copied().find(|&item| {
            reads
                .part::<SpawnSeq>(item)
                .is_some_and(|seq| *seq == self.0)
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ItemView {
    pub item: ItemRef,
    /// Bare noun, e.g. "rusty knife".
    pub name: String,
    pub glyph: char,
    pub fg: Rgb,
    /// The kind of body part it can be equipped on, if any.
    pub fits: Option<PartKind>,
    /// Loose ammunition: it can be nocked or put in a quiver.
    pub ammo: bool,
    /// What it holds, to show beside the name: a quiver's arrows, a bow's
    /// nocked arrow.
    pub note: Option<String>,
    /// The skills using it trains, by name (ADR 0017), in skill-file order.
    pub trains: Vec<String>,
    /// It can be studied: it holds a lesson, a technique, a memoir's
    /// skills or a journal's discoveries (what `training::study` reads).
    pub lesson: bool,
    /// It can be taken apart (it has a `Salvage` part).
    pub salvage: bool,
    /// It can be used on the spot (a `Descends` rope): the inventory's `u`.
    pub usable: bool,
    /// It is a crafting material (a `Material` part): the inventory groups
    /// it with the others.
    pub material: bool,
    /// What it does, a line per part, for a panel's details.
    pub facts: Vec<String>,
}

/// What `item` does, read from its parts: dice, reach, armor, light, notes.
pub(crate) fn facts(state: &GameState, item: Entity) -> Vec<String> {
    let world = &state.world;
    let mut facts = Vec::new();
    if let Some(f) = state.part::<crate::entity::Footwork>(item) {
        // Rounded to a tenth of a percent, so 5.25% reads 5.3%, not 5.2%.
        let tenths = (f.perfect_bp + 5) / 10;
        let (whole, part) = (tenths / 10, tenths % 10);
        facts.push(if part == 0 {
            format!("perfect dodge chance +{whole}%")
        } else {
            format!("perfect dodge chance +{whole}.{part}%")
        });
    }
    let table = state.blueprints.damage_types();
    if let Some(w) = state.part::<Weapon>(item) {
        let (min, max, kinds, stat) = (w.min, w.max, w.types.words(table), w.stat.abbr());
        facts.push(format!("melee {min}-{max} {kinds}, +{stat}"));
    }
    if let Some(on_hit) = state.part::<crate::entity::OnHit>(item) {
        for entry in &on_hit.0 {
            let Some(noun) = state
                .blueprints
                .by_id(entry.effect)
                .and_then(|effect| effect.noun())
            else {
                continue;
            };
            let pct = entry.chance_bp / 100;
            facts.push(format!("its blows may leave a foe {noun} ({pct}%)"));
        }
    }
    if let Some(focus) = state.part::<crate::entity::Focus>(item) {
        let school = match focus.school {
            crate::entity::School::Pyromancy => "pyromancy",
            crate::entity::School::Arcane => "the arcane",
            crate::entity::School::Hemomancy => "hemomancy",
        };
        let mut bonuses = Vec::new();
        for (value, what) in [
            (focus.range, "range"),
            (focus.damage, "damage"),
            (-focus.power, "cheaper"),
        ] {
            if value != 0 {
                bonuses.push(format!("{value:+} {what}"));
            }
        }
        facts.push(if bonuses.is_empty() {
            format!("a focus for {school}")
        } else {
            format!("a focus for {school}: {}", bonuses.join(", "))
        });
    }
    if let Some(t) = state.part::<Throwable>(item) {
        let (min, max, kinds, stat) = (t.min, t.max, t.types.words(table), t.stat.abbr());
        let range = t.range;
        facts.push(format!(
            "thrown {min}-{max} {kinds} up to {range} tiles, +{stat}"
        ));
    }
    if let Some(blast) = crate::spell::blast_of(Reads::of(world), item) {
        let (min, max, kinds) = (blast.min, blast.max, blast.types.words(table));
        let who = match blast.area.hits {
            crate::entity::Hits::All => "all",
            crate::entity::Hits::Enemies => "enemies",
            crate::entity::Hits::Allies => "allies",
        };
        let radius = match blast.area.shape {
            crate::entity::Shape::Burst { radius } | crate::entity::Shape::Nova { radius } => {
                radius
            }
            _ => 0,
        };
        facts.push(format!(
            "Thrown, it breaks: {kinds} {min}\u{2013}{max} to {who} within {radius}"
        ));
    }
    if state.part::<crate::entity::Shatters>(item).is_some()
        && let Some(lays) = state.part::<crate::entity::Lays>(item)
    {
        let noun = state
            .blueprints
            .id(&lays.0)
            .and_then(|id| state.blueprints.by_id(id))
            .and_then(|laid| laid.noun())
            .map_or_else(|| lays.0.to_lowercase(), str::to_string);
        let radius = state
            .part::<crate::entity::Area>(item)
            .map_or(0, |area| match area.shape {
                crate::entity::Shape::Burst { radius } | crate::entity::Shape::Nova { radius } => {
                    radius
                }
                _ => 0,
            });
        facts.push(format!("Thrown, it breaks: {noun} within {radius}"));
        // What the laid thing does is the find's to say: nobody has met it yet.
        let laid = state.blueprints.get(&lays.0);
        let parts = laid.map_or(&[][..], |laid| laid.components.as_slice());
        for part in parts {
            if let crate::blueprint::ComponentDef::Hazard(h) = part {
                let (min, max, kinds) = (h.min, h.max, h.types.words(table));
                let opening = if h.opens {
                    ", and leaves them off balance"
                } else {
                    ""
                };
                facts.push(format!(
                    "what it lays strikes whoever steps there: {kinds} {min}\u{2013}{max}{opening}"
                ));
            }
        }
        let blocks = parts
            .iter()
            .any(|part| matches!(part, crate::blueprint::ComponentDef::Obscures));
        let turns = parts
            .iter()
            .filter_map(|part| match part {
                crate::blueprint::ComponentDef::Lasts(l) => {
                    Some(l.duration / crate::cost::TICKS_PER_TURN)
                }
                _ => None,
            })
            .next_back();
        if blocks {
            facts.push(match turns {
                Some(turns) => format!("what it lays blocks sight for {turns} turns"),
                None => "what it lays blocks sight".to_string(),
            });
        }
    }
    if state.part::<crate::entity::Hold>(item).is_some() {
        facts.push("fix on a way-landing, at the stairs up: you may start dives there".to_string());
    }
    if state.part::<crate::entity::Descends>(item).is_some() {
        facts.push("climb down beside a chasm; a foe beside you strikes as you go".to_string());
    }
    if let Some(l) = state.part::<Launcher>(item) {
        let (range, steady, stat) = (l.range, l.steady, l.stat.abbr());
        facts.push(format!(
            "shoots arrows up to {range} tiles, steady to {steady}, +{stat}"
        ));
    }
    if let Some(p) = state.part::<Projectile>(item) {
        let (min, max, kinds) = (p.min, p.max, p.types.words(table));
        let breaks = p.break_bp / 100;
        facts.push(format!("hits for {min}-{max} {kinds}, {breaks}% to break"));
    }
    if let Some(q) = state.part::<Quiver>(item) {
        facts.push(format!("holds {} arrows", q.capacity));
    }
    if let Some(armor) = state.part::<Armor>(item) {
        let values: Vec<String> = table
            .ids()
            .filter_map(|kind| {
                let value = armor.of(kind);
                (value != 0).then_some(())?;
                Some(format!("{} {value}", table.noun(kind)?))
            })
            .collect();
        if !values.is_empty() {
            facts.push(format!("armor: {}", values.join(", ")));
        }
    }
    if let Some(light) = state.part::<Light>(item) {
        facts.push(format!("lights {} tiles around", light.radius));
    }
    if let Some(note) = state.part::<Note>(item) {
        facts.push(note.0.clone());
    }
    if state.part::<crate::entity::Offered>(item).is_some() {
        facts.push("one of three: take it and the others are lost".to_string());
    }
    if let Some(salvage) = state.part::<crate::entity::Salvage>(item) {
        facts.push(format!(
            "take apart: {}",
            crate::craft::salvage_gives(state, &salvage)
        ));
    }
    facts
}

/// A quiver's load or a launcher's nocked arrow, for display.
fn note(reads: Reads<'_>, item: Entity) -> Option<String> {
    if let Some(quiver) = reads.part::<Quiver>(item) {
        return Some(format!(
            "{}/{}",
            holding::carried(reads, item).len(),
            quiver.capacity
        ));
    }
    if reads.part::<Launcher>(item).is_some() {
        let arrow = holding::carried(reads, item).into_iter().next()?;
        let name = reads.part::<Name>(arrow)?;
        return Some(format!("nocked: {}", name.0));
    }
    None
}

impl ItemView {
    fn of(state: &GameState, item: Entity) -> Option<Self> {
        let world = &state.world;
        let book = state.blueprints.skills();
        let name = state
            .part::<Name>(item)
            .map_or_else(|| "thing".to_string(), |n| n.0.clone());
        let (glyph, fg) = state
            .part::<Appearance>(item)
            .map_or(('?', Rgb(200, 200, 200)), |look| (look.glyph, look.fg));
        // Panels agree with the map (ADR 0032).
        let fg = crate::phase::palette(state).world(fg);
        Some(Self {
            item: ItemRef::of(Reads::of(world), item)?,
            name,
            glyph,
            fg,
            fits: state.part::<Equippable>(item).map(|e| e.part),
            ammo: state.part::<Ammo>(item).is_some(),
            note: note(Reads::of(world), item),
            lesson: state.part::<Lesson>(item).is_some()
                || state.part::<crate::entity::Teaches>(item).is_some()
                || state.part::<crate::entity::Memoir>(item).is_some()
                || state.part::<crate::entity::Reveals>(item).is_some(),
            salvage: state.part::<crate::entity::Salvage>(item).is_some(),
            usable: state.part::<crate::entity::Descends>(item).is_some()
                || state.part::<crate::entity::Hold>(item).is_some(),
            material: state.part::<crate::entity::Material>(item).is_some(),
            trains: skill::of_item(Reads::of(world), book, item)
                .into_iter()
                .filter_map(|id| book.get(id).map(|def| def.name.clone()))
                .collect(),
            facts: facts(state, item),
        })
    }
}

/// What the player carries, in the order it was picked up.
pub fn inventory_view(state: &GameState) -> Vec<ItemView> {
    carried(state)
        .into_iter()
        .filter_map(|item| ItemView::of(state, item))
        .collect()
}

/// One of the player's body parts and what is equipped on it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PartView {
    /// Pass back as `PlayerAction::Equip { part: Some(index), .. }`.
    pub index: u32,
    pub name: String,
    pub kind: PartKind,
    pub item: Option<ItemView>,
}

/// The player's body parts in anatomy order, equipped or empty.
pub fn equipment_view(state: &GameState) -> Vec<PartView> {
    let world = &state.world;
    let Some(body) = state.part::<Body>(state.player) else {
        return Vec::new();
    };
    let worn = equipped(Reads::of(world), state.player);
    (0..)
        .zip(&body.0)
        .map(|(index, part)| PartView {
            index,
            name: part.name.clone(),
            kind: part.kind,
            item: worn
                .iter()
                .find(|&&(_, at)| at == index)
                .and_then(|&(item, _)| ItemView::of(state, item)),
        })
        .collect()
}

/// The player's numbers, for a character panel.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CharacterSheet {
    pub health: i32,
    pub max_health: i32,
    /// Current and maximum mana, read from the timestamps; `None` without a pool.
    pub mana: Option<(u32, u32)>,
    /// Ticks per mana point regained, for the player's stats; 0 never.
    pub mana_regen_ticks: Option<u64>,
    /// Current and limit heat, read from the timestamps; `None` without a pool.
    pub heat: Option<(u32, u32)>,
    /// Ticks per heat point cooled, for the player's stats; 0 never.
    pub heat_decay_ticks: Option<u64>,
    pub stats: Option<Stats>,
    /// Resistance per kind of damage: the player's own plus everything equipped.
    pub armor: Armor,
    /// Its armor as the sheet marks it: each damage type with an abbreviation
    /// in file order (the physical three first), its mark and what it resists.
    pub armor_marks: Vec<(String, i32)>,
    /// Melee damage before armor, stat bonus included; `None` if unable.
    pub damage: Option<(i32, i32)>,
    /// The kinds of that damage.
    /// The kinds its blow carries, as they read ("slashing+piercing").
    pub damage_types: String,
    /// What melee hits are made with, if not bare-handed.
    pub wielding: Option<String>,
    pub speed: u32,
    /// The origin's name, as the menu showed it; `None` without one.
    pub origin: Option<String>,
}

/// How the player died (docs/plans/legibility.md): the chain, not just the
/// last blow.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeathView {
    /// "the goblin's blow", "the fall into the chasm", "bleeding".
    pub killer: String,
    /// The damage that killed.
    pub amount: i32,
    /// Enemies beside you beyond the first, as you fell.
    pub outnumbered: u32,
    /// The rest budget left on the floor; `None` at camp.
    pub rest_left: Option<u32>,
    /// "The caves, floor 3".
    pub place: String,
    /// The dungeon's name and the floor, `None` at camp.
    pub floor: Option<(String, u32)>,
    /// Killed during a turn of rest.
    pub resting: bool,
    /// Not resting, but within a few turns of a rest's end.
    pub just_woken: bool,
    /// What the death leaves to be told (docs/plans/telling.md).
    pub facts: crate::telling::Facts,
}

/// How the player died, once they have.
pub fn death(state: &GameState) -> Option<&DeathView> {
    state.death.as_ref()
}

/// The player's chance to hit with a blow, and why (docs/plans/legibility.md).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HitChance {
    /// Out of 100.
    pub percent: u32,
    /// What made it, in percentage points; they add up to `percent`.
    pub reasons: Vec<(String, i32)>,
}

/// The player's chance to land a blow on the creature at `at`, from the same
/// odds the blow rolls; `None` if nothing there can be struck.
pub fn hit_chance(state: &GameState, at: (i32, i32)) -> Option<HitChance> {
    let player = state.player;
    let target = state
        .world
        .query::<(Entity, &crate::entity::Position, &crate::entity::Health)>()
        .without::<&crate::entity::Dead>()
        .iter()
        .find(|&(other, pos, _)| other != player && (pos.x, pos.y) == at)
        .map(|(other, _, _)| other)?;
    let mods = crate::combat::BlowMods::bump(state.reads(), player);
    let (strike, _) =
        crate::combat::blow_strike(state.reads(), state.blueprints.skills(), player, &mods)?;
    let (odds, reasons) = crate::combat::odds_explained(state, &strike, player, target);
    Some(HitChance {
        percent: odds.hit_bp / 100,
        reasons: reasons
            .into_iter()
            .map(|reason| (reason.what, reason.bp / 100))
            .collect(),
    })
}

/// How many enemies stand beside the player beyond the first, each making
/// `types` as they read: "slashing+piercing"; empty for none.
pub fn damage_words(state: &GameState, types: crate::entity::DamageTypes) -> String {
    types.words(state.blueprints.damage_types())
}

/// the player easier to hit (`combat::outnumbered`).
pub fn outnumbered(state: &GameState) -> u32 {
    crate::combat::outnumbered(state, state.player)
}

pub fn character_sheet(state: &GameState) -> CharacterSheet {
    let world = &state.world;
    let player = state.player;
    let (health, max_health) = state
        .part::<Health>(player)
        .map_or((0, 0), |h| (h.current, h.max));
    let armor = total_armor(Reads::of(world), player);
    let strike = strike(Reads::of(world), state.blueprints.skills(), player);
    CharacterSheet {
        health,
        max_health,
        mana: spell::pool(Reads::of(world), player)
            .map(|(mana, rates)| (mana.current(rates, state.now), rates.max)),
        mana_regen_ticks: spell::pool(Reads::of(world), player).map(|(_, rates)| rates.regen_ticks),
        heat: state
            .part::<crate::entity::Heat>(player)
            .map(|heat| (heat.current(state.now), heat.limit)),
        heat_decay_ticks: state
            .part::<crate::entity::Heat>(player)
            .map(|heat| heat.decay_ticks),
        stats: state.part::<Stats>(player).map(|stats| *stats),
        armor,
        armor_marks: {
            let table = state.blueprints.damage_types();
            table
                .ids()
                .filter_map(|kind| Some((table.abbr(kind)?.to_string(), armor.of(kind))))
                .collect()
        },
        damage: strike.map(Dice::range),
        damage_types: strike.map_or_else(String::new, |strike| {
            strike.types.words(state.blueprints.damage_types())
        }),
        wielding: strike
            .and_then(|strike| strike.weapon)
            .and_then(|weapon| state.part::<Name>(weapon).map(|name| name.0.clone())),
        speed: state.part::<Speed>(player).map_or(0, |speed| speed.0),
        origin: state
            .part::<crate::entity::Origin>(player)
            .and_then(|origin| state.blueprints.origin(&origin.0))
            .map(|origin| origin.name.clone()),
    }
}

pub(crate) fn carried(state: &GameState) -> Vec<Entity> {
    // Known styles are carried too (ADR 0019), but they are not things.
    holding::carried(state.reads(), state.player)
        .into_iter()
        .filter(|&thing| !state.world.satisfies::<&Style>(thing))
        .collect()
}

/// Everything the player has in hand or on: carried, then equipped.
pub(crate) fn held(state: &GameState) -> Vec<Entity> {
    let mut held = carried(state);
    held.extend(
        equipped(state.reads(), state.player)
            .into_iter()
            .map(|(item, _)| item),
    );
    held
}

/// The spells the player knows, in the order they were learned.
pub(crate) fn known_spells(state: &GameState) -> Vec<Entity> {
    holding::attached(state.reads(), state.player)
        .into_iter()
        .filter(|&spell| state.world.satisfies::<&Spell>(spell))
        .collect()
}

/// What the player can cast: the spells they know, then the scrolls they
/// carry.
pub(crate) fn castable(state: &GameState) -> Vec<Entity> {
    let mut castable = known_spells(state);
    castable.extend(
        carried(state)
            .into_iter()
            .filter(|&item| state.world.satisfies::<(&Spell, &Scroll)>(item)),
    );
    castable
}

/// One price a cast takes, as the discipline that takes it describes it:
/// "2 mana", "6 turn recharge".
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CostLine {
    pub resource: String,
    pub amount: u64,
}

/// What casting a spell now would take, or why it can't be cast. Built from
/// the disciplines' `CheckCast` answers, so a new way to pay needs no
/// frontend change.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CastPreview {
    pub costs: Vec<CostLine>,
    pub blocked: Option<String>,
    /// Chance, out of 10 000, that the cast fizzles once paid for.
    pub fizzle_bp: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SpellView {
    pub spell: ItemRef,
    /// Bare noun, e.g. "firebolt".
    pub name: String,
    pub range: i32,
    /// The ground it covers; `None` for a bolt.
    pub shape: Option<Shape>,
    /// Damage range before the target's defences; `None` if it does none.
    pub damage: Option<(i32, i32)>,
    /// How many creatures it calls, and what they are.
    pub summons: Option<(u32, String)>,
    pub preview: CastPreview,
}

/// What the player can cast (`castable`), in that order.
pub fn spells(state: &GameState) -> Vec<SpellView> {
    let world = &state.world;
    castable(state)
        .into_iter()
        .filter_map(|spell| {
            let (ready, blocked) = spell::inspect_cast(state, state.player, spell).ok()?;
            Some(SpellView {
                spell: ItemRef::of(Reads::of(world), spell)?,
                name: state
                    .part::<Name>(spell)
                    .map_or_else(|| "spell".to_string(), |name| name.0.clone()),
                range: ready.range,
                shape: ready.area.map(|area| area.shape),
                damage: ready.strike.map(Dice::range),
                summons: ready.summon.map(|summon| {
                    let noun = state
                        .blueprints
                        .by_id(summon.blueprint)
                        .and_then(ResolvedBlueprint::noun)
                        .unwrap_or("creature");
                    (summon.count, noun.to_string())
                }),
                preview: CastPreview {
                    costs: ready.costs,
                    blocked,
                    fizzle_bp: ready.fizzle_bp,
                },
            })
        })
        .collect()
}

/// One skill the player has, for a skills panel (ADR 0017).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SkillView {
    pub name: String,
    pub domain: Domain,
    pub level: u32,
    pub xp: u32,
    /// Total XP the next level needs; `None` at the highest level.
    pub next: Option<u32>,
    /// What it does; `None` for content with no explanations.
    pub explains: Option<String>,
    /// How much it counts in an action's level (`SkillDef.weight`).
    pub weight: u32,
    /// Whether it counts toward a use's level at all: false for a style's own
    /// skill (weight 1, but ADR 0019), so the panel shows it as a tag.
    pub counts: bool,
}

/// The skills the player has any XP in, by domain, then in skill-file
/// order. Weightless tags are left out.
pub fn skills(state: &GameState) -> Vec<SkillView> {
    let book = state.blueprints.skills();
    let Some(learned) = state.part::<Skills>(state.player) else {
        return Vec::new();
    };
    let mut views: Vec<(Domain, SkillId, SkillView)> = learned
        .0
        .iter()
        .filter(|&&(_, xp)| xp > 0)
        .filter_map(|&(id, xp)| {
            // A weightless skill is a tag (the short bow), not something to
            // grow: it never counts toward a level.
            let def = book.get(id).filter(|def| def.weight > 0)?;
            let level = skill::level(xp);
            let view = SkillView {
                name: def.name.clone(),
                domain: def.domain,
                level,
                xp,
                next: (level < skill::MAX_LEVEL).then(|| skill::xp_for(level + 1)),
                explains: state
                    .blueprints
                    .explanations()
                    .skill(id)
                    .map(str::to_string),
                weight: def.weight,
                counts: def.weight > 0 && !crate::style::is_style_skill(&state.blueprints, id),
            };
            Some((def.domain, id, view))
        })
        .collect();
    views.sort_by_key(|&(domain, id, _)| (domain, id));
    views.into_iter().map(|(_, _, view)| view).collect()
}

/// What the player could throw right now.
pub fn throwables(state: &GameState) -> Vec<ItemView> {
    held(state)
        .into_iter()
        .filter(|&item| state.world.satisfies::<&Throwable>(item))
        .filter_map(|item| ItemView::of(state, item))
        .collect()
}

/// Armor of everything `entity` is and wears: its own plus its equipment.
pub(crate) fn total_armor(reads: Reads<'_>, entity: Entity) -> Armor {
    let armor_of = |thing| {
        reads
            .part::<Armor>(thing)
            .map_or(Armor::default(), |armor| *armor)
    };
    equipped(reads, entity)
        .into_iter()
        .fold(armor_of(entity), |sum, (item, _)| sum.plus(armor_of(item)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::entity::{Stat, Trains};
    use crate::input::PlayerAction;

    fn data_state() -> GameState {
        let data = crate::testkit::data();
        crate::state::tests::bare_state_with(crate::Blueprints::load(&data).unwrap())
    }

    #[test]
    fn footwork_facts_round_to_a_tenth_of_a_percent() {
        let mut state = crate::state::tests::bare_state();
        let read = |state: &mut GameState, bp| {
            let item = crate::testkit::thing("footwork")
                .with(crate::entity::Footwork { perfect_bp: bp })
                .make(state);
            facts(state, item)
        };
        assert_eq!(read(&mut state, 525), ["perfect dodge chance +5.3%"]);
        assert_eq!(read(&mut state, 500), ["perfect dodge chance +5%"]);
    }

    #[test]
    fn the_hit_chance_on_a_creature_comes_with_its_reasons() {
        let mut state = crate::state::tests::bare_state();
        crate::testkit::thing("goblin")
            .health(5)
            .hostile()
            .at(2, 1)
            .make(&mut state);
        let chance = hit_chance(&state, (2, 1)).unwrap();
        assert_eq!(chance.percent, 75);
        assert_eq!(chance.reasons.iter().map(|(_, p)| p).sum::<i32>(), 75);
        assert_eq!(hit_chance(&state, (5, 5)), None, "nothing there");
    }

    #[test]
    fn the_short_bow_tag_trains_but_counts_toward_no_level_and_is_not_listed() {
        let mut state = data_state();
        let book = state.blueprints.skills().clone();
        let id = |name| book.id(name).unwrap();
        let (bow, archery, tag) = (id("Bow"), id("Archery"), id("Short bow"));
        let player = state.player;
        let mut learned = Skills::default();
        learned.set(bow, skill::xp_for(6));
        learned.set(archery, skill::xp_for(2));
        state.world.insert_one(player, learned).unwrap();
        let level = |state: &GameState, skills: &[SkillId]| {
            skill::effective(state.reads(), &book, player, skills)
        };
        assert_eq!(
            level(&state, &[bow, archery, tag]),
            level(&state, &[bow, archery])
        );

        // The player starts with a short bow in hand: bashing with it trains
        // the tag.
        let goblin = crate::testkit::thing("goblin")
            .hostile()
            .health(1000)
            .at(2, 1)
            .make(&mut state);
        crate::testkit::sure_hits(&mut state, player);
        state.run(crate::command::Command::from(crate::command::Move {
            actor: player,
            dir: crate::input::Dir::E,
        }));
        assert!(state.world.contains(goblin));
        assert!(skill::xp(state.reads(), player, tag) > 0);
        assert!(skills(&state).iter().all(|view| view.name != "Short bow"));
        assert!(skills(&state).iter().any(|view| view.name == "Bow"));
    }

    #[test]
    fn skills_list_those_with_xp_by_domain_and_items_list_what_they_train() {
        let mut state = bare_state();
        let book = state.blueprints.skills();
        let id = |name| book.id(name).unwrap();
        let (dodge, dagger, melee) = (id("Dodge"), id("Dagger"), id("Melee"));
        let player = state.player;
        let learned = Skills(vec![(melee, 0), (dagger, skill::xp_for(2) + 5), (dodge, 1)]);
        state.world.insert_one(player, learned).unwrap();
        let shown: Vec<(String, Domain, u32, u32, Option<u32>)> = skills(&state)
            .into_iter()
            .map(|s| (s.name, s.domain, s.level, s.xp, s.next))
            .collect();
        assert_eq!(
            shown,
            [
                ("Dagger".into(), Domain::Martial, 2, 205, Some(450)),
                ("Dodge".into(), Domain::Defence, 0, 1, Some(50)),
            ]
        );

        thing("knife")
            .item()
            .weapon(1, 3, Stat::Agility)
            .with(Trains(vec![dagger]))
            .carried_by(player)
            .make(&mut state);
        assert_eq!(inventory_view(&state)[0].trains, ["Slash", "Dagger"]);
    }
    use crate::state::tests::bare_state;
    use crate::testkit::{last_log, thing};
    use crate::time::take_turn;

    fn knife_at(state: &mut GameState, x: i32, y: i32) -> Entity {
        thing("knife")
            .look('/', Rgb(1, 2, 3))
            .item()
            .at(x, y)
            .make(state)
    }

    #[test]
    fn the_inventory_view_lists_what_was_picked_up() {
        let mut state = bare_state();
        knife_at(&mut state, 1, 1);
        assert!(inventory_view(&state).is_empty());

        take_turn(&mut state, PlayerAction::PickUp);

        let view = inventory_view(&state);
        assert_eq!(view.len(), 1);
        assert_eq!((view[0].name.as_str(), view[0].glyph), ("knife", '/'));
        assert_eq!(view[0].fg, Rgb(1, 2, 3));
    }

    #[test]
    fn picking_up_and_dropping_take_a_turn_each() {
        let mut state = bare_state();
        knife_at(&mut state, 1, 1);
        let start = state.now;
        take_turn(&mut state, PlayerAction::PickUp);
        let picked = state.now;
        assert!(picked > start);

        let item = inventory_view(&state)[0].item;
        take_turn(&mut state, PlayerAction::Drop(item));
        assert!(state.now > picked);
        assert!(inventory_view(&state).is_empty());
    }

    #[test]
    fn picking_up_nothing_is_refused_without_spending_time() {
        let mut state = bare_state();
        let start = state.now;
        take_turn(&mut state, PlayerAction::PickUp);
        assert_eq!(state.now, start);
        assert_eq!(last_log(&state), "There is nothing here to pick up.");
    }

    #[test]
    fn the_character_sheet_combines_stats_and_equipment() {
        use crate::entity::{PartKind, Stat};

        let mut state = bare_state();
        let player = state.player;
        state
            .world
            .insert_one(
                player,
                Stats {
                    strength: 18,
                    agility: 20,
                    ..Stats::AVERAGE
                },
            )
            .unwrap();
        let sheet = character_sheet(&state);
        assert_eq!(
            (sheet.health, sheet.max_health, sheet.armor, sheet.speed),
            (20, 20, Armor::default(), 100)
        );
        // Test player: natural 2-4, +1 Strength.
        assert_eq!((sheet.damage, sheet.wielding), (Some((3, 5)), None));

        let blade = thing("knife")
            .item()
            .at(1, 1)
            .fits(PartKind::Hand)
            .weapon(1, 3, Stat::Agility)
            .make(&mut state);
        let mail = thing("mail")
            .item()
            .at(1, 1)
            .fits(PartKind::Body)
            .armor(2)
            .make(&mut state);
        take_turn(&mut state, PlayerAction::PickUp);
        for item in [blade, mail] {
            let item = ItemRef::of(state.reads(), item).unwrap();
            take_turn(&mut state, PlayerAction::Equip { item, part: None });
        }

        let sheet = character_sheet(&state);
        assert_eq!(sheet.armor, Armor::uniform(2));
        // Knife 1-3, +2 Agility.
        assert_eq!(sheet.damage, Some((3, 5)));
        assert_eq!(sheet.wielding.as_deref(), Some("knife"));
    }

    #[test]
    fn dropping_an_item_ref_you_do_not_carry_is_refused() {
        let mut state = bare_state();
        let knife = knife_at(&mut state, 3, 3);
        let item = ItemRef::of(state.reads(), knife).unwrap();
        let start = state.now;
        take_turn(&mut state, PlayerAction::Drop(item));
        assert_eq!(state.now, start);
        assert_eq!(last_log(&state), "You do not carry that.");
    }
}
