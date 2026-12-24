//! What a turn showed, as values. The rules that fill a `Fx` stay in `fx`.

use hecs::Entity;

use crate::base::entity::{Position, SpawnSeq};
use crate::base::ranged::Trail;
use crate::base::resolve::{Mutate, Resolve};
use crate::cell::Cell;

/// One thing worth showing, in the order it happened. Positions are world
/// tiles, read when it happened.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Fx {
    Flight(Trail),
    /// `amount` got through; `blocked` was stopped by armor.
    Damage {
        at: (i32, i32),
        amount: i32,
        blocked: i32,
        to_player: bool,
    },
    Outcome {
        at: (i32, i32),
        kind: Outcome,
    },
    /// A creature that changed tile, for a frontend to slide: `who` is its
    /// `SpawnSeq`, so one creature can be followed across effects. Seen when
    /// either end is.
    Move {
        who: SpawnSeq,
        from: (i32, i32),
        to: (i32, i32),
        how: Moved,
    },
    /// A melee blow's contact: `from` the striker's tile `at` the struck's.
    /// Pushed where the blow resolves (a miss at once, a hit with its damage),
    /// before the `Damage` or `Outcome` it goes with. `who` struck and `whom`
    /// was struck, as `SpawnSeq`s, so a frontend can lean the one and recoil
    /// the other after the moves that brought them there.
    Strike {
        who: SpawnSeq,
        whom: SpawnSeq,
        from: (i32, i32),
        at: (i32, i32),
        weight: Weight,
    },
    /// A blow, shot or spell reached a creature with `Ripples`, absorbed or
    /// not: a frontend sends a ring out from `at`. Look only.
    Ripple {
        at: (i32, i32),
        weight: Weight,
    },
    /// `glyph` is what died, as it was drawn; `from` is the tile the killing
    /// blow came from, `None` when nothing struck it (bleeding, a fall).
    Death {
        who: SpawnSeq,
        at: (i32, i32),
        glyph: Cell,
        from: Option<(i32, i32)>,
    },
    /// A blow or a death the player cannot see, within `EARSHOT` of them:
    /// `from` is its tile. Told in the log (`tell_heard`) and heard, never
    /// shown on the map; the only effect pushed for what is out of sight.
    Heard {
        from: (i32, i32),
        kind: Noise,
    },
    /// The player's `skill` (as the log names it, lower case) rose to `level`,
    /// at their tile: a frontend lets the word rise over them. Pushed after
    /// the log line, from `skill::gain`, so use and lessons all show.
    Grew {
        at: (i32, i32),
        skill: String,
        level: u32,
    },
    /// The player had a spark (`spark::bring`) at their tile: a frontend lets
    /// a `*` rise over them. Pushed after the `Growth` line that names it.
    Spark {
        at: (i32, i32),
    },
    /// A thing that lay at `at` is gone (a cache's forfeited find): `glyph` is
    /// how it was drawn, which a frontend fades in its own colour. No `who`:
    /// nothing follows it across effects.
    Vanish {
        at: (i32, i32),
        glyph: Cell,
    },
    /// `who` was made open, or its opening renewed, at `at` (ADR 0036): a
    /// frontend shakes, streaks and lets a `!` rise. Pushed from
    /// `effect::apply_effect`, so every way of making an opening shows.
    Opened {
        who: SpawnSeq,
        at: (i32, i32),
    },
    /// The first sign came into view at `at` (the tile of what was seen), as
    /// its hint fired (`hint::sight`): a frontend points a notice there. Look
    /// only; pushed once per lineage, as the hint is.
    Sign {
        at: (i32, i32),
    },
}

/// How far from the player, in tiles as a step counts them, a blow or a death
/// out of sight is heard. Not content: no rule reads it (a creature's hearing
/// is `Sleeps.hears`).
pub const EARSHOT: i32 = 12;

/// What was heard.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Noise {
    /// A blow, landed or not.
    Blow,
    Death,
}

/// How a creature came to change tile.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Moved {
    Step,
    Shoved,
    Leapt,
}

/// How hard a blow landed: a fact about the blow, which a frontend shows as
/// held frames and recoil and `sound` will hear.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Weight {
    Light,
    Solid,
    Heavy,
}

/// Under this share of the struck's full health a blow is `Light`.
pub const LIGHT_BELOW_PCT: i32 = 15;

/// From this share it is `Heavy`.
pub const HEAVY_FROM_PCT: i32 = 40;

/// A blow that did no damage, or only some.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outcome {
    Miss,
    Graze,
    Dodge,
    Deflect,
    /// Armor took all of it.
    Absorbed,
}

/// Records an effect at `entity`'s tile, if the player sees it: the
/// effects show no more than the log and the map do.
pub fn at(on: &mut impl Mutate, entity: Entity, fx: impl FnOnce((i32, i32)) -> Fx) {
    let Some(at) = on
        .reads()
        .part::<Position>(entity)
        .map(|position| (position.x, position.y))
    else {
        return;
    };
    let beside = on.beside();
    if beside.ground.memory.visible.get(at.0, at.1) == Some(&true) {
        beside.fx.push(fx(at));
    }
}

/// The weight of a blow that dealt `dealt` to something whose maximum health
/// was `max`. A graze or a blow armor took everything from is `Light`; one
/// that spent an opening or took `HEAVY_FROM_PCT` of full health is `Heavy`.
pub fn weigh(dealt: i32, max: i32, graze: bool, opened: bool) -> Weight {
    let max = max.max(1);
    let share = |pct: i32| i64::from(dealt) * 100 >= i64::from(pct) * i64::from(max);
    if graze || dealt <= 0 {
        Weight::Light
    } else if opened || share(HEAVY_FROM_PCT) {
        Weight::Heavy
    } else if share(LIGHT_BELOW_PCT) {
        Weight::Solid
    } else {
        Weight::Light
    }
}

/// Records a blow's contact through an applier's mutation capability.
pub fn strike_resolve(r: &mut Resolve<'_>, attacker: Entity, target: Entity, weight: Weight) {
    let (from, at, who, whom, player) = {
        let reads = r.reads();
        (
            reads.part::<Position>(attacker).map(|p| (p.x, p.y)),
            reads.part::<Position>(target).map(|p| (p.x, p.y)),
            reads.part::<SpawnSeq>(attacker).map(|seq| *seq),
            reads.part::<SpawnSeq>(target).map(|seq| *seq),
            reads
                .part::<Position>(r.state().player())
                .map(|p| (p.x, p.y)),
        )
    };
    let (Some(from), Some(at), Some(who), Some(whom)) = (from, at, who, whom) else {
        return;
    };
    let beside = r.beside();
    if beside.ground.memory.visible.get(from.0, from.1) == Some(&true)
        || beside.ground.memory.visible.get(at.0, at.1) == Some(&true)
    {
        beside.fx.push(Fx::Strike {
            who,
            whom,
            from,
            at,
            weight,
        });
    } else if let Some(player) = player
        && crate::base::ranged::distance(player, at) <= EARSHOT
    {
        beside.fx.push(Fx::Heard {
            from: at,
            kind: Noise::Blow,
        });
    }
}

/// Records an effect through an applier's mutation capability.
pub fn at_resolve(r: &mut Resolve<'_>, entity: Entity, fx: impl FnOnce((i32, i32)) -> Fx) {
    at(r, entity, fx)
}
