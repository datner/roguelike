//! Lore (ADR 0017): what the player knows about the creatures they meet.
//! Beast lore grows by novelty, the first sight of each kind of creature,
//! and decides how much the look cursor reveals (`inspect`); Arcana grows
//! by the first cast of each spell and reads the spells a creature knows.

use hecs::Entity;

use crate::base::resolve::{Mutate, Resolve};
use crate::entity::{
    Attuned, Bleeding, DamageTypes, Dead, Health, Item, Learner, Name, Note, Position,
    Regeneration, Sighted, SpawnSeq, Spell, SpellDamage, Timed,
};
use crate::grammar::Subject;
use crate::skill;
use crate::state::GameState;
use crate::state::Reads;
use crate::view::total_armor;

/// XP the first sight of a kind of creature teaches.
const FIRST_SIGHT_XP: u32 = 30;
/// Beast lore needed to read a creature's health, and its armor.
const HEALTH_FROM: u32 = 1;
const ARMOR_FROM: u32 = 3;

/// After the player's view is refreshed: every kind of creature in view
/// for the first time teaches Beast lore. Novelty, not stakes: it never
/// inspires a discovery.
pub(crate) fn sight(r: &mut Resolve<'_>) {
    let player = r.state().player();
    let Some(beast_lore) = r
        .state()
        .blueprints
        .skills()
        .core()
        .map(|core| core.beast_lore)
    else {
        return;
    };
    if !r
        .state()
        .entity(player)
        .is_some_and(|view| view.has::<Learner>())
    {
        return;
    }
    let mut sighted = r
        .state()
        .part::<Sighted>(player)
        .map(|s| (*s).clone())
        .unwrap_or_default();
    let mut new: Vec<String> = r
        .state()
        .select::<(hecs::Entity, &Position, &Name, &Health)>()
        .without::<&Dead>()
        .iter()
        .filter(|&(entity, pos, ..)| {
            entity != player && r.state().board.memory.visible.get(pos.x, pos.y) == Some(&true)
        })
        .map(|(_, _, name, _)| name.0.clone())
        .filter(|name| !sighted.0.contains(name))
        .collect();
    new.sort();
    new.dedup();
    if new.is_empty() {
        return;
    }
    let xp = FIRST_SIGHT_XP * u32::try_from(new.len()).unwrap_or(u32::MAX);
    sighted.0.extend(new);
    sighted.0.sort();
    r.give(player, sighted);
    skill::gain_on(r, player, &[(beast_lore, xp)], player);
}

/// XP the first cast of each spell teaches Arcana.
const FIRST_CAST_XP: u32 = 30;
/// Arcana needed to tell which spells a creature knows, and their damage.
const SPELLS_FROM: u32 = 1;
const SPELL_DAMAGE_FROM: u32 = 3;

/// After `caster` casts `spell`: the first cast of each spell (by name)
/// teaches the player Arcana. Novelty, not stakes: it never inspires.
#[cfg(test)]
pub(crate) fn first_cast(state: &mut GameState, caster: Entity, spell: Entity) {
    let Some(core) = state.blueprints.skills().core() else {
        return;
    };
    if caster != state.player()
        || !state
            .entity(caster)
            .is_some_and(|view| view.has::<Learner>())
    {
        return;
    }
    let Some(name) = state.part::<Name>(spell).map(|name| name.0.clone()) else {
        return;
    };
    let mut attuned = state
        .part::<Attuned>(caster)
        .map(|a| (*a).clone())
        .unwrap_or_default();
    if attuned.0.contains(&name) {
        return;
    }
    attuned.0.push(name);
    attuned.0.sort();
    state.give(caster, attuned);
    skill::gain(state, caster, &[(core.arcana, FIRST_CAST_XP)]);
}

/// `first_cast` through the applier's capability.
pub(crate) fn first_cast_resolve(
    r: &mut crate::base::resolve::Resolve<'_>,
    caster: Entity,
    spell: Entity,
) {
    let Some(core) = r.state().blueprints.skills().core() else {
        return;
    };
    if caster != r.state().player()
        || !r
            .state()
            .entity(caster)
            .is_some_and(|view| view.has::<Learner>())
    {
        return;
    }
    let Some(name) = r.state().part::<Name>(spell).map(|name| name.0.clone()) else {
        return;
    };
    let mut attuned = r
        .state()
        .part::<Attuned>(caster)
        .map(|a| (*a).clone())
        .unwrap_or_default();
    if attuned.0.contains(&name) {
        return;
    }
    attuned.0.push(name);
    attuned.0.sort();
    let player = r.state().player();
    r.give(caster, attuned);
    crate::skill::gain_on(r, caster, &[(core.arcana, FIRST_CAST_XP)], player);
}

/// The spells `creature` knows, as far as the player's Arcana reads them.
fn spells_known(state: &GameState, creature: Entity) -> Vec<String> {
    let level = state.blueprints.skills().core().map_or(0, |core| {
        skill::level(skill::xp(state.reads(), state.player(), core.arcana))
    });
    if level < SPELLS_FROM {
        return Vec::new();
    }
    crate::holding::attached(state.reads(), creature)
        .into_iter()
        .filter(|&thing| state.part::<Spell>(thing).is_some())
        .map(|spell| {
            let damage = state.part::<SpellDamage>(spell).map(|d| (d.min, d.max));
            match damage {
                Some((min, max)) if level >= SPELL_DAMAGE_FROM => {
                    format!("casts {} ({min}-{max})", noun(state.reads(), spell))
                }
                _ => format!("casts {}", noun(state.reads(), spell)),
            }
        })
        .collect()
}

/// The player's active effects as logical events, never as raw timer entries.
/// Duration changes move an event in time without changing its place among
/// effects that become due together.
fn effect_forecast(state: &GameState, creature: Entity) -> Vec<String> {
    let now = state.now;
    let mut events = Vec::new();
    for effect in crate::holding::attached(state.reads(), creature) {
        let Some(timed) = state.part::<Timed>(effect).map(|timed| *timed) else {
            continue;
        };
        if !timed.is_active(now) {
            continue;
        }
        let Some(name) = state.part::<Name>(effect).map(|name| name.0.clone()) else {
            continue;
        };
        let Some(order) = state.part::<SpawnSeq>(effect).map(|seq| *seq) else {
            continue;
        };
        if timed.end() > now {
            events.push((timed.end(), order, 1, format!("{name} ends")));
        }
        if state.part::<Bleeding>(effect).is_some()
            && let Some(at) = state.timers.next_for(crate::time::Timer::BleedTick(effect))
            && at <= timed.end()
        {
            events.push((at, order, 0, format!("{name} hurts")));
        }
    }
    if state.part::<Regeneration>(creature).is_some()
        && let Some(at) = state
            .timers
            .next_for(crate::time::Timer::Regenerate(creature))
        && let Some(order) = state.part::<SpawnSeq>(creature).map(|seq| *seq)
    {
        events.push((at, order, 2, "you regenerate".to_string()));
    }
    events.sort_by_key(|&(at, order, kind, _)| (at, order, kind));
    if events.is_empty() {
        return Vec::new();
    }
    let total = events.len();
    let shown = total.min(6);
    let mut lines = vec!["next on you:".to_string()];
    for (index, (at, _, _, what)) in events.into_iter().take(shown).enumerate() {
        let ticks = at.since(now);
        let turns = ticks.div_ceil(crate::cost::TICKS_PER_TURN).max(1);
        let when = if turns == 1 {
            "1 turn".to_string()
        } else {
            format!("{turns} turns")
        };
        let lead = if index == 0 { "first" } else { "then" };
        lines.push(format!("{lead}, {what} in {when}"));
    }
    if shown < total {
        lines.push(format!("and {} more", total - shown));
    }
    lines
}

/// What the look cursor shows at a tile in view: who or what is there, and
/// as much about a creature as the player's Beast lore reads.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Inspection {
    pub name: String,
    pub lines: Vec<String>,
    /// A sleeper (`sleep`): it does nothing until something wakes it.
    pub asleep: bool,
    /// What a hostile would do next (`ai::intent`); `None` for the player, an
    /// ally and an item. No lore level gates it.
    pub intent: Option<crate::Intent>,
}

/// The creature (else the top item) at `at`, if the player can see it.
pub fn inspect(state: &GameState, at: (i32, i32)) -> Option<Inspection> {
    if state.board.memory.visible.get(at.0, at.1) != Some(&true) {
        return None;
    }
    let here = |pos: &Position| (pos.x, pos.y) == at;
    let creature = state
        .select::<(hecs::Entity, &Position, &Health)>()
        .without::<&Dead>()
        .iter()
        .find(|(_, pos, _)| here(pos) && !crate::fov::hidden_in_grass(state, **pos))
        .map(|(entity, _, health)| (entity, *health));
    if let Some((creature, health)) = creature {
        let level = state.blueprints.skills().core().map_or(0, |core| {
            skill::level(skill::xp(state.reads(), state.player(), core.beast_lore))
        });
        // What its look shows needs no lore: a note says what is seen, as a thing's does
        // (docs/plans/first-hour.md: what took the one-armed man's arm).
        let mut lines: Vec<String> = state
            .part::<Note>(creature)
            .map(|note| note.0.clone())
            .into_iter()
            .collect();
        // Nothing is identified by use (bible check 2): what it does is said.
        // [Claude] draft.
        if state.part::<crate::entity::Unwatched>(creature).is_some() {
            lines.push("It does not move while you watch it.".to_string());
        }
        // You always know your own health.
        if creature == state.player() || level >= HEALTH_FROM {
            lines.push(format!("health {}/{}", health.current, health.max));
        }
        if creature != state.player() && level >= ARMOR_FROM {
            let armor = total_armor(state.reads(), creature);
            let table = state.blueprints.damage_types();
            let kinds: Vec<String> = table
                .ids()
                .filter_map(|kind| {
                    let value = armor.against(DamageTypes::single(kind));
                    (value != 0).then_some(())?;
                    Some(format!("{} {value}", table.noun(kind)?))
                })
                .collect();
            lines.push(if kinds.is_empty() {
                "no armor".to_string()
            } else {
                format!("armor: {}", kinds.join(", "))
            });
        }
        if creature != state.player() && level < HEALTH_FROM {
            lines.push("you know too little of its kind".to_string());
        }
        if creature != state.player() {
            lines.extend(spells_known(state, creature));
        }
        // Seen, not learned: what the creature is doing now needs no lore.
        if !crate::effect::openings(state.reads(), creature, state.now).is_empty() {
            lines.push("off balance".to_string());
        }
        if creature == state.player() {
            lines.extend(effect_forecast(state, creature));
        }
        return Some(Inspection {
            name: noun(state.reads(), creature),
            lines,
            asleep: state.part::<crate::entity::Dozing>(creature).is_some(),
            intent: crate::ai::intent(state, creature),
        });
    }
    let item = state
        .select::<(hecs::Entity, &Position, &Item, &crate::entity::SpawnSeq)>()
        .iter()
        .filter(|(_, pos, ..)| here(pos))
        .max_by_key(|&(_, _, _, seq)| *seq)
        .map(|(entity, ..)| entity);
    // Else something with a note to read, such as a ruin.
    let thing = item.or_else(|| {
        state
            .select::<(hecs::Entity, &Position, &Note)>()
            .iter()
            .find(|(_, pos, _)| here(pos))
            .map(|(entity, ..)| entity)
            // Else what was laid there, such as smoke.
            .or_else(|| {
                state
                    .select::<(hecs::Entity, &Position, &crate::entity::Obscures)>()
                    .iter()
                    .find(|(_, pos, _)| here(pos))
                    .map(|(entity, ..)| entity)
            })
            // Else a hazard, such as caltrops.
            .or_else(|| {
                state
                    .select::<(hecs::Entity, &Position, &crate::entity::Hazard)>()
                    .iter()
                    .find(|(_, pos, _)| here(pos))
                    .map(|(entity, ..)| entity)
            })
    })?;
    // A ruin's epitaph comes first, under its name (docs/plans/telling.md); remains below are
    // told on their own occasion, by the narrator (`remains.rs`).
    let occasion = if state.part::<crate::entity::Remains>(thing).is_some() {
        crate::telling::Occasion::Remains
    } else {
        crate::telling::Occasion::Ruin
    };
    let mut lines: Vec<String> = state
        .part::<crate::telling::Epitaph>(thing)
        .map(|epitaph| {
            crate::base::telling::epitaph::tell_on(
                &epitaph,
                crate::telling::telling(&state.blueprints),
                occasion,
                epitaph.seed,
            )
            .text()
        })
        .filter(|text| !text.is_empty())
        .into_iter()
        .collect();
    if let Some(note) = state.part::<Note>(thing) {
        lines.push(note.0.clone());
    }
    // A material says what it is (docs/plans/crafting.md).
    if let Some(material) = state.part::<crate::entity::Material>(thing) {
        let stock = state
            .part::<crate::entity::Stock>(thing)
            .map(|stock| stock.0.clone());
        lines.push(match stock {
            Some(stock) if material.0.is_empty() => stock.to_string(),
            Some(stock) => format!("{}, {}", stock, material.0.join(", ")),
            None => material.0.join(", "),
        });
    }
    // A weapon shape says what a bump with it strikes (ADR 0028).
    if let Some(shape) = state.part::<crate::entity::Strikes>(thing) {
        lines.push(match *shape {
            crate::entity::Strikes::Through => "Strikes the one behind as well.".to_string(),
            crate::entity::Strikes::Arc => "Strikes those beside the target as well.".to_string(),
            crate::entity::Strikes::Back(n) => format!("A hit knocks back {n}."),
        });
    }
    // A knife says what it spends (ADR 0029).
    if let Some(spends) = state.part::<crate::entity::Spends>(thing) {
        lines.push(format!("Into an opening: +{}%.", spends.0));
    }
    // Smoke says it hides and how long it stays (docs/plans/finds.md).
    if state.part::<crate::entity::Obscures>(thing).is_some() {
        lines.push("Nothing is seen into it or through it.".to_string());
    }
    // A hazard says it hurts (docs/plans/finds.md).
    if let Some(hazard) = state.part::<crate::entity::Hazard>(thing) {
        lines.push(if hazard.opens {
            "It hurts whoever steps on it and leaves them off balance.".to_string()
        } else {
            "It hurts whoever steps on it.".to_string()
        });
    }
    if let Some(turns) = crate::laid::turns_left(state, thing) {
        lines.push(format!("It lasts {turns} more turns."));
    }
    Some(Inspection {
        name: noun(state.reads(), thing),
        lines,
        asleep: false,
        intent: None,
    })
}

/// Where the look cursor can jump: every other creature in view, nearest
/// first (ties by row, then column), then the player's own tile.
pub fn look_targets(state: &GameState) -> Vec<(i32, i32)> {
    let Some(me) = state.part::<Position>(state.player()).map(|p| (p.x, p.y)) else {
        return Vec::new();
    };
    let mut tiles: Vec<(i32, i32)> = state
        .select::<(hecs::Entity, &Position, &Health)>()
        .without::<&Dead>()
        .iter()
        .filter(|&(entity, pos, _)| {
            entity != state.player()
                && state.board.memory.visible.get(pos.x, pos.y) == Some(&true)
                && !crate::fov::hidden_in_grass(state, *pos)
        })
        .map(|(_, pos, _)| (pos.x, pos.y))
        .collect();
    tiles.sort_by_key(|&(x, y)| (crate::ranged::distance(me, (x, y)), y, x));
    tiles.dedup();
    tiles.push(me);
    tiles
}

fn noun(reads: Reads<'_>, entity: hecs::Entity) -> String {
    let subject = Subject::of(reads, entity);
    subject.noun().trim_start_matches("the ").to_string()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::command::Command;
    use crate::entity::{Armor, Skills};
    use crate::testkit::Kit;
    use crate::testkit::bare_state;
    use crate::testkit::{see_everything, thing};

    fn lore_xp(state: &GameState) -> u32 {
        let core = state.blueprints.skills().core().unwrap();
        skill::xp(state.reads(), state.player(), core.beast_lore)
    }

    #[test]
    fn a_creature_hidden_in_grass_is_not_offered_to_look_at() {
        let mut state = crate::testkit::bare_state();
        crate::testkit::thing("goblin")
            .health(5)
            .hostile()
            .at(3, 1)
            .make(&mut state);
        crate::testkit::see_everything(&mut state);
        assert!(look_targets(&state).contains(&(3, 1)));
        state.board.terrain.set(3, 1, crate::map::Tile::Grass);
        assert!(!look_targets(&state).contains(&(3, 1)));
        assert!(inspect(&state, (3, 1)).is_none_or(|seen| seen.name != "goblin"));
    }

    #[test]
    fn the_first_sight_of_each_kind_teaches_beast_lore_once() {
        let mut state = bare_state();
        let player = state.player();
        state.give(player, Learner);
        thing("goblin").health(5).at(3, 1).make(&mut state);
        thing("goblin").health(5).at(4, 1).make(&mut state);
        state.run(Command::UpdateFov);
        assert_eq!(lore_xp(&state), FIRST_SIGHT_XP, "two goblins, one kind");
        state.run(Command::UpdateFov);
        assert_eq!(lore_xp(&state), FIRST_SIGHT_XP);
        thing("rat").health(2).at(5, 1).make(&mut state);
        state.run(Command::UpdateFov);
        assert_eq!(lore_xp(&state), 2 * FIRST_SIGHT_XP);
    }

    #[test]
    fn looking_at_a_ruin_reads_its_note() {
        let mut state = bare_state();
        thing("abandoned camp")
            .with(Note("An abandoned camp, left years ago.".into()))
            .at(3, 1)
            .make(&mut state);
        see_everything(&mut state);
        let look = inspect(&state, (3, 1)).unwrap();
        assert_eq!(look.name, "abandoned camp");
        assert_eq!(look.lines, ["An abandoned camp, left years ago."]);
    }

    #[test]
    fn looking_at_a_creature_reads_its_note_before_any_lore() {
        let mut state = bare_state();
        thing("ape")
            .health(5)
            .with(Note("It stands up.".into()))
            .at(3, 1)
            .make(&mut state);
        see_everything(&mut state);
        let look = inspect(&state, (3, 1)).unwrap();
        assert_eq!(look.name, "ape");
        assert_eq!(
            look.lines.first().map(String::as_str),
            Some("It stands up.")
        );
    }

    #[test]
    fn looking_at_the_player_forecasts_logical_effect_events_once() {
        let mut state = bare_state();
        let player = state.player();
        let blueprint = state.blueprints.id("Bleeding").unwrap();
        state.run(
            crate::verbs::ApplyEffect {
                target: player,
                blueprint,
                giver: None,
            }
            .into(),
        );
        state.run(
            crate::verbs::ModifyDuration {
                effect: crate::holding::attached(state.reads(), player)[0],
                change: crate::effect::DurationChange::AddTicks(100),
            }
            .into(),
        );
        see_everything(&mut state);
        let at = state.part::<Position>(player).unwrap();
        let look = inspect(&state, (at.x, at.y)).unwrap();
        let first = look
            .lines
            .iter()
            .position(|line| line.starts_with("first, bleeding hurts"));
        let end = look
            .lines
            .iter()
            .position(|line| line.starts_with("then, bleeding ends"));
        assert!(
            first.is_some_and(|first| end.is_some_and(|end| first < end)),
            "{:?}",
            look.lines
        );
        assert_eq!(
            look.lines
                .iter()
                .filter(|line| line.contains("bleeding hurts"))
                .count(),
            1
        );
        assert_eq!(
            look.lines
                .iter()
                .filter(|line| line.contains("bleeding ends"))
                .count(),
            1
        );
    }

    #[test]
    fn beast_lore_decides_what_a_look_reveals() {
        let mut state = bare_state();
        let goblin = thing("goblin").health(8).at(3, 1).make(&mut state);
        thing("mail")
            .with(Armor::only(crate::entity::DamageTypeId::SLASHING, 2))
            .equipped_on(goblin, 0)
            .make(&mut state);
        see_everything(&mut state);
        let look = |state: &GameState| inspect(state, (3, 1)).unwrap();
        assert_eq!(look(&state).name, "goblin");
        assert_eq!(look(&state).lines, ["you know too little of its kind"]);

        let core = state.blueprints.skills().core().unwrap();
        let mut skills = Skills::default();
        skills.set(core.beast_lore, skill::xp_for(ARMOR_FROM));
        let player = state.player();
        state.give(player, skills);
        assert_eq!(look(&state).lines, ["health 8/8", "armor: slashing 2"]);

        state.board.memory.visible.set(3, 1, false);
        assert_eq!(inspect(&state, (3, 1)), None, "only what is in view");
    }

    #[test]
    fn the_first_cast_of_a_spell_teaches_arcana_which_reads_a_casters_spells() {
        let mut state = bare_state();
        let player = state.player();
        state.give(player, Learner);
        let shaman = thing("shaman").health(9).at(3, 1).make(&mut state);
        thing("blood bolt")
            .spell(crate::entity::School::Hemomancy, 6, 2)
            .spell_damage(2, 5)
            .attached_to(shaman)
            .make(&mut state);
        let spell = thing("firebolt")
            .spell(crate::entity::School::Pyromancy, 6, 1)
            .spell_damage(1, 1)
            .attached_to(player)
            .make(&mut state);
        see_everything(&mut state);
        let core = state.blueprints.skills().core().unwrap();
        let arcana = |state: &GameState| skill::xp(state.reads(), state.player(), core.arcana);
        let lines = |state: &GameState| inspect(state, (3, 1)).unwrap().lines;
        assert!(!lines(&state).iter().any(|l| l.starts_with("casts")));

        first_cast(&mut state, player, spell);
        first_cast(&mut state, player, spell);
        assert_eq!(arcana(&state), FIRST_CAST_XP, "once per spell");

        let mut skills = Skills::default();
        skills.set(core.arcana, skill::xp_for(SPELLS_FROM));
        state.give(player, skills.clone());
        assert!(lines(&state).contains(&"casts blood bolt".to_string()));
        skills.set(core.arcana, skill::xp_for(SPELL_DAMAGE_FROM));
        state.give(player, skills);
        assert!(lines(&state).contains(&"casts blood bolt (2-5)".to_string()));
    }
}
