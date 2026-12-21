//! Styles (ADR 0019): practices a creature discovers and follows. A style
//! grows by uses that follow it; its principles switch on at levels of its
//! skill, so a fresh style changes nothing. Known styles are carried and
//! inert; the followed one is attached.

use hecs::Entity;
use serde::{Deserialize, Serialize};

use crate::base::action::Action;
use crate::base::blueprint::BlueprintId;
use crate::base::blueprints::Blueprints;
use crate::base::entity::{Body, Does, EquippedOn, PartKind, Principle, SpawnSeq, Style};
use crate::base::grammar::{Subject, capitalize};
use crate::base::resolve::{Mutate, Resolve};
use crate::base::skill::{Domain, SkillId};
use crate::base::skill_book::{self as skill, SkillBook};
use crate::base::spawn::Spawn;
use crate::base::state::{GameState, Reads};
use crate::base::technique::{Missing, Names};
use crate::base::verbs::FollowStyle;
use crate::holding;

/// A `Style` as written in RON and saves: skills by name.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StyleDef {
    pub domains: Vec<Domain>,
    pub skill: String,
    pub follows: Vec<String>,
    /// Skills the wielded weapon must have for a use to follow it (the
    /// short bow); read from the hand, not the use.
    #[serde(default)]
    pub wielding: Vec<String>,
    #[serde(default)]
    pub principles: Vec<Principle>,
    /// Technique blueprints by name, each at a level of its skill.
    #[serde(default)]
    pub invents: Vec<(u32, String)>,
    /// Phases by key, each with % more style XP on a dive there.
    #[serde(default)]
    pub thrives: Vec<(String, u32)>,
}

impl StyleDef {
    /// The skills it names, for checking at load.
    pub(crate) fn names(&self) -> impl Iterator<Item = &String> {
        std::iter::once(&self.skill)
            .chain(&self.follows)
            .chain(&self.wielding)
    }

    /// With every name resolved, or the first one `names` lacks.
    pub(crate) fn resolve(&self, names: &Names<'_>) -> Result<Style, Missing> {
        let id = |name: &String| {
            names
                .skills
                .id(name)
                .ok_or_else(|| Missing::Skill(name.clone()))
        };
        let mut follows = self.follows.iter().map(id).collect::<Result<Vec<_>, _>>()?;
        follows.sort();
        let mut wielding = self
            .wielding
            .iter()
            .map(id)
            .collect::<Result<Vec<_>, _>>()?;
        wielding.sort();
        Ok(Style {
            domains: self.domains.clone(),
            skill: id(&self.skill)?,
            follows,
            wielding,
            principles: self.principles.clone(),
            invents: self
                .invents
                .iter()
                .map(|(level, name)| {
                    let id =
                        (names.blueprint)(name).ok_or_else(|| Missing::Blueprint(name.clone()))?;
                    Ok((*level, id))
                })
                .collect::<Result<_, Missing>>()?,
            thrives: self.thrives.clone(),
        })
    }

    /// `style` with every id named, or the first one `names` lacks.
    pub(crate) fn of(style: &Style, names: &Names<'_>) -> Result<Self, Missing> {
        let name = |id: SkillId| {
            names
                .skills
                .get(id)
                .map(|def| def.name.clone())
                .ok_or(Missing::SkillId(id))
        };
        Ok(Self {
            domains: style.domains.clone(),
            skill: name(style.skill)?,
            follows: style
                .follows
                .iter()
                .map(|&id| name(id))
                .collect::<Result<_, _>>()?,
            wielding: style
                .wielding
                .iter()
                .map(|&id| name(id))
                .collect::<Result<_, _>>()?,
            principles: style.principles.clone(),
            invents: style
                .invents
                .iter()
                .map(|&(level, id)| {
                    let name = (names.blueprint_name)(id).ok_or(Missing::BlueprintId(id))?;
                    Ok((level, name))
                })
                .collect::<Result<_, Missing>>()?,
            thrives: style.thrives.clone(),
        })
    }
}

/// How much more style XP `skill` (a style's own) gains now, in percent: what
/// the followed style it belongs to thrives on in the dive's phase.
pub(crate) fn thriving(state: &GameState, creature: Entity, skill: SkillId) -> u32 {
    let Some(phase) = crate::base::phase::on_dive(state) else {
        return 0;
    };
    followed(state.reads(), creature)
        .into_iter()
        .filter_map(|style| state.part::<Style>(style).map(|s| (*s).clone()))
        .filter(|style| style.skill == skill)
        .flat_map(|style| style.thrives)
        .filter(|(key, _)| *key == phase.key)
        .map(|(_, pct)| pct)
        .sum()
}

/// `invent` through an applier's mutation capability. Blueprint nouns are
/// resolved before the first spawn, so no blueprint borrow crosses a mutation.
pub(crate) fn invent_resolve(r: &mut Resolve<'_>, learner: Entity) {
    let inventions: Vec<(String, BlueprintId, String)> = {
        let state = r.state();
        followed(state.reads(), learner)
            .into_iter()
            .filter_map(|thing| {
                let style = state.part::<Style>(thing)?;
                let level = skill::level(skill::xp(state.reads(), learner, style.skill));
                let name = state
                    .part::<crate::base::components::Name>(thing)
                    .map_or_else(|| "your style".to_string(), |name| name.0.clone());
                Some(
                    style
                        .invents
                        .iter()
                        .filter(|&&(at, _)| level >= at)
                        .filter_map(|&(_, id)| {
                            let noun = state
                                .blueprints
                                .by_id(id)
                                .and_then(|bp| bp.noun())?
                                .to_string();
                            Some((name.clone(), id, noun))
                        })
                        .collect::<Vec<_>>(),
                )
            })
            .flatten()
            .collect()
    };
    for (style, id, noun) in inventions {
        if crate::base::technique::knows(r.reads(), learner, &noun)
            || r.spawn(Spawn::id(id).attached_to(learner)).is_err()
        {
            continue;
        }
        let whom = Subject::of(r.reads(), learner);
        r.beside().log.push_kind(
            capitalize(&format!(
                "{style} teaches {} something new: the {noun}.",
                whom.noun()
            )),
            crate::base::state::LineKind::Growth,
        );
    }
}

/// Each followed style whose skill has reached the level of one of its
/// inventions teaches it, unless `learner` knows it already (ADR 0024).
/// Called only from `skill::train`, after a use with stakes.
#[cfg(test)]
pub(crate) fn invent(state: &mut GameState, learner: Entity) {
    let inventions: Vec<(String, BlueprintId)> = followed(state.reads(), learner)
        .into_iter()
        .filter_map(|thing| {
            let style = state.part::<Style>(thing)?;
            let level = skill::level(skill::xp(state.reads(), learner, style.skill));
            let name = state
                .part::<crate::base::components::Name>(thing)
                .map_or_else(|| "your style".to_string(), |name| name.0.clone());
            Some(
                style
                    .invents
                    .iter()
                    .filter(|&&(at, _)| level >= at)
                    .map(|&(_, id)| (name.clone(), id))
                    .collect::<Vec<_>>(),
            )
        })
        .flatten()
        .collect();
    for (style, id) in inventions {
        let Some(noun) = state.blueprints.by_id(id).and_then(|bp| bp.noun()) else {
            continue;
        };
        let noun = noun.to_string();
        if crate::base::technique::knows(state.reads(), learner, &noun)
            || state.spawn(Spawn::id(id).attached_to(learner)).is_err()
        {
            continue;
        }
        let whom = Subject::of(state.reads(), learner);
        state.log.push_kind(
            capitalize(&format!(
                "{style} teaches {} something new: the {noun}.",
                whom.noun()
            )),
            crate::base::state::LineKind::Growth,
        );
    }
}

/// The next techniques `creature`'s followed styles would invent, within
/// `NEAR` levels: (the style's skill, its level now, the technique's
/// blueprint and noun).
pub(crate) fn near_inventions(
    state: &GameState,
    creature: Entity,
) -> Vec<(SkillId, u32, crate::base::blueprint::BlueprintId, String)> {
    const NEAR: u32 = 2;
    let world = state.reads();
    followed(world, creature)
        .into_iter()
        .filter_map(|thing| state.part::<Style>(thing).map(|style| (*style).clone()))
        .flat_map(|style| {
            let level = skill::level(skill::xp(world, creature, style.skill));
            style
                .invents
                .iter()
                .filter(|&&(at, _)| level < at && level + NEAR >= at)
                .filter_map(|&(_, id)| {
                    Some((id, state.blueprints.by_id(id).and_then(|bp| bp.noun())?))
                })
                .filter(|(_, noun)| !crate::base::technique::knows(world, creature, noun))
                .map(|(id, noun)| (style.skill, level, id, noun.to_string()))
                .collect::<Vec<_>>()
        })
        .collect()
}

/// The styles `creature` follows (attached), in attachment order.
pub(crate) fn followed(reads: Reads<'_>, creature: Entity) -> Vec<Entity> {
    holding::attached(reads, creature)
        .into_iter()
        .filter(|&thing| reads.part::<Style>(thing).is_some())
        .collect()
}

/// The styles `creature` knows: followed or not.
pub(crate) fn known(reads: Reads<'_>, creature: Entity) -> Vec<Entity> {
    let mut known = followed(reads, creature);
    known.extend(
        holding::carried(reads, creature)
            .into_iter()
            .filter(|&thing| reads.part::<Style>(thing).is_some()),
    );
    known
}

/// The skills of `creature`'s followed styles that a use of `used` skills
/// follows: they train with it, but never count toward its level. A use
/// follows a style when it is in one of the style's domains, uses all it
/// `follows`, and the wielded weapon has all it asks to be `wielding`.
pub(crate) fn following(
    reads: Reads<'_>,
    book: &SkillBook,
    creature: Entity,
    used: &[SkillId],
) -> Vec<SkillId> {
    followed(reads, creature)
        .into_iter()
        .filter_map(|thing| {
            let style = reads.part::<Style>(thing)?;
            let hand = if style.wielding.is_empty() {
                Vec::new()
            } else {
                bump(reads, book, creature).0
            };
            meets(&style, book, used, &hand).then_some(style.skill)
        })
        .collect()
}

/// The skills a bump would use now, and the weapon in hand (`None` bare-handed).
/// The skills only, so it reads what is in hand (`equipment::wielded`) and not
/// the blow's rules.
fn bump(reads: Reads<'_>, book: &SkillBook, creature: Entity) -> (Vec<SkillId>, Option<Entity>) {
    crate::base::equipment::wielded(reads, creature, false)
        .map_or_else(Default::default, |(dice, _)| {
            (skill::melee(reads, book, creature, &dice), dice.weapon)
        })
}

/// Whether a use of `used` skills, with `hand` the skills of what is in
/// hand, follows `style`: it is in one of its domains, uses all it `follows`
/// and the hand has all it asks to be `wielding`. `following` and `fit` share
/// it, so the readout and training never disagree.
fn meets(style: &Style, book: &SkillBook, used: &[SkillId], hand: &[SkillId]) -> bool {
    let in_domain = used.iter().any(|&skill| {
        book.get(skill)
            .is_some_and(|def| style.domains.contains(&def.domain))
    });
    in_domain
        && style.follows.iter().all(|skill| used.contains(skill))
        && style.wielding.iter().all(|skill| hand.contains(skill))
}

/// Whether `skill` is a style's own skill (Fencing): trained by uses that
/// follow the style, never counted toward a use's level (ADR 0019), whatever
/// its `weight`.
pub(crate) fn is_style_skill(blueprints: &Blueprints, skill: SkillId) -> bool {
    blueprints
        .all()
        .any(|(_, blueprint)| blueprint.style.as_ref().is_some_and(|s| s.skill == skill))
}

/// One thing a style asks of a use, and whether the use a bump would be now meets it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Need {
    pub skill: String,
    /// Asked of what is in hand (`wielding`), not of the use (`follows`).
    pub in_hand: bool,
    pub met: bool,
}

/// Whether what is in hand meets a style right now.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Fit {
    Met,
    Unmet(Vec<Unmet>),
}

/// Why a style is unmet, one per missing need, in `follows` then `wielding` order.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Unmet {
    /// `Empty offhand` is missing and another hand holds this item (its name,
    /// the first in SpawnSeq order).
    OffhandHolds(String),
    /// Nothing is wielded, so the bump is bare-handed (given once).
    NoWeapon,
    /// The blow with this weapon (its name) does not use this skill (its name).
    BlowLacks { with: String, skill: String },
    /// The style asks for this skill in hand (`wielding`) and the hand lacks it.
    NotWielding(String),
}

/// The first item (in SpawnSeq order) in a hand other than the one holding `weapon`.
fn offhand_holder(reads: Reads<'_>, wielder: Entity, weapon: Entity) -> Option<Entity> {
    let on = reads.part::<EquippedOn>(weapon)?.0;
    let body = reads.part::<Body>(wielder)?;
    let hands: Vec<u32> = (0..)
        .zip(&body.0)
        .filter(|&(index, part)| part.kind == PartKind::Hand && index != on)
        .map(|(index, _)| index)
        .collect();
    crate::base::equipment::equipped(reads, wielder)
        .into_iter()
        .filter(|&(_, part)| hands.contains(&part))
        .map(|(item, _)| item)
        .min_by_key(|&item| reads.part::<SpawnSeq>(item).map(|seq| *seq))
}

pub(crate) fn noun(reads: Reads<'_>, thing: Entity) -> String {
    Subject::of(reads, thing)
        .noun()
        .trim_start_matches("the ")
        .to_string()
}

/// What `style` asks of the use a bump would be now, and whether what
/// `creature` holds meets it. The bump is the use most blows are, so what is
/// in hand decides; domains are not judged (a bump is martial).
pub(crate) fn fit(
    reads: Reads<'_>,
    book: &SkillBook,
    creature: Entity,
    style: &Style,
) -> (Vec<Need>, Fit) {
    let (used, weapon) = bump(reads, book, creature);
    let name = |skill: SkillId| {
        book.get(skill)
            .map_or_else(String::new, |def| def.name.clone())
    };
    let needs: Vec<Need> = style
        .follows
        .iter()
        .map(|&skill| (skill, false, used.contains(&skill)))
        .chain(
            style
                .wielding
                .iter()
                .map(|&skill| (skill, true, used.contains(&skill))),
        )
        .map(|(skill, in_hand, met)| Need {
            skill: name(skill),
            in_hand,
            met,
        })
        .collect();
    let mut why = Vec::new();
    let empty_offhand = book.core().map(|core| core.empty_offhand);
    let ids = style.follows.iter().chain(&style.wielding);
    for (&skill, need) in ids.zip(&needs).filter(|(_, need)| !need.met) {
        let reason = match weapon {
            None => Unmet::NoWeapon,
            Some(_) if need.in_hand => Unmet::NotWielding(need.skill.clone()),
            Some(weapon) => match Some(skill) == empty_offhand {
                true => offhand_holder(reads, creature, weapon)
                    .map(|item| Unmet::OffhandHolds(noun(reads, item))),
                false => None,
            }
            .unwrap_or_else(|| Unmet::BlowLacks {
                with: noun(reads, weapon),
                skill: need.skill.clone(),
            }),
        };
        if !why.contains(&reason) {
            why.push(reason);
        }
    }
    let fit = if why.is_empty() {
        Fit::Met
    } else {
        Fit::Unmet(why)
    };
    (needs, fit)
}

/// The styles `creature` follows that what is in hand does not meet now.
pub(crate) fn unmet_followed(state: &GameState, creature: Entity) -> Vec<Entity> {
    let world = state.reads();
    followed(world, creature)
        .into_iter()
        .filter(|&thing| {
            state.part::<Style>(thing).is_some_and(|style| {
                let (_, fit) = fit(world, state.blueprints.skills(), creature, &style);
                matches!(fit, Fit::Unmet(_))
            })
        })
        .collect()
}

/// Whether `style` has `does` switched on for `action`: its skill has reached
/// the level of one of its principles, and the action follows it
/// (`Action.follows`). A style answers only for what follows it: the same
/// fencer's buckler hand is not fencing.
pub(crate) fn principle(reads: Reads<'_>, style: &Style, action: &Action, does: Does) -> bool {
    let level = skill::level(skill::xp(reads, action.actor, style.skill));
    action.follows.contains(&style.skill)
        && style
            .principles
            .iter()
            .any(|p| p.does == does && level >= p.from_level)
}

/// Whether one of `creature`'s followed styles answers `action` with `does`.
pub(crate) fn answers(reads: Reads<'_>, creature: Entity, action: &Action, does: Does) -> bool {
    followed(reads, creature).into_iter().any(|thing| {
        reads
            .part::<Style>(thing)
            .is_some_and(|style| principle(reads, &style, action, does))
    })
}

/// Whether one of `creature`'s followed styles has `does` switched on at its
/// skill's level, whatever it is doing: for a principle that is not an answer
/// to an action (bow dancing's gathering, with every action; a shot's steady
/// close, read before the shot is an action).
pub(crate) fn has_principle(reads: Reads<'_>, creature: Entity, does: Does) -> bool {
    followed(reads, creature).into_iter().any(|thing| {
        reads.part::<Style>(thing).is_some_and(|style| {
            let level = skill::level(skill::xp(reads, creature, style.skill));
            style
                .principles
                .iter()
                .any(|p| p.does == does && level >= p.from_level)
        })
    })
}

crate::base::turn::rules_with_act!(FollowStyleRules for FollowStyle, |verb, r, _action| {

    let attached = follow(r, verb.actor, verb.style);
    if attached && r.state().player == verb.actor {
        let unmet = unmet_followed(r.state(), verb.actor).contains(&verb.style);
        let followed_hint = crate::base::hint::fresh(r.state(), crate::base::hint::Trigger::StyleFollowed);
        let unmet_hint = crate::base::hint::fresh(r.state(), crate::base::hint::Trigger::StyleUnmet);
        let beside = r.beside();
        crate::base::hint::keep(beside.log, beside.kept, followed_hint);
        if unmet {
            crate::base::hint::keep(beside.log, beside.kept, unmet_hint);
        }
    }
});

/// Applies `Command::FollowStyle`: sets a followed style aside, or takes up
/// a known one, setting aside any followed style sharing a domain with it.
/// Returns whether a style was taken up, so the applier can fire its hints.
pub(crate) fn follow(r: &mut impl Mutate, actor: Entity, style: Entity) -> bool {
    fn name(r: &impl Mutate, thing: Entity) -> String {
        Subject::of(r.reads(), thing)
            .noun()
            .trim_start_matches("the ")
            .to_string()
    }
    let who = Subject::of(r.reads(), actor);
    if followed(r.reads(), actor).contains(&style) {
        set_aside(r, actor, style);
        let message = who.sentence("set", &format!("{} aside", name(r, style)));
        r.beside().log.push(message);
        return false;
    }
    if !known(r.reads(), actor).contains(&style) {
        return false;
    }
    let domains = match r.parts::<&Style>(style) {
        Some(taken) => taken.domains.clone(),
        None => return false,
    };
    for other in followed(r.reads(), actor) {
        let clashes = r
            .parts::<&Style>(other)
            .is_some_and(|s| s.domains.iter().any(|d| domains.contains(d)));
        if clashes {
            set_aside(r, actor, other);
        }
    }
    r.unstow(actor, style);
    r.attach(actor, style);
    let message = who.sentence("take", &format!("up {}", name(r, style)));
    r.beside().log.push(message);
    true
}

fn set_aside(r: &mut impl Mutate, actor: Entity, style: Entity) {
    r.detach(actor, style);
    r.stow(actor, style);
}
