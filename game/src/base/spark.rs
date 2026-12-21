//! What a spark brings (docs/plans/sparks.md, Decisions): a spark entry is a
//! grant and its requirements, listed per domain in `data/sparks.ron` and on
//! the `Sparks` part of creatures, items, styles and spells. A grant goes
//! through discovery's granting, so a technique or style arrives exactly as
//! a discovered one does.

use std::collections::BTreeMap;

use hecs::Entity;
use serde::{Deserialize, Serialize};

use crate::base::resolve::Resolve;

use crate::base::blueprint::BlueprintError;
use crate::base::blueprints::Blueprints;
use crate::base::discovery::{self, DiscoveryDef, Grant, Granted, Requirement};
use crate::base::entity::{Dozing, Hostile, Position, Sparks};
use crate::base::skill::{Domain, SkillId};
use crate::base::state::GameState;

/// What a spark gives, as written in RON: discovery's grants, plus a lump of
/// xp, kept apart from `Grant` so discoveries' RON stays as it is.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum SparkGrant {
    Proficiency(String),
    Style(String),
    Technique(String),
    Recipe(String),
    /// Xp into skills, by name. Never held, so it is always there to give.
    Xp(BTreeMap<String, u32>),
}

impl SparkGrant {
    /// The discovery grant this is, if it is not xp.
    fn discovery(&self) -> Option<Grant> {
        match self {
            Self::Proficiency(name) => Some(Grant::Proficiency(name.clone())),
            Self::Style(name) => Some(Grant::Style(name.clone())),
            Self::Technique(name) => Some(Grant::Technique(name.clone())),
            Self::Recipe(name) => Some(Grant::Recipe(name.clone())),
            Self::Xp(_) => None,
        }
    }
}

/// One spark entry: `(grant, requires)`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SparkEntry(pub SparkGrant, pub Vec<Requirement>);

/// `data/sparks.ron`: each domain's entries, in the order they are tried.
pub type SparkTable = BTreeMap<Domain, Vec<SparkEntry>>;

/// A spark entry after load: every name resolved.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Gift {
    requires: Vec<(SkillId, u32)>,
    phase: Option<String>,
    given: Given,
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum Given {
    /// Discovery's grant, under the name its log line says.
    Granted(String, Granted),
    Xp(Vec<(SkillId, u32)>),
}

impl Gift {
    /// A recipe this gives, for `with_crafting`'s check.
    pub(crate) fn recipe(&self) -> Option<&String> {
        match &self.given {
            Given::Granted(_, Granted::Recipe(name)) => Some(name),
            _ => None,
        }
    }

    /// The phase it must happen in, for `with_phases`' check.
    pub(crate) fn phase(&self) -> Option<&String> {
        self.phase.as_ref()
    }
}

/// `sparks.ron`.
impl crate::content::Table for SparkTable {
    const NAME: &'static str = "sparks";

    fn needs() -> Vec<std::any::TypeId> {
        vec![std::any::TypeId::of::<crate::damage_type::DamageTypeTable>()]
    }

    fn build(
        src: &dyn crate::content::Source,
        _: &crate::content::Content,
    ) -> Result<Self, BlueprintError> {
        crate::content::required(src, "sparks.ron")
    }
}

/// Resolves one entry against `blueprints` through discovery's resolution,
/// so a spark names exactly what a discovery may.
pub(crate) fn resolve(entry: &SparkEntry, blueprints: &Blueprints) -> Result<Gift, BlueprintError> {
    let SparkEntry(grant, requires) = entry;
    let name = match grant {
        SparkGrant::Proficiency(name)
        | SparkGrant::Style(name)
        | SparkGrant::Technique(name)
        | SparkGrant::Recipe(name) => name.clone(),
        SparkGrant::Xp(_) => "xp".to_string(),
    };
    let unknown = |what: &str| BlueprintError::UnknownInDiscovery {
        discovery: format!("spark {name}"),
        what: what.to_string(),
    };
    let def = DiscoveryDef {
        name: name.clone(),
        requires: requires.clone(),
        grants: grant
            .discovery()
            .unwrap_or_else(|| Grant::Recipe(String::new())),
    };
    let resolved = discovery::resolve(vec![def], blueprints)?
        .pop()
        .ok_or_else(|| unknown(&name))?;
    let given = match grant {
        SparkGrant::Xp(xp) => Given::Xp(
            xp.iter()
                .map(|(skill, &amount)| {
                    let id = blueprints
                        .skills()
                        .id(skill)
                        .ok_or_else(|| unknown(skill))?;
                    Ok((id, amount))
                })
                .collect::<Result<_, BlueprintError>>()?,
        ),
        _ => {
            // The log names a technique or style as its blueprint's noun.
            let said = match &resolved.grants {
                Granted::Blueprint { id, .. } => blueprints
                    .by_id(*id)
                    .and_then(|bp| bp.noun())
                    .map_or_else(|| name.clone(), str::to_string),
                Granted::Recipe(_) => name.clone(),
            };
            Given::Granted(said, resolved.grants)
        }
    };
    Ok(Gift {
        requires: resolved.requires,
        phase: resolved.phase,
        given,
    })
}

/// Resolves the table; every domain a use can charge (all but craft) must
/// list an `Xp` entry with no requirements, so a spark of nothing never
/// fires.
pub(crate) fn resolve_table(
    table: SparkTable,
    blueprints: &Blueprints,
) -> Result<BTreeMap<Domain, Vec<Gift>>, BlueprintError> {
    let mut resolved = BTreeMap::new();
    for (domain, entries) in table {
        let gifts = entries
            .iter()
            .map(|entry| resolve(entry, blueprints))
            .collect::<Result<Vec<_>, _>>()?;
        resolved.insert(domain, gifts);
    }
    let charging = [
        Domain::Martial,
        Domain::Defence,
        Domain::Magic,
        Domain::Lore,
        Domain::Attunement,
    ];
    for domain in charging {
        let floor = resolved.get(&domain).is_some_and(|gifts: &Vec<Gift>| {
            gifts.iter().any(|gift| {
                matches!(gift.given, Given::Xp(_))
                    && gift.requires.is_empty()
                    && gift.phase.is_none()
            })
        });
        if !floor {
            return Err(BlueprintError::UnknownInDiscovery {
                discovery: format!("sparks {domain:?}"),
                what: "an Xp entry with no requirements".into(),
            });
        }
    }
    Ok(resolved)
}

/// Applies `Command::Spark`: the first candidate whose requirements hold and
/// whose grant `learner` lacks is given. Candidates, in order: the `Sparks`
/// of the strongest-rated creature faced, then of whatever `learner` has
/// attached (its wielded item, followed style, spells), then `domain`'s
/// table. An exhausted list gives the table's first unconditional `Xp`.
pub(crate) fn bring(r: &mut Resolve<'_>, learner: Entity, domain: Domain) {
    let mut entries: Vec<SparkEntry> = Vec::new();
    let mut sources: Vec<Entity> = strongest(r.state(), learner).into_iter().collect();
    sources.extend(crate::holding::attached(r.state().reads(), learner));
    for source in sources {
        if let Some(sparks) = r.state().part::<Sparks>(source) {
            entries.extend(sparks.0.iter().cloned());
        }
    }
    let table = r
        .state()
        .blueprints
        .sparks()
        .get(&domain)
        .cloned()
        .unwrap_or_default();
    // Parts were checked at load; one that fails here is skipped.
    let candidates: Vec<Gift> = entries
        .iter()
        .filter_map(|entry| resolve(entry, &r.state().blueprints).ok())
        .chain(table.iter().cloned())
        .collect();
    let pick = candidates
        .into_iter()
        .find(|gift| meets(r.state(), learner, gift) && !holds(r.state(), learner, gift))
        .or_else(|| {
            table
                .iter()
                .find(|gift| matches!(gift.given, Given::Xp(_)) && gift.requires.is_empty())
                .cloned()
        });
    let Some(gift) = pick else {
        return;
    };
    let what = match &gift.given {
        Given::Xp(xp) => xp
            .iter()
            .filter_map(|(skill, _)| r.state().blueprints.skills().get(*skill))
            .map(|def| def.name.to_lowercase())
            .collect::<Vec<_>>()
            .join(" and "),
        Given::Granted(said, _) => said.clone(),
    };
    r.beside().log.push_kind(
        format!("Something comes clear: {what}."),
        crate::base::state::LineKind::Growth,
    );
    let player = r.state().player;
    if learner == player {
        crate::base::fx::at(r, learner, |at| crate::base::fx::Fx::Spark { at });
    }
    match gift.given {
        Given::Xp(xp) => crate::skill::gain_on(r, learner, &xp, player),
        Given::Granted(name, granted) => {
            discovery::bestow(r, learner, &name, granted);
        }
    }
}

fn meets(state: &GameState, learner: Entity, gift: &Gift) -> bool {
    gift.requires
        .iter()
        .all(|&req| discovery::met(state, learner, req))
        && gift
            .phase
            .as_ref()
            .is_none_or(|key| discovery::in_phase(state, key))
}

fn holds(state: &GameState, learner: Entity, gift: &Gift) -> bool {
    match &gift.given {
        Given::Granted(_, granted) => discovery::holds(state, learner, granted),
        Given::Xp(_) => false,
    }
}

/// The strongest-rated awake hostile `learner`'s world shows (as
/// `rating::faced` counts them); ties go to the earliest spawned.
fn strongest(state: &GameState, learner: Entity) -> Option<Entity> {
    // `select` yields in `SpawnSeq` order, so the index is the spawn order.
    let seen: Vec<(Entity, usize)> = state
        .select::<(Entity, &Position)>()
        .with::<&Hostile>()
        .without::<&Dozing>()
        .iter()
        .filter(|&(creature, pos)| {
            creature != learner && state.memory.visible.get(pos.x, pos.y) == Some(&true)
        })
        .map(|(creature, _)| creature)
        .enumerate()
        .map(|(seq, creature)| (creature, seq))
        .collect();
    seen.into_iter()
        .map(|(creature, seq)| {
            (
                crate::rating::rating(state, creature),
                std::cmp::Reverse(seq),
                creature,
            )
        })
        .max_by_key(|&(rating, seq, _)| (rating, seq))
        .map(|(_, _, creature)| creature)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::base::state::tests::bare_state_with;
    use crate::entity::{Learner, Skills, Spark};

    fn learner() -> GameState {
        let blueprints = crate::testkit::blueprints();
        let mut state = bare_state_with(blueprints);
        crate::testkit::see_everything(&mut state);
        let player = state.player;
        state.give_all(player, (Learner, Skills::default(), Spark::new()));
        state
    }

    fn spawn(state: &mut GameState, name: &str, at: (i32, i32)) -> Entity {
        state
            .spawn(crate::spawn::Spawn::blueprint(name).at(at.0, at.1))
            .unwrap()
    }

    /// The first entry of `name`'s `Sparks` part, resolved.
    fn first_of(state: &GameState, name: &str) -> Gift {
        let id = state.blueprints.id(name).unwrap();
        let bp = state.blueprints.by_id(id).unwrap();
        let entry = bp
            .components
            .iter()
            .find_map(|c| match c {
                crate::blueprint::ComponentDef::Sparks(sparks) => sparks.0.first().cloned(),
                _ => None,
            })
            .unwrap();
        resolve(&entry, &state.blueprints).unwrap()
    }

    fn skills(state: &GameState) -> Skills {
        let player = state.player;
        state.part::<Skills>(player).map(|s| (*s).clone()).unwrap()
    }

    #[test]
    fn the_strongest_creatures_entry_wins_over_the_table() {
        let mut state = learner();
        spawn(&mut state, "Rat", (3, 1));
        let goblin = spawn(&mut state, "Goblin", (2, 1));
        let player = state.player;
        assert_eq!(strongest(&state, player), Some(goblin));
        let gift = first_of(&state, "Goblin");
        assert!(!holds(&state, player, &gift));
        bring(&mut state, player, Domain::Magic);
        assert!(
            holds(&state, player, &gift),
            "the goblin's, not magic's table"
        );
    }

    #[test]
    fn a_granted_entry_is_skipped_next_time() {
        let mut state = learner();
        spawn(&mut state, "Goblin", (2, 1));
        let player = state.player;
        bring(&mut state, player, Domain::Martial);
        let attached = crate::holding::attached(state.reads(), player).len();
        let before = skills(&state);
        bring(&mut state, player, Domain::Martial);
        assert_eq!(
            crate::holding::attached(state.reads(), player).len(),
            attached,
            "the technique is not given twice"
        );
        assert_ne!(skills(&state), before, "the goblin's next entry is given");
    }

    #[test]
    fn an_exhausted_list_gives_xp() {
        let mut state = learner();
        let player = state.player;
        // Every martial entry granted or out of reach: an untrained learner
        // meets only the first, unconditional technique.
        let first = state.blueprints.sparks()[&Domain::Martial][0].clone();
        bring(&mut state, player, Domain::Martial);
        assert!(holds(&state, player, &first));
        let held = crate::holding::attached(state.reads(), player).len();
        let before = skills(&state);
        bring(&mut state, player, Domain::Martial);
        assert_eq!(crate::holding::attached(state.reads(), player).len(), held);
        assert_ne!(skills(&state), before, "xp, never a spark of nothing");
    }

    #[test]
    fn a_martial_charged_meter_tipped_by_a_cast_gives_a_martial_spark() {
        let mut state = learner();
        let player = state.player;
        let threshold = crate::skill::SPARK_THRESHOLD;
        state.give(
            player,
            Spark {
                charge: threshold - 1,
                threshold,
                by_domain: vec![(Domain::Martial, threshold - 1)],
                fired: 0,
            },
        );
        let target = crate::testkit::thing("dummy").at(2, 1).make(&mut state);
        let magic = state.blueprints.skills().id("Magic").unwrap();
        crate::skill::train(&mut state, player, &[magic], target, crate::skill::BASE_XP);
        let mut fired = None;
        state.commands.retain(|command| match command {
            crate::base::command::Command::Spark { domain, .. } => {
                fired = Some(*domain);
                false
            }
            _ => true,
        });
        assert_eq!(fired, Some(Domain::Martial));
        let first = state.blueprints.sparks()[&Domain::Martial][0].clone();
        bring(&mut state, player, Domain::Martial);
        assert!(holds(&state, player, &first), "martial's first entry");
    }

    /// The tests drive the real command, as play does.
    fn bring(state: &mut GameState, learner: Entity, domain: Domain) {
        state.run(crate::base::command::Command::Spark { learner, domain });
    }
}
