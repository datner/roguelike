//! Filling a floor from the dungeon's spawn table and its vaults.

use rand::RngExt;
use rand_pcg::Pcg64;

use crate::blueprint::BlueprintError;
use crate::dungeon::{Dungeon, Encounter, Spot};
use crate::entity::{Position, Quiver};
use crate::map::choose_spawn_position;
use crate::spawn::Spawn;
use crate::state::GameState;

impl GameState {
    /// Arrows in the player's quiver at the start: a bow is no use without,
    /// and no RNG is drawn, so seeded worlds are unchanged by it.
    pub(crate) fn stock_quivers(&mut self) -> Result<(), BlueprintError> {
        self.stock_quivers_of(self.player, crate::state::STARTING_ARROWS)
    }

    fn quivers_of(&self, holder: hecs::Entity) -> Vec<hecs::Entity> {
        crate::equipment::equipped(self.reads(), holder)
            .into_iter()
            .map(|(item, _)| item)
            .filter(|&item| {
                self.entity(item)
                    .is_some_and(|view| view.satisfies::<&Quiver>())
            })
            .collect()
    }

    /// `count` arrows in each quiver `holder` wears.
    pub(crate) fn stock_quivers_of(
        &mut self,
        holder: hecs::Entity,
        count: usize,
    ) -> Result<(), BlueprintError> {
        for quiver in self.quivers_of(holder) {
            for _ in 0..count {
                self.spawn(Spawn::blueprint("Arrow").carried_by(quiver))?;
            }
        }
        Ok(())
    }

    pub(crate) fn populate(&mut self) -> Result<(), BlueprintError> {
        let Some(from) = self.part::<Position>(self.player).map(|pos| (pos.x, pos.y)) else {
            return Ok(());
        };
        let crate::dive::Place::Floor {
            dungeon,
            phase,
            floor,
            dive,
            ..
        } = &self.place
        else {
            // A lineage's first character meets the one-armed man once.
            let first = self.kept.first_dive_fixed;
            let lines = crate::camp::camp(&self.blueprints)
                .map(|camp| camp.arrival_lines(first))
                .unwrap_or_default();
            for line in lines {
                self.log.push_kind(line, crate::state::LineKind::Speech);
            }
            return Ok(());
        };
        let (floor, phase, dive, dungeon_key) = (*floor, phase.clone(), *dive, dungeon.clone());
        let Some(dungeon) = crate::dungeon::dungeon(&self.blueprints, &dungeon_key).cloned() else {
            return Ok(());
        };
        self.place_vault_things(&dungeon_key, &phase, floor)?;
        self.place_encounters(&dungeon, &phase, floor, from)?;
        self.place_items(&dungeon, &dungeon_key, &phase, floor, from)?;
        self.place_fixtures(&dungeon, &phase, floor)?;
        self.announce_arrival(&dungeon, &dungeon_key, &phase, dive, floor);
        Ok(())
    }

    /// A placed vault's things, where its layout put them, before any
    /// encounter.
    pub(crate) fn place_vault_things(
        &mut self,
        dungeon_key: &str,
        phase: &str,
        floor: u32,
    ) -> Result<(), BlueprintError> {
        let things: Vec<_> = self
            .vaults
            .iter()
            .enumerate()
            .flat_map(|(group, placed)| {
                placed
                    .things
                    .iter()
                    .map(move |(at, thing)| (group, *at, thing.clone()))
            })
            .collect();
        let here = crate::find::Here {
            dungeon: dungeon_key.to_string(),
            floor,
            phase: phase.to_string(),
        };
        for (group, (x, y), thing) in things {
            let spawned = if let Some(name) = &thing.blueprint {
                self.spawn(Spawn::blueprint(name).at(x, y))?
            } else if let Some(roll) = &thing.find {
                let Some(found) =
                    crate::find::found(self, &here, roll.least.as_deref(), &roll.tags, (x, y))
                else {
                    continue;
                };
                if thing.offered {
                    let group = u32::try_from(group).unwrap_or(u32::MAX);
                    self.give(found, crate::entity::Offered(group));
                }
                found
            } else {
                continue;
            };
            self.settle(spawned, (x, y));
            if thing.asleep
                && self
                    .entity(spawned)
                    .is_some_and(|view| view.satisfies::<&crate::entity::Sleeps>())
            {
                self.give(spawned, crate::entity::Dozing);
            }
            // A shooter a vault places (the bone archer behind its slit) needs arrows as an
            // encounter's does; drawn only for one, so a floor without it is as it was.
            if !self.quivers_of(spawned).is_empty() {
                let arrows = self.rngs.spawn.random_range(crate::state::CREATURE_ARROWS);
                self.stock_quivers_of(spawned, arrows)?;
            }
        }
        Ok(())
    }

    fn place_encounters(
        &mut self,
        dungeon: &Dungeon,
        phase: &str,
        floor: u32,
        from: (i32, i32),
    ) -> Result<(), BlueprintError> {
        for encounter in dungeon
            .encounters
            .iter()
            .filter(|e| e.stands_on(dungeon, phase, floor))
        {
            for _ in 0..encounter.on_floor(floor) {
                if !self.place(encounter, from, dungeon.spacing)? {
                    break;
                }
            }
        }
        Ok(())
    }

    /// After the creatures, so adding items leaves their placement alone;
    /// named finds after the rest, likewise.
    fn place_items(
        &mut self,
        dungeon: &Dungeon,
        dungeon_key: &str,
        phase: &str,
        floor: u32,
        from: (i32, i32),
    ) -> Result<(), BlueprintError> {
        let here: Vec<_> = dungeon
            .items
            .iter()
            .filter(|scatter| scatter.stands_on(dungeon, phase, floor))
            .collect();
        let any = here
            .iter()
            .filter(|scatter| scatter.blueprint.is_none())
            .map(|scatter| scatter.on_floor(floor))
            .sum();
        if crate::find::finds(&self.blueprints).is_empty() {
            self.scatter_items(self.blueprints.items(), any, from)?;
        } else {
            let here = crate::find::Here {
                dungeon: dungeon_key.to_string(),
                floor,
                phase: phase.to_string(),
            };
            self.scatter_with(any, from, |state, at| {
                crate::find::found(state, &here, None, &[], at);
                Ok(())
            })?;
        }
        for scatter in here {
            if let Some(id) = scatter
                .blueprint
                .as_ref()
                .and_then(|b| self.blueprints.id(b))
            {
                self.scatter_items(vec![id], scatter.on_floor(floor), from)?;
            }
        }
        Ok(())
    }

    /// Last of all, on the map stream, so everything drawn before them stays
    /// put.
    fn place_fixtures(
        &mut self,
        dungeon: &Dungeon,
        phase: &str,
        floor: u32,
    ) -> Result<(), BlueprintError> {
        for fixture in dungeon.fixtures.iter().filter(|f| f.in_phase(phase)) {
            let count = fixture.on_floor(floor);
            if count == 0 {
                continue;
            }
            // Read the taken ground once a fixture, not once a spawn.
            let mut taken = self.occupied();
            taken.extend(
                self.vaults
                    .iter()
                    .flat_map(|placed| placed.footprint.iter().copied()),
            );
            for _ in 0..count {
                let spots: Vec<(i32, i32)> = self
                    .spot_candidates(fixture.at)
                    .into_iter()
                    .filter(|at| !taken.contains(at))
                    .collect();
                if spots.is_empty() {
                    break;
                }
                let (x, y) = spots[self.rngs.map.random_range(0..spots.len())];
                self.spawn(Spawn::blueprint(&fixture.blueprint).at(x, y))?;
                taken.push((x, y));
            }
        }
        Ok(())
    }

    /// The place's words, then what a visitor notices of the floor's
    /// creatures. The telling reads the world and draws from a local
    /// generator on the TELLING stream, seeded from the floor's address, so
    /// it moves no shared stream.
    fn announce_arrival(
        &mut self,
        dungeon: &Dungeon,
        dungeon_key: &str,
        phase: &str,
        dive: u32,
        floor: u32,
    ) {
        let mut line = dungeon.arrival.at(floor).cloned().unwrap_or_default();
        let mut rng = Pcg64::new(
            u128::from(crate::dive::floor_seed(
                self.seed,
                dungeon_key,
                phase,
                dive,
                floor,
            )),
            crate::rng::stream::TELLING,
        );
        let seed = rng.random_range(0..u64::MAX);
        // The ground is told from what the player sees, so the first sight comes first; the
        // turn's own `UpdateFov` finds the same.
        crate::fov::update(self);
        let facts = crate::telling::facts::of_arrival(self);
        let words = crate::telling::telling(&self.blueprints);
        let ground =
            crate::telling::traces::tell_ground(words, &facts, rng.random_range(0..u64::MAX));
        let told =
            crate::telling::traces::tell(words, &facts, &crate::telling::Speaker::visitor(), seed)
                .text();
        for told in ground.iter().chain(std::iter::once(&told)) {
            if told.is_empty() {
                continue;
            }
            if !line.is_empty() {
                line.push(' ');
            }
            line.push_str(told);
        }
        self.log.push(line);
    }

    /// Tiles `spot` allows on this floor, row-major: a hall's are read from
    /// the halls `dive::build` laid (`halls`), every other from the map.
    fn spot_candidates(&self, spot: Spot) -> Vec<(i32, i32)> {
        if spot != Spot::Hall {
            return spot.candidates(&self.map);
        }
        let mut tiles: Vec<(i32, i32)> = self
            .halls
            .iter()
            .flatten()
            .copied()
            .filter(|&(x, y)| self.map.get(x, y) == Some(&crate::map::Tile::Floor))
            .collect();
        tiles.sort_by_key(|&(x, y)| (y, x));
        tiles.dedup();
        tiles
    }

    /// One group of `encounter`: an anchor drawn on a free tile at least
    /// `CREATURE_MIN_DISTANCE` from `from`, then its members on the free
    /// tiles nearest the anchor, in the order listed (`dungeon::gather`).
    /// Members that don't fit within `GROUP_RADIUS` are dropped. False when
    /// the floor has no room for an anchor, so the caller stops. The anchor is
    /// also at least `spacing` from every creature already placed.
    pub(crate) fn place(
        &mut self,
        encounter: &Encounter,
        from: (i32, i32),
        spacing: i32,
    ) -> Result<bool, BlueprintError> {
        let mut occupied = self.occupied();
        // A vault is arranged by hand: no encounter stands in one (docs/plans/vaults.md).
        occupied.extend(
            self.vaults
                .iter()
                .flat_map(|placed| placed.footprint.iter().copied()),
        );
        // Groups keep apart (docs/plans/longer-floors.md); none kept at 0, which draws as before.
        let others = if spacing > 0 {
            self.creature_tiles()
        } else {
            Vec::new()
        };
        let apart = |(x, y): (i32, i32)| {
            others
                .iter()
                .all(|&(ox, oy)| (x - ox).abs().max((y - oy).abs()) >= spacing)
        };
        // A spot with no free candidate on this floor falls back to open
        // ground, so a dungeon without doors can still list a door group.
        let free = |spot: Spot| -> Vec<(i32, i32)> {
            self.spot_candidates(spot)
                .into_iter()
                .filter(|&(x, y)| {
                    (x - from.0).abs().max((y - from.1).abs())
                        >= crate::state::CREATURE_MIN_DISTANCE
                        && !occupied.contains(&(x, y))
                        && apart((x, y))
                })
                .collect()
        };
        let mut spot = free(encounter.at);
        // A hall taken or absent: a beast holds a den instead.
        if encounter.at == Spot::Hall && spot.is_empty() {
            spot = free(Spot::Den);
        }
        let anchor = if encounter.at == Spot::Open || spot.is_empty() {
            // The candidates and the one draw `choose_spawn_position` makes,
            // so spacing 0 moves no seed.
            let open: Vec<(i32, i32)> = crate::map::floor_candidates(&self.map, &occupied)
                .into_iter()
                .filter(|&(x, y)| {
                    (x - from.0).abs().max((y - from.1).abs())
                        >= crate::state::CREATURE_MIN_DISTANCE
                        && apart((x, y))
                })
                .collect();
            (!open.is_empty()).then(|| open[self.rngs.spawn.random_range(0..open.len())])
        } else {
            Some(spot[self.rngs.spawn.random_range(0..spot.len())])
        };
        let Some(anchor) = anchor else {
            return Ok(false);
        };
        let lineup: Vec<&str> = encounter.lineup().collect();
        let far_enough = |(x, y): (i32, i32)| {
            (x - from.0).abs().max((y - from.1).abs()) >= crate::state::CREATURE_MIN_DISTANCE
        };
        let tiles = crate::dungeon::gather(
            &self.map,
            anchor,
            |at| far_enough(at) && !occupied.contains(&at),
            lineup.len(),
            crate::state::GROUP_RADIUS,
        );
        for (blueprint, (x, y)) in lineup.into_iter().zip(tiles) {
            let creature = self.spawn(Spawn::blueprint(blueprint).at(x, y))?;
            self.settle(creature, (x, y));
            if encounter.asleep
                && self
                    .entity(creature)
                    .is_some_and(|view| view.satisfies::<&crate::entity::Sleeps>())
            {
                self.give(creature, crate::entity::Dozing);
            }
            // An archer's quiver comes with a few arrows, drawn after its
            // placement, so creatures placed before it stay put.
            if !self.quivers_of(creature).is_empty() {
                let arrows = self.rngs.spawn.random_range(crate::state::CREATURE_ARROWS);
                self.stock_quivers_of(creature, arrows)?;
            }
        }
        Ok(true)
    }

    /// A `Holds` creature's `Home` is the tile it was placed on: one source for
    /// encounter members and vault things.
    fn settle(&mut self, entity: hecs::Entity, (x, y): (i32, i32)) {
        if self
            .entity(entity)
            .is_some_and(|view| view.satisfies::<&crate::entity::Holds>())
        {
            self.give(entity, crate::entity::Home { x, y });
        }
    }

    /// Where every creature stands, the player excepted.
    fn creature_tiles(&self) -> Vec<(i32, i32)> {
        self.select::<(hecs::Entity, &Position, &crate::entity::Health)>()
            .iter()
            .filter(|(entity, ..)| *entity != self.player)
            .map(|(_, pos, _)| (pos.x, pos.y))
            .collect()
    }

    pub(crate) fn occupied(&self) -> Vec<(i32, i32)> {
        self.select::<&Position>()
            .iter()
            .map(|pos| (pos.x, pos.y))
            .collect()
    }

    /// `count` items, each picked from `pool`, away from `from`.
    fn scatter_items(
        &mut self,
        pool: Vec<crate::blueprint::BlueprintId>,
        count: usize,
        from: (i32, i32),
    ) -> Result<(), BlueprintError> {
        if pool.is_empty() {
            return Ok(());
        }
        self.scatter_with(count, from, |state, (x, y)| {
            let id = pool[state.rngs.spawn.random_range(0..pool.len())];
            state.spawn(Spawn::id(id).at(x, y)).map(|_| ())
        })
    }

    /// `count` items, a position found first and then each put there by `place`, both on the
    /// spawn stream; a place that spawns nothing leaves the position empty.
    fn scatter_with(
        &mut self,
        count: usize,
        from: (i32, i32),
        mut place: impl FnMut(&mut GameState, (i32, i32)) -> Result<(), BlueprintError>,
    ) -> Result<(), BlueprintError> {
        for _ in 0..count {
            let occupied = self.occupied();
            let Some((x, y)) = choose_spawn_position(
                &self.map,
                &occupied,
                from,
                crate::state::ITEM_MIN_DISTANCE,
                &mut self.rngs.spawn,
            ) else {
                break;
            };
            place(self, (x, y))?;
        }
        Ok(())
    }
}
