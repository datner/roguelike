//! Prosperity (docs/plans/prosperity.md): what a dive brings home becomes coin in the camp's
//! purse, and each homecoming runs a cycle over it. The purse is the lineage's (`Kept.purse`,
//! `Lineage.purse`), one number for many pockets.

use hecs::Entity;
use serde::Deserialize;

use crate::base::blueprint::BlueprintError;
use crate::base::camp::layout::{Settled, Stage};
use crate::base::camp::{self, CampLayout, Household, Settlement, Trade};
use crate::base::dive::Place;
use crate::base::grammar::Subject;
use crate::base::resolve::{Mutate, Resolve};
use crate::base::state::GameState;
use crate::base::worth::Tag;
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

/// A settled household's building stage: its first (front) building's.
fn stage_of(settled: &Settled) -> Stage {
    settled
        .buildings
        .first()
        .map_or(Stage::Thriving, |b| b.stage)
}

fn rank(stage: Stage) -> usize {
    match stage {
        Stage::Thriving => 0,
        Stage::Struggling => 1,
        Stage::Shuttered => 2,
        Stage::Ruin => 3,
    }
}

/// What a standing household costs this cycle. A shuttered or ruined building costs nothing; a
/// lasting one (the inn) drops a rung with each stage it falls, down to its free first.
fn due(household: &Household, settled: &Settled) -> u64 {
    let stage = stage_of(settled);
    if household.tiers.is_empty() {
        return if rank(stage) < 2 { household.upkeep } else { 0 };
    }
    let top = household.tiers.len() - 1;
    household.due(top - rank(stage).min(top))
}

fn household<'a>(settlement: &'a Settlement, settled: &Settled) -> Option<&'a Household> {
    settlement.households.iter().find(|h| h.id == settled.kind)
}

/// What the camp's standing buildings cost this cycle.
fn upkeep(settlement: &Settlement, layout: &CampLayout) -> u64 {
    layout
        .households
        .iter()
        .filter_map(|s| household(settlement, s).map(|h| due(h, s)))
        .sum()
}

/// Unpaid, every building with upkeep falls a stage. The inn never goes: it stops at shuttered,
/// a lean-to with no upkeep.
fn decline(settlement: &Settlement, layout: &mut CampLayout) {
    for settled in &mut layout.households {
        let Some(owner) = household(settlement, settled) else {
            continue;
        };
        if owner.lasting && due(owner, settled) == 0 {
            continue;
        }
        for building in &mut settled.buildings {
            building.stage = match building.stage {
                Stage::Thriving => Stage::Struggling,
                Stage::Struggling => Stage::Shuttered,
                Stage::Shuttered | Stage::Ruin if owner.lasting => Stage::Shuttered,
                Stage::Shuttered | Stage::Ruin => Stage::Ruin,
            };
        }
    }
}

/// What a household costs once it opens: its richest rung.
fn opening(household: &Household) -> u64 {
    household
        .tiers
        .len()
        .checked_sub(1)
        .map_or(household.upkeep, |top| household.due(top))
}

/// The newcomer income and size draw, if one can be kept: a base trade by the tags of income,
/// else a service trade by the camp's size. Only a household whose upkeep, on top of what
/// stands, income covers; the fewest of its kind standing first, then catalogue order.
fn draw<'a>(
    settlement: &'a Settlement,
    layout: &CampLayout,
    income: &Sales,
    owed: u64,
) -> Option<&'a Household> {
    let standing = |h: &Household| {
        layout
            .households
            .iter()
            .filter(|s| s.kind == h.id && stage_of(s) != Stage::Ruin)
            .count()
    };
    let size = layout
        .households
        .iter()
        .filter(|s| stage_of(s) != Stage::Ruin)
        .count();
    // There is always an inn: the first newcomer, or a replacement, needs no income.
    if let Some(inn) = settlement
        .households
        .iter()
        .find(|h| h.lasting && !layout.households.iter().any(|s| s.kind == h.id))
    {
        return Some(inn);
    }
    let can = |h: &&Household| {
        !(h.once && layout.households.iter().any(|s| s.kind == h.id))
            && owed + opening(h) <= income.total()
    };
    let mut tags = [Tag::Ore, Tag::Food, Tag::Trophy, Tag::Goods];
    tags.sort_by_key(|&tag| std::cmp::Reverse(income.of(tag)));
    let by_tag = tags
        .into_iter()
        .filter(|&tag| income.of(tag) > 0)
        .find_map(|tag| {
            settlement
                .households
                .iter()
                .filter(|h| h.trade == Trade::Base(tag))
                .filter(can)
                .min_by_key(|h| standing(h))
        });
    by_tag.or_else(|| {
        settlement
            .households
            .iter()
            .filter(|h| h.trade == Trade::Service && size >= h.from)
            .filter(can)
            .min_by_key(|h| standing(h))
    })
}

/// One cycle over the camp: decline if upkeep went unpaid, else at most one newcomer, who
/// settles through camp-growth's `settle` or waits.
fn advance(state: &GameState, layout: &CampLayout, paid: bool, owed: u64) -> CampLayout {
    let settlement = camp::settlement(&state.blueprints);
    let mut layout = layout.clone();
    if !paid {
        decline(settlement, &mut layout);
        return layout;
    }
    let income = income(purse(state));
    let (Some(camp), Some(newcomer)) = (
        camp::camp(&state.blueprints),
        draw(settlement, &layout, &income, owed),
    ) else {
        return layout;
    };
    let id = camp::household::next_id(&layout);
    let mut rng = camp::seed(state.seed, u64::from(id), id);
    match camp::settle(&layout, camp, &state.blueprints, newcomer, &mut rng) {
        Ok(grown) => grown,
        Err(_) => layout,
    }
}

/// One homecoming's cycle (docs/plans/prosperity.md, A cycle is one homecoming): what was
/// sold since the last one joins income, upkeep is paid from the purse, and the camp then
/// declines if it could not be, or draws at most one newcomer if it could. Randomness is only
/// `settle`'s, seeded by the camp's next household, so the same purse and camp give the same
/// cycle.
pub(crate) fn cycle(state: &mut GameState) {
    let window = prosperity(&state.blueprints).window;
    let layout = camp::layout(state);
    let owed = upkeep(camp::settlement(&state.blueprints), &layout);
    let purse = &mut state.beside().kept.purse;
    let sold = std::mem::take(&mut purse.sold);
    purse.income.insert(0, sold);
    purse.income.truncate(window);
    // Unpaid is a purse short of the bill, income short of it, or none at all: with no income
    // even a shuttered building (no bill) keeps falling.
    let paid = purse.coin >= owed;
    purse.coin = purse.coin.saturating_sub(owed);
    let layout = advance(state, &layout, paid, owed);
    camp::set_layout(state, layout);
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

    /// Homecomings of `haul` ore each, the purse topped up so upkeep is always paid; the
    /// camp's households after each.
    fn grown(seed: u64, haul: u32, cycles: usize) -> Vec<usize> {
        let mut state = camp(seed);
        let mut sizes = Vec::new();
        for _ in 0..cycles {
            state.beside().kept.purse.coin = 10_000;
            sold(&mut state, haul);
            cycle(&mut state);
            sizes.push(camp::layout(&state).households.len());
        }
        sizes
    }

    #[test]
    fn at_most_one_newcomer_a_cycle_and_none_without_income() {
        let sizes = grown(5, 60, 8);
        assert!(sizes.windows(2).all(|w| w[1] <= w[0] + 1));
        assert!(sizes[0] <= 1);
        assert!(sizes.last().copied().unwrap_or(0) > 1, "{sizes:?}");
    }

    #[test]
    fn the_camp_stops_growing_once_upkeep_meets_income() {
        let state = camp(5);
        let settlement = camp::settlement(&state.blueprints);
        let sizes = grown(5, 24, 24);
        let end = sizes.last().copied().unwrap_or(0);
        assert!(end > 1, "{sizes:?}");
        assert_eq!(sizes[sizes.len() - 6], end, "still growing: {sizes:?}");
        // And richer income grows it further.
        let richer = grown(5, 80, 24);
        assert!(
            richer.last().copied().unwrap_or(0) > end,
            "{richer:?} {sizes:?}"
        );
        // Upkeep stays within income.
        let mut state = camp(5);
        for _ in 0..24 {
            state.beside().kept.purse.coin = 10_000;
            sold(&mut state, 24);
            cycle(&mut state);
        }
        let layout = camp::layout(&state);
        assert!(upkeep(settlement, &layout) <= income(purse(&state)).total());
    }

    #[test]
    fn with_income_cut_buildings_decline_a_stage_a_cycle_and_the_inn_stays() {
        let mut state = camp(5);
        for _ in 0..10 {
            state.beside().kept.purse.coin = 10_000;
            sold(&mut state, 60);
            cycle(&mut state);
        }
        let stages = |state: &GameState| -> Vec<(String, Stage)> {
            camp::layout(state)
                .households
                .iter()
                .map(|s| (s.kind.clone(), stage_of(s)))
                .collect()
        };
        assert!(stages(&state).iter().any(|(k, _)| k != "the inn"));
        state.beside().kept.purse.coin = 0;
        let mut seen = vec![stages(&state)];
        for _ in 0..4 {
            cycle(&mut state);
            seen.push(stages(&state));
        }
        // One stage a cycle: none skips one.
        for pair in seen.windows(2) {
            for (before, after) in pair[0].iter().zip(&pair[1]) {
                assert!(rank(after.1) <= rank(before.1) + 1, "{seen:?}");
            }
        }
        let last = &seen[seen.len() - 1];
        assert!(
            last.iter()
                .filter(|(k, _)| k != "the inn")
                .all(|(_, s)| *s == Stage::Shuttered),
            "{seen:?}"
        );
        let inn = last
            .iter()
            .find(|(k, _)| k == "the inn")
            .expect("the inn stays");
        assert_ne!(inn.1, Stage::Ruin);
    }

    #[test]
    fn the_inn_has_stages_and_its_lean_to_is_free() {
        let state = camp(5);
        let inn = camp::settlement(&state.blueprints)
            .households
            .iter()
            .find(|h| h.lasting)
            .expect("an inn lasts");
        let names: Vec<&str> = inn.tiers.iter().map(|t| t.name.as_str()).collect();
        assert_eq!(names, ["lean-to", "alehouse", "crossroads inn"]);
        assert_eq!(inn.due(0), 0);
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
