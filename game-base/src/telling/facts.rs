//! Facts (docs/plans/telling.md, Decisions, A fact is typed and weighed; The facts of a
//! death): what happened, gathered by code from the simulation and the ledger, each with a
//! weight saying how much it mattered. Told text may state these and nothing else.

use super::ledger::Deepest;
pub use super::record::{Band, DEEPEST, Fact, Facts, Key, SkillKind, Weighed};
use super::record::{Blow, Exchange, Landed, Ledger, Pool, Who};
use crate::base::entity::Health;
use crate::base::skill::Domain;
use crate::base::state::GameState;

/// The odds at or above which a failed attack is bad luck, in percent.
pub const GOOD_ODDS: u32 = 60;

fn share(part: i32, whole: i32) -> u32 {
    if whole <= 0 {
        return 0;
    }
    u32::try_from((part.max(0) * 100 / whole).min(100)).unwrap_or(0)
}

/// What a skill does in a fight; `None` for one that is no fighting skill.
pub fn kind_of(
    book: &crate::base::skill_book::SkillBook,
    id: crate::base::skill::SkillId,
) -> Option<SkillKind> {
    let core = book.core();
    match book.get(id)?.domain {
        Domain::Magic => Some(SkillKind::Spell),
        _ if core.is_some_and(|core| id == core.archery || id == core.thrown) => {
            Some(SkillKind::Ranged)
        }
        Domain::Martial => Some(SkillKind::Melee),
        _ => None,
    }
}

/// The best fighting skill (martial or magic), its level and kind.
fn best_skill(state: &GameState) -> Option<(String, u32, SkillKind)> {
    let book = state.blueprints.skills();
    let skills = state
        .part::<crate::base::entity::Skills>(state.player())?
        .0
        .clone();
    skills
        .into_iter()
        .filter_map(|(id, xp)| {
            let def = book.get(id)?;
            let kind = kind_of(book, id)?;
            let level = crate::base::skill_book::level(xp);
            (level > 0).then(|| (def.name.clone(), level, kind))
        })
        .max_by(|a, b| a.1.cmp(&b.1).then_with(|| b.0.cmp(&a.0)))
}

/// What camp can know of a life that ended below (docs/plans/telling.md): that they
/// went down and did not come back, what they came as, were good at and carried, how long ago,
/// and that the teller has it from others.
pub const CAMP_KNOWS: [Key; 7] = [
    Key::WentDown,
    Key::NotBack,
    Key::Origin,
    Key::Skill,
    Key::Carried,
    Key::Ago,
    Key::Hearsay,
];

/// The facts of the player's death, from the death just recorded, the ledger and the
/// world as it was when they fell. Called once, from the death itself.
pub fn of_death(state: &GameState, outnumbered: u32) -> Facts {
    let mut facts = Facts::default();
    let player = state.player();
    let ledger = state
        .part::<Ledger>(player)
        .map(|ledger| (*ledger).clone())
        .unwrap_or_default();
    let max = state.part::<Health>(player).map_or(1, |health| health.max);
    let blows: Vec<&Blow> = ledger
        .exchanges
        .iter()
        .filter_map(|exchange| match exchange {
            Exchange::Blow(blow) => Some(blow),
            Exchange::Step { .. } => None,
        })
        .collect();
    let last = blows
        .iter()
        .rev()
        .find(|blow| blow.struck == Who::You && blow.damage > 0)
        .copied();
    let killer = last.and_then(|blow| match &blow.striker {
        Who::Creature { seq, .. } => Some(*seq),
        _ => None,
    });
    let killer_health = killer
        .and_then(|seq| super::ledger::find(state.reads(), seq))
        .and_then(|entity| state.part::<Health>(entity).map(|health| *health));
    let hurt = state
        .last_hurt()
        .clone()
        .unwrap_or_else(crate::fate::Hurt::unseen);
    let (fall, bled) = (
        hurt.kind == crate::fate::HurtKind::Fall,
        hurt.kind == crate::fate::HurtKind::Bleed,
    );
    let (by, amount) = (hurt.by, hurt.amount);
    let who = last.and_then(|blow| match &blow.striker {
        Who::Creature { name, .. } => Some(name.clone()),
        _ => None,
    });
    facts.add(
        Fact::Blow {
            by,
            amount,
            who,
            fall,
            bled,
        },
        30 + share(amount, max) * 7 / 10,
    );

    let numbers = outnumbered;
    if numbers >= 1 {
        facts.add(Fact::Numbers(numbers), 30 + 20 * numbers);
    }

    let now = super::ledger::pools(state);
    if let Some(fight) = &ledger.fight {
        let spent: Vec<Pool> = fight
            .pools
            .all()
            .into_iter()
            .zip(now.all())
            .filter_map(|((pool, before), (_, after))| match (before, after) {
                (Some(before), Some(0)) if before > 0 => Some(pool),
                _ => None,
            })
            .collect();
        if !spent.is_empty() {
            let weight = 50 + 15 * u32::try_from(spent.len()).unwrap_or(0);
            facts.add(Fact::Spent(spent), weight);
        }
    }

    if state.resting() {
        facts.add(Fact::Asleep, 90);
    } else if state.death().as_ref().is_some_and(|death| death.just_woken) {
        facts.add(Fact::JustWoken, 70);
    }

    if let Some(pos) = state.part::<crate::base::entity::Position>(player) {
        let free = super::ledger::neighbours((pos.x, pos.y))
            .into_iter()
            .filter(|&tile| super::ledger::open(state, tile))
            .count();
        let free = u32::try_from(free).unwrap_or(u32::MAX);
        if free <= 1 {
            facts.add(Fact::Cornered { free }, 80 - 20 * free);
        }
    }

    let attacks: Vec<&&Blow> = blows
        .iter()
        .filter(|blow| blow.striker == Who::You && blow.odds.is_some_and(|odds| odds >= GOOD_ODDS))
        .collect();
    let recent = &attacks[attacks.len().saturating_sub(5)..];
    let missed = recent
        .iter()
        .filter(|blow| blow.landed != Landed::Hit)
        .count();
    let missed = u32::try_from(missed).unwrap_or(0);
    if missed >= 3 {
        facts.add(
            Fact::BadLuck {
                missed,
                of: u32::try_from(recent.len()).unwrap_or(0),
            },
            40 + 15 * (missed - 2),
        );
    }

    if let (Some(seq), Some(health)) = (killer, killer_health) {
        let landed: Vec<&&Blow> = blows
            .iter()
            .filter(|blow| {
                blow.striker == Who::You
                    && matches!(blow.struck, Who::Creature { seq: s, .. } if s == seq)
                    && blow.damage > 0
            })
            .collect();
        let hits = u32::try_from(landed.len()).unwrap_or(0);
        let damage: i32 = landed.iter().map(|blow| blow.damage).sum();
        if hits >= 3 && damage * 10 < health.max {
            facts.add(Fact::NoEffect { hits, damage }, 60 + 5 * hits);
        }
    }

    let skill = best_skill(state);
    if let (Some((name, _, kind)), Some(seq)) = (&skill, killer)
        && kind.reaches()
        && ledger
            .beside
            .iter()
            .any(|&(s, turns)| s == seq && turns >= 3)
    {
        facts.add(
            Fact::OutOfReach {
                skill: name.clone(),
            },
            // Under `Spent`'s 65, so `ironic`, whose blow already says how close the killer
            // stood, tells the tiredness rather than the reach again.
            60,
        );
    }

    if let Some(seq) = killer {
        let steps: Vec<(i32, i32)> = ledger
            .exchanges
            .iter()
            .filter_map(|exchange| match exchange {
                Exchange::Step { away, .. } => away
                    .iter()
                    .find(|&&(s, _, _)| s == seq)
                    .map(|&(_, before, after)| (before, after)),
                Exchange::Blow(_) => None,
            })
            .collect();
        if steps.len() >= 3
            && steps[steps.len() - 3..]
                .iter()
                .all(|&(before, after)| after > before)
        {
            facts.add(Fact::Fled, 60);
        }
    }

    if last.is_some_and(|blow| matches!(blow.striker, Who::You | Who::World)) {
        facts.add(Fact::OwnDoing, 80);
    }

    let mut deepest = false;
    if let crate::base::dive::Place::Floor { dungeon, floor, .. } = &state.place {
        let before = state
            .part::<Deepest>(player)
            .and_then(|deepest| deepest.of(dungeon));
        deepest = before.is_none_or(|before| *floor >= before);
        facts.add(
            Fact::Depth {
                dungeon: dungeon.clone(),
                floor: *floor,
                deepest,
            },
            if deepest {
                DEEPEST
            } else {
                (20 + 5 * floor).min(60)
            },
        );
    }

    if let Some((name, level, kind)) = skill.clone() {
        facts.add(Fact::Skill { name, level, kind }, 20 + 2 * level);
    }

    if let Some(fight) = &ledger.fight {
        let unspent = !fight.pools.any_spent();
        if fight.health * 2 < fight.max {
            facts.add(
                Fact::Hurt {
                    health: fight.health,
                },
                50 + (100 - share(fight.health, fight.max)) / 4,
            );
        }
        let killer_far = killer.and_then(|seq| {
            fight
                .foes
                .iter()
                .find(|&&(s, _)| s == seq)
                .map(|&(_, distance)| distance)
        });
        let ranged = skill.as_ref().is_some_and(|(_, _, kind)| kind.reaches());
        if fight.health * 2 > fight.max
            && unspent
            && fight.foes.len() <= 2
            && (!ranged || killer_far.is_some_and(|distance| distance >= 4))
        {
            facts.add(Fact::Favoured, 60);
        }
        if fight.health * 3 > fight.max * 2 && unspent {
            facts.add(Fact::Fresh, 50);
        }
        if fight.blows <= 4 || last.is_some_and(|blow| blow.damage * 2 >= max) {
            facts.add(Fact::Quick, 60);
        }
    }

    let wear = &ledger.wear;
    if wear.fights >= 3 || wear.low_turns >= 30 {
        facts.add(
            Fact::Worn {
                fights: wear.fights,
                turns: wear.low_turns,
            },
            50 + 10 * wear.fights.min(4),
        );
    }

    if !blows
        .iter()
        .any(|blow| blow.struck == Who::You && blow.damage * 3 > max)
    {
        facts.add(Fact::NoBigBlow, 50);
    }

    if killer_health.is_some_and(|health| health.current * 5 < health.max) {
        facts.add(Fact::Nearly, 70);
    }

    if ledger.stayed >= 3 {
        facts.add(
            Fact::Stayed {
                turns: ledger.stayed,
            },
            60 + 5 * ledger.stayed.min(6),
        );
    }

    if deepest
        && let (Some(arrival), crate::base::dive::Place::Floor { dungeon, floor, .. }) =
            (&wear.arrival, &state.place)
        && arrival.dungeon == *dungeon
        && arrival.floor == *floor
        && (arrival.health * 2 < arrival.max || arrival.pools.any_spent())
    {
        facts.add(Fact::Beyond, 80);
    }
    facts
}

/// One family on a floor, as `arrival` weighs it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Family {
    /// The blueprint whose traces word it.
    pub name: String,
    pub count: usize,
    /// How many of them are asleep.
    pub dozing: usize,
    /// It lives on no earlier floor of this dungeon in this phase.
    pub new: bool,
    /// The player's beast lore has sighted one of them.
    pub known: bool,
}

/// What a newcomer weighs: something new below is the most worth saying.
const NEW: u32 = 80;

/// The facts of a floor's families (docs/plans/telling.md, A floor's arrival is observed),
/// the largest family first. A family weighs its share of the floor's creatures; one awake is
/// worth more than one asleep, since the player can act on a patrol.
#[must_use]
pub fn arrival(families: &[Family]) -> Facts {
    let mut families: Vec<&Family> = families.iter().filter(|f| f.count > 0).collect();
    families.sort_by(|a, b| b.count.cmp(&a.count).then_with(|| a.name.cmp(&b.name)));
    let total: usize = families.iter().map(|f| f.count).sum();
    let share = |n: usize| {
        let whole = i32::try_from(total).unwrap_or(i32::MAX);
        share(i32::try_from(n).unwrap_or(i32::MAX), whole)
    };
    let mut facts = Facts::default();
    for f in families {
        let family = f.name.clone();
        facts.add(
            Fact::Dwellers {
                family: family.clone(),
                band: Band::of(f.count),
            },
            share(f.count),
        );
        let awake = f.count.saturating_sub(f.dozing);
        if awake > 0 {
            let band = Band::of(awake);
            let family = family.clone();
            facts.add(Fact::Roaming { family, band }, 50 + share(awake) / 2);
        }
        if f.dozing > 0 {
            let band = Band::of(f.dozing);
            let family = family.clone();
            facts.add(Fact::Sleeping { family, band }, 40 + share(f.dozing) / 2);
        }
        if f.new {
            facts.add(
                Fact::New {
                    family: family.clone(),
                },
                NEW,
            );
        }
        if !f.known {
            facts.add(Fact::Unknown { family }, 0);
        }
    }
    facts
}

/// `facts` and the ground in view (`what`, how much of it), each weighed by `GROUND`.
#[must_use]
pub fn grounded(mut facts: Facts, ground: &[(&str, usize)]) -> Facts {
    for &(what, count) in ground {
        let weight = GROUND
            .iter()
            .find(|(name, _)| *name == what)
            .map_or(0, |&(_, weight)| weight);
        facts.add(
            Fact::Ground {
                what: what.to_string(),
                band: Band::of(count),
            },
            weight,
        );
    }
    facts
}

/// What `Fact::Ground` names, and what each weighs: what someone made first, then what can
/// kill, then what is only there. An arrival words the heaviest one in view.
pub const GROUND: [(&str, u32); 6] = [
    ("barricade", 70),
    ("fire", 65),
    ("chasm", 60),
    ("water", 55),
    ("tunnel", 50),
    ("grass", 45),
];

/// The ground in the player's sight (`memory.visible`), each `what` with how much of it is
/// seen: tiles of water, chasm and grass, rubble tiles in a line of three or more (a
/// barricade), lights standing on the floor or a wall (fire), and one for a tunnel when the
/// player stands in one. Only what is seen, so a line built from it never says what is not
/// there (docs/plans/strata.md, The arrival is told from the ground).
pub fn ground(state: &GameState) -> Vec<(&'static str, usize)> {
    use crate::base::entity::{Light, Position};
    use crate::map::Tile;
    let terrain = &state.board.terrain;
    let seen = |x: i32, y: i32| state.board.memory.visible.get(x, y) == Some(&true);
    let is = |x: i32, y: i32, tile: Tile| terrain.get(x, y) == Some(&tile);
    let mut water = 0;
    let mut chasm = 0;
    let mut grass = 0;
    let mut barricade = 0;
    for y in 0..terrain.height {
        for x in 0..terrain.width {
            if !seen(x, y) {
                continue;
            }

            match terrain.get(x, y) {
                Some(Tile::DeepWater) => water += 1,
                Some(Tile::Chasm) => chasm += 1,
                Some(Tile::Grass) => grass += 1,
                Some(Tile::Rubble) => {
                    let run = |dx: i32, dy: i32| {
                        (1..3)
                            .take_while(|&step| is(x + dx * step, y + dy * step, Tile::Rubble))
                            .count()
                    };
                    let lined = [(1, 0), (0, 1), (1, 1), (1, -1)]
                        .iter()
                        .any(|&(dx, dy)| 1 + run(dx, dy) + run(-dx, -dy) >= 3);
                    barricade += usize::from(lined);
                }
                _ => {}
            }
        }
    }
    // A light with a place of its own is a fixture (or a torch let fall); a held one has none.
    let fire = state
        .select::<&Position>()
        .with::<&Light>()
        .without::<&Health>()
        .iter()
        .filter(|at| seen(at.x, at.y))
        .count();
    let tunnel = state
        .part::<Position>(state.player())
        .is_some_and(|at| in_tunnel(terrain, (at.x, at.y)));
    [
        ("barricade", barricade),
        ("fire", fire),
        ("chasm", chasm),
        ("water", water),
        ("tunnel", usize::from(tunnel)),
        ("grass", grass),
    ]
    .into_iter()
    .filter(|&(_, count)| count > 0)
    .collect()
}

/// Whether `at` is in a tunnel: it and the open tiles joined to it make a row of four, each
/// with at most two open tiles beside it (north, south, east, west).
fn in_tunnel(terrain: &crate::map::Terrain, at: (i32, i32)) -> bool {
    use crate::map::Tile;
    const ROW: usize = 4;
    let open = |(x, y): (i32, i32)| Tile::is_open(terrain.get(x, y));
    let beside = |(x, y): (i32, i32)| [(x + 1, y), (x - 1, y), (x, y + 1), (x, y - 1)];
    let narrow = |at| open(at) && beside(at).into_iter().filter(|&b| open(b)).count() <= 2;
    if !narrow(at) {
        return false;
    }
    let mut row = vec![at];
    let mut next = 0;
    while next < row.len() && row.len() < ROW {
        for b in beside(row[next]) {
            if narrow(b) && !row.contains(&b) {
                row.push(b);
            }
        }
        next += 1;
    }
    row.len() >= ROW
}
