use hecs::Entity;

use super::{Gait, Plan, chebyshev, plan};
use crate::entity::{Dead, Health, Hostile, Position, SpawnSeq, Summoned};
use crate::grammar::Subject;
use crate::spell;
use crate::state::GameState;
use crate::state::Reads;
use crate::technique;

/// What a hostile would do next, as the facts a frontend words. A forecast
/// (ADR 0030): `decide`'s answer read early, never stored.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IntentKind {
    Asleep,
    /// No enemy perceived, none remembered, no route.
    Unaware,
    /// Walking its route.
    OnRound,
    /// Walking back to the ground it holds, its foe being beyond it.
    Returning,
    /// Heading for where it last saw an enemy.
    Searching,
    Closing,
    /// Walking to look at a light it cannot make out.
    Looking,
    /// Keeping from a light it cannot make out.
    Shunning,
    /// Backing off because it is shaken.
    Fleeing,
    /// Running for its kin to rouse them.
    Rallying,
    /// Backing off to keep its range.
    BackingOff,
    /// Stepping to where a boulder covers it from its enemy.
    TakingCover,
    /// Stepping into a closed door: it opens it, which costs more than a step.
    OpensDoor,
    /// A bump on an adjacent enemy.
    Strikes,
    /// Performing a technique; `Intent::name` is its name.
    Technique,
    /// Casting a spell; `Intent::name` is its name.
    Spell,
    /// Drawing its launcher before it looses: the shot would fly `tiles` now,
    /// and is aimed again when it looses.
    Drawing,
    /// Holding still for a telegraphed technique (`name`).
    WindingUp,
    /// An `Unwatched` creature holding still because the player sees it.
    Watched,
    Waiting,
}

/// A hostile's forecast action. `target` is the enemy a strike, technique or
/// spell is aimed at ("you" for the player), `name` the technique's or
/// spell's, `tiles` the ground a shot, spell or technique would strike
/// (empty for a bump or a move).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Intent {
    pub kind: IntentKind,
    pub target: Option<Subject>,
    pub name: Option<String>,
    /// For a technique, the phrase the log performs it with, conjugated for
    /// the hostile: "shoves", "lunges at" (its `Verb`).
    pub verb: Option<String>,
    pub tiles: Vec<(i32, i32)>,
    /// A step that leaves a foe's reach: it gives that foe a free blow
    /// (docs/plans/opportunity.md).
    pub provokes: bool,
}

/// A hostile in the player's view with its forecast.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Sighted {
    pub who: Subject,
    pub at: (i32, i32),
    pub intent: Intent,
}

/// What hostile `actor` would do if it acted now, with the world as it
/// stands: `decide`'s plan read early. `None` for anything not hostile
/// (summons and allies show none). Reads only; the spell stream is cloned for
/// placement as `spell_at` does.
pub(crate) fn intent(state: &GameState, actor: Entity) -> Option<Intent> {
    let world = &state.world;
    if !state.part::<Hostile>(actor).is_some() {
        return None;
    }
    let plain = |kind| Intent {
        kind,
        target: None,
        name: None,
        verb: None,
        tiles: Vec::new(),
        provokes: false,
    };
    Some(match plan(state, actor) {
        Plan::Inert => return None,
        Plan::Asleep => plain(IntentKind::Asleep),
        Plan::Open(_) => plain(IntentKind::OpensDoor),
        Plan::Unaware => plain(IntentKind::Unaware),
        Plan::Watched => plain(IntentKind::Watched),
        Plan::Wait | Plan::Step(Gait::Follow, _) => plain(IntentKind::Waiting),
        Plan::Step(gait, dir) => Intent {
            provokes: state.part::<Position>(actor).is_some_and(|at| {
                let (dx, dy) = dir.delta();
                crate::command::walks_to(state, actor, (at.x + dx, at.y + dy))
                    && crate::opportunity::step_provokes(state, actor, dir)
            }),
            ..plain(match gait {
                Gait::Flee => IntentKind::Fleeing,
                Gait::Rally => IntentKind::Rallying,
                Gait::Back => IntentKind::BackingOff,
                Gait::Cover => IntentKind::TakingCover,
                Gait::Close => IntentKind::Closing,
                Gait::Search => IntentKind::Searching,
                Gait::Round => IntentKind::OnRound,
                Gait::Home => IntentKind::Returning,
                Gait::Follow => IntentKind::Waiting,
                Gait::Look => IntentKind::Looking,
                Gait::Shun => IntentKind::Shunning,
            })
        },
        Plan::Winding(telegraph) => Intent {
            name: state
                .part::<crate::entity::Telegraph>(telegraph)
                .map(|telegraph| technique::name(Reads::of(world), telegraph.technique)),
            ..plain(IntentKind::WindingUp)
        },
        Plan::Bump(_, foe) => Intent {
            target: Some(Subject::of(Reads::of(world), foe)),
            ..plain(IntentKind::Strikes)
        },
        Plan::Cast { spell, at, foe } => Intent {
            target: Some(Subject::of(Reads::of(world), foe)),
            name: Some(spell::name(Reads::of(world), spell)),
            tiles: spell_tiles(state, actor, spell, at),
            ..plain(IntentKind::Spell)
        },
        Plan::Perform { technique, at, foe } => Intent {
            target: Some(Subject::of(Reads::of(world), foe)),
            name: Some(technique::name(Reads::of(world), technique)),
            verb: technique_verb(Reads::of(world), actor, technique),
            tiles: technique_tiles(state, actor, technique, at),
            ..plain(IntentKind::Technique)
        },
        Plan::Draw { technique, at, foe } => Intent {
            target: Some(Subject::of(Reads::of(world), foe)),
            tiles: technique_tiles(state, actor, technique, at),
            ..plain(IntentKind::Drawing)
        },
    })
}

/// The ground `technique` performed at `at` would mark: a shot's line.
fn technique_tiles(
    state: &GameState,
    actor: Entity,
    technique: Entity,
    at: (i32, i32),
) -> Vec<(i32, i32)> {
    technique::ready(state, actor, technique)
        .ok()
        .and_then(|ready| {
            let footprint = technique::footprint(state, actor, &ready, at).ok()?;
            Some(technique::marked(state, actor, &ready, &footprint, at))
        })
        .unwrap_or_default()
}

/// How the log words `technique` performed by `actor`: its `Verb` conjugated.
fn technique_verb(reads: Reads<'_>, actor: Entity, technique: Entity) -> Option<String> {
    let verb = reads.part::<crate::entity::Verb>(technique)?;
    let word = Subject::of(reads, actor).verb(&verb.word);
    Some(if verb.at { format!("{word} at") } else { word })
}

/// The ground `spell` cast at `at` would cover: a bolt's flight, an area's
/// tiles, else where it lands.
fn spell_tiles(state: &GameState, actor: Entity, spell: Entity, at: (i32, i32)) -> Vec<(i32, i32)> {
    let Ok(ready) = spell::ready_cast(state, actor, spell) else {
        return Vec::new();
    };
    let mut rng = state.rngs.spell.clone();
    let Some(footprint) = spell::footprint(state, actor, &ready, at, &mut rng) else {
        return Vec::new();
    };
    let mut tiles = footprint.path;
    for tile in footprint.area {
        if !tiles.contains(&tile) {
            tiles.push(tile);
        }
    }
    if tiles.is_empty() {
        tiles.push(footprint.landing);
    }
    tiles
}

/// The intents of the hostiles the player sees (drawn as the render draws
/// them: in view, not hidden in grass), nearest first, ties by `SpawnSeq`.
/// Summons and allies show none.
pub fn intents(state: &GameState) -> Vec<Sighted> {
    sighted(state)
        .into_iter()
        .map(|(_, sighted)| sighted)
        .collect()
}

/// `intents` with the creature each belongs to.
pub(crate) fn sighted(state: &GameState) -> Vec<(Entity, Sighted)> {
    let world = &state.world;
    let Some(player) = state.part::<Position>(state.player).map(|p| *p) else {
        return Vec::new();
    };
    let mut seen: Vec<(i32, SpawnSeq, Entity, Position)> = state
        .select::<(Entity, &Position, &SpawnSeq)>()
        .with::<(&Hostile, &Health)>()
        .without::<&Dead>()
        .without::<&Summoned>()
        .iter()
        .filter(|&(_, pos, _)| {
            state.memory.visible.get(pos.x, pos.y) == Some(&true)
                && !crate::fov::hidden_in_grass(state, *pos)
        })
        .map(|(entity, pos, seq)| (chebyshev(player, *pos), *seq, entity, *pos))
        .collect();
    seen.sort_by_key(|&(distance, seq, ..)| (distance, seq));
    seen.into_iter()
        .filter_map(|(_, _, entity, pos)| {
            let sighted = Sighted {
                who: Subject::of(Reads::of(world), entity),
                at: (pos.x, pos.y),
                intent: intent(state, entity)?,
            };
            Some((entity, sighted))
        })
        .collect()
}
