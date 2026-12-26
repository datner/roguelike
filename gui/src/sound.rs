//! What a turn sounds like (docs/plans/sound.md): the cues, and `soundings`, the pure function from a turn's effects, timed by the motion plan (`fx::Effects::add`), to the soundings to start: cue, start, level, pan, pitch and track. It plays nothing; the stand-ins and the device play what it returns, so its tests are the proof the timing is right.

pub mod air;
pub mod device;
pub mod mix;
pub mod player;
pub mod recipe;

use std::time::Duration;

use game::{EARSHOT, Fx, GameState, Grid, Moved, Outcome, SpawnSeq, Tile as Terrain, Weight};

use crate::fx::{Timed, Times};

/// A world tile.
type Tile = (i32, i32);

/// The one sound a kind of event has, named for what happened (the plan's
/// cue table). A visitor's step is one of three by the ground stepped on.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Cue {
    Step,
    StepWet,
    StepGrass,
    Shift,
    Thrown,
    BlowLight,
    BlowSolid,
    BlowHeavy,
    Miss,
    Turned,
    Loosed,
    Struck,
    Cast,
    Death,
    End,
    Heard,
    Drip,
    SkillRises,
    Spark,
    Opening,
}

impl Cue {
    pub const ALL: [Cue; 20] = [
        Cue::Step,
        Cue::StepWet,
        Cue::StepGrass,
        Cue::Shift,
        Cue::Thrown,
        Cue::BlowLight,
        Cue::BlowSolid,
        Cue::BlowHeavy,
        Cue::Miss,
        Cue::Turned,
        Cue::Loosed,
        Cue::Struck,
        Cue::Cast,
        Cue::Death,
        Cue::End,
        Cue::Heard,
        Cue::Drip,
        Cue::SkillRises,
        Cue::Spark,
        Cue::Opening,
    ];

    /// Its row's name in `gui/assets/sounds.ron`.
    pub fn name(self) -> &'static str {
        match self {
            Cue::Step => "step",
            Cue::StepWet => "step-wet",
            Cue::StepGrass => "step-grass",
            Cue::Shift => "shift",
            Cue::Thrown => "thrown",
            Cue::BlowLight => "blow-light",
            Cue::BlowSolid => "blow-solid",
            Cue::BlowHeavy => "blow-heavy",
            Cue::Miss => "miss",
            Cue::Turned => "turned",
            Cue::Loosed => "loosed",
            Cue::Struck => "struck",
            Cue::Cast => "cast",
            Cue::Death => "death",
            Cue::End => "end",
            Cue::Heard => "heard",
            Cue::Drip => "drip",
            Cue::SkillRises => "skill-rises",
            Cue::Spark => "spark",
            Cue::Opening => "opening",
        }
    }

    fn blow(weight: Weight) -> Cue {
        match weight {
            Weight::Light => Cue::BlowLight,
            Weight::Solid => Cue::BlowSolid,
            Weight::Heavy => Cue::BlowHeavy,
        }
    }
}

/// The mixer track a sounding plays on, each with its own level and effects.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Track {
    Air,
    Events,
    /// Low-passed and far.
    Heard,
}

/// One cue played once.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Sounding {
    pub cue: Cue,
    /// On the frame clock from the turn's `now` (`fx::Times`).
    pub start: Duration,
    /// Gain on its track, 1 at the visitor's tile, falling to nothing past
    /// `EARSHOT`.
    pub level: f32,
    /// −1 left to 1 right, never past `PAN`.
    pub pan: f32,
    /// A playback rate near 1.
    pub pitch: f32,
    pub track: Track,
}

/// Where the turn is heard from: the visitor's tile, which creature the
/// visitor is, and the turn, which moves the pitch.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Ear {
    pub at: Tile,
    pub visitor: Option<SpawnSeq>,
    pub turn: u64,
}

impl Ear {
    /// `None` when the visitor stands nowhere.
    pub fn of(state: &GameState) -> Option<Ear> {
        Some(Ear {
            at: game::fx::player_at(state)?,
            visitor: game::fx::player(state),
            turn: state.now.turn(),
        })
    }
}

/// Soundings sounding at once; another drops the quietest.
pub const AT_ONCE: usize = 8;
/// Two of the same cue closer than this are one.
pub const SAME: Duration = Duration::from_millis(40);
/// How much of the quieter of two same cues the one keeps.
const LOUDER: f32 = 0.25;
/// The furthest left or right a sounding sits: nothing in one ear only.
pub const PAN: f32 = 0.6;
/// How far a hash of tile and turn moves a pitch either way.
pub const PITCH: f32 = 0.04;

/// What `turn` (`fx::Effects::add`) sounds like from `ear`, in order of
/// start: each cue with its effect, a blow's at its contact (as its held
/// frame starts, with the flash), a flight's at its start and its landing. Motion
/// off (`still`) starts them all at once. Two same cues within `SAME` are
/// one, a little louder; of more than `AT_ONCE`, the quietest are dropped.
/// `ground` is the floor's terrain, for the visitor's footing.
pub fn soundings(turn: &[Timed], ear: &Ear, ground: &Grid<Terrain>, still: bool) -> Vec<Sounding> {
    let mut all = Vec::new();
    for Timed { fx, times } in turn {
        let at = |when: fn(&Times) -> Duration| {
            times
                .as_ref()
                .filter(|_| !still)
                .map_or(Duration::ZERO, when)
        };
        let start = at(|times| times.start);
        let mut sound = |cue, tile, start, track| {
            all.extend(placed(cue, tile, start, track, ear));
        };
        match *fx {
            Fx::Move { who, to, how, .. } => {
                let cue = match how {
                    Moved::Step if Some(who) == ear.visitor => match ground.get(to.0, to.1) {
                        Some(Terrain::DeepWater) => Cue::StepWet,
                        Some(Terrain::Grass) => Cue::StepGrass,
                        _ => Cue::Step,
                    },
                    Moved::Step => Cue::Shift,
                    Moved::Shoved | Moved::Leapt => Cue::Thrown,
                };
                sound(cue, to, start, Track::Events);
            }
            Fx::Strike {
                at: tile, weight, ..
            } => {
                sound(
                    Cue::blow(weight),
                    tile,
                    at(|times| times.contact),
                    Track::Events,
                );
            }
            Fx::Outcome { at: tile, kind } => {
                let cue = match kind {
                    Outcome::Miss | Outcome::Dodge => Some(Cue::Miss),
                    Outcome::Deflect | Outcome::Absorbed => Some(Cue::Turned),
                    // The blow's own cue says it.
                    Outcome::Graze => None,
                };
                if let Some(cue) = cue {
                    sound(cue, tile, start, Track::Events);
                }
            }
            Fx::Flight(ref trail) => {
                if let (Some(&first), Some(&last)) = (trail.path.first(), trail.path.last()) {
                    sound(Cue::Loosed, first, start, Track::Events);
                    sound(Cue::Struck, last, at(|times| times.end), Track::Events);
                }
            }
            Fx::Death { who, at: tile, .. } => {
                let cue = if Some(who) == ear.visitor {
                    Cue::End
                } else {
                    Cue::Death
                };
                sound(cue, tile, start, Track::Events);
            }
            Fx::Heard { from, .. } => sound(Cue::Heard, from, start, Track::Heard),
            // The blow's cue says it.
            Fx::Damage { .. } | Fx::Ripple { .. } => {}
            // With its burst: at the contact of the blow that made it.
            Fx::Opened { at: tile, .. } => sound(Cue::Opening, tile, start, Track::Events),
            // Unpanned, at the visitor: the rise is theirs.
            Fx::Grew { .. } => sound(Cue::SkillRises, ear.at, start, Track::Events),
            Fx::Spark { .. } => sound(Cue::Spark, ear.at, start, Track::Events),
            // Silent: the taking's own line says it; no cue is made for it yet.
            Fx::Vanish { .. } => {}
            // Silent: a notice's cue is a later plan's (`notices`, Out of scope).
            Fx::Sign { .. } => {}
        }
    }
    all.sort_by_key(|sounding| sounding.start);
    let mut kept: Vec<Sounding> = Vec::new();
    for sounding in all {
        match kept
            .iter_mut()
            .find(|one| one.cue == sounding.cue && sounding.start.saturating_sub(one.start) < SAME)
        {
            Some(one) => {
                let (loud, quiet) = if one.level >= sounding.level {
                    (one.level, sounding.level)
                } else {
                    (sounding.level, one.level)
                };
                one.level = (loud + LOUDER * quiet).min(1.0);
            }
            None => kept.push(sounding),
        }
    }
    let mut steps = 0usize;
    while kept.len() > AT_ONCE {
        steps += 1;
        if steps > game::MAX_ITERATIONS {
            break;
        }
        // The quietest, the latest of equals.
        let Some(quietest) = (0..kept.len())
            .rev()
            .take(game::MAX_ITERATIONS)
            .min_by(|&a, &b| kept[a].level.total_cmp(&kept[b].level))
        else {
            break;
        };
        kept.remove(quietest);
    }
    kept
}

/// `cue` at `tile` as heard from `ear`; `None` past `EARSHOT`.
fn placed(cue: Cue, tile: Tile, start: Duration, track: Track, ear: &Ear) -> Option<Sounding> {
    let (dx, dy) = (tile.0 - ear.at.0, tile.1 - ear.at.1);
    let distance = dx.abs().max(dy.abs());
    if distance > EARSHOT {
        return None;
    }
    let reach = EARSHOT as f32;
    Some(Sounding {
        cue,
        start,
        level: 1.0 - distance as f32 / (reach + 1.0),
        pan: (dx as f32 / reach).clamp(-1.0, 1.0) * PAN,
        pitch: 1.0 + PITCH * spread(tile, ear.turn),
        track,
    })
}

/// A number from −1 to 1 fixed by `tile` and `turn` (splitmix64), so two
/// steps never sound the same and no RNG is drawn.
fn spread(tile: Tile, turn: u64) -> f32 {
    let mut z = (u64::from(tile.0 as u32) << 32 | u64::from(tile.1 as u32))
        ^ turn.wrapping_mul(0x9E37_79B9_7F4A_7C15);
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^= z >> 31;
    (z >> 40) as f32 / (1u64 << 23) as f32 - 1.0
}

#[cfg(test)]
mod tests {
    use std::time::Instant;

    use game::{Cell, Rgb, Trail};

    use super::*;
    use crate::fx::{CONTACT, Effects, STEP, held};

    const VISITOR: SpawnSeq = SpawnSeq(1);

    fn ear() -> Ear {
        Ear {
            at: (10, 10),
            visitor: Some(VISITOR),
            turn: 7,
        }
    }

    fn floor() -> Grid<Terrain> {
        Grid::new(40, 20, Terrain::Floor)
    }

    /// The turn as the motion plan times it, and what it sounds like.
    fn heard(fx: Vec<Fx>, still: bool, ground: &Grid<Terrain>) -> Vec<Sounding> {
        let mut effects = Effects::default();
        effects.still = still;
        effects.player = Some(VISITOR);
        let turn = effects.add(fx, Instant::now(), None);
        soundings(&turn, &ear(), ground, still)
    }

    fn strike(at: Tile, weight: Weight) -> Fx {
        Fx::Strike {
            who: VISITOR,
            whom: SpawnSeq(2),
            from: (10, 10),
            at,
            weight,
        }
    }

    fn step(who: SpawnSeq, to: Tile) -> Fx {
        Fx::Move {
            who,
            from: (to.0 - 1, to.1),
            to,
            how: Moved::Step,
        }
    }

    fn flight(from: i32, len: i32) -> Fx {
        Fx::Flight(Trail {
            glyph: '|',
            fg: Rgb(1, 1, 1),
            path: (from..from + len).map(|x| (x, 10)).collect(),
            look: game::FlightLook::default(),
        })
    }

    fn cues(soundings: &[Sounding]) -> Vec<(Cue, Duration)> {
        soundings.iter().map(|s| (s.cue, s.start)).collect()
    }

    #[test]
    fn an_opening_sounds_with_the_blow_that_made_it() {
        let opened = Fx::Opened {
            who: SpawnSeq(2),
            at: (11, 10),
        };
        let trip = strike((11, 10), Weight::Light);
        let sounded = heard(vec![trip.clone(), opened.clone()], false, &floor());
        assert_eq!(
            cues(&sounded),
            [(Cue::BlowLight, CONTACT), (Cue::Opening, CONTACT)]
        );
        let still = heard(vec![trip, opened], true, &floor());
        assert!(
            still.iter().any(|s| s.cue == Cue::Opening),
            "motion off too"
        );
    }

    #[test]
    fn a_rise_sounds_once_each_unpanned_on_the_near_track() {
        let grew = |skill: &str| Fx::Grew {
            at: (10, 10),
            skill: skill.to_string(),
            level: 2,
        };
        let sounded = heard(vec![grew("dodge"), grew("poise")], false, &floor());
        let rises: Vec<_> = sounded
            .iter()
            .filter(|s| s.cue == Cue::SkillRises)
            .collect();
        assert_eq!(rises.len(), 2);
        assert!(
            rises
                .iter()
                .all(|s| s.pan == 0.0 && s.track == Track::Events)
        );
        assert!(rises[1].start >= rises[0].start + crate::fx::GROWTH_GAP);
    }

    #[test]
    fn a_blow_sounds_at_its_contact_with_its_weights_cue() {
        for (weight, cue) in [
            (Weight::Light, Cue::BlowLight),
            (Weight::Solid, Cue::BlowSolid),
            (Weight::Heavy, Cue::BlowHeavy),
        ] {
            let sounded = heard(vec![strike((11, 10), weight)], false, &floor());
            // At contact, as the held frame starts with the flash.
            assert_eq!(cues(&sounded), [(cue, CONTACT)], "{weight:?}");
        }
    }

    #[test]
    fn a_step_on_water_is_the_wet_one_and_a_creatures_is_a_shift() {
        let mut ground = floor();
        ground.set(11, 10, Terrain::DeepWater);
        ground.set(12, 10, Terrain::Grass);
        let cue = |fx| heard(vec![fx], false, &ground)[0].cue;
        assert_eq!(cue(step(VISITOR, (11, 10))), Cue::StepWet);
        assert_eq!(cue(step(VISITOR, (12, 10))), Cue::StepGrass);
        assert_eq!(cue(step(VISITOR, (13, 10))), Cue::Step);
        assert_eq!(cue(step(SpawnSeq(5), (11, 10))), Cue::Shift);
    }

    #[test]
    fn two_same_cues_within_forty_ms_are_one_a_little_louder() {
        let two = heard(
            vec![step(SpawnSeq(5), (12, 10)), step(SpawnSeq(6), (14, 10))],
            false,
            &floor(),
        );
        let one = heard(vec![step(SpawnSeq(5), (12, 10))], false, &floor());
        assert_eq!(two.len(), 1);
        assert!(two[0].level > one[0].level && two[0].level <= 1.0);
    }

    #[test]
    fn a_ninth_sounding_drops_the_quietest() {
        // Nine shifts 50 ms apart, the furthest the quietest.
        let turn: Vec<Timed> = (1..=9)
            .map(|n| Timed {
                fx: step(SpawnSeq(10 + n as u64), (10 + n, 10)),
                times: Some(Times {
                    start: Duration::from_millis(50 * (9 - n) as u64),
                    contact: Duration::ZERO,
                    end: Duration::ZERO,
                }),
            })
            .collect();
        let sounded = soundings(&turn, &ear(), &floor(), false);
        assert_eq!(sounded.len(), AT_ONCE);
        let furthest = Duration::ZERO;
        assert!(sounded.iter().all(|s| s.start != furthest), "{sounded:?}");
    }

    #[test]
    fn a_held_frame_starts_nothing_but_its_blow() {
        // Flights in turn from the start: without the held frame the second
        // would leave, and the first land, inside it.
        let fx = vec![
            strike((11, 10), Weight::Heavy),
            flight(11, 2),
            flight(11, 2),
        ];
        let sounded = heard(fx, false, &floor());
        let hold = CONTACT..CONTACT + held(Weight::Heavy);
        // The blow itself starts as the held frame does; nothing else in it.
        assert!(
            sounded
                .iter()
                .all(|s| s.cue == Cue::BlowHeavy || !hold.contains(&s.start)),
            "{:?}",
            cues(&sounded)
        );
        assert_eq!(
            cues(&sounded),
            [
                (Cue::Loosed, Duration::ZERO),
                (Cue::BlowHeavy, hold.start),
                (Cue::Struck, STEP * 2 + hold.end - CONTACT),
                (Cue::Loosed, STEP * 2 + hold.end - CONTACT),
                (Cue::Struck, STEP * 4 + hold.end - CONTACT),
            ]
        );
    }

    #[test]
    fn with_motion_off_a_turns_soundings_start_together() {
        let gone = Cell {
            glyph: 'g',
            fg: Rgb(1, 1, 1),
            bg: Rgb(0, 0, 0),
            sprite: None,
        };
        let fx = vec![
            step(VISITOR, (11, 10)),
            strike((12, 10), Weight::Heavy),
            Fx::Outcome {
                at: (12, 10),
                kind: Outcome::Deflect,
            },
            flight(11, 3),
            Fx::Death {
                who: SpawnSeq(2),
                at: (12, 10),
                glyph: gone,
                from: Some((11, 10)),
            },
        ];
        let sounded = heard(fx, true, &floor());
        assert_eq!(sounded.len(), 6, "{:?}", cues(&sounded));
        assert!(sounded.iter().all(|s| s.start.is_zero()));
    }

    #[test]
    fn a_sounding_is_placed_by_distance_and_column_and_never_past_earshot() {
        let here = placed(Cue::Step, (10, 10), Duration::ZERO, Track::Events, &ear()).unwrap();
        let far = (10 + EARSHOT, 10);
        let there = placed(Cue::Step, far, Duration::ZERO, Track::Events, &ear()).unwrap();
        assert_eq!((here.level, here.pan), (1.0, 0.0));
        assert!(there.level > 0.0 && there.level < here.level);
        assert!((there.pan - PAN).abs() < 1e-6);
        assert!(
            placed(
                Cue::Step,
                (far.0 + 1, 10),
                Duration::ZERO,
                Track::Events,
                &ear()
            )
            .is_none()
        );
        // The pitch is moved a little, differently from tile to tile.
        assert!((here.pitch - 1.0).abs() <= PITCH && here.pitch != there.pitch);
    }
}
