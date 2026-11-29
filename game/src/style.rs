//! Styles (ADR 0019): practices a creature discovers and follows. A style
//! grows by uses that follow it; its principles switch on at levels of its
//! skill, so a fresh style changes nothing. Known styles are carried and
//! inert; the followed one is attached.

use std::ops::ControlFlow;

use hecs::{Entity, World};
use serde::{Deserialize, Serialize};

use crate::action::{Action, Done, Exit, On, Verb, VerbId};
use crate::blueprint::BlueprintId;
use crate::combat::{self, Outcome};
use crate::command::Command;
use crate::entity::{Does, Principle, Style};
use crate::event::{Ctx, EventRegistry, Side};
use crate::grammar::{Subject, capitalize};
use crate::holding;
use crate::prio;
use crate::skill::{self, Domain, SkillBook, SkillId};
use crate::spawn::Spawn;
use crate::state::GameState;
use crate::strike::{Strike, Struck};
use crate::technique::{Missing, Names};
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
    followed(&state.world, creature)
        .into_iter()
        .filter_map(|style| state.world.get::<&Style>(style).ok().map(|s| (*s).clone()))
        .filter(|style| style.skill == skill)
        .flat_map(|style| style.thrives)
        .filter(|(key, _)| *key == phase.key)
        .map(|(_, pct)| pct)
        .sum()
}

pub(crate) fn register(registry: &mut EventRegistry) {
    registry.on(prio::RIPOSTE, Side::On, riposte);
}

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
            .melee(&ev.verb.how_in(ctx.world, ctx.blueprints).means);
    if !melee {
        return ControlFlow::Continue(ev);
    }
    let Strike {
        attacker, target, ..
    } = ev.verb;
    let Some(dice) = combat::strike(ctx.world, ctx.blueprints.skills(), target) else {
        return ControlFlow::Continue(ev);
    };
    let back = Strike::of(target, attacker, dice);
    let action = Action::of(
        ctx.world,
        ctx.blueprints,
        VerbId(Strike::NAME),
        target,
        On::Creature(attacker),
        back.how_in(ctx.world, ctx.blueprints),
    );
    if principle(ctx.world, style, &action, Does::Riposte) {
        ctx.out.react(Command::Strike(back, None));
    }
    ControlFlow::Continue(ev)
}

/// Each followed style whose skill has reached the level of one of its
/// inventions teaches it, unless `learner` knows it already (ADR 0024).
/// Called only from `skill::train`, after a use with stakes.
pub(crate) fn invent(state: &mut GameState, learner: Entity) {
    let inventions: Vec<(String, BlueprintId)> = followed(&state.world, learner)
        .into_iter()
        .filter_map(|thing| {
            let style = state.world.get::<&Style>(thing).ok()?;
            let level = skill::level(skill::xp(&state.world, learner, style.skill));
            let name = state
                .world
                .get::<&crate::entity::Name>(thing)
                .map_or_else(|_| "your style".to_string(), |name| name.0.clone());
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
        if crate::technique::knows(&state.world, learner, &noun)
            || state.spawn(Spawn::id(id).attached_to(learner)).is_err()
        {
            continue;
        }
        let whom = Subject::of(&state.world, learner);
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
    let world = &state.world;
    followed(world, creature)
        .into_iter()
        .filter_map(|thing| {
            world
                .get::<&Style>(thing)
                .ok()
                .map(|style| (*style).clone())
        })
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
pub(crate) fn followed(world: &World, creature: Entity) -> Vec<Entity> {
    holding::attached(world, creature)
        .into_iter()
        .filter(|&thing| world.satisfies::<&Style>(thing))
        .collect()
}

/// The styles `creature` knows: followed or not.
pub(crate) fn known(world: &World, creature: Entity) -> Vec<Entity> {
    let mut known = followed(world, creature);
    known.extend(
        holding::carried(world, creature)
            .into_iter()
            .filter(|&thing| world.satisfies::<&Style>(thing)),
    );
    known
}

/// The skills of `creature`'s followed styles that a use of `used` skills
/// follows: they train with it, but never count toward its level. A use
/// follows a style when it is in one of the style's domains, uses all it
/// `follows`, and the wielded weapon has all it asks to be `wielding`.
pub(crate) fn following(
    world: &World,
    book: &SkillBook,
    creature: Entity,
    used: &[SkillId],
) -> Vec<SkillId> {
    let in_hand = || {
        crate::combat::blow_strike(world, book, creature, &Default::default())
            .map_or_else(Vec::new, |(_, skills)| skills)
    };
    followed(world, creature)
        .into_iter()
        .filter_map(|thing| {
            let style = world.get::<&Style>(thing).ok()?;
            let in_domain = used.iter().any(|&skill| {
                book.get(skill)
                    .is_some_and(|def| style.domains.contains(&def.domain))
            });
            let follows = style.follows.iter().all(|skill| used.contains(skill));
            let wielding = style.wielding.is_empty() || {
                let hand = in_hand();
                style.wielding.iter().all(|skill| hand.contains(skill))
            };
            (in_domain && follows && wielding).then_some(style.skill)
        })
        .collect()
}

/// Whether `style` has `does` switched on for `action`: its skill has reached
/// the level of one of its principles, and the action follows it
/// (`Action.follows`). A style answers only for what follows it: the same
/// fencer's buckler hand is not fencing.
pub(crate) fn principle(world: &World, style: &Style, action: &Action, does: Does) -> bool {
    let level = skill::level(skill::xp(world, action.actor, style.skill));
    action.follows.contains(&style.skill)
        && style
            .principles
            .iter()
            .any(|p| p.does == does && level >= p.from_level)
}

/// Whether one of `creature`'s followed styles answers `action` with `does`.
pub(crate) fn answers(world: &World, creature: Entity, action: &Action, does: Does) -> bool {
    followed(world, creature).into_iter().any(|thing| {
        world
            .get::<&Style>(thing)
            .is_ok_and(|style| principle(world, &style, action, does))
    })
}

/// Whether one of `creature`'s followed styles has `does` switched on at its
/// skill's level, whatever it is doing: for a principle that is not an answer
/// to an action (bow dancing's gathering, with every action; a shot's steady
/// close, read before the shot is an action).
pub(crate) fn has_principle(world: &World, creature: Entity, does: Does) -> bool {
    followed(world, creature).into_iter().any(|thing| {
        world.get::<&Style>(thing).is_ok_and(|style| {
            let level = skill::level(skill::xp(world, creature, style.skill));
            style
                .principles
                .iter()
                .any(|p| p.does == does && level >= p.from_level)
        })
    })
}

/// Applies `Command::FollowStyle`: sets a followed style aside, or takes up
/// a known one, setting aside any followed style sharing a domain with it.
pub(crate) fn follow(state: &mut GameState, actor: Entity, style: Entity) {
    let name = |state: &GameState, thing| {
        Subject::of(&state.world, thing)
            .noun()
            .trim_start_matches("the ")
            .to_string()
    };
    let who = Subject::of(&state.world, actor);
    if followed(&state.world, actor).contains(&style) {
        set_aside(state, actor, style);
        let message = who.sentence("set", &format!("{} aside", name(state, style)));
        state.log.push(message);
        return;
    }
    if !known(&state.world, actor).contains(&style) {
        return;
    }
    let domains = match state.world.get::<&Style>(style) {
        Ok(taken) => taken.domains.clone(),
        Err(_) => return,
    };
    for other in followed(&state.world, actor) {
        let clashes = state
            .world
            .get::<&Style>(other)
            .is_ok_and(|s| s.domains.iter().any(|d| domains.contains(d)));
        if clashes {
            set_aside(state, actor, other);
        }
    }
    holding::unstow(&mut state.world, actor, style);
    holding::attach(&mut state.world, actor, style);
    let message = who.sentence("take", &format!("up {}", name(state, style)));
    state.log.push(message);
    if actor == state.player {
        crate::hint::fire(state, crate::hint::Trigger::StyleFollowed);
    }
}

fn set_aside(state: &mut GameState, actor: Entity, style: Entity) {
    holding::detach(&mut state.world, actor, style);
    holding::stow(&mut state.world, actor, style);
}

/// One style the player knows, for a skills panel.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StyleView {
    /// Pass back as `PlayerAction::FollowStyle`.
    pub style: ItemRef,
    pub name: String,
    pub level: u32,
    pub followed: bool,
    /// Its principles: the level each switches on at, and what it does.
    pub principles: Vec<(u32, &'static str)>,
}

fn says(does: Does) -> &'static str {
    match does {
        Does::Riposte => "after a perfect dodge, strike back once, free",
        Does::SteadyClose => "shooting with a foe alongside costs no accuracy",
        Does::Gather => "arrows on or next to your tile go back in the quiver",
        Does::Pins => "a free blow that lands holds them where they are",
        Does::Opens => "a free blow that lands leaves them open",
        Does::ShootsFree => "your shots give no free blow",
        Does::PointBlank => "your free blow is a shot, bow drawn",
    }
}

/// The styles the player knows: followed ones first.
pub fn styles(state: &GameState) -> Vec<StyleView> {
    let world = &state.world;
    let followed = followed(world, state.player);
    known(world, state.player)
        .into_iter()
        .filter_map(|thing| {
            let style = world.get::<&Style>(thing).ok()?;
            Some(StyleView {
                style: ItemRef::of(world, thing)?,
                name: Subject::of(world, thing)
                    .noun()
                    .trim_start_matches("the ")
                    .to_string(),
                level: skill::level(skill::xp(world, state.player, style.skill)),
                followed: followed.contains(&thing),
                principles: style
                    .principles
                    .iter()
                    .map(|p| (p.from_level, says(p.does)))
                    .collect(),
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {

    use super::*;
    use crate::action::Reach;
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
        Blueprints::load(&crate::testkit::data()).unwrap()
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
        state.world.insert(player, (Learner, skills)).unwrap();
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
        skill::xp(&state.world, state.player, id)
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
            crate::combat::strike(&state.world, state.blueprints.skills(), player)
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
        let dice = crate::combat::strike(&state.world, state.blueprints.skills(), attacker)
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
        let health = |state: &GameState| state.world.get::<&Health>(goblin).unwrap().current;
        let before = health(&state);
        let _ = dispatch(&mut state, player, Side::On, ev);
        crate::command::apply_commands(&mut state);
        assert_eq!(health(&state), before, "below level 5: nothing yet");

        let fencing = state.blueprints.skills().id("Fencing").unwrap();
        state
            .world
            .get::<&mut Skills>(player)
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
        state
            .world
            .get::<&mut Skills>(player)
            .unwrap()
            .set(fencing, skill::xp_for(5));
        let archer = thing("archer")
            .health(1000)
            .melee(1, 1)
            .hostile()
            .at(8, 1)
            .make(&mut state);
        let health = |state: &GameState| state.world.get::<&Health>(archer).unwrap().current;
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
        state
            .world
            .get::<&mut Skills>(player)
            .unwrap()
            .set(fencing, skill::xp_for(5));
        // Something in the other hand: the strike no longer follows fencing.
        thing("buckler").equipped_on(player, 4).make(&mut state);
        let before = state.world.get::<&Health>(goblin).unwrap().current;
        let ev = dodged(&state, goblin, player);
        let _ = dispatch(&mut state, player, Side::On, ev);
        assert!(state.commands.is_empty(), "nothing set off");
        crate::command::apply_commands(&mut state);
        assert_eq!(state.world.get::<&Health>(goblin).unwrap().current, before);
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
        state
            .world
            .get::<&mut Skills>(player)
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
        let health = |state: &GameState| state.world.get::<&Health>(goblin).unwrap().current;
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
        state
            .world
            .get::<&mut Skills>(player)
            .unwrap()
            .set(fencing, skill::xp_for(5));
        crate::testkit::sure_dodges(&mut state, player);
        // The shot from beside the player would give it a free blow
        // (`opportunity`); this test is about the riposte alone.
        let _ = state.world.remove_one::<crate::entity::Opportunist>(player);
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
        crate::holding::stow(&mut state.world, bow, arrow);
        let before = state.world.get::<&Health>(archer).unwrap().current;
        // The shot is a real bracketed `Strike`, perfectly dodged: the riposte
        // hears it and answers none, because it flew.
        #[derive(Clone, Copy)]
        struct Watched;
        state.world.insert_one(player, Watched).unwrap();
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
        assert_eq!(state.world.get::<&Health>(archer).unwrap().current, before);
        assert!(
            state.world.get::<&Health>(player).unwrap().current > 0,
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
            let held = state.world.get::<&Skills>(player).unwrap();
            (*held).clone()
        };
        skills.set(fencing, skill::xp_for(5));
        state.world.insert_one(goblin, skills.clone()).unwrap();
        state.world.insert_one(player, skills).unwrap();
        // The goblin fences too: the player's hands, a rapier in one, the style
        // followed.
        let body = {
            let held = state.world.get::<&crate::entity::Body>(player).unwrap();
            (*held).clone()
        };
        state.world.insert_one(goblin, body).unwrap();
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
        state.world.insert_one(player, Watched).unwrap();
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
                combat::strike(&state.world, state.blueprints.skills(), player).unwrap(),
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

    /// docs/plans/log-colour.md: a riposte's lines are a reaction, and the
    /// first carries the reactor's glyph.
    #[test]
    fn a_ripostes_lines_are_a_reaction_with_the_reactors_glyph() {
        let (mut state, goblin) = discovered();
        take_up(&mut state, "fencing");
        let player = state.player;
        let fencing = state.blueprints.skills().id("Fencing").unwrap();
        state
            .world
            .get::<&mut Skills>(player)
            .unwrap()
            .set(fencing, skill::xp_for(5));
        crate::testkit::sure_dodges(&mut state, player);
        crate::testkit::sure_hits(&mut state, player);
        let dice = crate::combat::strike(&state.world, state.blueprints.skills(), goblin)
            .expect("the goblin can strike");
        state.run(Strike::of(goblin, player, dice).into());
        let lines = crate::testkit::marked(&state);
        let reacted: Vec<_> = lines.iter().filter(|(_, _, mark)| mark.reaction).collect();
        assert!(!reacted.is_empty(), "the riposte logged: {lines:?}");
        let me = state
            .world
            .get::<&crate::entity::Appearance>(player)
            .ok()
            .map(|look| (look.glyph, look.fg));
        assert_eq!(reacted[0].2.glyph, me, "the reactor's glyph, first");
        assert!(reacted[0].2.parent.is_some(), "it follows the dodged blow");
    }

    #[test]
    fn a_riposte_resolves_after_the_action_that_set_it_off() {
        let (mut state, goblin) = discovered();
        take_up(&mut state, "fencing");
        let player = state.player;
        let fencing = state.blueprints.skills().id("Fencing").unwrap();
        state
            .world
            .get::<&mut Skills>(player)
            .unwrap()
            .set(fencing, skill::xp_for(5));
        // The goblin's action: its blow is dodged perfectly, then a later
        // entry of the same action leaves it open (a turned-aside blow does).
        let ev = dodged(&state, goblin, player);
        let _ = dispatch(&mut state, player, Side::On, ev);
        crate::effect::unbalance(&mut state, goblin);
        crate::command::apply_commands(&mut state);
        assert!(
            !crate::effect::is_open(&state.world, goblin, state.now),
            "the riposte came after the opening was made, and spent it"
        );
    }
}
