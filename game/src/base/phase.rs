//! Phases (`docs/gdd.md`, docs/plans/dives.md): the world turns through phases, and at camp you choose which one to wait for. A dive is fixed to the phase it began in; a dungeon's spawn entries may belong to some phases only. Listed in `data/phases.ron`; the first is where the world starts.

use hecs::Entity;
use serde::Deserialize;

use crate::base::blueprint::BlueprintError;
use crate::base::blueprints::Blueprints;
use crate::base::damage_type::{DamageTypeId, DamageTypes};
use crate::base::dive::Place;
use crate::base::state::GameState;
use crate::cell::Rgb;

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Phase {
    /// How content and saves name it.
    pub key: String,
    /// What the player reads: "the embers".
    pub name: String,
    /// What camp says when the wheel turns to it: its air, never its name as a number.
    pub wait: String,
    /// The element it leans toward, if any (docs/plans/phases.md). One kind
    /// of lean among others to come, never what a phase is: nothing may
    /// decide behaviour by matching on it.
    #[serde(default)]
    pub element: Option<DamageTypeId>,
    /// How much stronger damage of `element` is while it holds, in percent,
    /// for everyone alike.
    #[serde(default)]
    pub lean: u32,
    /// The phase it is opposed to, by key; that one names it back.
    #[serde(default)]
    pub opposite: Option<String>,
    /// The rules it bends, for everyone.
    #[serde(default)]
    pub rules: Vec<Rule>,
    /// The skill a use with stakes during it trains (`skill::train`), whose
    /// level softens its rules for the one who has it.
    #[serde(default)]
    pub attunement: Option<String>,
    /// How the world looks while it holds (ADR 0032). Look only.
    #[serde(default)]
    pub palette: Palette,
    /// The weather its air holds, if any (motion, "One weather"). Look only.
    #[serde(default)]
    pub weather: Option<Weather>,
    /// The name of the sound its air makes, a row of the frontend's sounds
    /// (docs/plans/sound.md, The air is the phase's). Sound only.
    #[serde(default)]
    pub air: Option<String>,
}

/// The phases the world turns through, in order (`data/phases.ron`); empty
/// for content without.
pub fn list(blueprints: &Blueprints) -> &[Phase] {
    blueprints
        .table::<Phases>()
        .map_or(&[], |phases| phases.as_slice())
}

/// The assembly's load step for phases: checked, then kept. Before the
/// dungeons, which name phases.
pub(crate) fn install(
    blueprints: &mut Blueprints,
    content: &crate::base::content::Content,
) -> Result<(), BlueprintError> {
    let phases = content.require::<Phases>()?.0.clone();
    *blueprints = with_phases(std::mem::take(blueprints), phases)?;
    Ok(())
}

/// `blueprints` with `phases`: a phase's attunement must be a skill there
/// is, and every phase a style thrives in one listed.
pub fn with_phases(
    mut blueprints: Blueprints,
    phases: Vec<Phase>,
) -> Result<Blueprints, BlueprintError> {
    for phase in &phases {
        if let Some(skill) = &phase.attunement
            && blueprints.skills().id(skill).is_none()
        {
            return Err(BlueprintError::BadPhases(format!(
                "{:?}'s attunement {skill:?} is no skill",
                phase.key
            )));
        }
    }
    let known = |key: &String| phases.iter().any(|phase| &phase.key == key);
    for (_, blueprint) in blueprints.all() {
        for (key, _) in blueprint.style.iter().flat_map(|style| &style.thrives) {
            if !known(key) {
                return Err(BlueprintError::BadPhases(format!(
                    "{:?} thrives in no phase {key:?}",
                    blueprint.name
                )));
            }
        }
    }
    blueprints.insert_table(Phases(phases));
    Ok(blueprints)
}

/// What hangs in a phase's air, for the frontend to draw. Look only: no rule
/// reads it, it draws no RNG and is never saved (a phase is saved by key).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Weather {
    pub kind: WeatherKind,
    /// Motes per hundred lit tiles.
    pub density: u32,
    /// Seconds a mote takes to drift a tile.
    pub drift: u32,
}

/// Kinds of weather; each is a look the frontend knows how to draw.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
pub enum WeatherKind {
    /// Motes seen only inside the held light.
    Dust,
}

/// The weather the current phase holds, `None` in a phase without any or when
/// content has no phases.
pub fn weather(state: &GameState) -> Option<Weather> {
    current(state).and_then(|phase| phase.weather)
}

/// The air the current phase sounds, `None` in a phase without any or when
/// content has no phases. Sound only: no rule reads it.
pub fn air(state: &GameState) -> Option<&str> {
    current(state).and_then(|phase| phase.air.as_deref())
}

/// A phase's grade over the game's own colours (ADR 0032): what content
/// draws is graded, never recoloured, so a new phase costs one record. Look
/// only: no rule reads it, it is never saved, and the identity (the
/// `Default`) leaves every colour as content gave it. Percent fields are
/// integers so a `Phase` stays `Eq`; 100 is "as is" where it says so.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Palette {
    /// How much of its colour a thing keeps, in percent: at the bottom of a
    /// dive when `sat_at_top` is set.
    pub sat: u32,
    /// The saturation at the top of a dive, falling to `sat` at its bottom,
    /// in percent; `None` keeps `sat` everywhere. Look only.
    #[serde(default)]
    pub sat_at_top: Option<u32>,
    /// What the rest leans to: a grey of the same brightness in this tone.
    pub tone: Rgb,
    /// How much brighter the world is drawn than the grade gives, in percent.
    pub gain: u32,
    /// How far tones are pulled toward the middle, in percent (100 = not).
    pub contrast: u32,
    /// The colour of black: what unlit ground and the lowest tone are.
    pub dark: Rgb,
    /// How much of a glyph's colour remembered ground keeps, in percent.
    pub remembered: u32,
    /// How much of its colour a lit glyph keeps at the rim of the held light,
    /// in percent. Read by the frontend's light (`look`), not by
    /// `game`.
    pub dim: u32,
    /// The held light at rest, at the deep end of its flicker and at the pale
    /// end. Data for the frontend's light (`look`), not read by
    /// `game`.
    pub light: Rgb,
    pub light_deep: Rgb,
    pub light_pale: Rgb,
}

impl Palette {
    /// The identity: full colour kept, no tone shift, the held light and the
    /// dark unchanged, so a light shows its own tint. What a shot of light is
    /// drawn under (`GameState.baseline`); `remembered` is half, as remembered
    /// ground has always been drawn; the light is the torch's.
    pub const BASELINE: Self = Self {
        sat: 100,
        sat_at_top: None,
        tone: Rgb(255, 255, 255),
        gain: 100,
        contrast: 100,
        dark: Rgb(0, 0, 0),
        remembered: 50,
        dim: 100,
        light: Rgb(255, 150, 50),
        light_deep: Rgb(255, 150, 50),
        light_pale: Rgb(255, 150, 50),
    };
}

impl Default for Palette {
    /// The identity (`BASELINE`): today's colours.
    fn default() -> Self {
        Self::BASELINE
    }
}

fn luma([r, g, b]: [f32; 3]) -> f32 {
    0.2126 * r + 0.7152 * g + 0.0722 * b
}

fn floats(Rgb(r, g, b): Rgb) -> [f32; 3] {
    [f32::from(r), f32::from(g), f32::from(b)]
}

fn bytes(c: [f32; 3]) -> Rgb {
    let byte = |v: f32| v.round().clamp(0.0, 255.0) as u8;
    Rgb(byte(c[0]), byte(c[1]), byte(c[2]))
}

impl Palette {
    fn pct(value: u32) -> f32 {
        value as f32 / 100.0
    }

    /// The grade: keep `sat` of the colour, lean the rest to `tone`, pull the
    /// tones toward the middle by `contrast`, lift black to `dark`.
    fn graded(&self, c: [f32; 3]) -> [f32; 3] {
        let (tone, dark) = (floats(self.tone), floats(self.dark));
        let (sat, contrast) = (Self::pct(self.sat), Self::pct(self.contrast));
        let lum = luma(c);
        let tone_lum = luma(tone).max(1.0);
        [0, 1, 2].map(|i| {
            let grey = tone[i] * lum / tone_lum;
            let v = grey + (c[i] - grey) * sat;
            let v = (70.0 + (v - 70.0) * contrast).clamp(0.0, 255.0);
            dark[i] + v * (255.0 - dark[i]) / 255.0
        })
    }

    /// `colour` under the grade, without `gain`: for text, whose brightness
    /// the page rules.
    pub fn grade(&self, colour: Rgb) -> Rgb {
        bytes(self.graded(floats(colour)))
    }

    /// A world colour: the grade, then lifted by `gain` so ground and walls
    /// read against the black. What `render_view` gives every world cell.
    pub fn world(&self, colour: Rgb) -> Rgb {
        let gain = Self::pct(self.gain);
        bytes(self.graded(floats(colour)).map(|v| (v * gain).min(255.0)))
    }

    /// A world colour (already through `world`) as remembered ground shows
    /// it: `remembered` of the way from `dark` to it.
    pub fn remember(&self, Rgb(r, g, b): Rgb) -> Rgb {
        let Rgb(dr, dg, db) = self.dark;
        let keep = i32::try_from(self.remembered).unwrap_or(100);
        let mix = |c: u8, d: u8| (i32::from(d) + (i32::from(c) - i32::from(d)) * keep / 100) as u8;
        Rgb(mix(r, dr), mix(g, dg), mix(b, db))
    }
}

/// The current phase's palette, the identity when content has no phases, its
/// saturation read for where the player stands.
pub(crate) fn palette(state: &GameState) -> Palette {
    if state.baseline {
        return Palette::BASELINE;
    }
    let Some(phase) = current(state) else {
        return Palette::default();
    };
    Palette {
        sat: sat_at(phase.palette, state),
        ..phase.palette
    }
}

/// `palette`'s saturation where the player stands: one that deepens loses
/// colour floor by floor, from `sat_at_top` at the top of a dive to `sat` at
/// its bottom. Camp is the top; a dungeon with one floor is all bottom.
fn sat_at(palette: Palette, state: &GameState) -> u32 {
    let Some(top) = palette.sat_at_top else {
        return palette.sat;
    };
    let Place::Floor { dungeon, floor, .. } = &state.place else {
        return top;
    };
    let floors = crate::base::dungeon::dungeon(&state.blueprints, dungeon)
        .map_or(1, |dungeon| dungeon.floors);
    if floors <= 1 {
        return palette.sat;
    }
    let down = i64::from((*floor).clamp(1, floors) - 1);
    let span = i64::from(floors - 1);
    let (top, bottom) = (i64::from(top), i64::from(palette.sat));
    u32::try_from(top + (bottom - top) * down / span).unwrap_or(palette.sat)
}

/// Each level of a phase's attunement takes this much off its rules' strength
/// for the attuned, in percent, up to `MOST_SOFTENED`.
const SOFTEN_PER_LEVEL: u32 = 5;
const MOST_SOFTENED: u32 = 75;

/// A rule a phase bends, with its strength in percent (docs/plans/phases.md).
/// Each is read in one place only, where its system already decides.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
pub enum Rule {
    /// Held light reaches this much farther (`light.rs`).
    LightReach(u32),
    /// Stamina comes back this much more slowly (`technique::stamina`).
    StaminaRecovery(u32),
    /// A missile loses this much of its hit chance per tile it flies
    /// (`combat::odds`).
    RangedFalloff(u32),
    /// A step costs this much more energy (`apply_commands`).
    MoveCost(u32),
}

/// The current phase's strength for the rule `pick` names, as it bears on
/// `who` (summed, 0 when the phase doesn't bend it): their attunement to the
/// phase softens it, by `SOFTEN_PER_LEVEL` a level, never past
/// `MOST_SOFTENED`. `rule(state, who, |r| match r { Rule::MoveCost(p) =>
/// Some(p), _ => None })`.
pub(crate) fn rule(state: &GameState, who: Entity, pick: impl Fn(Rule) -> Option<u32>) -> u32 {
    let Some(phase) = current(state) else {
        return 0;
    };
    let (hard, kind): (Vec<_>, Vec<_>) = phase
        .rules
        .iter()
        .filter_map(|&r| pick(r).map(|pct| (r.is_hardship(), pct)))
        .partition(|&(hardship, _)| hardship);
    let boon: u32 = kind.iter().map(|&(_, pct)| pct).sum();
    let strength: u32 = hard.iter().map(|&(_, pct)| pct).sum();
    let level = attunement(state, phase).map_or(0, |skill| {
        crate::base::skill_book::level(crate::base::skill_book::xp(state.reads(), who, skill))
    });
    let softened = (level * SOFTEN_PER_LEVEL).min(MOST_SOFTENED);
    boon + strength * (100 - softened) / 100
}

impl Rule {
    /// Whether it makes things harder, so attunement softens it; a boon
    /// (light reaching farther) is left whole.
    fn is_hardship(self) -> bool {
        !matches!(self, Rule::LightReach(_))
    }
}

/// `phase`'s attunement skill, if it has one the content knows.
fn attunement(state: &GameState, phase: &Phase) -> Option<crate::base::skill::SkillId> {
    let name = phase.attunement.as_ref()?;
    state.blueprints.skills().id(name)
}

/// The attunement a use with stakes trains now: the phase's of the dive the
/// player is on. Camp is in no phase yet.
pub(crate) fn attuning(state: &GameState) -> Option<crate::base::skill::SkillId> {
    on_dive(state).and_then(|phase| attunement(state, phase))
}

/// The phase of the dive the player is on; `None` at camp, which is in no
/// phase yet. What the character systems read (attunement, thriving styles,
/// discoveries), where `current` is what the world's rules read.
pub(crate) fn on_dive(state: &GameState) -> Option<&Phase> {
    match state.place {
        Place::Floor { .. } => current(state),
        Place::Camp => None,
    }
}

/// `value` grown by `pct` percent.
pub(crate) fn grown(value: i64, pct: u32) -> i64 {
    value + value * i64::from(pct) / 100
}

/// The phases as a content table (a local type, so `Table` is not orphaned).
#[derive(Debug, Clone)]
pub struct Phases(pub Vec<Phase>);

impl std::ops::Deref for Phases {
    type Target = Vec<Phase>;

    fn deref(&self) -> &Vec<Phase> {
        &self.0
    }
}

/// `phases.ron`; at least one phase, keys unique.
impl crate::content::Table for Phases {
    const NAME: &'static str = "phases";

    fn needs() -> Vec<std::any::TypeId> {
        crate::content::after_damage_types()
    }

    fn build(
        src: &dyn crate::content::Source,
        _: &crate::content::Content,
    ) -> Result<Self, BlueprintError> {
        let phases: Vec<Phase> = crate::content::required(src, "phases.ron")?;
        if phases.is_empty() {
            return Err(BlueprintError::BadPhases(
                "there must be at least one phase".into(),
            ));
        }
        check(&phases)?;
        Ok(Self(phases))
    }
}

/// Keys unique; an opposite exists and names this one back.
fn check(phases: &[Phase]) -> Result<(), BlueprintError> {
    let bad = |why: String| Err(BlueprintError::BadPhases(why));
    for (i, phase) in phases.iter().enumerate() {
        if phases[..i].iter().any(|other| other.key == phase.key) {
            return bad(format!("{:?} is listed twice", phase.key));
        }
        let Some(opposite) = &phase.opposite else {
            continue;
        };
        match phases.iter().find(|other| &other.key == opposite) {
            None => {
                return bad(format!(
                    "{:?}'s opposite {opposite:?} is no phase",
                    phase.key
                ));
            }
            Some(other) if other.opposite.as_ref() != Some(&phase.key) => {
                return bad(format!(
                    "{opposite:?} must name {:?} back as its opposite",
                    phase.key
                ));
            }
            Some(_) => {}
        }
    }
    Ok(())
}

/// The phase the world is in for whoever reads it: a dive's own (fixed when
/// it began), or at camp the one being waited for. Every reader of the phase
/// goes through here, so how it is decided can change in one place.
pub(crate) fn current(state: &GameState) -> Option<&Phase> {
    let key = match &state.place {
        Place::Floor { phase, .. } => phase,
        Place::Camp => &state.phase,
    };
    crate::base::phase::list(&state.blueprints)
        .iter()
        .find(|phase| &phase.key == key)
}

/// `amount` of damage of `types` as the current phase leans it: stronger by
/// its `lean` when it carries the phase's element, for anyone who deals it.
pub(crate) fn leaned(state: &GameState, amount: i32, types: DamageTypes) -> i32 {
    match current(state) {
        Some(Phase {
            element: Some(element),
            lean,
            ..
        }) if types.contains(*element) => {
            let lean = i32::try_from(*lean).unwrap_or(0);
            amount + amount * lean / 100
        }
        _ => amount,
    }
}

/// Turns the wheel `places` along (wrapping) and returns the new phase's air, the
/// line camp says for it; `None` when content has no phases or the wheel comes
/// back to where it was. Nobody picks a phase: it turns on coming home
/// (`dive::ascend`) and across the gap between lives (`legacy::build_ruins`).
pub(crate) fn turn(state: &mut GameState, places: usize) -> Option<String> {
    let phases = crate::base::phase::list(&state.blueprints);
    let here = phases.iter().position(|phase| phase.key == state.phase)?;
    let next = phases.get((here + places) % phases.len())?;
    if next.key == state.phase {
        return None;
    }
    let (key, air) = (next.key.clone(), next.wait.clone());
    state.phase = key;
    Some(air)
}

/// A phase as the camp's chooser shows it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PhaseView {
    pub name: String,
    /// The phase the next dive will be in.
    pub chosen: bool,
    /// The element it leans toward (its noun) and how much, if any.
    pub leans: Option<(String, u32)>,
    /// The rules it bends.
    pub rules: Vec<Rule>,
    /// Its opposite's name.
    pub opposite: Option<String>,
    /// The bottom's guardian, by display name, once the lineage has met it (`bottom::meet`).
    pub guardian: Option<String>,
    /// The bottom's relic, by display name, once it has been brought home by any life.
    pub relic: Option<String>,
}

/// Every phase in order, the choices for which to wait for, each with why
/// it can't be chosen if it can't.
pub fn phases(state: &GameState) -> Vec<PhaseView> {
    crate::base::phase::list(&state.blueprints)
        .iter()
        .map(|phase| {
            let (guardian, relic) = bottom(state, &phase.key);
            PhaseView {
                name: phase.name.clone(),
                chosen: phase.key == state.phase,
                leans: phase.element.and_then(|element| {
                    let noun = state.blueprints.damage_types().noun(element)?;
                    Some((noun.to_string(), phase.lean))
                }),
                rules: phase.rules.clone(),
                opposite: phase.opposite.as_ref().map(|key| {
                    crate::base::phase::list(&state.blueprints)
                        .iter()
                        .find(|other| &other.key == key)
                        .map_or_else(|| key.clone(), |other| other.name.clone())
                }),
                guardian,
                relic,
            }
        })
        .collect()
}

/// The guardian and relic of `phase`'s bottom, by display name, each `None` until known. Both
/// dungeons hold the same pair per phase, so the first dungeon speaks for both. A guardian is
/// known once met; a relic once any life brought it home (`known_relics` or this life's).
fn bottom(state: &GameState, phase: &str) -> (Option<String>, Option<String>) {
    let Some(dungeon) = crate::base::dungeon::first(&state.blueprints)
        .and_then(|key| crate::base::dungeon::dungeon(&state.blueprints, key))
    else {
        return (None, None);
    };
    let shown = |name: &str| {
        state
            .blueprints
            .get(name)
            .and_then(|blueprint| blueprint.noun())
            .unwrap_or(name)
            .to_string()
    };
    let guardian = dungeon
        .bottom_guardians(phase)
        .first()
        .filter(|name| state.kept().met_guardians.contains(**name))
        .map(|name| shown(name));
    let relic = dungeon
        .bottom_relics(phase)
        .first()
        .filter(|name| {
            state.kept().known_relics.contains(**name)
                || state.kept().brought_home.iter().any(|home| home == **name)
        })
        .map(|name| shown(name));
    (guardian, relic)
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    #[test]
    fn the_baseline_palette_changes_no_colour() {
        let baseline = Palette::BASELINE;
        for colour in [
            Rgb(0, 0, 0),
            Rgb(255, 150, 50),
            Rgb(12, 200, 90),
            Rgb(255, 255, 255),
        ] {
            assert_eq!(Palette::world(&baseline, colour), colour);
            assert_eq!(baseline.grade(colour), colour);
        }
        assert_eq!(baseline, Palette::default());
    }

    /// Phases for tests: a still one, where the world starts, and embers.
    pub(crate) fn test_phases() -> Vec<Phase> {
        let phase = |key: &str, name: &str, wait: &str| Phase {
            key: key.into(),
            name: name.into(),
            wait: wait.into(),
            element: None,
            lean: 0,
            opposite: None,
            rules: Vec::new(),
            attunement: None,
            palette: Palette::default(),
            weather: None,
            air: None,
        };
        vec![
            phase("Still", "the stillness", "The air settles."),
            Phase {
                element: Some(DamageTypeId::FIRE),
                lean: 50,
                rules: vec![
                    Rule::LightReach(50),
                    Rule::StaminaRecovery(100),
                    Rule::RangedFalloff(10),
                    Rule::MoveCost(50),
                ],
                ..phase("Embers", "the embers", "Heat rises from below.")
            },
        ]
    }

    fn at_camp() -> GameState {
        let blueprints = crate::base::camp::with_camp(
            crate::base::state::tests::test_blueprints(),
            Some(crate::base::camp::tests::test_camp()),
        );
        crate::start::new(9, blueprints).unwrap()
    }

    #[test]
    fn the_wheel_turns_along_the_phases_and_wraps_and_says_the_air() {
        let mut state = at_camp();
        assert_eq!(state.phase, "Still", "the world starts in the first phase");
        assert_eq!(
            turn(&mut state, 1).as_deref(),
            Some("Heat rises from below.")
        );
        assert_eq!(state.phase, "Embers");
        assert_eq!(
            phases(&state).iter().map(|p| p.chosen).collect::<Vec<_>>(),
            [false, true]
        );
        assert_eq!(turn(&mut state, 3).as_deref(), Some("The air settles."));
        assert_eq!(state.phase, "Still", "past the last it wraps to the first");
        assert_eq!(turn(&mut state, 0), None, "no places, no turn");
        assert_eq!(turn(&mut state, 2), None, "a whole round comes back");
    }

    /// The data's phases, read under the game's own damage types (their
    /// elements are names).
    fn shipped(data: &std::path::Path) -> Vec<Phase> {
        crate::content::table::<Phases>(data).unwrap().0
    }

    #[test]
    fn the_shipped_phases_load() {
        let data = crate::testkit::data();
        let phases = shipped(&data);
        let keys: Vec<&str> = phases.iter().map(|p| p.key.as_str()).collect();
        assert_eq!(keys, ["Stillness", "Embers", "Rime", "Tempest", "Mire"]);
        assert_eq!(phases[0].element, None, "the stillness leans nowhere");
    }

    #[test]
    fn weather_is_the_current_phases_and_a_phase_without_has_none() {
        let dust = Weather {
            kind: WeatherKind::Dust,
            density: 3,
            drift: 7,
        };
        let mut phases = test_phases();
        phases[0].weather = Some(dust);
        let blueprints = crate::base::camp::with_camp(
            crate::base::phase::with_phases(crate::base::state::tests::test_blueprints(), phases)
                .unwrap(),
            Some(crate::base::camp::tests::test_camp()),
        );
        let mut state = crate::start::new(9, blueprints).unwrap();
        assert_eq!(weather(&state), Some(dust));
        turn(&mut state, 1);
        assert_eq!(weather(&state), None);
    }

    #[test]
    fn air_is_the_current_phases_and_a_phase_without_has_none() {
        let mut phases = test_phases();
        phases[0].air = Some("room".into());
        let blueprints = crate::base::camp::with_camp(
            crate::base::phase::with_phases(crate::base::state::tests::test_blueprints(), phases)
                .unwrap(),
            Some(crate::base::camp::tests::test_camp()),
        );
        let mut state = crate::start::new(9, blueprints).unwrap();
        assert_eq!(air(&state), Some("room"));
        turn(&mut state, 1);
        assert_eq!(air(&state), None);
    }

    #[test]
    fn only_the_stillness_in_content_has_an_air() {
        let phases = shipped(&crate::testkit::data());
        assert!(phases[0].air.is_some(), "the first phase has an air");
        assert!(phases[1..].iter().all(|phase| phase.air.is_none()));
    }

    #[test]
    fn the_stillness_in_content_holds_dust() {
        let phases = shipped(&crate::testkit::data());
        let weather = phases[0].weather.expect("the first phase has weather");
        assert_eq!(weather.kind, WeatherKind::Dust);
        assert!(phases[1..].iter().all(|phase| phase.weather.is_none()));
    }

    #[test]
    fn an_opposite_must_exist_and_name_its_phase_back() {
        let mut phases = test_phases();
        phases[1].opposite = Some("Rime".into());
        assert!(check(&phases).is_err(), "no such phase");
        phases[1].opposite = Some("Still".into());
        assert!(
            check(&phases).is_err(),
            "the stillness doesn't name it back"
        );
        phases[0].opposite = Some("Embers".into());
        assert!(check(&phases).is_ok());
    }

    #[test]
    fn the_lean_strengthens_its_element_only_and_only_in_its_phase() {
        let mut state = crate::base::state::tests::bare_state();
        let fire = DamageTypes::single(DamageTypeId::FIRE);
        let cold = DamageTypes::single(DamageTypeId::COLD);
        assert_eq!(
            leaned(&state, 10, fire),
            10,
            "the stillness changes nothing"
        );
        state.phase = "Embers".into();
        state.place = Place::Camp;
        assert_eq!(leaned(&state, 10, fire), 15);
        assert_eq!(leaned(&state, 10, cold), 10);
        assert_eq!(leaned(&state, 10, DamageTypes::default()), 10);
        state.place = Place::Floor {
            dungeon: "Test".into(),
            phase: "Still".into(),
            dive: 1,
            floor: 1,
        };
        assert_eq!(leaned(&state, 10, fire), 10, "a dive keeps its own phase");
    }

    /// A bare state in the test embers, which bend every rule.
    fn in_embers() -> GameState {
        let mut state = crate::base::state::tests::bare_state();
        set_floor_phase(&mut state, "Embers");
        state
    }

    /// The bare state's floor in `phase`: a dive's own phase is what holds.
    pub(crate) fn set_floor_phase(state: &mut GameState, key: &str) {
        if let Place::Floor { phase, .. } = &mut state.place {
            *phase = key.into();
        }
    }

    #[test]
    fn move_cost_makes_a_step_dearer_only_in_its_phase() {
        use crate::base::entity::Energy;
        for (mut state, cost) in [
            (crate::base::state::tests::bare_state(), crate::cost::MOVE),
            (in_embers(), crate::cost::MOVE * 3 / 2),
        ] {
            let player = state.player;
            state.give(player, Energy(0));
            state.run(crate::command::Command::from(crate::command::Move {
                actor: player,
                dir: crate::input::Dir::E,
            }));
            assert_eq!(state.part::<Energy>(player).unwrap().0, -cost);
        }
    }

    #[test]
    fn stamina_recovery_slows_stamina_only_in_its_phase() {
        use crate::base::entity::{Pool, Stamina};
        let pool = Stamina(Pool {
            value: 0,
            max: 10,
            as_of: crate::base::time::Tick::default(),
            regen_ticks: 100,
            growth: Vec::new(),
        });
        for (mut state, ticks) in [
            (crate::base::state::tests::bare_state(), 100),
            (in_embers(), 200),
        ] {
            let player = state.player;
            state.give(player, pool.clone());
            let (_, rates) = crate::base::technique::stamina(&state, player).unwrap();
            assert_eq!(rates.regen_ticks, ticks);
        }
    }

    #[test]
    fn light_reach_carries_a_held_light_farther_only_in_its_phase() {
        use crate::base::entity::Light;
        let lit_at_edge = |mut state: GameState| {
            let player = state.player;
            crate::testkit::thing("torch")
                .item()
                .with(Light {
                    radius: 2,
                    tint: crate::cell::Rgb(255, 150, 50),
                    tint_bp: 5_000,
                })
                .equipped_on(player, 0)
                .make(&mut state);
            crate::testkit::see_everything(&mut state);
            // Three tiles east of the player at (1, 1): past a radius of 2.
            crate::light::lit_by(&state)(4, 1).is_some()
        };
        assert!(!lit_at_edge(crate::base::state::tests::bare_state()));
        assert!(lit_at_edge(in_embers()));
    }

    /// A learner on a floor of the shipped data in `phase`, and a goblin.
    fn attuning_in(phase: &str) -> (GameState, Entity) {
        let data = crate::testkit::blueprints();
        let mut state = crate::base::state::tests::bare_state_with(data);
        set_floor_phase(&mut state, phase);
        let player = state.player;
        state.give(player, crate::base::entity::Learner);
        let goblin = state
            .spawn(crate::base::spawn::Spawn::blueprint("Goblin").at(3, 1))
            .unwrap();
        (state, goblin)
    }

    fn level_of(state: &GameState, who: Entity, skill: &str) -> u32 {
        let id = state.blueprints.skills().id(skill).unwrap();
        crate::base::skill_book::level(crate::base::skill_book::xp(state.reads(), who, id))
    }

    #[test]
    fn a_use_with_stakes_on_a_dive_trains_its_phases_attunement_and_camp_none() {
        let (mut state, goblin) = attuning_in("Rime");
        let player = state.player;
        let xp = |state: &GameState| {
            let id = state.blueprints.skills().id("Rime attunement").unwrap();
            crate::base::skill_book::xp(state.reads(), player, id)
        };
        crate::base::skill_book::train(&mut state, player, &[], goblin, 10);
        assert!(xp(&state) > 0);
        assert_eq!(level_of(&state, player, "Mire attunement"), 0);
        let before = xp(&state);
        state.place = Place::Camp;
        state.phase = "Rime".into();
        crate::base::skill_book::train(&mut state, player, &[], goblin, 10);
        assert_eq!(xp(&state), before, "camp is in no phase yet");
    }

    #[test]
    fn attunement_softens_a_hardship_for_the_attuned_only_and_never_the_lean() {
        let (mut state, goblin) = attuning_in("Mire");
        let player = state.player;
        let mud = |state: &GameState, who| {
            rule(state, who, |r| match r {
                Rule::MoveCost(pct) => Some(pct),
                _ => None,
            })
        };
        assert_eq!(mud(&state, player), 25);
        let id = state.blueprints.skills().id("Mire attunement").unwrap();
        let attuned = vec![(id, crate::base::skill_book::xp_for(10))];
        crate::base::skill_book::gain(&mut state, player, &attuned);
        assert_eq!(
            mud(&state, player),
            12,
            "half of 25, rounded down: 10 levels"
        );
        assert_eq!(mud(&state, goblin), 25, "the goblin is not attuned");
        let acid = DamageTypes::single(DamageTypeId::ACID);
        assert_eq!(leaned(&state, 10, acid), 15, "the lean is everyone's");
    }

    #[test]
    fn a_style_thriving_in_the_dives_phase_gains_more() {
        let brawling_xp = |phase: &str| {
            let (mut state, goblin) = attuning_in(phase);
            let player = state.player;
            state
                .spawn(crate::base::spawn::Spawn::blueprint("Brawling").attached_to(player))
                .unwrap();
            let book = state.blueprints.skills();
            let used = [book.id("Melee").unwrap(), book.id("Unarmed").unwrap()];
            crate::base::skill_book::train(&mut state, player, &used, goblin, 10);
            let id = state.blueprints.skills().id("Brawling").unwrap();
            crate::base::skill_book::xp(state.reads(), player, id)
        };
        assert_eq!(brawling_xp("Stillness"), 10);
        assert_eq!(brawling_xp("Embers"), 15, "brawling thrives in the embers");
    }

    #[test]
    fn a_phase_discovery_inspires_only_in_its_phase_with_stakes() {
        let hardened = |phase: &str| {
            let (mut state, goblin) = attuning_in(phase);
            let player = state.player;
            let book = state.blueprints.skills();
            let ready = vec![
                (
                    book.id("Toughness").unwrap(),
                    crate::base::skill_book::xp_for(3),
                ),
                (
                    book.id("Embers attunement").unwrap(),
                    crate::base::skill_book::xp_for(2),
                ),
            ];
            crate::base::skill_book::gain(&mut state, player, &ready);
            let idea = crate::base::discovery::ideas(&state)
                .into_iter()
                .find(|idea| idea.name == "Ember-hardened")
                .unwrap();
            let embers = crate::base::phase::list(&state.blueprints)
                .iter()
                .find(|p| p.key == "Embers")
                .map(|p| p.name.clone())
                .unwrap();
            assert_eq!(idea.phase, Some((embers, phase == "Embers")));
            crate::base::skill_book::train(&mut state, player, &[], goblin, 10);
            crate::discovery::proficiencies(&state)
                .iter()
                .any(|p| p.name == "ember-hardened")
        };
        assert!(!hardened("Mire"));
        assert!(hardened("Embers"));
    }

    #[test]
    fn a_phase_naming_an_unknown_attunement_fails_to_load() {
        let mut phases = test_phases();
        phases[1].attunement = Some("Lava attunement".into());
        let loaded =
            crate::base::phase::with_phases(crate::base::state::tests::test_blueprints(), phases);
        assert!(matches!(loaded, Err(BlueprintError::BadPhases(why)) if why.contains("Lava")));
    }

    /// The bottom of the chosen phase is named only as the lineage knows it: the guardian once
    /// met, the relic once brought home. Reads the shipped data's first pair, pins no names.
    #[test]
    fn a_bottom_names_its_guardian_once_met_and_its_relic_once_home() {
        let blueprints = crate::testkit::blueprints();
        let mut state = crate::start::bare(9, blueprints).unwrap();
        let key = state.phase.clone();
        let dungeon_key = crate::base::dungeon::first(&state.blueprints)
            .unwrap()
            .to_string();
        let dungeon = crate::base::dungeon::dungeon(&state.blueprints, &dungeon_key)
            .unwrap()
            .clone();
        let guardian = dungeon.bottom_guardians(&key)[0].to_string();
        let relic = dungeon.bottom_relics(&key)[0].to_string();
        let chosen = |state: &GameState| phases(state).into_iter().find(|p| p.chosen).unwrap();
        assert_eq!(chosen(&state).guardian, None);
        assert_eq!(chosen(&state).relic, None);
        state.kept.met_guardians.insert(guardian.clone());
        let named = state.blueprints.get(&guardian).unwrap().noun().unwrap();
        assert_eq!(chosen(&state).guardian.as_deref(), Some(named));
        assert_eq!(
            chosen(&state).relic,
            None,
            "meeting a guardian names no relic"
        );
        state.kept.brought_home.push(relic);
        assert!(chosen(&state).relic.is_some());
    }

    /// Folk names take "the" and a capital (docs/bible.md); pins no wording.
    #[test]
    fn shipped_phase_and_dungeon_names_are_folk_names() {
        let blueprints = crate::testkit::blueprints();
        let folk = |name: &str| {
            name.strip_prefix("the ")
                .and_then(|rest| rest.chars().next())
                .is_some_and(char::is_uppercase)
        };
        for phase in crate::base::phase::list(&blueprints) {
            assert!(folk(&phase.name), "phase {:?}", phase.name);
        }
        for (key, dungeon) in crate::base::dungeon::all(&blueprints) {
            assert!(folk(&dungeon.name), "dungeon {key}: {:?}", dungeon.name);
        }
    }

    #[test]
    fn a_deepening_palette_loses_colour_down_a_dive_and_camp_is_its_top() {
        let mut phases = test_phases();
        phases[0].palette = Palette {
            sat: 0,
            sat_at_top: Some(100),
            ..Palette::default()
        };
        let blueprints =
            crate::base::phase::with_phases(crate::base::state::tests::test_blueprints(), phases)
                .unwrap();
        let mut state = crate::base::state::tests::bare_state_with(blueprints);
        assert_eq!(palette(&state).sat, 100, "camp is the top");
        let floors = crate::base::dungeon::tests::test_dungeon().floors;
        assert!(floors > 1);
        let mut at = |floor| {
            state.place = Place::Floor {
                dungeon: "Test".into(),
                phase: "Still".into(),
                dive: 1,
                floor,
            };
            palette(&state).sat
        };
        assert_eq!(at(1), 100, "the top keeps its colour");
        assert_eq!(at(floors), 0, "the bottom is ash");
        let mut last = 100;
        for floor in 2..floors {
            let now = at(floor);
            assert!(now <= last, "floor {floor}: {now} after {last}");
            last = now;
        }
    }
}
