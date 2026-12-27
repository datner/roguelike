//! Prosperity (docs/plans/prosperity.md): what a dive brings home becomes coin in the camp's
//! purse, and each homecoming runs a cycle over it. The purse is the lineage's (`Kept.purse`,
//! `Lineage.purse`), one number for many pockets.

use hecs::Entity;
use serde::Deserialize;

use crate::base::blueprint::BlueprintError;
use crate::base::camp::layout::{Filled, Settled, Site, SlotState, Stage};
use crate::base::camp::{self, CampLayout, Fill, Household, Settlement, Slot, Tier, Trade};
use crate::base::components::Name;
use crate::base::dive::Place;
use crate::base::entity::{Furniture, Made, Note, Position};
use crate::base::grammar::Subject;
use crate::base::resolve::{Mutate, Resolve};
use crate::base::spawn::Spawn;
use crate::base::state::{GameState, LineKind};
use crate::base::telling::{Fact, Facts, keeper};
use crate::base::worth::Tag;
use crate::base::worth::{Purse, Sales, Worth};

/// How the camp's economy is tuned (`data/prosperity.ron`).
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Prosperity {
    /// How many homecomings income remembers: "the last few".
    pub window: usize,
    /// How many sites may stand open at once: "two or three at most".
    #[serde(default = "three")]
    pub sites: usize,
    /// How many homecomings an ordered slot takes to arrive: "a few cycles".
    #[serde(default = "three_cycles")]
    pub arrives: u32,
    /// How many homecomings' upkeep the purse holds before the keeper calls it full.
    #[serde(default = "three_cycles")]
    pub full: u32,
}

fn three() -> usize {
    3
}

fn three_cycles() -> u32 {
    3
}

static NONE: Prosperity = Prosperity {
    window: 1,
    sites: 3,
    arrives: 3,
    full: 3,
};

/// Content without `prosperity.ron` remembers a single homecoming.
impl Default for Prosperity {
    fn default() -> Self {
        NONE.clone()
    }
}

/// The content's tuning, or the default.
pub fn prosperity(blueprints: &crate::base::blueprints::Blueprints) -> &Prosperity {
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
    if prosperity.sites == 0 {
        return Err(BlueprintError::BadLegacy(
            "prosperity.ron: at least one site must be able to open".into(),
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
    if household.tiers.is_empty() {
        let open = rank(stage_of(settled)) < 2;
        return if open { household.upkeep } else { 0 };
    }
    household.due(rung(household, settled))
}

/// The tier a lasting household stands at: a rung down from its best for each stage it fell.
fn rung(household: &Household, settled: &Settled) -> usize {
    let top = household.tiers.len().saturating_sub(1);
    top - rank(stage_of(settled)).min(top)
}

/// The tier of the inn standing in `layout`; `None` with no inn.
fn inn<'a>(settlement: &'a Settlement, layout: &CampLayout) -> Option<&'a Tier> {
    layout.households.iter().find_map(|settled| {
        let owner = household(settlement, settled).filter(|owner| owner.lasting)?;
        owner.tiers.get(rung(owner, settled))
    })
}

/// Whether the inn standing now locks the stash up: what a gap that begins now takes from it
/// (`legacy::Record::locked`).
pub(crate) fn locks(state: &GameState) -> bool {
    inn(camp::settlement(&state.blueprints), &camp::layout(state)).is_some_and(|tier| tier.locks)
}

/// What `names` (blueprint names) are worth to the camp together.
pub(crate) fn worth_of(blueprints: &crate::base::blueprints::Blueprints, names: &[String]) -> u64 {
    let worths = blueprints.worths();
    names
        .iter()
        .filter_map(|name| blueprints.id(name))
        .filter_map(|id| worths.iter().find(|(of, _)| *of == id))
        .map(|(_, worth)| u64::from(worth.value))
        .sum()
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

/// Time passing across a gap between lives (`legacy::after_gap`): the camp declines by the
/// gap's size (a longer gap does at least what a shorter one does, and the inn is never past
/// shuttered), the purse drains, and food on site piles rots when the gap says so.
pub(crate) fn pass(
    blueprints: &crate::base::blueprints::Blueprints,
    layout: &mut CampLayout,
    purse: &mut Purse,
    gap: &crate::base::legacy::Gap,
) {
    use crate::base::legacy::Fall;
    let settlement = camp::settlement(blueprints);
    match gap.fall {
        Fall::Stage => decline(settlement, layout),
        Fall::Shutter | Fall::Ruin => {
            let floor = if gap.fall == Fall::Ruin {
                Stage::Ruin
            } else {
                Stage::Shuttered
            };
            for settled in &mut layout.households {
                let Some(owner) = household(settlement, settled) else {
                    continue;
                };
                let lasting = owner.lasting;
                for building in &mut settled.buildings {
                    let to = if lasting { Stage::Shuttered } else { floor };
                    if rank(building.stage) < rank(to) {
                        building.stage = to;
                    }
                }
            }
        }
    }
    purse.coin -= purse.coin * u64::from(gap.drain.min(100)) / 100;
    if gap.rots {
        let food: Vec<String> = blueprints
            .worths()
            .into_iter()
            .filter(|(_, worth)| worth.tag == Tag::Food)
            .filter_map(|(id, _)| blueprints.by_id(id)?.noun().map(str::to_string))
            .collect();
        for site in &mut layout.sites {
            site.pile.retain(|name| !food.contains(name));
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

/// The households standing and staked: a site counts as its household for who may come next.
fn present(layout: &CampLayout) -> impl Iterator<Item = &Settled> {
    layout
        .households
        .iter()
        .chain(layout.sites.iter().map(|site| &site.settled))
}

/// Whether `kind` is on the camp as itself or as its found variant (`Household::found`).
fn is_kind(settlement: &Settlement, settled: &Settled, kind: &Household) -> bool {
    settled.kind == kind.id
        || household(settlement, settled).is_some_and(|h| {
            settlement
                .households
                .iter()
                .any(|base| base.id == kind.id && base.found.as_deref() == Some(h.id.as_str()))
        })
}

/// A household that only a find makes: some other's found variant, never drawn itself.
fn variant(settlement: &Settlement, household: &Household) -> bool {
    settlement
        .households
        .iter()
        .any(|h| h.found.as_deref() == Some(household.id.as_str()))
}

/// The newcomer income and size draw, if one can be kept: a base trade by the tags of income,
/// else a service trade by the camp's size. Only a household whose upkeep, on top of what
/// stands and what its sites will cost, income covers; the fewest of its kind standing first,
/// then catalogue order.
fn draw<'a>(
    settlement: &'a Settlement,
    layout: &CampLayout,
    income: &Sales,
    owed: u64,
) -> Option<&'a Household> {
    let staked: u64 = layout
        .sites
        .iter()
        .filter_map(|site| household(settlement, &site.settled).map(opening))
        .sum();
    let owed = owed + staked;
    let standing = |h: &Household| {
        present(layout)
            .filter(|s| is_kind(settlement, s, h) && stage_of(s) != Stage::Ruin)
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
        .find(|h| h.lasting && !present(layout).any(|s| is_kind(settlement, s, h)))
    {
        return Some(inn);
    }
    let can = |h: &&Household| {
        !variant(settlement, h)
            && !(h.once && present(layout).any(|s| is_kind(settlement, s, h)))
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

/// Stakes `newcomer`'s lot: camp-growth's `settle` places its buildings, and the household is
/// held back as a site with an empty list. `None` when it cannot settle: it waits.
fn stake(
    blueprints: &crate::base::blueprints::Blueprints,
    seed: u64,
    layout: &CampLayout,
    newcomer: &Household,
) -> Option<CampLayout> {
    let camp = camp::camp(blueprints)?;
    let id = camp::household::next_id(layout);
    let mut rng = camp::seed(seed, u64::from(id), id);
    let mut grown = camp::settle(layout, camp, blueprints, newcomer, &mut rng).ok()?;
    let at = grown.households.iter().position(|s| s.id == id)?;
    let settled = grown.households.remove(at);
    let door = settled.buildings.first().map(|b| b.door_out)?;
    grown.sites.push(Site {
        at: door,
        slots: vec![SlotState::default(); newcomer.slots.len()],
        settled,
        pile: Vec::new(),
    });
    Some(grown)
}

/// Ordered slots come a cycle nearer; one whose wait is over is in.
fn arrive(layout: &mut CampLayout) {
    for state in layout.sites.iter_mut().flat_map(|site| &mut site.slots) {
        if state.filled.is_some() {
            continue;
        }
        match state.ordered {
            Some(0 | 1) => {
                state.ordered = None;
                state.filled = Some(Filled::Bought);
            }
            Some(n) => state.ordered = Some(n - 1),
            None => {}
        }
    }
}

/// The purse orders every open slot coin can fill that it can pay for, oldest site first.
fn order(settlement: &Settlement, layout: &mut CampLayout, coin: &mut u64, arrives: u32) {
    for site in &mut layout.sites {
        let Some(owner) = household(settlement, &site.settled) else {
            continue;
        };
        for (slot, state) in owner.slots.iter().zip(&mut site.slots) {
            let buyable = matches!(slot.fill, Fill::Either | Fill::Bought);
            if buyable && state.filled.is_none() && state.ordered.is_none() && slot.price <= *coin {
                *coin -= slot.price;
                state.ordered = Some(arrives);
            }
        }
    }
}

/// Raises the inn in a camp that has none: a first character who never came home left no cycle
/// to raise it, and whoever comes next finds it kept (`telling::keeper`). Content with no keeper
/// waits for the first homecoming's cycle, as before her.
pub(crate) fn raise_inn(
    blueprints: &crate::base::blueprints::Blueprints,
    seed: u64,
    layout: &mut CampLayout,
) {
    let settlement = camp::settlement(blueprints);
    let kept = camp::camp(blueprints).is_some_and(|camp| camp.keeper.is_some());
    if !kept || inn(settlement, layout).is_some() {
        return;
    }
    let lasting = settlement.households.iter().find(|h| h.lasting);
    if let Some(grown) = lasting.and_then(|inn| stake(blueprints, seed, layout, inn)) {
        *layout = grown;
        open(settlement, layout);
    }
}

/// Every site whose list is full opens: its household stands, as its found variant if a find
/// filled a slot coin could have (the forge-stone in place of the anvil).
fn open(settlement: &Settlement, layout: &mut CampLayout) {
    let (full, open): (Vec<Site>, Vec<Site>) = std::mem::take(&mut layout.sites)
        .into_iter()
        .partition(|site| site.slots.iter().all(|s| s.filled.is_some()));
    layout.sites = open;
    for site in full {
        let mut settled = site.settled;
        if let Some(owner) = household(settlement, &settled) {
            let found = owner
                .slots
                .iter()
                .zip(&site.slots)
                .any(|(slot, s)| slot.fill == Fill::Either && s.filled == Some(Filled::Found));
            if found && let Some(variant) = &owner.found {
                settled.kind = variant.clone();
            }
        }
        layout.households.push(settled);
    }
}

/// One cycle over the camp: orders arrive; then decline if upkeep went unpaid, else at most
/// one newcomer, who stakes a site through camp-growth's `settle` (or waits) while fewer than
/// the cap stand open, and the purse orders what it can; full sites open.
fn advance(state: &GameState, layout: &CampLayout, paid: bool, owed: u64) -> (CampLayout, u64) {
    let settlement = camp::settlement(&state.blueprints);
    let tuning = prosperity(&state.blueprints);
    let mut coin = purse(state).coin;
    let mut layout = layout.clone();
    arrive(&mut layout);
    if paid {
        let income = income(purse(state));
        if layout.sites.len() < tuning.sites
            && let Some(newcomer) = draw(settlement, &layout, &income, owed)
            && let Some(grown) = stake(&state.blueprints, state.seed, &layout, newcomer)
        {
            layout = grown;
        }
        order(settlement, &mut layout, &mut coin, tuning.arrives);
    } else {
        decline(settlement, &mut layout);
    }
    open(settlement, &mut layout);
    (layout, coin)
}

/// Where the keeper stands in the inn: the free floor cell with the fewest free cells beside it
/// (ties by row, then column) and none of them a door, so she never stands in the way through.
pub(crate) fn inn_corner(state: &GameState) -> Option<(i32, i32)> {
    use crate::base::camp::layout::ShellTile;
    let settlement = camp::settlement(&state.blueprints);
    let layout = camp::layout(state);
    let settled = layout
        .households
        .iter()
        .find(|settled| household(settlement, settled).is_some_and(|owner| owner.lasting))?;
    let front = settled.buildings.first()?;
    let tile = |at: (i32, i32)| {
        front
            .tiles
            .iter()
            .find(|(cell, _)| *cell == at)
            .map(|(_, tile)| *tile)
    };
    let free = |at: (i32, i32)| {
        tile(at) == Some(ShellTile::Floor) && !front.pieces.iter().any(|(cell, _)| *cell == at)
    };
    let beside = |(x, y): (i32, i32)| [(x, y - 1), (x - 1, y), (x + 1, y), (x, y + 1)];
    front
        .tiles
        .iter()
        .map(|(at, _)| *at)
        .filter(|&at| free(at))
        .filter(|&at| {
            !beside(at)
                .iter()
                .any(|&cell| matches!(tile(cell), Some(ShellTile::Door | ShellTile::OpenSide)))
        })
        .min_by_key(|&(x, y)| {
            let open = beside((x, y)).iter().filter(|&&cell| free(cell)).count();
            (open, y, x)
        })
}

/// How the camp stands, as the keeper knows it (`telling::keeper`): the purse against the bill,
/// whether anything sold, and who is in trouble. `None` with no inn standing, so no keeper.
/// The bill is at least the inn's at its best: a camp that has fallen owes less, and a purse that
/// could not raise it again must not read as full.
pub(crate) fn standing(state: &GameState) -> Option<Facts> {
    let settlement = camp::settlement(&state.blueprints);
    let layout = camp::layout(state);
    let inn = layout
        .households
        .iter()
        .filter_map(|settled| household(settlement, settled))
        .find(|owner| owner.lasting)?;
    let best = inn.due(inn.tiers.len().saturating_sub(1));
    let bill = upkeep(settlement, &layout).max(best);
    let full = bill.saturating_mul(u64::from(prosperity(&state.blueprints).full));
    let purse = purse(state);
    let mut facts = Facts::default();
    let held = match purse.coin {
        0 => Fact::PurseEmpty,
        coin if coin < bill => Fact::PurseLow,
        coin if coin < full => Fact::PurseEnough,
        _ => Fact::PurseFull,
    };
    facts.add(held, 80);
    let sold = purse.income.first().is_some_and(|s| *s != Sales::default());
    facts.add(if sold { Fact::Sold } else { Fact::Unsold }, 50);
    // The inn is left out: she keeps it, and at its lowest it is still open.
    let first = |stage: Stage| {
        layout
            .households
            .iter()
            .find(|s| stage_of(s) == stage && household(settlement, s).is_some_and(|h| !h.lasting))
            .map(|s| s.kind.clone())
    };
    if let Some(household) = first(Stage::Struggling) {
        facts.add(Fact::Struggling { household }, 80);
    }
    if let Some(household) = first(Stage::Shuttered) {
        facts.add(Fact::Shuttered { household }, 70);
    }
    Some(facts)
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
    let (layout, coin) = advance(state, &layout, paid, owed);
    state.beside().kept.purse.coin = coin;
    camp::set_layout(state, layout);
}

/// Where a find of `tag` goes on the site `actor` stands at or beside: the site and the first
/// slot of its list still wanting that tag. Delivering is at camp, of a carried thing with
/// worth; shared by the applier, `reject_input` and the inventory's offer.
pub(crate) fn deliverable(
    state: &GameState,
    actor: Entity,
    item: Entity,
) -> Result<(usize, usize, Worth), &'static str> {
    if state.place != Place::Camp {
        return Err("There is nothing to build down here.");
    }
    if !crate::base::holding::carried(state.reads(), actor).contains(&item) {
        return Err("You do not carry that.");
    }
    let worth = *state
        .part::<Worth>(item)
        .ok_or("Nobody at camp would build with that.")?;
    let at = state
        .part::<Position>(actor)
        .map(|p| (p.x, p.y))
        .ok_or("There is no site beside you.")?;
    let layout = camp::layout(state);
    let settlement = camp::settlement(&state.blueprints);
    let near = |site: &&Site| (site.at.0 - at.0).abs() <= 1 && (site.at.1 - at.1).abs() <= 1;
    let (index, site) = layout
        .sites
        .iter()
        .enumerate()
        .find(|(_, site)| near(site))
        .ok_or("There is no site beside you.")?;
    let owner = household(settlement, &site.settled).ok_or("There is no site beside you.")?;
    let slot = owner
        .slots
        .iter()
        .zip(&site.slots)
        .position(|(slot, s)| {
            s.filled.is_none() && slot.takes.is_some_and(|takes| takes.tag == worth.tag)
        })
        .ok_or("The site does not want that.")?;
    Ok((index, slot, worth))
}

/// `Deliver`'s applier: the find goes to the site's pile, never sold, and counts toward its
/// slot; enough of it fills the slot at once, even one already ordered.
pub(crate) fn deliver(r: &mut Resolve<'_>, actor: Entity, item: Entity) {
    let Ok((index, slot, worth)) = deliverable(r.state(), actor, item) else {
        return;
    };
    let settlement = camp::settlement(&r.state().blueprints);
    let mut layout = camp::layout(r.state());
    let Some(site) = layout.sites.get_mut(index) else {
        return;
    };
    let name = r
        .state()
        .part::<Name>(item)
        .map_or_else(|| "thing".to_string(), |n| n.0.clone());
    let takes = household(settlement, &site.settled)
        .and_then(|h| h.slots.get(slot))
        .and_then(|s| s.takes)
        .map_or(0, |t| t.worth);
    if let Some(state) = site.slots.get_mut(slot) {
        state.delivered = state.delivered.saturating_add(worth.value);
        if state.delivered >= takes {
            state.filled = Some(Filled::Found);
            state.ordered = None;
        }
    }
    site.pile.push(name);
    let at = site.at;
    let words = list(settlement, site);
    let who = Subject::of(r.state().reads(), actor);
    let message = who.sentence("deliver", Subject::of(r.state().reads(), item).noun());
    r.beside().log.push(message);
    r.beside().given.insert(layout);
    if let Some(pile) = pile_at(r.state(), at) {
        r.give(pile, Note(words));
    }
    r.unstow(actor, item);
    r.drop_with_holdings(item);
}

/// The furniture on a site's spot: its pile, which looking reads the list from.
fn pile_at(state: &GameState, at: (i32, i32)) -> Option<Entity> {
    state
        .select::<(Entity, &Position, &Furniture)>()
        .iter()
        .find(|(_, pos, _)| (pos.x, pos.y) == at)
        .map(|(entity, ..)| entity)
}

/// What finds of `tag` are called on a site's list.
fn finds(tag: Tag) -> &'static str {
    match tag {
        Tag::Ore => "ore",
        Tag::Food => "food",
        Tag::Trophy => "trophies",
        Tag::Goods => "goods",
    }
}

/// How far one slot has come, in words: the player reads the camp, never a number.
fn slot_words(slot: &Slot, state: &SlotState) -> String {
    let what = &slot.what;
    let how = match (state.filled, state.ordered, slot.takes) {
        (Some(_), ..) => "in".to_string(),
        (None, Some(_), _) => "on its way".to_string(),
        (None, None, Some(takes)) if state.delivered > 0 => {
            format!("some {} from below brought", finds(takes.tag))
        }
        (None, None, Some(takes)) if slot.fill == Fill::Found => {
            format!("{} from below", finds(takes.tag))
        }
        (None, None, Some(takes)) => format!("{} from below, or bought", finds(takes.tag)),
        (None, None, None) => "to be bought".to_string(),
    };
    format!("{what} ({how})")
}

/// A site's list as its pile shows it: who will build, and each slot exactly.
/// [Claude] draft wording.
pub(crate) fn list(settlement: &Settlement, site: &Site) -> String {
    let slots: Vec<String> = household(settlement, &site.settled)
        .map(|owner| {
            owner
                .slots
                .iter()
                .zip(&site.slots)
                .map(|(slot, state)| slot_words(slot, state))
                .collect()
        })
        .unwrap_or_default();
    let pile = if site.pile.is_empty() {
        String::new()
    } else {
        format!(" Piled here: {}.", site.pile.join(", "))
    };
    format!(
        "A staked lot: {} builds here once it has {}.{pile}",
        site.settled.kind,
        slots.join(", ")
    )
}

/// Each site's pile on the camp floor, at its spot, carrying its list.
pub(crate) fn place_sites(state: &mut GameState) -> Result<(), BlueprintError> {
    let layout = camp::layout(state);
    let settlement = camp::settlement(&state.blueprints);
    let piles: Vec<((i32, i32), String)> = layout
        .sites
        .iter()
        .map(|site| (site.at, list(settlement, site)))
        .collect();
    for ((x, y), words) in piles {
        state.spawn(
            crate::base::spawn::Spawn::blueprint("BuildingSite")
                .at(x, y)
                .with(Note(words)),
        )?;
    }
    Ok(())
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
    let credit = &mut r.beside().kept.credit;
    *credit = credit.saturating_add(u64::from(worth.value));
    r.unstow(actor, item);
    r.drop_with_holdings(item);
}

/// The proof the keeper gives for a character's own box (`data/entities/Tally.ron`).
pub(crate) const TALLY: &str = "Tally";
/// A dead predecessor's, found on their remains or in their ruin: it opens the box they left.
pub(crate) const OLD_TALLY: &str = "OldTally";

/// Why the keeper's box stays shut: something plainly amiss, or a thing she says herself.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum No {
    Plain(&'static str),
    Keeper(Fact),
}

impl No {
    /// As the log tells it.
    pub(crate) fn tell(&self, state: &mut GameState) {
        match self {
            Self::Plain(why) => state.log.push(*why),
            Self::Keeper(fact) => match keeper::of_box(state, fact.clone()) {
                Some(said) => state.log.push_kind(said, LineKind::Speech),
                None => state.log.push("The innkeeper will not."),
            },
        }
    }
}

fn made(state: &GameState, item: Entity) -> Option<String> {
    state.part::<Made>(item).map(|made| made.0.clone())
}

/// Whether `item` is a tally, so showing it to the keeper is worth offering.
pub(crate) fn is_tally(state: &GameState, item: Entity) -> bool {
    made(state, item).is_some_and(|name| name == TALLY || name == OLD_TALLY)
}

/// What `actor` must have to do anything with the keeper's box and `item`: be at camp with the
/// thing carried, and an inn there. The inn's tier.
fn at_the_inn(state: &GameState, actor: Entity, item: Entity) -> Result<&Tier, No> {
    if state.place != Place::Camp {
        return Err(No::Plain("There is no innkeeper down here."));
    }
    if !crate::base::holding::carried(state.reads(), actor).contains(&item) {
        return Err(No::Plain("You do not carry that."));
    }
    let tier = inn(camp::settlement(&state.blueprints), &camp::layout(state))
        .ok_or(No::Plain("There is no inn here yet."))?;
    if !keeper::is_here(state) {
        return Err(No::Plain("Nobody keeps the inn yet."));
    }
    Ok(tier)
}

/// The fee for putting `item` in `actor`'s box, or why it cannot go in; shared by the applier
/// and `reject_input`. The box keeps names, as the lineage does, so nothing that holds other
/// things goes in full.
pub(crate) fn depositable(state: &GameState, actor: Entity, item: Entity) -> Result<u64, No> {
    let tier = at_the_inn(state, actor, item)?;
    if is_tally(state, item) || made(state, item).is_none() {
        return Err(No::Plain("That is not for the box."));
    }
    let reads = state.reads();
    if !crate::base::holding::carried(reads, item).is_empty()
        || !crate::base::holding::attached(reads, item).is_empty()
    {
        return Err(No::Plain("Empty it first."));
    }
    let kept = state.kept();
    let strongbox = tier.strongbox.ok_or(No::Keeper(Fact::BoxNone))?;
    if kept.own_box.len() >= strongbox.holds {
        return Err(No::Keeper(Fact::BoxFull));
    }
    if kept.credit < strongbox.fee {
        return Err(No::Keeper(Fact::BoxShort));
    }
    Ok(strongbox.fee)
}

/// Whether the inventory offers the box for `item`: the keeper has one, or has the player's own
/// from before the inn fell. What she then refuses, she says.
pub(crate) fn offers_box(state: &GameState, item: Entity) -> bool {
    match depositable(state, state.player(), item) {
        Ok(_) => true,
        Err(No::Plain(_)) => false,
        Err(No::Keeper(Fact::BoxNone)) => !state.kept().own_box.is_empty(),
        Err(No::Keeper(_)) => true,
    }
}

/// `Deposit`'s applier: the thing goes into the character's box and the fee comes off their
/// credit, moving no coin: the sale's is in the purse already. The first gets them the tally.
pub(crate) fn deposit(r: &mut Resolve<'_>, actor: Entity, item: Entity) {
    let Ok(fee) = depositable(r.state(), actor, item) else {
        return;
    };
    let Some(name) = made(r.state(), item) else {
        return;
    };
    let who = Subject::of(r.state().reads(), actor);
    let what = Subject::of(r.state().reads(), item).noun().to_string();
    r.beside()
        .log
        .push(who.sentence("leave", &format!("{what} with the innkeeper")));
    let kept = &mut r.beside().kept;
    kept.credit = kept.credit.saturating_sub(fee);
    kept.own_box.push(name);
    r.unstow(actor, item);
    r.drop_with_holdings(item);
    let held = crate::base::holding::carried(r.state().reads(), actor)
        .into_iter()
        .any(|thing| made(r.state(), thing).is_some_and(|name| name == TALLY));
    if !held && let Err(err) = r.spawn(Spawn::blueprint(TALLY).carried_by(actor)) {
        r.beside().log.push(format!("There is no tally: {err}."));
    }
    if let Some(said) = keeper::of_box(r.state(), Fact::BoxTaken) {
        r.beside().log.push_kind(said, LineKind::Speech);
    }
}

/// The keeper's word at a homecoming that the last life's box still waits, while it does.
pub(crate) fn box_waits(state: &GameState) -> Option<String> {
    if state.kept().left_box.is_empty() {
        return None;
    }
    inn(camp::settlement(&state.blueprints), &camp::layout(state))?;
    keeper::of_box(state, Fact::BoxWaits)
}

/// Whether `actor` can have a box for the tally `item`, or why not; shared by the applier and
/// `reject_input`. Any inn hands one over, whatever tier it has fallen to.
pub(crate) fn claimable(state: &GameState, actor: Entity, item: Entity) -> Result<(), No> {
    at_the_inn(state, actor, item)?;
    let kept = state.kept();
    let held = match made(state, item).as_deref() {
        Some(TALLY) => &kept.own_box,
        Some(OLD_TALLY) => &kept.left_box,
        _ => return Err(No::Plain("That opens no box.")),
    };
    if held.is_empty() {
        return Err(No::Keeper(Fact::BoxGone));
    }
    Ok(())
}

/// `Claim`'s applier: the tally is given up and all its box held goes into the pack.
pub(crate) fn claim(r: &mut Resolve<'_>, actor: Entity, item: Entity) {
    if claimable(r.state(), actor, item).is_err() {
        return;
    }
    let own = made(r.state(), item).is_some_and(|name| name == TALLY);
    let kept = &mut r.beside().kept;
    let things = std::mem::take(if own {
        &mut kept.own_box
    } else {
        &mut kept.left_box
    });
    let mut taken = Vec::new();
    for name in &things {
        // A name content no longer has is skipped (ADR 0026).
        if r.state().blueprints.id(name).is_none() {
            continue;
        }
        if let Ok(thing) = r.spawn(Spawn::blueprint(name).carried_by(actor)) {
            taken.push(Subject::of(r.state().reads(), thing).noun().to_string());
        }
    }
    r.unstow(actor, item);
    r.drop_with_holdings(item);
    r.beside().log.push(if taken.is_empty() {
        "Nothing in the box has lasted.".to_string()
    } else {
        format!("You give up the tally and take {}.", taken.join(", "))
    });
    if let Some(said) = keeper::of_box(r.state(), Fact::BoxHanded) {
        r.beside().log.push_kind(said, LineKind::Speech);
    }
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

    /// A camp whose inn stands `fallen` stages below its best.
    fn with_inn(seed: u64, fallen: Stage) -> GameState {
        let mut state = camp(seed);
        cycle(&mut state);
        set_inn(&mut state, fallen);
        state.beside().kept.keeper = Some(seed);
        state
    }

    fn set_inn(state: &mut GameState, fallen: Stage) {
        let mut layout = camp::layout(state);
        let settlement = camp::settlement(&state.blueprints);
        let inn = layout
            .households
            .iter_mut()
            .find(|s| household(settlement, s).is_some_and(|h| h.lasting))
            .expect("an inn stands");
        for building in &mut inn.buildings {
            building.stage = fallen;
        }
        camp::set_layout(state, layout);
    }

    /// Hands the player a `name` and does `act` with it.
    fn with_new(state: &mut GameState, name: &str, act: fn(ItemRef) -> crate::input::PlayerAction) {
        let player = state.player();
        let thing = state
            .spawn(Spawn::blueprint(name).carried_by(player))
            .unwrap();
        let item = ItemRef::of(state.reads(), thing).unwrap();
        crate::time::take_turn(state, act(item));
    }

    /// Shows the keeper the carried `tally`.
    fn show(state: &mut GameState, tally: &str) {
        let item = carries(state, tally)[0];
        let item = ItemRef::of(state.reads(), item).unwrap();
        crate::time::take_turn(state, crate::input::PlayerAction::Claim(item));
    }

    fn carries(state: &GameState, name: &str) -> Vec<Entity> {
        crate::base::holding::carried(state.reads(), state.player())
            .into_iter()
            .filter(|&thing| made(state, thing).is_some_and(|n| n == name))
            .collect()
    }

    fn strongbox(state: &GameState) -> camp::Strongbox {
        inn(camp::settlement(&state.blueprints), &camp::layout(state))
            .and_then(|tier| tier.strongbox)
            .expect("a crossroads inn keeps a box")
    }

    use crate::input::PlayerAction::Deposit;

    /// A life with a full box at a crossroads inn.
    fn with_box(seed: u64) -> GameState {
        let mut state = with_inn(seed, Stage::Thriving);
        let strongbox = strongbox(&state);
        state.beside().kept.credit = strongbox.fee * strongbox.holds as u64;
        for _ in 0..strongbox.holds {
            with_new(&mut state, "Ironstone", Deposit);
        }
        assert_eq!(state.kept().own_box.len(), strongbox.holds);
        state
    }

    #[test]
    fn the_credit_is_what_was_sold_and_lapses_at_the_next_dive() {
        let mut state = with_inn(3, Stage::Thriving);
        let (worth, _) = sell_one(&mut state, "Ironstone");
        assert_eq!(state.kept().credit, u64::from(worth.unwrap().value));
        let coin = purse(&state).coin;
        crate::dive::go(&mut state, "Caves".into(), "Stillness".into(), 1, 1);
        assert_eq!(state.kept().credit, 0);
        assert_eq!(purse(&state).coin, coin, "the coin stays the camp's");
    }

    #[test]
    fn a_fee_draws_on_the_credit_and_moves_no_coin() {
        let mut state = with_inn(3, Stage::Thriving);
        let fee = strongbox(&state).fee;
        let coin = purse(&state).coin;
        state.beside().kept.credit = fee * 2 - 1;
        with_new(&mut state, "Ironstone", Deposit);
        assert_eq!(state.kept().own_box, ["Ironstone"]);
        assert_eq!(state.kept().credit, fee - 1);
        assert_eq!(purse(&state).coin, coin);
        assert_eq!(carries(&state, TALLY).len(), 1, "the first gets the tally");
        let before = state.now;
        with_new(&mut state, "Ironstone", Deposit);
        assert_eq!(state.kept().own_box.len(), 1, "the credit is short");
        assert_eq!(state.now, before, "a refusal costs no time");
        assert!(crate::testkit::last_log(&state).ends_with("the innkeeper says."));
        assert_eq!(carries(&state, "Ironstone").len(), 1);
    }

    #[test]
    fn a_box_holds_three_things_and_gives_them_back_for_the_tally() {
        let mut state = with_box(3);
        assert_eq!(strongbox(&state).holds, 3);
        assert_eq!(carries(&state, TALLY).len(), 1, "one tally for the box");
        state.beside().kept.credit = 1000;
        with_new(&mut state, "Ironstone", Deposit);
        assert_eq!(state.kept().own_box.len(), 3, "full");
        let had = carries(&state, "Ironstone").len();
        show(&mut state, TALLY);
        assert_eq!(carries(&state, "Ironstone").len(), had + 3);
        assert!(state.kept().own_box.is_empty());
        assert!(carries(&state, TALLY).is_empty(), "given up");
    }

    #[test]
    fn a_fallen_inn_hands_the_box_over_but_takes_nothing_new() {
        for fallen in [Stage::Struggling, Stage::Shuttered] {
            let mut state = with_box(3);
            state.beside().kept.own_box.pop();
            set_inn(&mut state, fallen);
            state.beside().kept.credit = 1000;
            with_new(&mut state, "Ironstone", Deposit);
            assert_eq!(state.kept().own_box.len(), 2, "nothing new: {fallen:?}");
            assert_eq!(state.kept().credit, 1000);
            show(&mut state, TALLY);
            assert!(state.kept().own_box.is_empty(), "claimed: {fallen:?}");
        }
    }

    /// How a life with a full box ended.
    #[derive(Clone, Copy)]
    enum End {
        Below,
        AtCamp,
        Abandoned,
    }

    /// The next life, after `state`'s ended so and a gap that keeps `survives`%.
    fn next_life(state: &GameState, end: End, survives: u32) -> GameState {
        use crate::base::legacy::{Ending, Gap, Legacy, Lineage};
        let mut lineage = Lineage::default();
        crate::base::legacy::end(&mut lineage, state, "Ana");
        lineage.camp = camp::layout(state);
        let below = Place::Floor {
            dungeon: "Caves".into(),
            phase: "Stillness".into(),
            dive: 1,
            floor: 2,
        };
        let record = &mut lineage.records[0];
        assert!(!record.gear.iter().any(|name| name == TALLY));
        if !matches!(end, End::Abandoned) {
            record.ending = Ending::Died {
                by: "the goblin's blow".into(),
            };
        }
        if !matches!(end, End::AtCamp) {
            record.place = below;
        }
        let legacy = Legacy {
            keep: 3,
            per: 0,
            gaps: vec![Gap {
                name: "a season".into(),
                weight: 1,
                survives,
                ..Gap::default()
            }],
        };
        let data = crate::base::legacy::with_legacy(crate::testkit::blueprints(), legacy).unwrap();
        // Through the file, as play does.
        let text = crate::base::legacy::to_ron(&lineage).unwrap();
        let lineage = crate::base::legacy::from_ron(&text).unwrap();
        crate::start::new_of(9, data, None, &lineage).unwrap()
    }

    /// The old tallies lying on this floor.
    fn lying(state: &GameState) -> usize {
        state
            .select::<(Entity, &Position, &Made)>()
            .iter()
            .filter(|(_, _, made)| made.0 == OLD_TALLY)
            .count()
    }

    #[test]
    fn one_who_died_below_has_the_tally_on_them_whatever_the_gap() {
        let mut state = next_life(&with_box(3), End::Below, 0);
        assert_eq!(state.kept().left_box.len(), 3, "the box never rolls");
        assert_eq!(lying(&state), 0);
        assert!(state.kept().remains.as_ref().unwrap().tally);
        crate::dive::go(&mut state, "Caves".into(), "Stillness".into(), 1, 2);
        let player = state.player();
        let at = state
            .select::<(&Position, &crate::entity::Remains)>()
            .iter()
            .map(|(at, _)| (at.x, at.y))
            .next()
            .expect("remains lie here");
        state.stand(player, at);
        crate::time::take_turn(
            &mut state,
            crate::input::PlayerAction::Tend(crate::input::RemainsChoice::Take),
        );
        assert_eq!(carries(&state, OLD_TALLY).len(), 1);
        crate::dive::ascend(&mut state, player);
        let had = carries(&state, "Ironstone").len();
        show(&mut state, OLD_TALLY);
        assert_eq!(carries(&state, "Ironstone").len(), had + 3);
        assert!(state.kept().left_box.is_empty());
        assert!(carries(&state, OLD_TALLY).is_empty());
    }

    #[test]
    fn one_who_died_at_camp_leaves_the_tally_in_the_ruin_if_it_lasts() {
        assert_eq!(lying(&next_life(&with_box(3), End::AtCamp, 100)), 1);
        assert_eq!(lying(&next_life(&with_box(3), End::AtCamp, 0)), 0);
    }

    #[test]
    fn one_who_was_abandoned_walked_off_with_the_tally() {
        let state = next_life(&with_box(3), End::Abandoned, 100);
        assert_eq!(state.kept().left_box.len(), 3);
        assert_eq!(lying(&state), 0);
        assert!(!state.kept().remains.as_ref().unwrap().tally);
    }

    #[test]
    fn a_life_without_a_box_leaves_no_tally() {
        let state = with_inn(3, Stage::Thriving);
        assert_eq!(lying(&next_life(&state, End::AtCamp, 100)), 0);
        let below = next_life(&state, End::Below, 100);
        assert!(!below.kept().remains.as_ref().unwrap().tally);
    }

    #[test]
    fn a_box_unclaimed_for_one_life_goes_to_the_purse() {
        let heir = next_life(&with_box(3), End::Below, 0);
        let coin = purse(&heir).coin;
        let worth = worth_of(&heir.blueprints, &heir.kept().left_box);
        assert!(worth > 0);
        let mut lineage = crate::base::legacy::Lineage::default();
        crate::base::legacy::end(&mut lineage, &heir, "Bo");
        assert_eq!(lineage.purse.coin, coin + worth);
        assert!(lineage.left_box.is_empty(), "nobody else can claim it");
    }

    #[test]
    fn a_locked_stash_loses_what_a_gap_one_size_shorter_takes() {
        for (fallen, locked) in [
            (Stage::Thriving, true),
            (Stage::Struggling, true),
            (Stage::Shuttered, false),
        ] {
            let mut state = with_inn(3, fallen);
            let (x, y) = state
                .part::<Position>(state.player())
                .map(|at| (at.x, at.y))
                .unwrap();
            for _ in 0..5 {
                state.spawn(Spawn::blueprint("Ironstone").at(x, y)).unwrap();
            }
            let record = crate::base::legacy::record(&state, "Ana");
            assert_eq!(record.locked, locked, "{fallen:?}");
            // One gap there is, so it is the shortest: a lock lets nothing go.
            let next = next_life(&state, End::Below, 0);
            let left = next
                .select::<(&Position, &Made)>()
                .iter()
                .filter(|(_, made)| made.0 == "Ironstone")
                .count();
            assert_eq!(left, if locked { 5 } else { 0 }, "{fallen:?}");
        }
    }

    /// A lineage's first character, still to come home.
    fn first_life(seed: u64) -> GameState {
        let data = crate::testkit::blueprints();
        crate::start::new_of(seed, data, None, &Default::default()).unwrap()
    }

    /// How many of her stand at camp, each on a tile nobody else blocks.
    fn women(state: &GameState) -> usize {
        let blueprint = &camp::camp(&state.blueprints)
            .unwrap()
            .keeper
            .as_ref()
            .unwrap()
            .blueprint;
        state
            .select::<(&Made, &Position)>()
            .iter()
            .filter(|(made, _)| made.0 == *blueprint)
            .count()
    }

    /// The floor walked on is the camp as it stands: every household's shell is on the map.
    fn walls_stand(state: &GameState) -> bool {
        let laid = camp::layout(state).lay(&camp::camp(&state.blueprints).unwrap().map);
        let shells = camp::layout(state)
            .households
            .into_iter()
            .flat_map(|settled| settled.buildings)
            .flat_map(|building| building.tiles);
        let mut cells = 0;
        for ((x, y), _) in shells {
            cells += 1;
            if state.board.terrain.get(x, y) != laid.get(x, y) {
                return false;
            }
        }
        cells > 0
    }

    fn logged(state: &GameState, line: &str) -> usize {
        state.log.recent(60).filter(|said| *said == line).count()
    }

    fn her_lines(state: &GameState) -> (Vec<String>, Vec<String>) {
        let keeper = camp::camp(&state.blueprints)
            .unwrap()
            .keeper
            .clone()
            .unwrap();
        (keeper.arrives, keeper.asks)
    }

    #[test]
    fn she_comes_at_the_first_homecoming_and_only_once() {
        let mut state = first_life(3);
        let (arrives, asks) = her_lines(&state);
        assert_eq!((women(&state), logged(&state, &arrives[0])), (0, 0));
        let player = state.player();
        for homecoming in 0..2 {
            crate::dive::go(&mut state, "Caves".into(), "Stillness".into(), 1, 1);
            assert_eq!(women(&state), 0, "she stays at camp");
            crate::dive::ascend(&mut state, player);
            assert_eq!(women(&state), 1, "homecoming {homecoming}");
            assert!(walls_stand(&state), "homecoming {homecoming}");
            assert_eq!(logged(&state, &arrives[0]), 1);
            assert_eq!(logged(&state, &asks[0]), 1);
        }
        assert_eq!(state.kept().keeper, Some(3));
    }

    #[test]
    fn she_is_there_for_the_next_life_when_the_first_never_came_home() {
        for seed in 0..8 {
            let mut first = first_life(seed);
            crate::dive::go(&mut first, "Caves".into(), "Stillness".into(), 1, 1);
            let mut lineage = crate::base::legacy::Lineage::default();
            crate::base::legacy::end(&mut lineage, &first, "Ana");
            lineage.camp = camp::layout(&first);
            assert_eq!(lineage.keeper, None);
            let next =
                crate::start::new_of(seed + 90, crate::testkit::blueprints(), None, &lineage)
                    .unwrap();
            let (arrives, asks) = her_lines(&next);
            assert_eq!(women(&next), 1, "seed {seed}");
            assert!(walls_stand(&next), "seed {seed}");
            assert_eq!(logged(&next, &arrives[0]), 1);
            assert_eq!(logged(&next, &asks[0]), 1);
        }
    }

    /// Once met she is the lineage's: no second arrival, the same person, and she tells the last
    /// life before she asks.
    #[test]
    fn she_tells_the_next_life_of_the_last_and_asks_again() {
        let mut state = first_life(3);
        let player = state.player();
        crate::dive::go(&mut state, "Caves".into(), "Stillness".into(), 1, 1);
        crate::dive::ascend(&mut state, player);
        let next = next_life(&state, End::Below, 50);
        let (arrives, asks) = her_lines(&next);
        assert_eq!((next.kept().keeper, women(&next)), (Some(3), 1));
        assert_eq!(logged(&next, &arrives[0]), 0);
        assert_eq!(logged(&next, &asks[0]), 1);
        let told = |state: &GameState| {
            state
                .log
                .recent(60)
                .any(|line| line.contains("Ana") && line.ends_with("the innkeeper says."))
        };
        assert!(told(&next));
        assert!(!told(&next_life(&state, End::Abandoned, 50)));
    }

    #[test]
    fn her_own_lines_hold_no_digit() {
        let mut state = next_life(&with_inn(3, Stage::Thriving), End::Below, 50);
        let (arrives, asks) = her_lines(&state);
        let mut last = crate::base::legacy::record(&state, "Ana");
        last.ending = crate::base::legacy::Ending::Died {
            by: "the goblin's blow".into(),
        };
        last.place = Place::Floor {
            dungeon: "Caves".into(),
            phase: "Stillness".into(),
            dive: 1,
            floor: 7,
        };
        let mut lines: Vec<String> = arrives.into_iter().chain(asks).collect();
        for seed in 0..200 {
            state.beside().kept.keeper = Some(seed);
            last.seed = seed * 7;
            lines.push(crate::base::legacy::heard_at_inn(&state, &last).expect("she has words"));
        }
        for line in lines {
            assert!(!line.chars().any(|c| c.is_ascii_digit()), "{line}");
            assert!(!line.contains(['{', '}']), "{line}");
        }
    }

    /// Every box line over many keepers: hers, and without a digit.
    #[test]
    fn the_keeper_speaks_of_the_box_without_a_digit() {
        let mut state = camp(3);
        for fact in [
            Fact::BoxTaken,
            Fact::BoxFull,
            Fact::BoxShort,
            Fact::BoxNone,
            Fact::BoxHanded,
            Fact::BoxGone,
            Fact::BoxWaits,
        ] {
            for seed in 0..60 {
                state.beside().kept.keeper = Some(seed);
                let said = keeper::of_box(&state, fact.clone()).expect("she has words");
                assert!(!said.chars().any(|c| c.is_ascii_digit()), "{said}");
                assert!(!said.contains(['{', '}']), "{said}");
            }
        }
    }

    #[test]
    fn coming_home_heals_in_full_and_free_at_every_tier() {
        use crate::base::health::Health;
        for fallen in [Stage::Thriving, Stage::Struggling, Stage::Shuttered] {
            let mut state = with_inn(5, fallen);
            let owed = upkeep(camp::settlement(&state.blueprints), &camp::layout(&state));
            state.beside().kept.purse.coin = owed + 7;
            let player = state.player();
            state.parts::<&mut Health>(player).unwrap().current = 1;
            crate::dive::ascend(&mut state, player);
            let health = state.part::<Health>(player).map(|h| (h.current, h.max));
            let (current, max) = health.expect("the player has health");
            assert_eq!(current, max, "{fallen:?}");
            // The upkeep is the cycle's, not the bed's; nothing but it is charged.
            assert_eq!(purse(&state).coin, 7, "{fallen:?}");
        }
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

    proptest::proptest! {
        #![proptest_config(proptest::prelude::ProptestConfig::with_cases(8))]

        /// Whatever the seed lays out, the camp settles once upkeep meets income and upkeep stays
        /// within it. Richer income is not compared: room, not coin, can be what stops a camp, and
        /// which households fit differs by purse.
        #[test]
        fn the_camp_stops_growing_once_upkeep_meets_income(seed in 0u64..10_000) {
            let state = camp(seed);
            let settlement = camp::settlement(&state.blueprints);
            let sizes = grown(seed, 24, 24);
            let end = sizes.last().copied().unwrap_or(0);
            // Some seeds leave a camp no room for a second household (7332 does); that is a
            // finding for the lots, not for upkeep, so only a settled camp is asserted here.
            proptest::prop_assert!(end >= 1, "{sizes:?}");
            proptest::prop_assert_eq!(sizes[sizes.len() - 6], end, "still growing: {:?}", sizes);
            let mut state = camp(seed);
            for _ in 0..24 {
                state.beside().kept.purse.coin = 10_000;
                sold(&mut state, 24);
                cycle(&mut state);
            }
            let layout = camp::layout(&state);
            proptest::prop_assert!(upkeep(settlement, &layout) <= income(purse(&state)).total());
        }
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

    /// A camp with `kind`'s site staked on it and nothing else.
    fn with_site(seed: u64, kind: &str) -> GameState {
        let mut state = camp(seed);
        let newcomer = camp::settlement(&state.blueprints)
            .households
            .iter()
            .find(|h| h.id == kind)
            .cloned()
            .expect("the household");
        let layout = stake(
            &state.blueprints,
            state.seed,
            &camp::layout(&state),
            &newcomer,
        )
        .expect("it settles");
        camp::set_layout(&mut state, layout);
        state
    }

    /// Delivers a carried find of `tag` while standing on the first site's spot.
    fn deliver_one(state: &mut GameState, tag: Tag) {
        let player = state.player();
        let at = camp::layout(state).sites[0].at;
        state.place(player, at);
        let thing = [
            "Ironstone",
            "RatHide",
            "GoblinBone",
            "LoafOfBread",
            "Vellum",
        ]
        .into_iter()
        .find_map(|name| {
            let thing = state
                .spawn(Spawn::blueprint(name).carried_by(player))
                .ok()?;
            if state.part::<Worth>(thing).is_some_and(|w| w.tag == tag) {
                Some(thing)
            } else {
                state.drop_with_holdings(thing);
                None
            }
        })
        .expect("a find of the tag");
        let item = ItemRef::of(state.reads(), thing).unwrap();
        let why = deliverable(state, player, thing).err();
        crate::time::take_turn(state, crate::input::PlayerAction::Deliver(item));
        assert!(
            !crate::base::holding::carried(state.reads(), player).contains(&thing),
            "not delivered: {why:?}"
        );
    }

    #[test]
    fn a_slot_filled_over_three_dives_opens_the_building_as_its_found_variant() {
        let mut state = with_site(5, "the smith");
        let open = |state: &GameState| {
            camp::layout(state)
                .sites
                .iter()
                .any(|site| site.settled.kind == "the smith")
        };
        // No coin, so nothing is ordered: only finds fill the list. The anvil (ore) is fed on
        // the first and third dives; the bellows takes a hide, the whetstone ore after it.
        let dives: [&[Tag]; 3] = [&[Tag::Ore, Tag::Goods], &[], &[Tag::Ore, Tag::Ore]];
        for (dive, finds) in dives.iter().enumerate() {
            assert!(open(&state), "opened before dive {}", dive + 1);
            for &tag in *finds {
                deliver_one(&mut state, tag);
            }
            state.beside().kept.purse.coin = 0;
            cycle(&mut state);
        }
        assert!(!open(&state), "the full site did not open");
        let layout = camp::layout(&state);
        let kinds: Vec<&String> = layout.households.iter().map(|s| &s.kind).collect();
        assert!(kinds.iter().any(|k| *k == "the deep smith"), "{kinds:?}");
    }

    #[test]
    fn an_ordered_slot_arrives_after_a_few_cycles_and_opens_the_plain_building() {
        let mut state = with_site(5, "a labourer");
        let arrives = prosperity(&state.blueprints).arrives;
        let mut cycles = 0;
        while !camp::layout(&state).sites.is_empty() {
            cycles += 1;
            assert!(cycles <= arrives + 2, "never arrived");
            let owed = upkeep(camp::settlement(&state.blueprints), &camp::layout(&state));
            state.beside().kept.purse.coin = owed + 100;
            cycle(&mut state);
        }
        // Ordered on the first homecoming, it arrives `arrives` homecomings later.
        assert_eq!(cycles, arrives + 1);
        assert!(
            camp::layout(&state)
                .households
                .iter()
                .any(|s| s.kind == "a labourer")
        );
    }

    #[test]
    fn no_more_than_the_cap_of_sites_stand_open() {
        let mut state = camp(5);
        let cap = prosperity(&state.blueprints).sites;
        for _ in 0..16 {
            sold(&mut state, 200);
            // Upkeep paid and nothing left to order with: sites stay open.
            let owed = upkeep(camp::settlement(&state.blueprints), &camp::layout(&state));
            state.beside().kept.purse.coin = owed;
            cycle(&mut state);
            assert!(camp::layout(&state).sites.len() <= cap);
        }
        assert_eq!(camp::layout(&state).sites.len(), cap);
    }

    #[test]
    fn a_bought_only_slot_never_sits_on_a_lasting_buildings_lowest_tier() {
        let state = camp(5);
        let settlement = camp::settlement(&state.blueprints);
        assert!(
            settlement
                .households
                .iter()
                .flat_map(|h| &h.slots)
                .any(|s| s.fill == Fill::Bought),
            "the content has a bought-only slot to keep off"
        );
        for lasting in settlement.households.iter().filter(|h| h.lasting) {
            assert!(
                lasting.slots.iter().all(|s| s.fill != Fill::Bought),
                "{} wants a bought-only slot",
                lasting.id
            );
        }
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

    /// The camp's told lines over many keepers and homecomings, for each way it can stand.
    #[test]
    fn the_keeper_tells_the_purse_and_never_a_digit() {
        use crate::base::telling::{About, Key, Occasion, keeper, telling};
        let blueprints = crate::testkit::blueprints();
        let words = telling(&blueprints);
        let about = About {
            name: "Ana".into(),
            pronoun: crate::base::components::Pronoun::She,
            dungeon: None,
        };
        let household = || camp::settlement(&blueprints).households[1].id.clone();
        let mut angles = std::collections::BTreeSet::new();
        for purse in [
            Fact::PurseFull,
            Fact::PurseEnough,
            Fact::PurseLow,
            Fact::PurseEmpty,
        ] {
            for state in 0..8 {
                let mut facts = Facts::default();
                facts.add(purse.clone(), 80);
                let sold = state & 1 == 0;
                facts.add(if sold { Fact::Sold } else { Fact::Unsold }, 50);
                if state & 2 != 0 {
                    let household = household();
                    facts.add(Fact::Struggling { household }, 80);
                }
                if state & 4 != 0 {
                    let household = household();
                    facts.add(Fact::Shuttered { household }, 70);
                }
                for seed in 0..60 {
                    let telling = keeper::tell(words, &about, &facts, seed, seed * 7);
                    let text = telling.text();
                    assert!(!text.is_empty(), "{facts:?}");
                    assert!(!text.chars().any(|c| c.is_ascii_digit()), "{text}");
                    assert!(!text.contains(['{', '}']), "{text}");
                    let stated = telling.stated();
                    assert!(stated.contains(&purse.key()), "no purse: {text}");
                    assert!(stated.iter().all(|&key: &Key| facts.of(key).is_some()));
                    angles.insert(telling.angle);
                }
            }
        }
        for angle in &words.angles {
            if angle.occasion == Occasion::Homecoming {
                assert!(angles.contains(&angle.name), "{} never told", angle.name);
            }
        }
    }

    /// The inn at its lowest still takes the player in: healed in full, nothing charged, and the
    /// keeper's word in the log.
    #[test]
    fn coming_home_to_the_lean_to_heals_in_full_and_free() {
        use crate::base::health::Health;
        let mut state = camp(5);
        cycle(&mut state);
        let mut layout = camp::layout(&state);
        let settlement = camp::settlement(&state.blueprints);
        let inn = layout
            .households
            .iter_mut()
            .find(|s| household(settlement, s).is_some_and(|h| h.lasting))
            .expect("an inn stands");
        for building in &mut inn.buildings {
            building.stage = Stage::Shuttered;
        }
        assert_eq!(upkeep(settlement, &layout), 0, "a lean-to costs nothing");
        camp::set_layout(&mut state, layout);
        state.beside().kept.purse.coin = 7;
        state.beside().kept.keeper = Some(5);
        let player = state.player();
        state.parts::<&mut Health>(player).unwrap().current = 1;
        crate::dive::ascend(&mut state, player);
        let health = state
            .part::<Health>(player)
            .map(|health| (health.current, health.max))
            .expect("the player has health");
        assert_eq!(health.0, health.1);
        assert_eq!(purse(&state).coin, 7);
        let said: Vec<&String> = state
            .log
            .recent(20)
            .filter(|line| line.ends_with("the innkeeper says."))
            .collect();
        assert_eq!(said.len(), 1, "{said:?}");
        assert!(!said[0].chars().any(|c| c.is_ascii_digit()), "{said:?}");
    }

    #[test]
    fn the_keeper_reads_the_purse_against_the_camps_bill() {
        use crate::base::telling::Key;
        let (mut state, layout, _) = grown_camp();
        let settlement = camp::settlement(&state.blueprints);
        let bill = upkeep(settlement, &layout);
        let full = bill * u64::from(prosperity(&state.blueprints).full);
        for (coin, key) in [
            (0, Key::PurseEmpty),
            (bill - 1, Key::PurseLow),
            (bill, Key::PurseEnough),
            (full, Key::PurseFull),
        ] {
            state.beside().kept.purse.coin = coin;
            let facts = standing(&state).expect("an inn stands");
            assert!(facts.of(key).is_some(), "{coin}: {facts:?}");
            assert!(facts.of(Key::Sold).is_some());
        }
        let mut fallen = layout;
        decline(camp::settlement(&state.blueprints), &mut fallen);
        camp::set_layout(&mut state, fallen);
        let facts = standing(&state).expect("an inn stands");
        assert!(facts.of(Key::Struggling).is_some(), "{facts:?}");
    }

    /// A camp grown on rich homecomings, and its purse.
    fn grown_camp() -> (GameState, CampLayout, Purse) {
        let mut state = camp(5);
        for _ in 0..12 {
            state.beside().kept.purse.coin = 10_000;
            sold(&mut state, 80);
            cycle(&mut state);
        }
        let layout = camp::layout(&state);
        let purse = purse(&state).clone();
        (state, layout, purse)
    }

    fn across(state: &GameState, layout: &CampLayout, purse: &Purse, gap: usize) -> CampLayout {
        let gaps = &crate::base::legacy::legacy(&state.blueprints).gaps;
        let (mut layout, mut purse) = (layout.clone(), purse.clone());
        pass(&state.blueprints, &mut layout, &mut purse, &gaps[gap]);
        layout
    }

    #[test]
    fn no_gap_leaves_the_camp_without_an_inn() {
        let (state, layout, purse) = grown_camp();
        let settlement = camp::settlement(&state.blueprints);
        let gaps = crate::base::legacy::legacy(&state.blueprints).gaps.len();
        for gap in 0..gaps {
            let after = across(&state, &layout, &purse, gap);
            let inn = after
                .households
                .iter()
                .find(|s| household(settlement, s).is_some_and(|h| h.lasting));
            let inn = inn.expect("the inn stands");
            assert_ne!(stage_of(inn), Stage::Ruin, "gap {gap}");
        }
    }

    #[test]
    fn a_long_gap_ruins_what_a_medium_one_shuttered() {
        let (state, layout, purse) = grown_camp();
        let settlement = camp::settlement(&state.blueprints);
        assert!(layout.households.len() > 1);
        let medium = across(&state, &layout, &purse, 1);
        let long = across(&state, &layout, &purse, 2);
        let upkept = |after: &CampLayout| -> Vec<Stage> {
            after
                .households
                .iter()
                .filter(|s| household(settlement, s).is_some_and(|h| !h.lasting))
                .map(stage_of)
                .collect()
        };
        assert!(upkept(&medium).iter().all(|s| rank(*s) >= 2));
        assert!(upkept(&long).iter().all(|s| *s == Stage::Ruin));
        assert!(!upkept(&long).is_empty());
    }

    #[test]
    fn a_gap_drains_the_purse_and_food_on_a_pile_rots() {
        let (state, _, purse) = grown_camp();
        let gaps = &crate::base::legacy::legacy(&state.blueprints).gaps;
        let drained = |gap: usize| {
            let (mut layout, mut purse) = (CampLayout::default(), purse.clone());
            pass(&state.blueprints, &mut layout, &mut purse, &gaps[gap]);
            purse.coin
        };
        assert!(drained(0) <= purse.coin);
        assert!(drained(2) <= drained(1) && drained(1) <= drained(0));
    }

    #[test]
    fn a_richer_camp_rolls_a_long_gap_less_often() {
        let blueprints = crate::testkit::blueprints();
        let legacy = crate::base::legacy::legacy(&blueprints);
        let long = legacy.gaps.len() - 1;
        let with = |ore: u64| Purse {
            income: vec![Sales {
                ore,
                ..Sales::default()
            }],
            ..Purse::default()
        };
        let longs = |purse: &Purse| {
            (0..400)
                .filter(|&seed| crate::base::legacy::first_gap(seed, legacy, purse) == long)
                .count()
        };
        let (poor, rich) = (longs(&with(0)), longs(&with(1_000)));
        assert!(rich < poor, "{rich} !< {poor}");
    }
}
