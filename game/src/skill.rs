//! Skills (ADR 0017): how well a creature does what it does, grown by doing
//! it. Skills are flat, overlapping tags listed in `data/skills.ron`; one
//! action uses several at once, and its level is their weighted average.
//! Only XP is stored; levels are derived, so the curve can change freely.

use std::collections::BTreeMap;

use hecs::Entity;
use serde::{Deserialize, Serialize};

use crate::base::resolve::{Mutate, Resolve};
use crate::blueprint::BlueprintError;
use crate::combat::{CERTAIN, Dice, Odds, Outcome};
use crate::damage_type::DamageTypeTable;
use crate::entity::{
    Area, Body, Chain, DamageTypeId, Delay, EquippedOn, Familiarity, Learner, Name, PartKind,
    School, Shape, Skills, Spark, Spell, SpellDamage, Summon, Trains, Weapon,
};
use crate::equipment::equipped;
use crate::grammar::{Subject, capitalize};
use crate::state::{GameState, Reads};

/// A skill's index in the `SkillBook` it was loaded into. Runtime-only, like
/// `BlueprintId`: anything persisted stores the skill's name.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct SkillId(u16);

/// What area of life a skill belongs to. A style fills one slot per domain.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Domain {
    Martial,
    Defence,
    Magic,
    Lore,
    /// Being at home in a phase (docs/plans/phases.md).
    Attunement,
    /// Making things (docs/plans/crafting.md): never counts toward a fight.
    Craft,
}

/// One entry of `data/skills.ron`. `weight` is how much the skill counts in
/// an action's level: specific skills weigh more than general ones.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SkillDef {
    pub name: String,
    pub domain: Domain,
    pub weight: u32,
}

/// The skills the code names itself, because an action or a circumstance
/// implies them rather than a part. Resolved once at load.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Core {
    pub melee: SkillId,
    pub unarmed: SkillId,
    pub dodge: SkillId,
    pub poise: SkillId,
    pub deflection: SkillId,
    pub shield: SkillId,
    pub one_handed: SkillId,
    pub empty_offhand: SkillId,
    pub thrown: SkillId,
    pub archery: SkillId,
    pub magic: SkillId,
    pub pyromancy: SkillId,
    pub arcane: SkillId,
    pub hemomancy: SkillId,
    pub bolt: SkillId,
    pub burst: SkillId,
    pub cone: SkillId,
    pub beam: SkillId,
    pub nova: SkillId,
    pub chain: SkillId,
    pub rune: SkillId,
    pub summoning: SkillId,
    pub beast_lore: SkillId,
    pub toughness: SkillId,
    pub recovery: SkillId,
    pub channeling: SkillId,
    pub bloodletting: SkillId,
    pub scroll_lore: SkillId,
    pub arcana: SkillId,
    /// What a kill yields (docs/plans/crafting.md).
    pub scavenging: SkillId,
}

/// Every skill there is. Empty by default, for tests that don't care about
/// skills: without the core skills no action uses or trains any.
#[derive(Debug, Clone, Default)]
pub struct SkillBook {
    /// Indexed by `SkillId`; ids follow file order.
    defs: Vec<SkillDef>,
    ids: BTreeMap<String, SkillId>,
    core: Option<Core>,
    /// The skill striking with each damage type trains, by `DamageTypeId`.
    damage: Vec<Option<SkillId>>,
    /// The skills each damage type's `tempers` names: being hurt by it trains them.
    tempered: Vec<Vec<SkillId>>,
}

/// `skills.ron`: a list of `SkillDef`s.
impl crate::content::Table for SkillBook {
    const NAME: &'static str = "skills";

    fn needs() -> Vec<std::any::TypeId> {
        vec![std::any::TypeId::of::<crate::damage_type::DamageTypeTable>()]
    }

    fn build(
        src: &dyn crate::content::Source,
        _: &crate::content::Content,
    ) -> Result<Self, BlueprintError> {
        Self::new(crate::content::required(src, "skills.ron")?)
    }
}

impl SkillBook {
    /// Rejects a name listed twice and a missing core skill, so neither can
    /// surface during play.
    pub fn new(defs: Vec<SkillDef>) -> Result<Self, BlueprintError> {
        let mut ids = BTreeMap::new();
        for (index, def) in defs.iter().enumerate() {
            let id = u16::try_from(index)
                .map(SkillId)
                .map_err(|_| BlueprintError::TooManySkills)?;
            if ids.insert(def.name.clone(), id).is_some() {
                return Err(BlueprintError::DuplicateSkill(def.name.clone()));
            }
        }
        let core_id = |name: &str| {
            ids.get(name)
                .copied()
                .ok_or_else(|| BlueprintError::MissingSkill(name.to_string()))
        };
        let core = Core {
            melee: core_id("Melee")?,
            unarmed: core_id("Unarmed")?,
            dodge: core_id("Dodge")?,
            poise: core_id("Poise")?,
            deflection: core_id("Deflection")?,
            shield: core_id("Shield")?,
            one_handed: core_id("One-handed")?,
            empty_offhand: core_id("Empty offhand")?,
            thrown: core_id("Thrown")?,
            archery: core_id("Archery")?,
            magic: core_id("Magic")?,
            pyromancy: core_id("Pyromancy")?,
            arcane: core_id("Arcane")?,
            hemomancy: core_id("Hemomancy")?,
            bolt: core_id("Bolt")?,
            burst: core_id("Burst")?,
            cone: core_id("Cone")?,
            beam: core_id("Beam")?,
            nova: core_id("Nova")?,
            chain: core_id("Chain")?,
            rune: core_id("Rune")?,
            summoning: core_id("Summoning")?,
            beast_lore: core_id("Beast lore")?,
            toughness: core_id("Toughness")?,
            recovery: core_id("Recovery")?,
            channeling: core_id("Channeling")?,
            bloodletting: core_id("Bloodletting")?,
            scroll_lore: core_id("Scroll lore")?,
            arcana: core_id("Arcana")?,
            scavenging: core_id("Scavenging")?,
        };
        let mut book = Self {
            defs,
            ids,
            core: Some(core),
            damage: Vec::new(),
            tempered: Vec::new(),
        };
        // The game's own damage types, until content gives its table.
        book.train_by_damage(&DamageTypeTable::default())?;
        Ok(book)
    }

    /// The skill each damage type's `trains` names; a name no skill has is a
    /// load error, so it never surfaces in play.
    pub(crate) fn train_by_damage(
        &mut self,
        table: &DamageTypeTable,
    ) -> Result<(), BlueprintError> {
        let mut damage = Vec::new();
        for kind in table.ids() {
            damage.push(match table.trains(kind) {
                Some(name) => Some(
                    self.id(name)
                        .ok_or_else(|| BlueprintError::MissingSkill(name.to_string()))?,
                ),
                None => None,
            });
        }
        self.damage = damage;
        let mut tempered = Vec::new();
        for kind in table.ids() {
            tempered.push(
                table
                    .tempers(kind)
                    .iter()
                    .map(|name| {
                        self.id(name)
                            .ok_or_else(|| BlueprintError::MissingSkill(name.to_string()))
                    })
                    .collect::<Result<Vec<_>, _>>()?,
            );
        }
        self.tempered = tempered;
        Ok(())
    }

    /// The skills being hurt by `kind` trains.
    pub(crate) fn tempered_by(&self, kind: DamageTypeId) -> &[SkillId] {
        self.tempered.get(kind.index()).map_or(&[], Vec::as_slice)
    }

    /// The skill striking with `kind` trains, if any.
    pub(crate) fn of_damage(&self, kind: DamageTypeId) -> Option<SkillId> {
        self.damage.get(kind.index()).copied().flatten()
    }

    /// The skills the code names, if the book has them (not an empty one).
    pub(crate) fn core(&self) -> Option<Core> {
        self.core
    }

    pub(crate) fn names(&self) -> impl Iterator<Item = &str> {
        self.defs.iter().map(|d| d.name.as_str())
    }

    pub fn id(&self, name: &str) -> Option<SkillId> {
        self.ids.get(name).copied()
    }

    pub fn get(&self, id: SkillId) -> Option<&SkillDef> {
        self.defs.get(usize::from(id.0))
    }

    fn weight(&self, id: SkillId) -> u32 {
        self.get(id).map_or(0, |def| def.weight)
    }
}

/// The highest level there is.
pub const MAX_LEVEL: u32 = 20;
/// XP for one counted use, before repetition decays it.
pub(crate) const BASE_XP: u32 = 10;
/// Charge a spark takes from a flat meter. Set by the bench (docs/plans/sparks.md, slice 7):
/// a fresh naive build's first spark lands on floor 1–2 of the Caves in 15 of 20 runs.
pub(crate) const SPARK_THRESHOLD: u32 = 60;
/// A fresh threshold is drawn from 80–120% of `SPARK_THRESHOLD`, so nobody
/// waits more than 1.2 meters for a spark (docs/plans/sparks.md).
const SPARK_BAND: std::ops::RangeInclusive<u32> = SPARK_THRESHOLD * 4 / 5..=SPARK_THRESHOLD * 6 / 5;
/// The odds (basis points) a use charges by: a quarter of its own rating at
/// the least, four times it at the most (docs/plans/sparks.md, Decisions).
const SPARK_ODDS_FLOOR: u32 = 2_500;
const SPARK_ODDS_CAP: u32 = 40_000;
/// A use's XP divided by this is what it attunes to the dive's phase.
const ATTUNE_SHARE: u32 = 4;
/// How fast repetition decays XP: the `n`th use against the same kind of
/// thing is worth `DECAY / (DECAY + n)` of a first one.
const DECAY: u32 = 20;

/// Total XP needed to reach `level`.
pub fn xp_for(level: u32) -> u32 {
    50 * level * level
}

/// The level `xp` reaches.
pub fn level(xp: u32) -> u32 {
    (0..=MAX_LEVEL)
        .take_while(|&n| xp_for(n) <= xp)
        .last()
        .unwrap_or(0)
}

/// `creature`'s XP in `skill`.
pub(crate) fn xp(reads: Reads<'_>, creature: Entity, skill: SkillId) -> u32 {
    reads.part::<Skills>(creature).map_or(0, |skills| {
        skills
            .0
            .iter()
            .find(|&&(id, _)| id == skill)
            .map_or(0, |&(_, xp)| xp)
    })
}

/// `creature`'s level at an action using `skills`: the weighted average of
/// its levels in them, rounded down. A sum would make the tool with the most
/// skills the best one; an average keeps extra skills neutral.
pub(crate) fn effective(
    reads: Reads<'_>,
    book: &SkillBook,
    creature: Entity,
    skills: &[SkillId],
) -> u32 {
    let total: u32 = skills.iter().map(|&id| book.weight(id)).sum();
    if total == 0 {
        return 0;
    }
    let weighted: u32 = skills
        .iter()
        .map(|&id| book.weight(id) * level(xp(reads, creature, id)))
        .sum();
    weighted / total
}

/// Extra damage at an effective level.
pub(crate) fn damage_bonus(level: u32) -> i32 {
    i32::try_from(level / 4).unwrap_or(0)
}

/// The skills a melee `strike` uses: Melee, what the weapon trains (Unarmed
/// for natural attacks), one skill per kind of damage it deals, and how it
/// is held: One-handed for a weapon in one hand, Empty offhand when every
/// other hand is free. Sorted and without duplicates.
pub(crate) fn melee(
    reads: Reads<'_>,
    book: &SkillBook,
    attacker: Entity,
    strike: &Dice,
) -> Vec<SkillId> {
    let Some(core) = book.core else {
        return Vec::new();
    };
    let mut skills = vec![core.melee];
    match strike.weapon {
        Some(weapon) => {
            if let Some(trains) = reads.part::<Trains>(weapon) {
                skills.extend(trains.0.iter().copied());
            }
            skills.extend(grip(reads, core, attacker, weapon));
            // A blow struck from behind a shield uses it (the Spear and
            // shield style follows Shield); the weapon is not the shield.
            if equipped(reads, attacker).into_iter().any(|(item, _)| {
                item != weapon && reads.part::<crate::entity::Block>(item).is_some()
            }) {
                skills.push(core.shield);
            }
        }
        None => skills.push(core.unarmed),
    }
    skills.extend(strike.types.iter().filter_map(|kind| book.of_damage(kind)));
    skills.sort();
    skills.dedup();
    skills
}

/// How `weapon` is held by whoever wields it. Every weapon takes one hand
/// for now (no two-handed weapons yet); the off hand is empty when the
/// wielder has another hand and nothing is equipped on any of them.
fn grip(reads: Reads<'_>, core: Core, wielder: Entity, weapon: Entity) -> Vec<SkillId> {
    let Some(on) = reads.part::<EquippedOn>(weapon).map(|on| on.0) else {
        return Vec::new();
    };
    let mut grip = vec![core.one_handed];
    let hands: Vec<u32> = reads
        .part::<Body>(wielder)
        .map(|body| {
            (0..)
                .zip(&body.0)
                .filter(|&(index, part)| part.kind == PartKind::Hand && index != on)
                .map(|(index, _)| index)
                .collect()
        })
        .unwrap_or_default();
    let worn = equipped(reads, wielder);
    let free = |hand: &u32| !worn.iter().any(|&(_, part)| part == *hand);
    if !hands.is_empty() && hands.iter().all(free) {
        grip.push(core.empty_offhand);
    }
    grip
}

/// How a missile leaves its shooter.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Launch {
    Thrown,
    /// From this launcher.
    Fired(Entity),
}

/// The skills a missile `strike` uses: Thrown and what the missile trains,
/// or Archery and what the launcher trains (a bow, Bow); then one skill per
/// kind of damage it deals. Sorted and without duplicates.
pub(crate) fn missile(
    reads: Reads<'_>,
    book: &SkillBook,
    launch: Launch,
    strike: &Dice,
) -> Vec<SkillId> {
    let Some(core) = book.core else {
        return Vec::new();
    };
    let (action, tool) = match launch {
        Launch::Thrown => (core.thrown, strike.weapon),
        Launch::Fired(launcher) => (core.archery, Some(launcher)),
    };
    let mut skills = vec![action];
    if let Some(Some(trains)) = tool.map(|tool| reads.part::<Trains>(tool)) {
        skills.extend(trains.0.iter().copied());
    }
    skills.extend(strike.types.iter().filter_map(|kind| book.of_damage(kind)));
    skills.sort();
    skills.dedup();
    skills
}

/// The skills casting `spell` uses: Magic, its school, its form (Bolt for
/// damage without an area, else the area's shape; Chain, Rune and
/// Summoning on top for those payloads) and whatever it `Trains`. A scroll
/// is its spell, so reading one trains the same. Sorted, without duplicates.
pub(crate) fn cast(reads: Reads<'_>, book: &SkillBook, spell: Entity) -> Vec<SkillId> {
    let (Some(core), Some(data)) = (book.core, reads.part::<Spell>(spell)) else {
        return Vec::new();
    };
    let school = match data.school {
        School::Pyromancy => core.pyromancy,
        School::Arcane => core.arcane,
        School::Hemomancy => core.hemomancy,
    };
    let mut skills = vec![core.magic, school];
    match reads.part::<Area>(spell).map(|area| area.shape) {
        Some(Shape::Burst { .. }) => skills.push(core.burst),
        Some(Shape::Cone) => skills.push(core.cone),
        Some(Shape::Beam) => skills.push(core.beam),
        Some(Shape::Nova { .. }) => skills.push(core.nova),
        None if reads.part::<SpellDamage>(spell).is_some() => skills.push(core.bolt),
        None => {}
    }
    for (payload, skill) in [
        (reads.part::<Chain>(spell).is_some(), core.chain),
        (reads.part::<Delay>(spell).is_some(), core.rune),
        (reads.part::<Summon>(spell).is_some(), core.summoning),
    ] {
        if payload {
            skills.push(skill);
        }
    }
    if let Some(trains) = reads.part::<Trains>(spell) {
        skills.extend(trains.0.iter().copied());
    }
    skills.sort();
    skills.dedup();
    skills
}

/// How much less likely a cast is to fizzle per level of skill at it.
const FIZZLE_BP_PER_LEVEL: u32 = 200;

/// `fizzle_bp` for a caster at `level` with the spell: steadier hands.
pub(crate) fn steadied(fizzle_bp: u32, level: u32) -> u32 {
    fizzle_bp.saturating_sub(FIZZLE_BP_PER_LEVEL * level)
}

/// The skills wielding `item` trains beyond the action's own: what it
/// `Trains`, and one per kind of damage its `Weapon` deals. For showing on
/// the item; `melee` decides for a real strike.
pub(crate) fn of_item(reads: Reads<'_>, book: &SkillBook, item: Entity) -> Vec<SkillId> {
    let mut skills = reads
        .part::<Trains>(item)
        .map(|trains| trains.0.clone())
        .unwrap_or_default();
    if let (Some(_), Some(weapon)) = (book.core, reads.part::<Weapon>(item)) {
        skills.extend(weapon.types.iter().filter_map(|kind| book.of_damage(kind)));
    }
    skills.sort();
    skills.dedup();
    skills
}

/// A new learner's meter (`GameState::spawn`). Every `Learner` has one, so a
/// use with stakes has somewhere to charge (docs/plans/sparks.md).
/// Built from what `builder` holds, before the entity exists.
pub(crate) fn start(builder: &hecs::EntityBuilder) -> Option<Spark> {
    (builder.has::<Learner>() && !builder.has::<Spark>()).then(Spark::new)
}

/// `learner` used `skills` against `subject`: each gains `base` XP, less the
/// more often it has been used against that kind of thing (by name). Logs
/// each level gained. Does nothing for creatures without `Learner`.
pub(crate) fn train_resolve(
    r: &mut Resolve<'_>,
    learner: Entity,
    skills: &[SkillId],
    subject: Entity,
    base: u32,
) {
    if r.reads()
        .entity(learner)
        .is_none_or(|view| !view.has::<Learner>())
    {
        return;
    }
    let mut skills = skills.to_vec();
    skills.extend(crate::style::following(
        r.reads(),
        r.skills(),
        learner,
        &skills,
    ));
    skills.sort();
    skills.dedup();
    let thriving: Vec<(SkillId, u32)> = skills
        .iter()
        .map(|&skill| (skill, crate::style::thriving(r.state(), learner, skill)))
        .collect();
    let attunement = crate::phase::attuning(r.state());
    let mut defs: Vec<(SkillId, String, u32)> = skills
        .iter()
        .filter_map(|&skill| {
            let def = r.skills().get(skill)?;
            Some((skill, def.name.to_lowercase(), def.weight))
        })
        .collect();
    if let Some(attunement) = attunement
        && let Some(def) = r.skills().get(attunement)
    {
        defs.push((attunement, def.name.to_lowercase(), def.weight));
    }
    let player = r.state().player;
    let gains = grow_prepared(r, learner, subject, base, &skills, &thriving, attunement);
    gain_prepared(r, learner, &gains, &defs, player);
    // Only uses with stakes reach here, so only they charge a spark or
    // invent or inspire.
    charge_resolve(r, learner, &gains, odds(r.state(), learner));
    crate::style::invent_resolve(r, learner);
    crate::discovery::inspire_resolve(r, learner);
}

/// `learner` used `skills` against `subject`: each gains `base` XP, less the
/// more often it has been used against that kind of thing (by name). Logs
/// each level gained. Does nothing for creatures without `Learner`.
#[cfg(test)]
pub(crate) fn train(
    state: &mut GameState,
    learner: Entity,
    skills: &[SkillId],
    subject: Entity,
    base: u32,
) {
    if state.part::<Learner>(learner).is_none() {
        return;
    }
    let gains = grow(state, learner, skills, subject, base);
    // Only uses with stakes reach here, so only they charge a spark or
    // invent or inspire.
    charge(state, learner, &gains);
    crate::style::invent(state, learner);
    crate::discovery::inspire(state, learner);
}

/// `train` without its moment of inspiration: a use that counts, decaying
/// with repetition against the same kind of thing, but whose stakes don't
/// call for one (a craft from common materials, docs/plans/crafting.md). It
/// charges no spark either, and returns what it granted.
#[cfg(test)]
pub(crate) fn grow(
    state: &mut GameState,
    learner: Entity,
    skills: &[SkillId],
    subject: Entity,
    base: u32,
) -> Vec<(SkillId, u32)> {
    if state.part::<Learner>(learner).is_none() {
        return Vec::new();
    }
    // A followed style trains along with any use that follows it.
    let mut skills = skills.to_vec();
    let book = state.blueprints.skills();
    skills.extend(crate::style::following(
        state.reads(),
        book,
        learner,
        &skills,
    ));
    skills.sort();
    skills.dedup();
    let thriving: Vec<(SkillId, u32)> = skills
        .iter()
        .map(|&skill| (skill, crate::style::thriving(state, learner, skill)))
        .collect();
    let kind = state
        .part::<Name>(subject)
        .map_or_else(|| "something".to_string(), |name| name.0.clone());
    let mut gains = Vec::with_capacity(skills.len());
    {
        let mut familiarity = state
            .part::<Familiarity>(learner)
            .map(|f| (*f).clone())
            .unwrap_or_default();
        for &skill in &skills {
            let uses = familiarity.uses(skill, &kind);
            let more = thriving
                .iter()
                .find(|&&(at, _)| at == skill)
                .map_or(0, |&(_, pct)| pct);
            gains.push((skill, base * DECAY / (DECAY + uses) * (100 + more) / 100));
            familiarity.count(skill, &kind);
        }
        state.give(learner, familiarity);
    }
    // The dive's phase attunes every use (docs/plans/phases.md), a share of
    // it: it rides along with everything, so at full XP it would outgrow
    // the skills that earned it.
    if let Some(attunement) = crate::phase::attuning(state) {
        gains.push((attunement, base / ATTUNE_SHARE));
    }
    gain(state, learner, &gains);
    gains
}

/// `grow` through the applier's capability.
pub(crate) fn grow_resolve(
    r: &mut Resolve<'_>,
    learner: Entity,
    skills: &[SkillId],
    subject: Entity,
    base: u32,
) -> Vec<(SkillId, u32)> {
    if r.state().part::<Learner>(learner).is_none() {
        return Vec::new();
    }
    let mut skills = skills.to_vec();
    let book = r.state().blueprints.skills().clone();
    skills.extend(crate::style::following(r.reads(), &book, learner, &skills));
    skills.sort();
    skills.dedup();
    let thriving: Vec<(SkillId, u32)> = skills
        .iter()
        .map(|&skill| (skill, crate::style::thriving(r.state(), learner, skill)))
        .collect();
    let kind = r
        .state()
        .part::<Name>(subject)
        .map_or_else(|| "something".to_string(), |name| name.0.clone());
    let mut gains = Vec::with_capacity(skills.len());
    {
        let mut familiarity = r
            .state()
            .part::<Familiarity>(learner)
            .map(|f| (*f).clone())
            .unwrap_or_default();
        for &skill in &skills {
            let uses = familiarity.uses(skill, &kind);
            let more = thriving
                .iter()
                .find(|&&(at, _)| at == skill)
                .map_or(0, |&(_, pct)| pct);
            gains.push((skill, base * DECAY / (DECAY + uses) * (100 + more) / 100));
            familiarity.count(skill, &kind);
        }
        r.give(learner, familiarity);
    }
    if let Some(attunement) = crate::phase::attuning(r.state()) {
        gains.push((attunement, base / ATTUNE_SHARE));
    }
    let player = r.state().player;
    crate::skill::gain_on(r, learner, &gains, player);
    gains
}

fn grow_prepared(
    on: &mut impl Mutate,
    learner: Entity,
    subject: Entity,
    base: u32,
    skills: &[SkillId],
    thriving: &[(SkillId, u32)],
    attunement: Option<SkillId>,
) -> Vec<(SkillId, u32)> {
    let kind = on
        .reads()
        .part::<Name>(subject)
        .map_or_else(|| "something".to_string(), |name| name.0.clone());
    let mut gains = Vec::with_capacity(skills.len());
    let mut familiarity = on
        .reads()
        .part::<Familiarity>(learner)
        .map(|f| (*f).clone())
        .unwrap_or_default();
    for &skill in skills {
        let uses = familiarity.uses(skill, &kind);
        let more = thriving
            .iter()
            .find(|&&(at, _)| at == skill)
            .map_or(0, |&(_, pct)| pct);
        gains.push((skill, base * DECAY / (DECAY + uses) * (100 + more) / 100));
        familiarity.count(skill, &kind);
    }
    on.give(learner, familiarity);
    if let Some(attunement) = attunement {
        gains.push((attunement, base / ATTUNE_SHARE));
    }
    gains
}

/// Charges `learner`'s spark meter with what `gains` just earned, by the odds
/// of the moment (docs/plans/sparks.md, Decisions). A meter that fills fires
/// once, no matter how much charge one use brought: `Command::Spark` names
/// the domain that charged most, `by_domain` clears, the leftover carries
/// over, and the next threshold is drawn from the band.
#[cfg(test)]
fn charge(state: &mut GameState, learner: Entity, gains: &[(SkillId, u32)]) {
    let Some(mut spark) = state.part::<Spark>(learner).map(|spark| (*spark).clone()) else {
        return;
    };
    // By domain, since a spark is for the domain that charged it, not the
    // skill that happened to tip it over.
    let adds: Vec<(Domain, u32)> = {
        let odds = odds(state, learner);
        let book = state.blueprints.skills();
        gains
            .iter()
            .filter_map(|&(skill, xp)| {
                let def = book.get(skill)?;
                Some((def.domain, xp * odds / 10_000))
            })
            .filter(|&(_, add)| add > 0)
            .collect()
    };
    for (domain, add) in adds {
        spark.charge = spark.charge.saturating_add(add);
        match spark.by_domain.iter_mut().find(|(at, _)| *at == domain) {
            Some((_, share)) => *share = share.saturating_add(add),
            None => spark.by_domain.push((domain, add)),
        }
    }
    let fired = match spark.charge >= spark.threshold {
        true => {
            spark.charge -= spark.threshold;
            spark.fired += 1;
            spark.threshold = next_threshold(state);
            let fired = lead(&spark.by_domain);
            spark.by_domain.clear();
            fired
        }
        false => None,
    };
    state.give(learner, spark);
    if let Some(domain) = fired {
        state
            .commands
            .push_back(crate::command::Command::Spark { learner, domain });
    }
}

fn charge_resolve(r: &mut Resolve<'_>, learner: Entity, gains: &[(SkillId, u32)], odds: u32) {
    use rand::RngExt;
    let Some(mut spark) = r
        .reads()
        .part::<Spark>(learner)
        .map(|spark| (*spark).clone())
    else {
        return;
    };
    let book = r.skills();
    let adds: Vec<(Domain, u32)> = gains
        .iter()
        .filter_map(|&(skill, xp)| {
            let def = book.get(skill)?;
            Some((def.domain, xp * odds / 10_000))
        })
        .filter(|&(_, add)| add > 0)
        .collect();
    for (domain, add) in adds {
        spark.charge = spark.charge.saturating_add(add);
        match spark.by_domain.iter_mut().find(|(at, _)| *at == domain) {
            Some((_, share)) => *share = share.saturating_add(add),
            None => spark.by_domain.push((domain, add)),
        }
    }
    let fired = match spark.charge >= spark.threshold {
        true => {
            spark.charge -= spark.threshold;
            spark.fired += 1;
            spark.threshold = r.beside().rngs.spark.random_range(SPARK_BAND);
            let fired = lead(&spark.by_domain);
            spark.by_domain.clear();
            fired
        }
        false => None,
    };
    r.give(learner, spark);
    if let Some(domain) = fired {
        r.push(crate::command::Command::Spark { learner, domain });
    }
}

/// The odds of the moment in basis points: every awake hostile `learner`'s
/// world shows, summed, against its own rating, clamped to the meter's band
/// (docs/plans/sparks.md, Decisions).
fn odds(state: &GameState, learner: Entity) -> u32 {
    let own = crate::rating::rating(state, learner).max(1);
    let faced = crate::rating::faced(state, learner);
    (faced * 10_000 / own).clamp(SPARK_ODDS_FLOOR, SPARK_ODDS_CAP)
}

/// The domain a spark is for: the largest share of `by_domain`, ties by
/// `Domain` order. `None` when nothing charged (an exhausted meter still
/// fires; slice 4 decides what a spark of nothing brings).
fn lead(by_domain: &[(Domain, u32)]) -> Option<Domain> {
    by_domain
        .iter()
        .min_by_key(|&&(domain, share)| (std::cmp::Reverse(share), domain))
        .map(|&(domain, _)| domain)
}

/// A fresh threshold, drawn from the band: deterministic luck, so that
/// nobody is overly lucky or unlucky (docs/plans/sparks.md, Decisions).
#[cfg(test)]
fn next_threshold(state: &mut GameState) -> u32 {
    use rand::RngExt;
    state.rngs.spark.random_range(SPARK_BAND)
}

/// Adds each `(skill, xp)` to `learner`'s skills and logs every level
/// gained. The bare gain: no repetition, no styles, no inspiration. Lessons
/// and lessons use it directly; `train` adds those for uses with stakes.
pub(crate) fn gain(state: &mut GameState, learner: Entity, gains: &[(SkillId, u32)]) {
    gain_on(state, learner, gains, state.player);
}

/// The same gain for an applier, which names the player from its read capability.
pub(crate) fn gain_on(
    on: &mut impl Mutate,
    learner: Entity,
    gains: &[(SkillId, u32)],
    player: Entity,
) {
    let defs: Vec<(SkillId, String, u32)> = gains
        .iter()
        .filter_map(|&(skill, _)| {
            let def = on.skills().get(skill)?;
            Some((skill, def.name.to_lowercase(), def.weight))
        })
        .collect();
    gain_prepared(on, learner, gains, &defs, player);
}

fn gain_prepared(
    on: &mut impl Mutate,
    learner: Entity,
    gains: &[(SkillId, u32)],
    defs: &[(SkillId, String, u32)],
    player: Entity,
) {
    let mut learned = on
        .reads()
        .part::<Skills>(learner)
        .map(|s| (*s).clone())
        .unwrap_or_default();
    let mut risen = Vec::new();
    for &(skill, gain) in gains {
        let before = learned.xp(skill);
        let after = before.saturating_add(gain);
        learned.set(skill, after);
        if level(after) > level(before) {
            risen.push((skill, level(after)));
        }
    }
    on.give(learner, learned);

    let whose = Subject::of(on.reads(), learner).possessive();
    for (skill, level) in risen {
        let Some((_, name, weight)) = defs.iter().find(|&&(at, _, _)| at == skill) else {
            continue;
        };
        let name = name.clone();
        on.beside().log.push_kind(
            capitalize(&format!("{whose} {name} skill rises to {level}.")),
            crate::state::LineKind::Growth,
        );
        // A weightless skill is a tag (the short bow) the Skills view hides:
        // its rise stays in the log but never rises over the map.
        if learner == player && *weight > 0 {
            crate::fx::at(on, learner, |at| crate::fx::Fx::Grew {
                at,
                skill: name,
                level,
            });
        }
    }
}

/// After a blow between enemies, both sides learn from it. The attacker
/// trains the skills it `used`: a hit teaches more the less likely it was, a
/// miss or graze teaches half. A learning defender trains Dodge and Poise
/// (Deflection if it wore something to deflect with, Shield if a shield to block with); a perfect dodge
/// teaches up to double, more the less likely it was. `extra_pct` adds to
/// what the attacker learns (a run of a form, ADR 0024).
/// `after_blow` through the applier's capability.
pub(crate) fn after_blow_resolve(
    r: &mut Resolve<'_>,
    (attacker, defender): (Entity, Entity),
    used: &[SkillId],
    odds: &Odds,
    outcome: Outcome,
    extra_pct: u32,
) {
    let unlikely = |bp: u32| BASE_XP * (2 * CERTAIN - bp.min(CERTAIN)) / CERTAIN;
    let xp = match outcome {
        Outcome::Hit => unlikely(odds.hit_bp),
        _ => BASE_XP / 2,
    };
    let xp = xp * (100 + extra_pct) / 100;
    train_resolve(r, attacker, used, defender, xp);

    let Some(core) = r.state().blueprints.skills().core() else {
        return;
    };
    let mut guard = vec![core.dodge, core.poise];
    if odds.deflector.is_some() {
        guard.push(core.deflection);
    }
    if odds.blocker.is_some() {
        guard.push(core.shield);
    }
    guard.sort();
    let xp = match outcome {
        Outcome::PerfectDodge => unlikely(odds.perfect_bp),
        _ => BASE_XP,
    };
    train_resolve(r, defender, &guard, attacker, xp);
}

impl Skills {
    pub(crate) fn xp(&self, skill: SkillId) -> u32 {
        self.0
            .iter()
            .find(|&&(id, _)| id == skill)
            .map_or(0, |&(_, xp)| xp)
    }

    /// Sets `skill`'s XP, keeping the list sorted by id.
    pub(crate) fn set(&mut self, skill: SkillId, xp: u32) {
        match self.0.binary_search_by_key(&skill, |&(id, _)| id) {
            Ok(at) => self.0[at].1 = xp,
            Err(at) => self.0.insert(at, (skill, xp)),
        }
    }
}

impl Familiarity {
    fn uses(&self, skill: SkillId, kind: &str) -> u32 {
        self.0
            .iter()
            .find(|(id, name, _)| *id == skill && name == kind)
            .map_or(0, |&(_, _, uses)| uses)
    }

    /// One more use of `skill` against `kind`, keeping the list sorted.
    fn count(&mut self, skill: SkillId, kind: &str) {
        match self
            .0
            .binary_search_by(|(id, name, _)| (*id, name.as_str()).cmp(&(skill, kind)))
        {
            Ok(at) => self.0[at].2 += 1,
            Err(at) => self.0.insert(at, (skill, kind.to_string(), 1)),
        }
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::command::Attack;
    use crate::entity::{Health, Stat};
    use crate::state::tests::bare_state;
    use crate::testkit::{sure_hits, thing};

    fn def(name: &str, domain: Domain, weight: u32) -> SkillDef {
        SkillDef {
            name: name.to_string(),
            domain,
            weight,
        }
    }

    /// The core skills plus Dagger, weighted as in `data/skills.ron`.
    pub(crate) fn book() -> SkillBook {
        SkillBook::new(vec![
            def("Melee", Domain::Martial, 1),
            def("Unarmed", Domain::Martial, 3),
            def("Pierce", Domain::Martial, 2),
            def("Slash", Domain::Martial, 2),
            def("Blunt", Domain::Martial, 2),
            def("Dagger", Domain::Martial, 3),
            def("Dodge", Domain::Defence, 1),
            def("Poise", Domain::Defence, 1),
            def("Deflection", Domain::Defence, 1),
            def("Shield", Domain::Defence, 1),
            def("Toughness", Domain::Defence, 1),
            def("Recovery", Domain::Defence, 1),
            def("One-handed", Domain::Martial, 1),
            def("Empty offhand", Domain::Martial, 1),
            def("Thrown", Domain::Martial, 1),
            def("Archery", Domain::Martial, 1),
            def("Bow", Domain::Martial, 3),
            def("Magic", Domain::Magic, 1),
            def("Pyromancy", Domain::Magic, 3),
            def("Arcane", Domain::Magic, 3),
            def("Hemomancy", Domain::Magic, 3),
            def("Bolt", Domain::Magic, 2),
            def("Burst", Domain::Magic, 2),
            def("Cone", Domain::Magic, 2),
            def("Beam", Domain::Magic, 2),
            def("Nova", Domain::Magic, 2),
            def("Chain", Domain::Magic, 2),
            def("Rune", Domain::Magic, 2),
            def("Summoning", Domain::Magic, 2),
            def("Beast lore", Domain::Lore, 1),
            def("Channeling", Domain::Magic, 1),
            def("Bloodletting", Domain::Magic, 1),
            def("Scroll lore", Domain::Magic, 1),
            def("Arcana", Domain::Lore, 1),
            def("Scavenging", Domain::Craft, 1),
            def("Short bow", Domain::Martial, 0),
        ])
        .unwrap()
    }

    #[test]
    fn levels_follow_the_curve() {
        assert_eq!(level(0), 0);
        assert_eq!(level(49), 0);
        assert_eq!(level(50), 1);
        assert_eq!(level(199), 1);
        assert_eq!(level(200), 2);
        assert_eq!(level(u32::MAX), MAX_LEVEL);
    }

    #[test]
    fn a_name_listed_twice_or_a_missing_core_skill_fails() {
        let mut defs = book().defs;
        defs.push(def("Dagger", Domain::Martial, 1));
        assert!(matches!(
            SkillBook::new(defs),
            Err(BlueprintError::DuplicateSkill(name)) if name == "Dagger"
        ));
        let defs = vec![def("Melee", Domain::Martial, 1)];
        assert!(matches!(
            SkillBook::new(defs),
            Err(BlueprintError::MissingSkill(name)) if name == "Unarmed"
        ));
    }

    fn id(state: &GameState, name: &str) -> SkillId {
        state.blueprints.skills().id(name).unwrap()
    }

    /// Sets `creature`'s levels by skill name.
    fn learn(state: &mut GameState, creature: Entity, levels: &[(&str, u32)]) {
        let mut skills = Skills::default();
        for &(name, level) in levels {
            skills.set(id(state, name), xp_for(level));
        }
        state.give(creature, skills);
    }

    fn goblin(state: &mut GameState, x: i32) -> Entity {
        thing("goblin").health(50).hostile().at(x, 1).make(state)
    }

    fn knife(state: &mut GameState, owner: Entity) -> Entity {
        let dagger = id(state, "Dagger");
        thing("knife")
            .weapon(1, 3, Stat::Agility)
            .with(Trains(vec![dagger]))
            .equipped_on(owner, 2)
            .make(state)
    }

    fn names(state: &GameState, skills: &[SkillId]) -> Vec<String> {
        let book = state.blueprints.skills();
        skills
            .iter()
            .map(|&id| book.get(id).unwrap().name.clone())
            .collect()
    }

    fn player_strike(state: &GameState) -> Dice {
        crate::combat::strike(state.reads(), state.blueprints.skills(), state.player).unwrap()
    }

    #[test]
    fn a_strike_uses_melee_the_tool_and_its_kinds_of_damage() {
        let mut state = bare_state();
        let bare = player_strike(&state);
        let used = melee(
            state.reads(),
            state.blueprints.skills(),
            state.player,
            &bare,
        );
        assert_eq!(names(&state, &used), ["Melee", "Unarmed", "Blunt"]);

        let player = state.player;
        knife(&mut state, player);
        let armed = player_strike(&state);
        let used = melee(
            state.reads(),
            state.blueprints.skills(),
            state.player,
            &armed,
        );
        assert_eq!(
            names(&state, &used),
            ["Melee", "Slash", "Dagger", "One-handed", "Empty offhand"]
        );

        // Something in the other hand: still one-handed, no longer empty.
        thing("buckler").equipped_on(player, 3).make(&mut state);
        let used = melee(state.reads(), state.blueprints.skills(), player, &armed);
        assert_eq!(
            names(&state, &used),
            ["Melee", "Slash", "Dagger", "One-handed"]
        );
    }

    #[test]
    fn the_level_at_an_action_is_the_weighted_average() {
        let mut state = bare_state();
        let player = state.player;
        knife(&mut state, player);
        // Melee 8 (weight 1), Slash 0 (2), Dagger 4 (3), One-handed 6 (1),
        // Empty offhand 0 (1): (8 + 0 + 12 + 6 + 0) / 8 = 3, rounded down.
        learn(
            &mut state,
            player,
            &[("Melee", 8), ("Dagger", 4), ("One-handed", 6)],
        );
        assert_eq!(player_strike(&state).level, 3);
    }

    #[test]
    fn every_four_levels_add_a_point_of_damage_and_the_preview_agrees() {
        let mut state = bare_state();
        let player = state.player;
        sure_hits(&mut state, player);
        let target = goblin(&mut state, 2);
        let base = player_strike(&state).range();
        let player = state.player;
        learn(
            &mut state,
            player,
            &[("Melee", 9), ("Unarmed", 9), ("Blunt", 9)],
        );
        let skilled = player_strike(&state);
        assert_eq!(skilled.level, 9);
        assert_eq!(skilled.range(), (base.0 + 2, base.1 + 2));

        let preview = crate::combat::preview_damage(&state, player, target).unwrap();
        let before = state.part::<Health>(target).unwrap().current;
        state.run(
            Attack {
                attacker: player,
                target,
            }
            .into(),
        );
        let after = state.part::<Health>(target).unwrap().current;
        assert_eq!(before - after, preview);
    }

    #[test]
    fn hitting_an_enemy_trains_every_skill_used_less_each_time() {
        let mut state = bare_state();
        let player = state.player;
        sure_hits(&mut state, player);
        state.give(player, Learner);
        let target = goblin(&mut state, 2);
        let attack = Attack {
            attacker: player,
            target,
        }
        .into();
        state.run(attack);
        for skill in ["Melee", "Unarmed", "Blunt"] {
            assert_eq!(
                xp(state.reads(), player, id(&state, skill)),
                BASE_XP,
                "{skill}"
            );
        }
        assert_eq!(xp(state.reads(), player, id(&state, "Dagger")), 0);

        // The second goblin teaches 10 / 11 of the first.
        state.run(attack);
        let melee = id(&state, "Melee");
        assert_eq!(
            xp(state.reads(), player, melee),
            BASE_XP + BASE_XP * 10 / 11
        );

        // Something new teaches in full again.
        let rat = thing("rat").health(50).hostile().at(1, 2).make(&mut state);
        state.run(
            Attack {
                attacker: player,
                target: rat,
            }
            .into(),
        );
        assert_eq!(
            xp(state.reads(), player, melee),
            2 * BASE_XP + BASE_XP * 10 / 11
        );
    }

    #[test]
    fn only_a_learner_hitting_an_enemy_trains() {
        let mut state = bare_state();
        let player = state.player;
        let friend = thing("friend").health(50).at(2, 1).make(&mut state);
        state.give(player, Learner);
        state.run(
            Attack {
                attacker: player,
                target: friend,
            }
            .into(),
        );
        assert!(state.part::<Skills>(player).is_none());

        let goblin = goblin(&mut state, 1);
        state.run(
            Attack {
                attacker: goblin,
                target: player,
            }
            .into(),
        );
        assert!(state.part::<Skills>(goblin).is_none());
    }

    #[test]
    fn a_level_gained_is_logged() {
        let mut state = bare_state();
        let player = state.player;
        state.give(player, Learner);
        let mut skills = Skills::default();
        skills.set(id(&state, "Unarmed"), xp_for(1) - 1);
        state.give(player, skills);
        let target = goblin(&mut state, 2);
        state.run(
            Attack {
                attacker: player,
                target,
            }
            .into(),
        );
        assert!(
            state
                .log
                .recent(5)
                .any(|line| line == "Your unarmed skill rises to 1."),
        );
    }

    #[test]
    fn a_players_rise_pushes_one_grew_a_creatures_none() {
        let mut state = bare_state();
        let player = state.player;
        let at = {
            let p = state.part::<crate::entity::Position>(player).unwrap();
            (p.x, p.y)
        };
        state.memory.visible.set(at.0, at.1, true);
        state.fx.clear();
        let (unarmed, blunt) = (id(&state, "Unarmed"), id(&state, "Blunt"));
        gain(
            &mut state,
            player,
            &[(unarmed, xp_for(2)), (blunt, xp_for(1))],
        );
        let grew: Vec<_> = state
            .fx
            .iter()
            .filter_map(|fx| match fx {
                crate::fx::Fx::Grew { at, skill, level } => Some((*at, skill.clone(), *level)),
                _ => None,
            })
            .collect();
        assert_eq!(
            grew,
            vec![(at, "unarmed".to_string(), 2), (at, "blunt".to_string(), 1)]
        );
        let (_, _, kind) = state.log.recent_with_kind(1).next().unwrap();
        assert_eq!(kind, crate::state::LineKind::Growth);

        state.fx.clear();
        let short_bow = id(&state, "Short bow");
        gain(&mut state, player, &[(short_bow, xp_for(1))]);
        assert!(state.fx.is_empty(), "a weightless skill rises unseen");
        let (line, _, kind) = state.log.recent_with_kind(1).next().unwrap();
        assert!(line.contains("short bow"));
        assert_eq!(kind, crate::state::LineKind::Growth);

        let goblin = goblin(&mut state, 2);
        gain(&mut state, goblin, &[(unarmed, xp_for(2))]);
        assert!(state.fx.is_empty());
    }

    #[test]
    fn a_blows_line_is_an_event_and_a_loaded_log_is_all_events() {
        let mut log = crate::state::MessageLog::default();
        log.push("You hit.");
        log.push_kind(
            "Your dodge skill rises to 2.",
            crate::state::LineKind::Growth,
        );
        let kinds: Vec<_> = log.recent_with_kind(2).map(|l| l.2).collect();
        assert_eq!(
            kinds,
            [
                crate::state::LineKind::Growth,
                crate::state::LineKind::Event
            ]
        );
        let saved = ron::to_string(&log).unwrap();
        let loaded: crate::state::MessageLog = ron::from_str(&saved).unwrap();
        assert!(
            loaded
                .recent_with_kind(5)
                .all(|l| l.2 == crate::state::LineKind::Event)
        );
    }

    #[test]
    fn the_data_file_loads() {
        let book = crate::content::table::<SkillBook>(&crate::testkit::data()).unwrap();
        assert!(book.core.is_some());
        assert!(book.id("Dagger").is_some());
    }

    fn spark_state(seed: u64) -> GameState {
        let mut state = crate::state::tests::bare_state_seeded(seed);
        crate::testkit::see_everything(&mut state);
        state
    }

    fn spawn(state: &mut GameState, name: &str, at: (i32, i32)) -> Entity {
        state
            .spawn(crate::spawn::Spawn::blueprint(name).at(at.0, at.1))
            .unwrap()
    }

    /// A learner facing `foes` goblins of its own blueprint: its odds against
    /// one are even, against four fourfold (the cap).
    fn facing(state: &mut GameState, foes: i32) -> Entity {
        let learner = spawn(state, "Goblin", (1, 1));
        state.give(learner, Learner);
        state.give(learner, Spark::new());
        for x in 2..2 + foes {
            spawn(state, "Goblin", (x, 1));
        }
        learner
    }

    /// Whether a spark fired, and the domain it is for; takes it off the
    /// queue, since nothing drains one in these tests.
    fn fired(state: &mut GameState) -> Option<Domain> {
        let mut fired = None;
        state.commands.retain(|command| match command {
            crate::command::Command::Spark { domain, .. } => {
                fired = Some(*domain);
                false
            }
            _ => true,
        });
        fired
    }

    /// Uses `Melee` against the player at `BASE_XP` a use until `sparks` have
    /// fired, and gives the uses between sparks. Repetition's decay is not
    /// what this meters, so familiarity starts fresh each use.
    fn gaps(state: &mut GameState, learner: Entity, sparks: usize) -> Vec<u32> {
        let melee = id(state, "Melee");
        let subject = state.player;
        let mut gaps = Vec::new();
        let mut uses = 0;
        while gaps.len() < sparks && uses < 200 {
            uses += 1;
            state.forget::<Familiarity>(learner);
            train(state, learner, &[melee], subject, BASE_XP);
            if fired(state).is_some() {
                gaps.push(uses);
                uses = 0;
            }
        }
        gaps
    }

    #[test]
    fn equal_odds_fill_a_meter_in_threshold_over_base_xp_uses() {
        let expected = SPARK_THRESHOLD / BASE_XP;
        let mut state = spark_state(1);
        let learner = facing(&mut state, 1);
        let melee = id(&state, "Melee");
        state.forget::<Familiarity>(learner);
        let mut uses = 1;
        while fired(&mut state).is_none() && uses < 100 {
            state.forget::<Familiarity>(learner);
            let player = state.player;
            train(&mut state, learner, &[melee], player, BASE_XP);
            if let Some(domain) = fired(&mut state) {
                assert_eq!(domain, Domain::Martial, "Melee is a martial skill");
                break;
            }
            uses += 1;
        }
        assert_eq!(uses, expected, "the first meter is the plain threshold");

        let gaps = gaps(&mut state, learner, 20);
        assert_eq!(gaps.len(), 20);
        let total: u32 = gaps.iter().sum();
        let mean = f64::from(total) / gaps.len() as f64;
        let expected = f64::from(expected);
        assert!(
            (mean - expected).abs() <= expected * 0.2,
            "mean {mean} uses against {expected}"
        );
    }

    #[test]
    fn four_times_the_odds_fill_it_in_a_quarter_of_the_uses() {
        let mut state = spark_state(1);
        let learner = facing(&mut state, 4);
        let gaps = gaps(&mut state, learner, 20);
        let mean = f64::from(gaps.iter().sum::<u32>()) / gaps.len() as f64;
        let expected = f64::from(SPARK_THRESHOLD) / f64::from(4 * BASE_XP);
        // The carried leftover and the whole-use rounding keep single gaps off the mean.
        assert!(
            (mean - expected).abs() <= expected * 0.3,
            "the cap is four times the charge: mean {mean} uses against {expected}"
        );
    }

    #[test]
    fn a_lesson_and_a_craft_charge_nothing() {
        let mut state = spark_state(1);
        let learner = facing(&mut state, 1);
        let melee = id(&state, "Melee");
        // A lesson, and a craft's own growth: no stakes, no charge.
        gain(&mut state, learner, &[(melee, xp_for(2))]);
        let player = state.player;
        grow(&mut state, learner, &[melee], player, BASE_XP);
        {
            let spark = state.part::<Spark>(learner).unwrap();
            assert_eq!(spark.charge, 0);
            assert!(spark.by_domain.is_empty());
        }
        assert!(fired(&mut state).is_none());
    }

    #[test]
    fn two_seeds_never_differ_by_more_than_the_band() {
        // The band's width in uses, plus one for the use a leftover rounds up.
        let band = (SPARK_THRESHOLD * 2 / 5).div_ceil(BASE_XP) + 1;
        let mut one = spark_state(1);
        let learner = facing(&mut one, 1);
        let a = gaps(&mut one, learner, 12);
        let mut two = spark_state(2);
        let learner = facing(&mut two, 1);
        let b = gaps(&mut two, learner, 12);
        for (a, b) in a.iter().zip(&b) {
            assert!(
                a.abs_diff(*b) <= band,
                "seed 1 waits {a}, seed 2 waits {b}, band {band}"
            );
        }
    }

    #[test]
    fn replaying_a_seed_gives_the_same_sparks() {
        let run = |seed: u64| {
            let mut state = spark_state(seed);
            let learner = facing(&mut state, 1);
            gaps(&mut state, learner, 12)
        };
        assert_eq!(run(7), run(7));
        assert_ne!(run(7), run(8), "a seed still decides the luck");
    }
}
