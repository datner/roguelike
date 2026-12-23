//! Discovery (ADR 0018): combinations of skills that, once reached, inspire
//! the learner with something new. Listed in `data/discoveries.ron`; checked
//! only after a use with stakes, so a lesson never inspires.

use hecs::Entity;
use serde::{Deserialize, Serialize};

use crate::base::blueprint::{BlueprintError, BlueprintId};
use crate::base::blueprints::{Blueprints, ComponentDef};
use crate::base::entity::{Discovered, Proficiency, Revealed};
use crate::base::grammar::Subject;
use crate::base::resolve::{Mutate, Resolve};
use crate::base::skill_book::{self as skill, SkillId};
use crate::base::spawn::Spawn;
use crate::base::state::{GameState, LineKind};
use crate::holding;

pub use crate::base::skill::Requirement;

/// What a discovery gives, as written in RON.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum Grant {
    /// A proficiency: this blueprint, attached to the learner.
    Proficiency(String),
    /// A style (ADR 0019): this blueprint, known but not yet followed.
    Style(String),
    /// A technique (ADR 0024): this blueprint, attached to the learner.
    Technique(String),
    /// A recipe (docs/plans/crafting.md), by name: known from then on.
    Recipe(String),
}

/// One entry of `data/discoveries.ron`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DiscoveryDef {
    pub name: String,
    pub requires: Vec<Requirement>,
    pub grants: Grant,
}

/// A discovery after load: every name resolved.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Discovery {
    pub name: String,
    pub requires: Vec<(SkillId, u32)>,
    /// The phase it must happen in, by key, if any.
    pub phase: Option<String>,
    pub grants: Granted,
}

/// What a discovery gives, resolved.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Granted {
    /// A style, carried until followed; else a proficiency or a technique,
    /// attached.
    Blueprint { id: BlueprintId, carried: bool },
    /// A recipe by name; `Blueprints::with_crafting` checks it exists.
    Recipe(String),
}

/// `discoveries.ron`: a list of `DiscoveryDef`s.
#[derive(Debug, Clone)]
pub(crate) struct DiscoveryDefs(pub(crate) Vec<DiscoveryDef>);

impl crate::content::Table for DiscoveryDefs {
    const NAME: &'static str = "discoveries";

    fn needs() -> Vec<std::any::TypeId> {
        vec![std::any::TypeId::of::<crate::damage_type::DamageTypeTable>()]
    }

    fn build(
        src: &dyn crate::content::Source,
        _: &crate::content::Content,
    ) -> Result<Self, BlueprintError> {
        crate::content::required(src, "discoveries.ron").map(Self)
    }
}

/// What skill combinations inspire (`data/discoveries.ron`, ADR 0018), in
/// list order; empty for content without them.
pub(crate) fn discoveries(blueprints: &Blueprints) -> &[Discovery] {
    blueprints
        .table::<Vec<Discovery>>()
        .map_or(&[], Vec::as_slice)
}

/// The assembly's load step for discoveries: resolved against the core,
/// each phase one there is, then kept in `blueprints`' tables.
pub(crate) fn check(
    blueprints: &mut Blueprints,
    content: &crate::content::Content,
) -> Result<(), BlueprintError> {
    let defs = content.require::<DiscoveryDefs>()?.0.clone();
    *blueprints = with_discoveries(std::mem::take(blueprints), defs)?;
    let phases = crate::base::phase::list(blueprints);
    for discovery in discoveries(blueprints) {
        if let Some(key) = discovery
            .phase
            .as_ref()
            .filter(|key| !phases.iter().any(|phase| &phase.key == *key))
        {
            return Err(BlueprintError::BadPhases(format!(
                "discovery {:?} needs no phase {key:?}",
                discovery.name
            )));
        }
    }
    Ok(())
}

/// `blueprints` with `defs` as their discoveries, every name checked.
pub fn with_discoveries(
    mut blueprints: Blueprints,
    defs: Vec<DiscoveryDef>,
) -> Result<Blueprints, BlueprintError> {
    let resolved = resolve(defs, &blueprints)?;
    blueprints.insert_table(resolved);
    Ok(blueprints)
}

/// Resolves `defs` against `blueprints`: every skill and blueprint named
/// must exist, and the blueprint granted must be a proficiency, a style or a
/// technique, as the grant says.
pub(crate) fn resolve(
    defs: Vec<DiscoveryDef>,
    blueprints: &Blueprints,
) -> Result<Vec<Discovery>, BlueprintError> {
    defs.into_iter()
        .map(|def| {
            let unknown = |what: String| BlueprintError::UnknownInDiscovery {
                discovery: def.name.clone(),
                what,
            };
            let requires = def
                .requires
                .iter()
                .filter_map(|req| match req {
                    Requirement::Skill(name, level) => Some((name, *level)),
                    Requirement::Phase(_) => None,
                })
                .map(|(name, level)| {
                    let id = blueprints
                        .skills()
                        .id(name)
                        .ok_or_else(|| unknown(name.clone()))?;
                    Ok((id, level))
                })
                .collect::<Result<_, BlueprintError>>()?;
            // Phases load after discoveries; `Blueprints::with_phases` checks it.
            let phase = def.requires.iter().find_map(|req| match req {
                Requirement::Phase(key) => Some(key.clone()),
                Requirement::Skill(..) => None,
            });
            let (granted, carried) = match &def.grants {
                Grant::Proficiency(name) | Grant::Technique(name) => (name, false),
                Grant::Style(name) => (name, true),
                // Recipes load after discoveries; `with_crafting` checks it.
                Grant::Recipe(name) => {
                    return Ok(Discovery {
                        name: def.name.clone(),
                        requires,
                        phase,
                        grants: Granted::Recipe(name.clone()),
                    });
                }
            };
            let fits = |bp: &crate::base::blueprints::ResolvedBlueprint| match def.grants {
                Grant::Proficiency(_) => bp.components.contains(&ComponentDef::Proficiency),
                Grant::Style(_) => bp.style.is_some(),
                Grant::Technique(_) => bp.technique.is_some(),
                Grant::Recipe(_) => false,
            };
            let id = blueprints
                .id(granted)
                .filter(|&id| blueprints.by_id(id).is_some_and(fits))
                .ok_or_else(|| unknown(granted.clone()))?;
            if blueprints.by_id(id).is_some_and(|bp| bp.is_ability()) {
                return Err(BlueprintError::AbilityHandedOut {
                    by: format!("discovery {:?}", def.name),
                    ability: granted.clone(),
                });
            }
            Ok(Discovery {
                name: def.name,
                requires,
                phase,
                grants: Granted::Blueprint { id, carried },
            })
        })
        .collect()
}

pub(crate) fn met(state: &GameState, learner: Entity, (skill, level): (SkillId, u32)) -> bool {
    skill::level(skill::xp(state.reads(), learner, skill)) >= level
}

/// Whether the player is on a dive in the phase `key`.
pub(crate) fn in_phase(state: &GameState, key: &str) -> bool {
    crate::base::phase::on_dive(state).is_some_and(|phase| phase.key == key)
}

pub(crate) fn made(state: &GameState, learner: Entity) -> Vec<String> {
    state
        .part::<Discovered>(learner)
        .map(|discovered| discovered.0.clone())
        .unwrap_or_default()
}

/// A moment of inspiration: every discovery `learner` has newly met the
/// requirements of, in file order, is made: a proficiency or a technique is
/// attached, a style becomes known. Called only from `skill::train`, after a use with
/// stakes.
#[cfg(test)]
pub(crate) fn inspire(state: &mut GameState, learner: Entity) {
    let mut discovered = made(state, learner);
    let new: Vec<(String, Granted)> = crate::base::discovery::discoveries(&state.blueprints)
        .iter()
        .filter(|d| !discovered.contains(&d.name))
        .filter(|d| d.requires.iter().all(|&req| met(state, learner, req)))
        .filter(|d| d.phase.as_ref().is_none_or(|key| in_phase(state, key)))
        .map(|d| (d.name.clone(), d.grants.clone()))
        .collect();
    for (name, granted) in new {
        // Held already (a technique from a manual, a style from an origin)
        // still counts as made.
        if !holds(state, learner, &granted) {
            bestow(&mut Resolve::new(state), learner, &name, granted);
        }
        discovered.push(name);
    }
    discovered.sort();
    state.give(learner, Discovered(discovered));
}

/// Whether `learner` already has what `granted` gives: a technique known by
/// its noun, a style known, a proficiency attached, a recipe known.
pub(crate) fn holds(state: &GameState, learner: Entity, granted: &Granted) -> bool {
    let grants = match granted {
        Granted::Blueprint { id, .. } => *id,
        Granted::Recipe(recipe) => {
            return state
                .part::<crate::base::entity::Recipes>(learner)
                .is_some_and(|known| known.0.iter().any(|name| name == recipe));
        }
    };
    let noun = state.blueprints.by_id(grants).and_then(|bp| bp.noun());
    if noun.is_some_and(|noun| crate::base::technique::knows(state.reads(), learner, noun)) {
        return true;
    }
    let made = |thing: Entity| {
        state
            .part::<crate::base::entity::Made>(thing)
            .is_some_and(|made| state.blueprints.id(&made.0) == Some(grants))
    };
    crate::base::style::known(state.reads(), learner)
        .into_iter()
        .chain(holding::attached(state.reads(), learner))
        .any(made)
}

/// `inspire` through an applier's mutation capability.
pub(crate) fn inspire_resolve(r: &mut Resolve<'_>, learner: Entity) {
    let mut discovered = made(r.state(), learner);
    let new: Vec<(String, Granted)> = crate::base::discovery::discoveries(&r.state().blueprints)
        .iter()
        .filter(|d| !discovered.contains(&d.name))
        .filter(|d| d.requires.iter().all(|&req| met(r.state(), learner, req)))
        .filter(|d| d.phase.as_ref().is_none_or(|key| in_phase(r.state(), key)))
        .map(|d| (d.name.clone(), d.grants.clone()))
        .collect();
    for (name, granted) in new {
        // Held already (a technique from a manual, a style from an origin)
        // still counts as made.
        if !holds(r.state(), learner, &granted) {
            bestow_resolve(r, learner, &name, granted);
        }
        discovered.push(name);
    }
    discovered.sort();
    r.give(learner, Discovered(discovered));
}

fn fire_resolve(r: &mut Resolve<'_>, trigger: crate::base::hint::Trigger) {
    let fresh = crate::base::hint::fresh(r.state(), trigger);
    let beside = r.beside();
    crate::base::hint::keep(beside.log, beside.kept, fresh);
}

/// `bestow` through an applier's mutation capability.
pub(crate) fn bestow_resolve(r: &mut Resolve<'_>, learner: Entity, name: &str, granted: Granted) {
    let (grants, carried) = match granted {
        Granted::Blueprint { id, carried } => (id, carried),
        Granted::Recipe(recipe) => {
            crate::base::craft::learn_resolve(r, learner, &recipe);
            let message = Subject::of(r.reads(), learner).sentence("discover", name);
            r.beside()
                .log
                .push_kind(format!("Inspiration. {message}"), LineKind::Growth);
            if learner == r.state().player() {
                fire_resolve(r, crate::base::hint::Trigger::Discovery);
            }
            return;
        }
    };
    let spawn = Spawn::id(grants);
    let spawn = if carried {
        spawn.carried_by(learner)
    } else {
        spawn.attached_to(learner)
    };
    let Ok(made) = r.spawn(spawn) else {
        return;
    };
    let message = Subject::of(r.reads(), learner).sentence("discover", name);
    r.beside()
        .log
        .push_kind(format!("Inspiration. {message}"), LineKind::Growth);
    if learner == r.state().player() {
        fire_resolve(r, crate::base::hint::Trigger::Discovery);
        if r.reads()
            .entity(made)
            .is_some_and(|view| view.satisfies::<&Proficiency>())
        {
            fire_resolve(r, crate::base::hint::Trigger::Proficiency);
        }
    }
}

/// Gives `learner` what `granted` names, under `name` in the log: a recipe
/// known, a style carried, a proficiency or technique attached. The one
/// granting discoveries and sparks share.
pub(crate) fn bestow(r: &mut Resolve<'_>, learner: Entity, name: &str, granted: Granted) {
    let player = r.state().player();
    let (grants, carried) = match granted {
        Granted::Blueprint { id, carried } => (id, carried),
        Granted::Recipe(recipe) => {
            crate::base::craft::learn(r, learner, &recipe);
            let message = Subject::of(r.state().reads(), learner).sentence("discover", name);
            r.beside()
                .log
                .push_kind(format!("Inspiration. {message}"), LineKind::Growth);
            if learner == player {
                crate::base::hint::fire_in(r, crate::base::hint::Trigger::Discovery);
            }
            return;
        }
    };
    let spawn = Spawn::id(grants);
    let spawn = if carried {
        spawn.carried_by(learner)
    } else {
        spawn.attached_to(learner)
    };
    let Ok(made) = r.spawn(spawn) else {
        return;
    };
    let message = Subject::of(r.state().reads(), learner).sentence("discover", name);
    r.beside()
        .log
        .push_kind(format!("Inspiration. {message}"), LineKind::Growth);
    if learner == player {
        crate::base::hint::fire_in(r, crate::base::hint::Trigger::Discovery);
        if r.state()
            .reads()
            .entity(made)
            .is_some_and(|view| view.satisfies::<&crate::base::entity::Proficiency>())
        {
            crate::base::hint::fire_in(r, crate::base::hint::Trigger::Proficiency);
        }
    }
}

/// A half-formed idea, for the journal: a discovery not yet made with at
/// least half its requirements met, or one read of in a predecessor's
/// journal (docs/plans/legacy.md). Only the met requirements are named,
/// unless it was read of.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IdeaView {
    pub name: String,
    /// Skill and level, for each requirement already met.
    pub met: Vec<(String, u32)>,
    /// How many requirements are still unmet.
    pub unmet: usize,
    /// The unmet ones by skill and level, when it was read of; else empty.
    pub missing: Vec<(String, u32)>,
    /// The phase it must happen in, by name ("the embers"), and whether the
    /// player is on a dive in it now: where to go is always said.
    pub phase: Option<(String, bool)>,
    /// What is still missing, in the character's own words
    /// (`data/thoughts.ron`): the first unmet skill requirement's, or the
    /// invention's for a style near one; none when read of. Bare words: the
    /// frontend puts them in quotes, as what a person says.
    pub thought: Option<String>,
}

/// The player's half-formed ideas, in file order, then what their followed
/// styles are close to inventing.
pub fn ideas(state: &GameState) -> Vec<IdeaView> {
    let player = state.player();
    let discovered = made(state, player);
    let revealed = state
        .part::<Revealed>(player)
        .map(|r| r.0.clone())
        .unwrap_or_default();
    let book = state.blueprints.skills();
    let thoughts = crate::base::thought::thoughts(&state.blueprints);
    let named = |reqs: Vec<&(SkillId, u32)>| -> Vec<(String, u32)> {
        reqs.into_iter()
            .filter_map(|&(id, level)| Some((book.get(id)?.name.clone(), level)))
            .collect()
    };
    crate::base::discovery::discoveries(&state.blueprints)
        .iter()
        .filter(|d| !discovered.contains(&d.name))
        .filter_map(|d| {
            let (met, missing): (Vec<_>, Vec<_>) =
                d.requires.iter().partition(|&&req| met(state, player, req));
            let phase = d.phase.as_ref().map(|key| {
                let name = crate::base::phase::list(&state.blueprints)
                    .iter()
                    .find(|phase| &phase.key == key)
                    .map_or_else(|| key.clone(), |phase| phase.name.clone());
                (name, in_phase(state, key))
            });
            let away = usize::from(phase.as_ref().is_some_and(|&(_, here)| !here));
            let (met, unmet) = (named(met), missing.len() + away);
            let read_of = revealed.contains(&d.name);
            // The first unmet skill requirement's, in `requires` order;
            // none once its needs are named.
            let thought = missing
                .first()
                .filter(|_| !read_of)
                .and_then(|&&(skill, _)| thoughts.of_requirement(&d.name, skill))
                .map(str::to_string);
            (read_of || (!met.is_empty() && met.len() >= unmet)).then(|| IdeaView {
                name: d.name.clone(),
                met,
                unmet,
                missing: if read_of { named(missing) } else { Vec::new() },
                phase,
                thought,
            })
        })
        // A followed style close to inventing something (ADR 0024).
        .chain(
            crate::base::style::near_inventions(state, player)
                .into_iter()
                .filter_map(|(style, level, technique, noun)| {
                    Some(IdeaView {
                        name: noun,
                        met: vec![(book.get(style)?.name.clone(), level)],
                        unmet: 1,
                        missing: Vec::new(),
                        phase: None,
                        thought: thoughts.of_invention(technique).map(str::to_string),
                    })
                }),
        )
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::combat;
    use crate::entity::{Footwork, Learner, Skills};
    use crate::testkit::Kit;
    use crate::testkit::bare_state_with;
    use crate::testkit::{last_log, thing};

    fn data() -> Blueprints {
        crate::testkit::blueprints()
    }

    /// The player as a learner at these levels.
    fn learner(levels: &[(&str, u32)]) -> GameState {
        let mut state = bare_state_with(data());
        let player = state.player();
        let mut skills = Skills::default();
        for &(name, level) in levels {
            let id = state.blueprints.skills().id(name).unwrap();
            skills.set(id, skill::xp_for(level));
        }
        state.give_all(player, (Learner, skills));
        state
    }

    /// One training use with stakes, of a skill unrelated to any discovery.
    fn train_once(state: &mut GameState) {
        let melee = state.blueprints.skills().id("Melee").unwrap();
        let goblin = thing("goblin").hostile().make(state);

        let player = state.player();
        skill::train(state, player, &[melee], goblin, 1);
    }

    #[test]
    fn reaching_the_requirements_inspires_once_and_attaches_the_proficiency() {
        let mut state = learner(&[("Dodge", 4), ("Poise", 1)]);
        train_once(&mut state);
        assert!(crate::discovery::proficiencies(&state).is_empty());

        let mut state = learner(&[("Dodge", 4), ("Poise", 2)]);
        train_once(&mut state);
        assert_eq!(last_log(&state), "Inspiration. You discover Footwork.");
        let names = |state: &GameState| -> Vec<String> {
            crate::discovery::proficiencies(state)
                .into_iter()
                .map(|p| p.name)
                .collect()
        };
        assert_eq!(names(&state), ["footwork"]);
        let held = crate::discovery::proficiencies(&state);
        assert_eq!(held[0].facts.len(), 1);
        assert!(
            held[0].facts[0].starts_with("perfect dodge chance +"),
            "{:?}",
            held[0].facts
        );
        train_once(&mut state);
        assert_eq!(names(&state), ["footwork"], "made once");
    }

    #[test]
    fn an_armor_proficiency_states_its_armor_as_a_fact() {
        let mut state = learner(&[]);
        let player = state.player();
        let id = state.blueprints.id("EmberHardened").unwrap();
        let held = state.spawn(Spawn::id(id).carried_by(player)).unwrap();
        let facts = crate::view::facts(&state, held);
        assert!(
            facts.iter().any(|line| line.starts_with("armor: fire ")),
            "{facts:?}"
        );
    }

    #[test]
    fn archery_and_unarmed_inspire_bow_dancing() {
        let mut state = learner(&[("Archery", 3), ("Unarmed", 2)]);
        train_once(&mut state);
        assert_eq!(last_log(&state), "Inspiration. You discover Bow dancing.");
        let player = state.player();
        assert!(
            crate::style::known(state.reads(), player)
                .into_iter()
                .any(|style| state
                    .reads()
                    .part::<crate::entity::Name>(style)
                    .unwrap()
                    .0
                    .clone()
                    == "bow dancing")
        );
    }

    #[test]
    fn a_style_already_held_is_not_made_again() {
        let mut state = learner(&[("Archery", 3), ("Unarmed", 2)]);
        let player = state.player();
        let id = state.blueprints.id("BowDancing").unwrap();
        state.spawn(Spawn::id(id).carried_by(player)).unwrap();
        let before = state.log.len();
        train_once(&mut state);
        let styles = crate::style::known(state.reads(), player);
        assert_eq!(styles.len(), 1, "one style, not two");
        assert!(made(&state, player).contains(&"Bow dancing".to_string()));
        assert!(
            state.log.len() == before || !last_log(&state).starts_with("Inspiration"),
            "no inspiration for a style already held"
        );
    }

    #[test]
    fn footwork_helps_only_its_holder_dodge() {
        let mut state = learner(&[("Dodge", 4), ("Poise", 2)]);
        train_once(&mut state);
        let player = state.player();
        let goblin = thing("goblin")
            .melee(1, 1)
            .hostile()
            .at(2, 1)
            .make(&mut state);
        state.give(player, crate::entity::Melee { min: 1, max: 1 });
        let strike = |state: &GameState, who| {
            combat::strike(state.reads(), state.blueprints.skills(), who).unwrap()
        };
        let defending = combat::odds(&state, &strike(&state, goblin), goblin, player);
        assert_eq!(
            defending.perfect_bp,
            2 * 100 + Footwork { perfect_bp: 500 }.perfect_bp
        );
        let attacking = combat::odds(&state, &strike(&state, player), player, goblin);
        assert_eq!(attacking.perfect_bp, 0);
    }

    #[test]
    fn the_journal_shows_ideas_half_met_naming_only_what_is_met() {
        let state = learner(&[("Poise", 2)]);
        let dodge = state.blueprints.skills().id("Dodge").unwrap();
        assert_eq!(
            ideas(&state),
            [IdeaView {
                name: "Footwork".into(),
                met: vec![("Poise".into(), 2)],
                unmet: 1,
                missing: Vec::new(),
                phase: None,
                thought: crate::base::thought::thoughts(&state.blueprints)
                    .of_requirement("Footwork", dodge)
                    .map(str::to_string),
            }]
        );
        // In no discovery at all.
        assert!(ideas(&learner(&[("Thrown", 9)])).is_empty());
    }

    #[test]
    fn a_discovery_read_of_is_listed_with_all_it_needs_before_any_is_met() {
        let mut state = learner(&[]);
        let player = state.player();
        state.give(player, Revealed(vec!["Footwork".into()]));
        let idea = ideas(&state)
            .into_iter()
            .find(|i| i.name == "Footwork")
            .unwrap();
        assert!(idea.met.is_empty());
        assert_eq!(idea.unmet, idea.missing.len());
        assert_eq!(
            idea.missing,
            [("Dodge".to_string(), 4), ("Poise".to_string(), 2)]
        );
        assert_eq!(idea.thought, None, "its needs are named");
    }

    /// The thought shown is the file's, for the first unmet skill
    /// requirement in `requires` order, for every discovery that shows.
    #[test]
    fn an_ideas_thought_is_the_files_for_its_first_unmet_requirement() {
        let written =
            crate::testkit::table::<crate::thought::ThoughtsDef>(&crate::testkit::data()).unwrap();
        let blueprints = data();
        let book = blueprints.skills();
        let mut shown = 0;
        for d in crate::base::discovery::discoveries(&blueprints) {
            let names: Vec<(&str, u32)> = d
                .requires
                .iter()
                .map(|&(id, level)| (book.get(id).unwrap().name.as_str(), level))
                .collect();
            let n = names.len();
            for first in 0..n {
                for last in first..n {
                    // Every requirement met but `first` and `last`.
                    let levels: Vec<_> = names
                        .iter()
                        .enumerate()
                        .filter(|&(i, _)| i != first && i != last)
                        .map(|(_, &req)| req)
                        .collect();
                    let state = learner(&levels);
                    let Some(idea) = ideas(&state).into_iter().find(|i| i.name == d.name) else {
                        continue;
                    };
                    shown += 1;
                    let expected = &written.discoveries[&d.name][names[first].0];
                    assert_eq!(idea.thought.as_ref(), Some(expected), "{}", d.name);
                }
            }
        }
        assert!(shown > 0);
    }

    #[test]
    fn a_discovery_must_name_real_skills_and_a_proficiency() {
        let def = |skill: &str, grants: &str| DiscoveryDef {
            name: "Odd".into(),
            requires: vec![Requirement::Skill(skill.into(), 1)],
            grants: Grant::Proficiency(grants.into()),
        };
        let error = |defs| {
            crate::base::discovery::with_discoveries(data(), defs)
                .unwrap_err()
                .to_string()
        };
        assert_eq!(
            error(vec![def("Juggling", "Footwork")]),
            r#"discovery "Odd" names unknown "Juggling" (or not a proficiency)"#
        );
        assert_eq!(
            error(vec![def("Dodge", "Goblin")]),
            r#"discovery "Odd" names unknown "Goblin" (or not a proficiency)"#
        );
    }
}
