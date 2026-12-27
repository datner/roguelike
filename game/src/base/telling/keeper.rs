//! The innkeeper's word on how the camp stands, said as the player comes home
//! (docs/plans/prosperity.md, The player reads the camp, never a number).

use rand::RngExt;
use rand_pcg::Pcg64;

use crate::base::blueprints::BlueprintError;
use crate::base::camp;
use crate::base::components::{Name, Pronoun};
use crate::base::resolve::Mutate;
use crate::base::spawn::Spawn;
use crate::base::state::GameState;
use crate::base::telling::{
    About, Fact, Facts, Know, Occasion, Speaker, Telling, Words, say, telling,
};
use crate::rng::stream;

/// Tells `facts` as the keeper would. Her temper is rolled from `world` alone, the seed of the
/// world she came in (`Kept.keeper`), so she is the same person to every life; `homecoming` tells
/// one telling from the next. She has no tics: a temper's are worded for the dead.
#[must_use]
pub fn tell(words: &Words, about: &About, facts: &Facts, world: u64, homecoming: u64) -> Telling {
    tell_on(words, Occasion::Homecoming, about, facts, world, homecoming)
}

/// `tell` on any occasion of hers: the camp at a homecoming, or her box.
#[must_use]
pub fn tell_on(
    words: &Words,
    occasion: Occasion,
    about: &About,
    facts: &Facts,
    world: u64,
    now: u64,
) -> Telling {
    let mut rng = Pcg64::new(u128::from(world), stream::TELLING);
    let speaker = if words.tempers.is_empty() {
        Speaker::narrator()
    } else {
        let temper = &words.tempers[rng.random_range(0..words.tempers.len())];
        Speaker::person(&temper.name, Know::All, Vec::new())
    };
    let seed = rng.random_range(0..u64::MAX) ^ now;
    say(words, occasion, about, facts, &speaker, seed)
}

/// Whether she has come and has an inn to keep: without her nobody at camp speaks for it.
pub(crate) fn is_here(state: &GameState) -> bool {
    state.kept().keeper.is_some() && crate::base::prosperity::standing(state).is_some()
}

/// She comes to the inn if it is time and she has not: the first character is home from a dive, or
/// is dead and another has come (docs/plans/lineage-first.md). Her arriving, for the log; empty
/// when she was here already, is not due, or the content has no keeper or no inn.
pub(crate) fn arrive(state: &mut GameState) -> Vec<String> {
    if state.kept().keeper.is_some()
        || state.kept().first_dive_fixed
        || crate::base::prosperity::standing(state).is_none()
    {
        return Vec::new();
    }
    let Some(keeper) = camp::camp(&state.blueprints).and_then(|camp| camp.keeper.clone()) else {
        return Vec::new();
    };
    let seed = state.seed;
    state.beside().kept.keeper = Some(seed);
    keeper.arrives.into_iter().chain(keeper.asks).collect()
}

/// What she says to a character who finds her already here: the last life as the inn heard it
/// (`legacy::heard_at_inn`), then what she asks everyone.
pub(crate) fn greet(state: &GameState, heard: Option<String>) -> Vec<String> {
    if !is_here(state) {
        return Vec::new();
    }
    let asks = camp::camp(&state.blueprints)
        .and_then(|camp| camp.keeper.as_ref())
        .map(|keeper| keeper.asks.clone())
        .unwrap_or_default();
    heard.into_iter().chain(asks).collect()
}

/// One who went below and did not come back, as she heard it: only what the inn could know.
pub(crate) fn of_fallen(
    state: &GameState,
    name: &str,
    pronoun: Pronoun,
    dungeon: &str,
    seed: u64,
) -> Option<String> {
    let mut facts = Facts::default();
    facts.add(
        Fact::WentDown {
            dungeon: dungeon.to_string(),
        },
        60,
    );
    facts.add(Fact::NotBack, 70);
    facts.add(Fact::Hearsay, 60);
    let about = About {
        name: name.to_string(),
        pronoun,
        dungeon: Some(
            crate::base::dungeon::dungeon(&state.blueprints, dungeon)
                .map_or_else(|| dungeon.to_string(), |found| found.name.clone()),
        ),
    };
    quoted(state, Occasion::Fallen, &about, &facts, seed)
}

/// Her figure in the inn, once she has come: against a wall, where she closes off no part of the
/// room. She is no creature, so nothing at camp can strike her.
pub(crate) fn place(state: &mut GameState) -> Result<(), BlueprintError> {
    if !is_here(state) {
        return Ok(());
    }
    let Some(keeper) = camp::camp(&state.blueprints).and_then(|camp| camp.keeper.clone()) else {
        return Ok(());
    };
    let Some((x, y)) = crate::base::prosperity::inn_corner(state) else {
        return Ok(());
    };
    state.spawn(Spawn::blueprint(&keeper.blueprint).at(x, y))?;
    Ok(())
}

/// Her line for the log, quoted and marked as hers; `None` before she comes, with no inn to keep,
/// or in content without her words.
pub(crate) fn line(state: &GameState) -> Option<String> {
    let facts = crate::base::prosperity::standing(state)?;
    said(state, Occasion::Homecoming, &facts)
}

/// Her line about her box: `fact` is one of the `Box` facts and all she speaks of.
pub(crate) fn of_box(state: &GameState, fact: Fact) -> Option<String> {
    let mut facts = Facts::default();
    facts.add(fact, 80);
    said(state, Occasion::Box, &facts)
}

fn said(state: &GameState, occasion: Occasion, facts: &Facts) -> Option<String> {
    let player = state.player();
    let about = About {
        name: state
            .part::<Name>(player)
            .map_or_else(String::new, |name| name.0.clone()),
        pronoun: state
            .part::<Pronoun>(player)
            .map_or_else(Pronoun::default, |pronoun| *pronoun),
        dungeon: None,
    };
    quoted(state, occasion, &about, facts, state.now.0)
}

fn quoted(
    state: &GameState,
    occasion: Occasion,
    about: &About,
    facts: &Facts,
    now: u64,
) -> Option<String> {
    let who = state.kept().keeper?;
    let words = telling(&state.blueprints);
    let text = tell_on(words, occasion, about, facts, who, now).text();
    let said = text.strip_suffix('.').unwrap_or(&text);
    (!said.is_empty()).then(|| format!("\"{said},\" the innkeeper says."))
}
