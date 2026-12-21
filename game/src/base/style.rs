//! Styles (ADR 0019): practices a creature discovers and follows. A style
//! grows by uses that follow it; its principles switch on at levels of its
//! skill, so a fresh style changes nothing. Known styles are carried and
//! inert; the followed one is attached.

use std::ops::ControlFlow;

use hecs::Entity;
use serde::{Deserialize, Serialize};

use crate::action::{Action, Done, Exit, On, Verb, VerbId};
use crate::base::resolve::{Mutate, Resolve};
use crate::base::skill::{Domain, SkillId};
use crate::base::skill_book::{self as skill, SkillBook};
use crate::base::strike::{Strike, Struck};
use crate::blueprint::BlueprintId;
use crate::blueprint::Blueprints;
use crate::combat::{self, Outcome};
use crate::command::Command;
use crate::entity::{Body, Does, EquippedOn, PartKind, Principle, SpawnSeq, Style};
use crate::event::{Ctx, EventRegistry, Side};
use crate::grammar::{Subject, capitalize};
use crate::holding;
use crate::prio;
use crate::spawn::Spawn;
use crate::state::{GameState, Reads};
use crate::technique::{Missing, Names};
use crate::verbs::FollowStyle;
use crate::view::ItemRef;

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
    let Some(phase) = crate::phase::on_dive(state) else {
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

pub(crate) fn register(registry: &mut EventRegistry) {
    registry.on(prio::RIPOSTE, Side::On, riposte);
    registry.on(prio::SHIELD_BLOW, Side::On, shield_blow);
}

/// The defender's followed style, at a high enough level, shoves the striker
/// back a tile after it blocks a melee blow (`Done<Strike>`, heard at the
/// defender): the *schiltslac*, to blocking what Riposte is to the perfect
/// dodge. The shove is a reaction, so it waits for the blow to resolve whole.
/// It follows the style by the defender's own strike, as Riposte does.
fn shield_blow(
    ctx: &mut Ctx<'_>,
    style: &Style,
    ev: Done<Strike>,
) -> ControlFlow<Done<Strike>, Done<Strike>> {
    let blocked = matches!(
        ev.exit,
        Exit::Did(Struck {
            outcome: Outcome::Blocked(_),
            ..
        })
    );
    let melee = blocked
        && ctx
            .blueprints
            .means()
            .melee(&ev.verb.how_in(ctx.reads, ctx.blueprints).means);
    if !melee {
        return ControlFlow::Continue(ev);
    }
    let Strike {
        attacker, target, ..
    } = ev.verb;
    let Some(dice) = combat::strike(ctx.reads, ctx.blueprints.skills(), target) else {
        return ControlFlow::Continue(ev);
    };
    let back = Strike::of(target, attacker, dice);
    let action = Action::of(
        ctx.reads,
        ctx.blueprints,
        VerbId(Strike::NAME),
        target,
        On::Creature(attacker),
        back.how_in(ctx.reads, ctx.blueprints),
    );
    if principle(ctx.reads, style, &action, Does::ShieldBlow) {
        ctx.out.react(
            crate::verbs::Ride {
                actor: target,
                target: attacker,
                rider: crate::entity::Rider::Shove { tiles: 1 },
            }
            .into(),
        );
    }
    ControlFlow::Continue(ev)
}

/// Whether `defender` holds the line: a followed style has `Does::Holds` on
/// (it answers no action, so `has_principle`), it holds a `Block` shield, and it
/// has not stepped within `STILL` (`Strode` read as a timestamp, ADR 0006).
pub(crate) fn holds(state: &GameState, defender: Entity) -> bool {
    let world = state.reads();
    let stood = state
        .part::<crate::entity::Strode>(defender)
        .is_none_or(|strode| state.now.since(strode.at) > STILL);
    stood && combat::blocks(world, defender) && has_principle(world, defender, Does::Holds)
}

/// How long after a step a holder is still counted as having moved: one turn,
/// the step's own and the foe's reply to it.
const STILL: u64 = crate::cost::TICKS_PER_TURN;

/// The defender's followed style, at a high enough level, strikes back
/// after a perfect dodge (`Done<Strike>`, heard at the
/// defender). The blow is the defender's own `Strike`, built as the bracket
/// builds one (`Action::of`), and it is set off only if that strike follows
/// this style (a buckler in the off hand is not fencing). It is a reaction
/// (`ctx.out.react`): it waits until the action it answers has resolved whole,
/// and counts toward `MAX_REACTIONS` (ADR 0036, 0037). Its own Consider refuses
/// it beyond reach, so an archer across the room is never struck.
fn riposte(
    ctx: &mut Ctx<'_>,
    style: &Style,
    ev: Done<Strike>,
) -> ControlFlow<Done<Strike>, Done<Strike>> {
    let dodged = matches!(
        ev.exit,
        Exit::Did(Struck {
            outcome: Outcome::PerfectDodge,
            ..
        })
    );
    // Only a melee means is answered: a shot or throw, even at point blank, is
    // turned aside without a riposte.
    // The strike's means as its action got it (`how_in` builds both).
    let melee = dodged
        && ctx
            .blueprints
            .means()
            .melee(&ev.verb.how_in(ctx.reads, ctx.blueprints).means);
    if !melee {
        return ControlFlow::Continue(ev);
    }
    let Strike {
        attacker, target, ..
    } = ev.verb;
    let Some(dice) = combat::strike(ctx.reads, ctx.blueprints.skills(), target) else {
        return ControlFlow::Continue(ev);
    };
    let back = Strike::of(target, attacker, dice);
    let action = Action::of(
        ctx.reads,
        ctx.blueprints,
        VerbId(Strike::NAME),
        target,
        On::Creature(attacker),
        back.how_in(ctx.reads, ctx.blueprints),
    );
    if principle(ctx.reads, style, &action, Does::Riposte) {
        ctx.out.react(Command::Strike(back, None));
    }
    ControlFlow::Continue(ev)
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
                    .part::<crate::entity::Name>(thing)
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
        if crate::technique::knows(r.reads(), learner, &noun)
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
            crate::state::LineKind::Growth,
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
                .part::<crate::entity::Name>(thing)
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
        if crate::technique::knows(state.reads(), learner, &noun)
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
            crate::state::LineKind::Growth,
        );
    }
}

/// The next techniques `creature`'s followed styles would invent, within
/// `NEAR` levels: (the style's skill, its level now, the technique's
/// blueprint and noun).
pub(crate) fn near_inventions(
    state: &GameState,
    creature: Entity,
) -> Vec<(SkillId, u32, crate::blueprint::BlueprintId, String)> {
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
                .filter(|(_, noun)| !crate::technique::knows(world, creature, noun))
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
fn bump(reads: Reads<'_>, book: &SkillBook, creature: Entity) -> (Vec<SkillId>, Option<Entity>) {
    crate::combat::blow_strike(reads, book, creature, &Default::default())
        .map_or_else(Default::default, |(dice, skills)| (skills, dice.weapon))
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
    crate::equipment::equipped(reads, wielder)
        .into_iter()
        .filter(|&(_, part)| hands.contains(&part))
        .map(|(item, _)| item)
        .min_by_key(|&item| reads.part::<SpawnSeq>(item).map(|seq| *seq))
}

fn noun(reads: Reads<'_>, thing: Entity) -> String {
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

crate::action::rules_with_act!(FollowStyleRules for FollowStyle, |verb, r, _action| {
    let attached = follow(r, verb.actor, verb.style);
    if attached && r.state().player == verb.actor {
        let unmet = unmet_followed(r.state(), verb.actor).contains(&verb.style);
        let followed_hint = crate::hint::fresh(r.state(), crate::hint::Trigger::StyleFollowed);
        let unmet_hint = crate::hint::fresh(r.state(), crate::hint::Trigger::StyleUnmet);
        let beside = r.beside();
        crate::hint::keep(beside.log, beside.kept, followed_hint);
        if unmet {
            crate::hint::keep(beside.log, beside.kept, unmet_hint);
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

/// One style the player knows, for a skills panel.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StyleView {
    /// Pass back as `PlayerAction::FollowStyle`.
    pub style: ItemRef,
    pub name: String,
    pub level: u32,
    pub followed: bool,
    /// What it does; `None` for content with no explanations.
    pub explains: Option<String>,
    /// What it asks of a use, each with whether the hand meets it now.
    pub needs: Vec<Need>,
    /// Whether what is in hand meets it right now (`fit`).
    pub fit: Fit,
    /// Its principles: the level each switches on at, and what it does.
    /// `None` for content with no explanations.
    pub principles: Vec<(u32, Option<String>)>,
}

/// The styles the player knows: followed ones first.
pub fn styles(state: &GameState) -> Vec<StyleView> {
    let world = state.reads();
    let followed = followed(world, state.player);
    known(world, state.player)
        .into_iter()
        .filter_map(|thing| {
            let style = state.part::<Style>(thing)?;
            let (needs, fit) = fit(world, state.blueprints.skills(), state.player, &style);
            Some(StyleView {
                style: ItemRef::of(world, thing)?,
                name: noun(world, thing),
                level: skill::level(skill::xp(world, state.player, style.skill)),
                followed: followed.contains(&thing),
                explains: state
                    .blueprints
                    .explanation_of(&noun(world, thing))
                    .map(str::to_string),
                needs,
                fit,
                principles: style
                    .principles
                    .iter()
                    .map(|p| {
                        let says = state.blueprints.explanations().principle(p.does);
                        (p.from_level, says.map(str::to_string))
                    })
                    .collect(),
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {

    use super::*;
    use crate::action::Reach;
    use crate::base::resolve::Mutate;
    use crate::blueprint::Blueprints;
    use crate::command::{Attack, dispatch};
    use crate::entity::{Health, Learner, Skills};
    use crate::input::PlayerAction;
    use crate::spawn::Spawn;
    use crate::state::tests::bare_state_with;
    use crate::testkit::{last_log, sure_hits, thing};
    use crate::time::take_turn;
    use crate::view::inventory_view;

    fn data() -> Blueprints {
        crate::testkit::blueprints()
    }

    /// The player as a learner at these levels, with a rapier in hand and the
    /// other hand free.
    fn fencer(levels: &[(&str, u32)]) -> GameState {
        let mut state = bare_state_with(data());
        let player = state.player;
        let mut skills = Skills::default();
        for &(name, level) in levels {
            let id = state.blueprints.skills().id(name).unwrap();
            skills.set(id, skill::xp_for(level));
        }
        state.give_all(player, (Learner, skills));
        // The player starts with a bow and a torch in hand; put them away.
        for name in ["short bow", "torch"] {
            let held = crate::view::equipment_view(&state)
                .into_iter()
                .find_map(|part| part.item.filter(|item| item.name == name))
                .unwrap()
                .item;
            take_turn(&mut state, PlayerAction::Unequip(held));
        }
        let rapier = state.blueprints.id("Rapier").unwrap();
        state.spawn(Spawn::id(rapier).carried_by(player)).unwrap();
        let rapier = inventory_view(&state)
            .into_iter()
            .find(|item| item.name == "rapier")
            .unwrap()
            .item;
        take_turn(
            &mut state,
            PlayerAction::Equip {
                item: rapier,
                part: None,
            },
        );
        state
    }

    fn goblin(state: &mut GameState) -> Entity {
        thing("goblin")
            .health(1000)
            .melee(1, 1)
            .hostile()
            .at(2, 1)
            .make(state)
    }

    fn hit(state: &mut GameState, target: Entity) {
        let player = state.player;
        state.run(
            Attack {
                attacker: player,
                target,
            }
            .into(),
        );
    }

    fn fencing_xp(state: &GameState) -> u32 {
        let id = state.blueprints.skills().id("Fencing").unwrap();
        skill::xp(state.reads(), state.player, id)
    }

    fn take_up(state: &mut GameState, name: &str) {
        let style = styles(state)
            .into_iter()
            .find(|s| s.name == name)
            .unwrap()
            .style;
        take_turn(state, PlayerAction::FollowStyle(style));
    }

    /// Fencing, discovered by hitting a goblin at the threshold.
    fn discovered() -> (GameState, Entity) {
        let mut state = fencer(&[
            ("Melee", 3),
            ("Pierce", 3),
            ("One-handed", 3),
            ("Empty offhand", 3),
        ]);
        let player = state.player;
        sure_hits(&mut state, player);
        let goblin = goblin(&mut state);
        hit(&mut state, goblin);
        (state, goblin)
    }

    #[test]
    fn a_discovered_style_is_known_not_followed_and_not_an_item() {
        let (state, _) = discovered();
        assert!(
            state
                .log
                .recent(5)
                .any(|l| l == "Inspiration. You discover Fencing.")
        );
        let known = styles(&state);
        assert_eq!(known.len(), 1);
        assert_eq!(
            (known[0].name.as_str(), known[0].followed),
            ("fencing", false)
        );
        assert!(
            inventory_view(&state)
                .iter()
                .all(|item| item.name != "fencing")
        );
    }

    #[test]
    fn a_discovery_and_a_style_taken_up_each_fire_a_hint_once() {
        use crate::hint::{Trigger, shown, teach};
        let mut state = fencer(&[
            ("Melee", 3),
            ("Pierce", 3),
            ("One-handed", 3),
            ("Empty offhand", 3),
        ]);
        teach(&mut state, &[Trigger::Discovery, Trigger::StyleFollowed]);
        let player = state.player;
        sure_hits(&mut state, player);
        let goblin = goblin(&mut state);
        hit(&mut state, goblin);
        assert_eq!(shown(&state, Trigger::Discovery), 1);
        assert_eq!(shown(&state, Trigger::StyleFollowed), 0);
        take_up(&mut state, "fencing");
        take_up(&mut state, "fencing");
        take_up(&mut state, "fencing");
        assert_eq!(shown(&state, Trigger::StyleFollowed), 1);
    }

    #[test]
    fn following_takes_a_turn_and_toggles() {
        let (mut state, _) = discovered();
        let now = state.now;
        take_up(&mut state, "fencing");
        assert!(state.now > now, "it took a turn");
        assert_eq!(last_log(&state), "You take up fencing.");
        assert!(styles(&state)[0].followed);
        take_up(&mut state, "fencing");
        assert_eq!(last_log(&state), "You set fencing aside.");
        assert!(!styles(&state)[0].followed);
    }

    #[test]
    fn taking_up_a_style_sets_aside_one_sharing_a_domain() {
        let (mut state, _) = discovered();
        let player = state.player;
        let fencing = state.blueprints.id("Fencing").unwrap();
        let mut other = Spawn::id(fencing).carried_by(player);
        other = other.with(crate::entity::Name("brawling".into()));
        state.spawn(other).unwrap();
        take_up(&mut state, "fencing");
        take_up(&mut state, "brawling");
        let followed: Vec<(String, bool)> = styles(&state)
            .into_iter()
            .map(|s| (s.name, s.followed))
            .collect();
        assert_eq!(
            followed,
            [("brawling".into(), true), ("fencing".into(), false)]
        );
    }

    #[test]
    fn a_followed_style_trains_only_with_uses_that_follow_it_and_never_weakens_a_blow() {
        let (mut state, goblin) = discovered();
        hit(&mut state, goblin);
        assert_eq!(fencing_xp(&state), 0, "known but not followed");

        let player = state.player;
        let level = |state: &GameState| {
            crate::combat::strike(state.reads(), state.blueprints.skills(), player)
                .unwrap()
                .level
        };
        let before = level(&state);
        take_up(&mut state, "fencing");
        assert_eq!(level(&state), before, "a fresh style changes nothing");
        hit(&mut state, goblin);
        let trained = fencing_xp(&state);
        assert!(trained > 0);

        // Something in the other hand: no longer fencing.
        thing("buckler").equipped_on(player, 4).make(&mut state);
        hit(&mut state, goblin);
        assert_eq!(fencing_xp(&state), trained);
    }

    /// `attacker`'s strike at `defender`, dodged perfectly: its `Done`, as the
    /// bracket tells it at the defender.
    fn dodged(state: &GameState, attacker: Entity, defender: Entity) -> Done<Strike> {
        let dice = crate::combat::strike(state.reads(), state.blueprints.skills(), attacker)
            .expect("the attacker strikes with something");
        Done {
            action: state.turn.next_id(),
            verb: Strike::of(attacker, defender, dice),
            exit: Exit::Did(Struck {
                outcome: Outcome::PerfectDodge,
                crit: false,
            }),
        }
    }

    #[test]
    fn at_its_level_fencing_ripostes_a_perfect_dodge() {
        let (mut state, goblin) = discovered();
        take_up(&mut state, "fencing");
        let player = state.player;
        let ev = dodged(&state, goblin, player);
        let health = |state: &GameState| state.part::<Health>(goblin).unwrap().current;
        let before = health(&state);
        let _ = dispatch(&mut state, player, Side::On, ev);
        crate::command::apply_commands(&mut state);
        assert_eq!(health(&state), before, "below level 5: nothing yet");

        let fencing = state.blueprints.skills().id("Fencing").unwrap();
        Mutate::parts::<&mut Skills>(&mut state, player)
            .unwrap()
            .set(fencing, skill::xp_for(5));
        let _ = dispatch(&mut state, player, Side::On, ev);
        crate::command::apply_commands(&mut state);
        assert!(health(&state) < before, "the riposte landed");
    }

    /// The riposte answers a dodged strike whatever its reach in the event, but
    /// its own `Strike` is refused beyond its weapon's reach (docs/modularity.md).
    #[test]
    fn a_riposte_never_strikes_beyond_reach() {
        let (mut state, _) = discovered();
        take_up(&mut state, "fencing");
        let player = state.player;
        let fencing = state.blueprints.skills().id("Fencing").unwrap();
        Mutate::parts::<&mut Skills>(&mut state, player)
            .unwrap()
            .set(fencing, skill::xp_for(5));
        let archer = thing("archer")
            .health(1000)
            .melee(1, 1)
            .hostile()
            .at(8, 1)
            .make(&mut state);
        let health = |state: &GameState| state.part::<Health>(archer).unwrap().current;
        let before = health(&state);
        let ev = dodged(&state, archer, player);
        let _ = dispatch(&mut state, player, Side::On, ev);
        crate::command::apply_commands(&mut state);
        assert_eq!(health(&state), before, "struck from seven tiles away");
    }

    #[test]
    fn a_riposte_with_a_buckler_in_the_off_hand_does_not_strike() {
        let (mut state, goblin) = discovered();
        take_up(&mut state, "fencing");
        let player = state.player;
        let fencing = state.blueprints.skills().id("Fencing").unwrap();
        Mutate::parts::<&mut Skills>(&mut state, player)
            .unwrap()
            .set(fencing, skill::xp_for(5));
        // Something in the other hand: the strike no longer follows fencing.
        thing("buckler").equipped_on(player, 4).make(&mut state);
        let before = state.part::<Health>(goblin).unwrap().current;
        let ev = dodged(&state, goblin, player);
        let _ = dispatch(&mut state, player, Side::On, ev);
        assert!(state.commands.is_empty(), "nothing set off");
        crate::command::apply_commands(&mut state);
        assert_eq!(state.part::<Health>(goblin).unwrap().current, before);
    }

    /// The player behind a round shield with a spear, following Spear and
    /// shield at `level`.
    fn holder(level: u32) -> GameState {
        let mut state = fencer(&[
            ("Spear", 1),
            ("Pierce", 1),
            ("Shield", 1),
            ("Spear and shield", level),
        ]);
        put_away(&mut state, "rapier");
        wield(&mut state, "Spear", "spear");
        wield(&mut state, "RoundShield", "round shield");
        let player = state.player;
        let id = state.blueprints.id("SpearAndShield").unwrap();
        state.spawn(Spawn::id(id).attached_to(player)).unwrap();
        state
    }

    fn blocked(state: &GameState, attacker: Entity, defender: Entity) -> Done<Strike> {
        let mut ev = dodged(state, attacker, defender);
        ev.exit = Exit::Did(Struck {
            outcome: Outcome::Blocked(defender),
            crit: false,
        });
        ev
    }

    #[test]
    fn holding_a_place_counts_each_foe_one_fewer_until_a_step() {
        for (level, still, outnumbered) in [(1, true, 1), (0, true, 2), (1, false, 2)] {
            let mut state = holder(level);
            let player = state.player;
            let at = *state.part::<crate::entity::Position>(player).unwrap();
            for (dx, dy) in [(1, 0), (0, 1), (1, 1)] {
                thing("goblin")
                    .health(10)
                    .melee(1, 1)
                    .hostile()
                    .at(at.x + dx, at.y + dy)
                    .make(&mut state);
            }
            if !still {
                state.give(player, crate::entity::Strode { at: state.now });
            }
            assert_eq!(
                combat::outnumbered(&state, player),
                outnumbered,
                "level {level}, still {still}"
            );
        }
    }

    #[test]
    fn a_blocked_blow_is_shoved_back_from_level_three_only() {
        for (level, shoved) in [(3, true), (2, false)] {
            let mut state = holder(level);
            let player = state.player;
            let goblin = goblin(&mut state);
            let from = *state.part::<crate::entity::Position>(goblin).unwrap();
            let ev = blocked(&state, goblin, player);
            let _ = dispatch(&mut state, player, Side::On, ev);
            crate::command::apply_commands(&mut state);
            let now = *state.part::<crate::entity::Position>(goblin).unwrap();
            assert_eq!(now.x, from.x + i32::from(shoved), "level {level}");
        }
    }

    fn put_away(state: &mut GameState, name: &str) {
        let held = crate::view::equipment_view(state)
            .into_iter()
            .find_map(|part| part.item.filter(|item| item.name == name))
            .unwrap()
            .item;
        take_turn(state, PlayerAction::Unequip(held));
    }

    fn wield(state: &mut GameState, blueprint: &str, name: &str) {
        let id = state.blueprints.id(blueprint).unwrap();
        let player = state.player;
        state.spawn(Spawn::id(id).carried_by(player)).unwrap();
        let item = inventory_view(state)
            .into_iter()
            .find(|item| item.name == name)
            .unwrap()
            .item;
        take_turn(state, PlayerAction::Equip { item, part: None });
    }

    /// Fencing's fit with what is in hand after `setup`, and whether one
    /// following blow then trained it.
    fn fencing_case(setup: impl FnOnce(&mut GameState)) -> (Vec<Need>, Fit, bool) {
        let (mut state, goblin) = discovered();
        take_up(&mut state, "fencing");
        setup(&mut state);
        let view = styles(&state)
            .into_iter()
            .find(|s| s.name == "fencing")
            .unwrap();
        let before = fencing_xp(&state);
        hit(&mut state, goblin);
        (view.needs, view.fit, fencing_xp(&state) > before)
    }

    #[test]
    fn a_style_is_met_by_what_it_asks_and_trains() {
        let (needs, fit, trained) = fencing_case(|_| {});
        assert_eq!(fit, Fit::Met);
        assert!(needs.iter().all(|need| need.met) && !needs.is_empty());
        assert!(trained);
    }

    #[test]
    fn a_buckler_in_the_other_hand_leaves_fencing_unmet_and_untrained() {
        let (needs, fit, trained) = fencing_case(|s| {
            let player = s.player;
            thing("buckler").equipped_on(player, 4).make(s);
        });
        assert_eq!(fit, Fit::Unmet(vec![Unmet::OffhandHolds("buckler".into())]));
        assert!(
            needs
                .iter()
                .any(|need| need.skill == "Empty offhand" && !need.met)
        );
        assert!(!trained);
    }

    #[test]
    fn a_second_weapon_in_the_other_hand_leaves_fencing_unmet() {
        let (_, fit, trained) = fencing_case(|s| {
            let player = s.player;
            thing("rapier").equipped_on(player, 4).make(s);
        });
        assert_eq!(fit, Fit::Unmet(vec![Unmet::OffhandHolds("rapier".into())]));
        assert!(!trained);
    }

    fn unmet_hint_state() -> GameState {
        let (mut state, _) = discovered();
        crate::hint::teach(&mut state, &[crate::hint::Trigger::StyleUnmet]);
        state
    }

    #[test]
    fn a_buckler_beside_a_followed_style_logs_the_unmet_hint_once() {
        use crate::hint::{Trigger, shown};
        let mut state = unmet_hint_state();
        take_up(&mut state, "fencing");
        assert_eq!(shown(&state, Trigger::StyleUnmet), 0);
        wield(&mut state, "Buckler", "buckler");
        assert_eq!(shown(&state, Trigger::StyleUnmet), 1);
        put_away(&mut state, "buckler");
        wield(&mut state, "Buckler", "buckler");
        assert_eq!(shown(&state, Trigger::StyleUnmet), 1);
    }

    #[test]
    fn a_buckler_with_no_followed_style_logs_no_unmet_hint() {
        use crate::hint::{Trigger, shown};
        let mut state = unmet_hint_state();
        wield(&mut state, "Buckler", "buckler");
        assert_eq!(shown(&state, Trigger::StyleUnmet), 0);
    }

    #[test]
    fn following_a_style_while_unmet_logs_the_unmet_hint() {
        use crate::hint::{Trigger, shown};
        let mut state = unmet_hint_state();
        wield(&mut state, "Buckler", "buckler");
        take_up(&mut state, "fencing");
        assert_eq!(shown(&state, Trigger::StyleUnmet), 1);
    }

    #[test]
    fn bare_hands_leave_fencing_unmet() {
        let (_, fit, trained) = fencing_case(|s| put_away(s, "rapier"));
        assert!(matches!(&fit, Fit::Unmet(why) if why.first() == Some(&Unmet::NoWeapon)));
        assert!(!trained);
    }

    #[test]
    fn a_blow_that_does_not_pierce_leaves_fencing_unmet() {
        let (_, fit, trained) = fencing_case(|s| {
            put_away(s, "rapier");
            wield(s, "Sabre", "sabre");
        });
        assert_eq!(
            fit,
            Fit::Unmet(vec![Unmet::BlowLacks {
                with: "sabre".into(),
                skill: "Pierce".into()
            }])
        );
        assert!(!trained);
    }

    #[test]
    fn a_style_that_asks_for_a_skill_in_hand_is_unmet_without_it() {
        let (mut state, _) = discovered();
        let player = state.player;
        let dancing = state.blueprints.id("BowDancing").unwrap();
        state.spawn(Spawn::id(dancing).carried_by(player)).unwrap();
        put_away(&mut state, "rapier");
        wield(&mut state, "Sabre", "sabre");
        let view = styles(&state)
            .into_iter()
            .find(|s| s.name == "bow dancing")
            .unwrap();
        assert_eq!(
            view.fit,
            Fit::Unmet(vec![Unmet::NotWielding("Short bow".into())])
        );
        assert!(view.needs.iter().any(|n| n.in_hand && !n.met));
    }

    #[test]
    fn a_style_skill_is_listed_but_does_not_count() {
        let state = fencer(&[("Melee", 3), ("Fencing", 2), ("Short bow", 1)]);
        let views = crate::view::skills(&state);
        let by = |name: &str| views.iter().find(|v| v.name == name).unwrap();
        assert!(!by("Fencing").counts);
        // A weightless skill is a tag left out of the list altogether, so it
        // can never show as one that counts.
        assert!(views.iter().all(|v| v.name != "Short bow"));
        assert!(by("Melee").counts);
        assert!(by("Melee").explains.is_some());
    }

    /// The riposte is scoped to a melee means: a blow delivered by a means the
    /// content adds (a psionic one, not a blow in hand) is answered by none,
    /// though it is struck at arm's length.
    #[test]
    fn a_perfect_dodge_of_another_means_sets_off_no_riposte() {
        let (mut state, goblin) = discovered();
        take_up(&mut state, "fencing");
        let player = state.player;
        let fencing = state.blueprints.skills().id("Fencing").unwrap();
        Mutate::parts::<&mut Skills>(&mut state, player)
            .unwrap()
            .set(fencing, skill::xp_for(5));
        state
            .blueprints
            .set_means(crate::means::MeansTable::listing(&[(
                "Psionic",
                true,
                crate::means::HurtBy::Shot,
            )]));
        let focus = thing("focus")
            .with(crate::entity::Delivers(vec!["Psionic".into()]))
            .make(&mut state);
        let mut ev = dodged(&state, goblin, player);
        ev.verb.via = Some(focus);
        let _ = dispatch(&mut state, player, Side::On, ev);
        crate::command::apply_commands(&mut state);
        let health = |state: &GameState| state.part::<Health>(goblin).unwrap().current;
        let before = health(&state);
        assert!(state.commands.is_empty(), "nothing set off");
        let ev = dodged(&state, goblin, player);
        let _ = dispatch(&mut state, player, Side::On, ev);
        crate::command::apply_commands(&mut state);
        assert!(health(&state) < before, "a blow in hand is answered");
    }

    #[test]
    fn a_perfect_dodge_of_a_shot_sets_off_no_riposte() {
        let (mut state, _) = discovered();
        take_up(&mut state, "fencing");
        let player = state.player;
        let fencing = state.blueprints.skills().id("Fencing").unwrap();
        Mutate::parts::<&mut Skills>(&mut state, player)
            .unwrap()
            .set(fencing, skill::xp_for(5));
        crate::testkit::sure_dodges(&mut state, player);
        // The shot from beside the player would give it a free blow
        // (`opportunity`); this test is about the riposte alone.
        state.forget::<crate::entity::Opportunist>(player);
        let archer = thing("archer")
            .health(1000)
            .hostile()
            .at(2, 1)
            .make(&mut state);
        let bow = thing("bow")
            .item()
            .launcher(
                8,
                crate::entity::AmmoKind::Arrow,
                crate::entity::Stat::Agility,
            )
            .equipped_on(archer, 3)
            .make(&mut state);
        let arrow = thing("arrow")
            .item()
            .ammo(crate::entity::AmmoKind::Arrow)
            .projectile(2, 2, &[crate::entity::DamageTypeId::PIERCING], 0)
            .make(&mut state);
        state.stow(bow, arrow);
        let before = state.part::<Health>(archer).unwrap().current;
        // The shot is a real bracketed `Strike`, perfectly dodged: the riposte
        // hears it and answers none, because it flew.
        #[derive(Clone, Copy)]
        struct Watched;
        state.give(player, Watched);
        let heard = std::rc::Rc::new(std::cell::RefCell::new(Vec::new()));
        let log = std::rc::Rc::clone(&heard);
        state
            .events
            .on::<Done<Strike>, Watched>(prio::TEST_WATCH, Side::Both, move |_, _, ev| {
                log.borrow_mut().push((ev.verb.reach, ev.exit));
                ControlFlow::Continue(ev)
            });
        state.run(
            crate::ranged::Fire {
                actor: archer,
                at: (1, 1),
            }
            .into(),
        );
        assert!(state.commands.is_empty() && state.set_off.is_empty());
        assert_eq!(state.part::<Health>(archer).unwrap().current, before);
        assert!(
            state.part::<Health>(player).unwrap().current > 0,
            "the shot was dodged, not landed"
        );
        let heard = heard.borrow();
        assert!(
            matches!(
                heard[..],
                [(
                    Reach::Flight,
                    Exit::Did(Struck {
                        outcome: Outcome::PerfectDodge,
                        ..
                    })
                )]
            ),
            "one flown strike, dodged perfectly: {heard:?}"
        );
    }

    #[test]
    fn two_fencers_who_always_dodge_riposte_each_other_only_to_the_cap() {
        use crate::action::{Exit, MAX_REACTIONS};
        use std::cell::RefCell;
        use std::rc::Rc;
        let (mut state, goblin) = discovered();
        take_up(&mut state, "fencing");
        let player = state.player;
        let fencing = state.blueprints.skills().id("Fencing").unwrap();
        let mut skills = {
            let held = state.part::<Skills>(player).unwrap();
            (*held).clone()
        };
        skills.set(fencing, skill::xp_for(5));
        state.give(goblin, skills.clone());
        state.give(player, skills);
        // The goblin fences too: the player's hands, a rapier in one, the style
        // followed.
        let body = {
            let held = state.part::<crate::entity::Body>(player).unwrap();
            (*held).clone()
        };
        state.give(goblin, body);
        let rapier = state.blueprints.id("Rapier").unwrap();
        state
            .spawn(Spawn::id(rapier).equipped_on(goblin, 3))
            .unwrap();
        let style = state.blueprints.id("Fencing").unwrap();
        state.spawn(Spawn::id(style).attached_to(goblin)).unwrap();
        crate::testkit::sure_dodges(&mut state, player);
        crate::testkit::sure_dodges(&mut state, goblin);

        #[derive(Clone, Copy)]
        struct Watched;
        state.give(player, Watched);
        let heard = Rc::new(RefCell::new(Vec::new()));
        let log = Rc::clone(&heard);
        state
            .events
            .on::<Done<Strike>, Watched>(prio::TEST_WATCH, Side::Both, move |_, _, ev| {
                log.borrow_mut().push(ev.exit.erased());
                ControlFlow::Continue(ev)
            });
        state.run(
            Strike::of(
                player,
                goblin,
                combat::strike(state.reads(), state.blueprints.skills(), player).unwrap(),
            )
            .into(),
        );
        let heard = heard.borrow();
        let did = heard.iter().filter(|e| matches!(e, Exit::Did(()))).count();
        assert_eq!(did, MAX_REACTIONS + 1, "the blow, then a riposte each way");
        assert!(
            matches!(heard.last(), Some(Exit::Refused(why))
                if why.reason == state.blueprints.reasons().exhausted()),
            "the last was cut off: {heard:?}"
        );
    }

    /// A riposte's lines follow the blow it answers, so they merge into its
    /// chain rather than starting one.
    #[test]
    fn a_ripostes_lines_follow_the_dodged_blow() {
        let (mut state, goblin) = discovered();
        take_up(&mut state, "fencing");
        let player = state.player;
        let fencing = state.blueprints.skills().id("Fencing").unwrap();
        Mutate::parts::<&mut Skills>(&mut state, player)
            .unwrap()
            .set(fencing, skill::xp_for(5));
        crate::testkit::sure_dodges(&mut state, player);
        crate::testkit::sure_hits(&mut state, player);
        let dice = crate::combat::strike(state.reads(), state.blueprints.skills(), goblin)
            .expect("the goblin can strike");
        state.run(Strike::of(goblin, player, dice).into());
        let lines = crate::testkit::marked(&state);
        assert!(
            lines.iter().any(|(_, _, mark)| mark.parent.is_some()),
            "the riposte follows the dodged blow: {lines:?}"
        );
    }

    #[test]
    fn a_riposte_resolves_after_the_action_that_set_it_off() {
        let (mut state, goblin) = discovered();
        take_up(&mut state, "fencing");
        let player = state.player;
        let fencing = state.blueprints.skills().id("Fencing").unwrap();
        Mutate::parts::<&mut Skills>(&mut state, player)
            .unwrap()
            .set(fencing, skill::xp_for(5));
        // The goblin's action: its blow is dodged perfectly, then a later
        // entry of the same action leaves it open (a turned-aside blow does).
        let ev = dodged(&state, goblin, player);
        let _ = dispatch(&mut state, player, Side::On, ev);
        crate::effect::unbalance(&mut state, goblin);
        crate::command::apply_commands(&mut state);
        assert!(
            !crate::effect::is_open(state.reads(), goblin, state.now),
            "the riposte came after the opening was made, and spent it"
        );
    }
}
