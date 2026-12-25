//! Prosperity (docs/plans/prosperity.md): what a dive brings home becomes coin in the camp's
//! purse, and each homecoming runs a cycle over it. The purse is the lineage's (`Kept.purse`,
//! `Lineage.purse`), one number for many pockets.

use hecs::Entity;
use serde::Deserialize;

use crate::base::blueprint::BlueprintError;
use crate::base::dive::Place;
use crate::base::grammar::Subject;
use crate::base::resolve::{Mutate, Resolve};
use crate::base::state::GameState;
use crate::base::worth::{Purse, Sales, Worth};

/// How the camp's economy is tuned (`data/prosperity.ron`).
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Prosperity {
    /// How many homecomings income remembers: "the last few".
    pub window: usize,
}

/// Content without `prosperity.ron` remembers a single homecoming.
impl Default for Prosperity {
    fn default() -> Self {
        Self { window: 1 }
    }
}

/// The content's tuning, or the default.
pub fn prosperity(blueprints: &crate::base::blueprints::Blueprints) -> &Prosperity {
    static NONE: Prosperity = Prosperity { window: 1 };
    blueprints.table::<Prosperity>().unwrap_or(&NONE)
}

impl crate::content::Table for Prosperity {
    const NAME: &'static str = "prosperity";

    fn build(
        src: &dyn crate::content::Source,
        _: &crate::content::Content,
    ) -> Result<Self, BlueprintError> {
        let Some(prosperity) = crate::content::optional::<Prosperity>(src, "prosperity.ron")?
        else {
            return Ok(Self::default());
        };
        check(&prosperity)?;
        Ok(prosperity)
    }
}

fn check(prosperity: &Prosperity) -> Result<(), BlueprintError> {
    if prosperity.window == 0 {
        return Err(BlueprintError::BadLegacy(
            "prosperity.ron: income must remember at least one homecoming".into(),
        ));
    }
    Ok(())
}

/// The assembly's load step: puts the tuning into `Blueprints`' tables.
pub(crate) fn install(
    blueprints: &mut crate::base::blueprints::Blueprints,
    content: &crate::content::Content,
) -> Result<(), BlueprintError> {
    let prosperity = content.require::<Prosperity>()?.clone();
    check(&prosperity)?;
    blueprints.insert_table(prosperity);
    Ok(())
}

/// The camp's purse as `state` holds it: the lineage writes it back at a life's end.
pub fn purse(state: &GameState) -> &Purse {
    &state.kept().purse
}

/// Income: the average of the remembered homecomings' sales, by tag. Nothing remembered is
/// no income.
pub fn income(purse: &Purse) -> Sales {
    let n = u64::try_from(purse.income.len()).unwrap_or(u64::MAX).max(1);
    let sum = purse
        .income
        .iter()
        .fold(Sales::default(), |mut sum, sales| {
            sum.ore = sum.ore.saturating_add(sales.ore);
            sum.food = sum.food.saturating_add(sales.food);
            sum.trophy = sum.trophy.saturating_add(sales.trophy);
            sum.goods = sum.goods.saturating_add(sales.goods);
            sum
        });
    Sales {
        ore: sum.ore / n,
        food: sum.food / n,
        trophy: sum.trophy / n,
        goods: sum.goods / n,
    }
}

/// What the camp's standing buildings cost this cycle. No building has upkeep yet: buildings
/// and their stages come with prosperity slice 3, which adds them here.
fn upkeep(_state: &GameState) -> u64 {
    0
}

/// One homecoming's cycle (docs/plans/prosperity.md, A cycle is one homecoming): what was
/// sold since the last one joins income, then upkeep is paid from the purse. Decline moves
/// with buildings' stages (slice 3); none stand yet. It draws nothing at random, so the same
/// purse and camp give the same cycle.
pub(crate) fn cycle(state: &mut GameState) {
    let window = prosperity(&state.blueprints).window;
    let due = upkeep(state);
    let purse = &mut state.beside().kept.purse;
    let sold = std::mem::take(&mut purse.sold);
    purse.income.insert(0, sold);
    purse.income.truncate(window);
    purse.coin = purse.coin.saturating_sub(due);
}

/// Why `actor` can't sell `item` now, shared by the applier and `reject_input` so a refusal
/// logs its reason and costs no time. Selling is at the inn, so only at camp.
pub(crate) fn sellable(
    state: &GameState,
    actor: Entity,
    item: Entity,
) -> Result<Worth, &'static str> {
    if state.place != Place::Camp {
        return Err("There is no one to sell to down here.");
    }
    if !crate::base::holding::carried(state.reads(), actor).contains(&item) {
        return Err("You do not carry that.");
    }
    state
        .part::<Worth>(item)
        .map(|worth| *worth)
        .ok_or("Nobody at camp would pay for that.")
}

/// `Sell`'s applier: the worth becomes coin in the purse at once and the thing leaves the
/// game (the trader sells it on, the cook burns it); the camp keeps a purse, never a
/// warehouse.
pub(crate) fn sell(r: &mut Resolve<'_>, actor: Entity, item: Entity) {
    let Ok(worth) = sellable(r.state(), actor, item) else {
        return;
    };
    let who = Subject::of(r.state().reads(), actor);
    let message = who.sentence("sell", Subject::of(r.state().reads(), item).noun());
    r.beside().log.push(message);
    let purse = &mut r.beside().kept.purse;
    purse.coin = purse.coin.saturating_add(u64::from(worth.value));
    purse.sold.add(worth);
    r.unstow(actor, item);
    r.drop_with_holdings(item);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::base::spawn::Spawn;
    use crate::base::view::ItemRef;
    use crate::base::worth::Tag;

    fn camp(seed: u64) -> GameState {
        crate::start::new(seed, crate::testkit::blueprints()).unwrap()
    }

    /// Sells a carried `name`: the worth it had, and whether it is still carried.
    fn sell_one(state: &mut GameState, name: &str) -> (Option<Worth>, bool) {
        let player = state.player();
        let thing = state
            .spawn(Spawn::blueprint(name).carried_by(player))
            .unwrap();
        let worth = state.part::<Worth>(thing).map(|w| *w);
        let item = ItemRef::of(state.reads(), thing).unwrap();
        crate::time::take_turn(state, crate::input::PlayerAction::Sell(item));
        let kept = crate::base::holding::carried(state.reads(), player).contains(&thing);
        (worth, kept)
    }

    #[test]
    fn selling_at_camp_puts_the_worth_in_the_purse_and_the_thing_leaves() {
        let mut state = camp(3);
        assert_eq!(state.place, Place::Camp);
        let (worth, kept) = sell_one(&mut state, "Ironstone");
        let worth = worth.expect("Ironstone has worth");
        assert!(!kept);
        assert_eq!(purse(&state).coin, u64::from(worth.value));
        assert_eq!(purse(&state).sold.of(worth.tag), u64::from(worth.value));
    }

    #[test]
    fn what_has_no_worth_does_not_sell() {
        let mut state = camp(3);
        let (worth, kept) = sell_one(&mut state, "Flint");
        assert!(worth.is_none());
        assert!(kept);
        assert_eq!(purse(&state).coin, 0);
    }

    fn sold(state: &mut GameState, value: u32) {
        let purse = &mut state.beside().kept.purse;
        let worth = Worth {
            value,
            tag: Tag::Ore,
        };
        purse.coin += u64::from(value);
        purse.sold.add(worth);
    }

    fn after_three_cycles(haul: u32) -> Purse {
        let mut state = camp(7);
        sold(&mut state, haul);
        for _ in 0..3 {
            cycle(&mut state);
        }
        purse(&state).clone()
    }

    #[test]
    fn a_cycle_is_the_same_from_the_same_seed() {
        assert_eq!(after_three_cycles(50), after_three_cycles(50));
    }

    #[test]
    fn a_big_haul_leaves_a_fuller_purse_than_a_small_one() {
        assert!(after_three_cycles(200).coin > after_three_cycles(20).coin);
    }

    #[test]
    fn income_remembers_only_the_window() {
        let mut state = camp(7);
        let window = prosperity(&state.blueprints).window;
        for _ in 0..window + 2 {
            sold(&mut state, 10);
            cycle(&mut state);
        }
        assert_eq!(purse(&state).income.len(), window);
        assert_eq!(income(purse(&state)).ore, 10);
        assert_eq!(purse(&state).sold, Sales::default());
    }
}
