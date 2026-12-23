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
pub fn install(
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
pub fn palette(state: &GameState) -> Palette {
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
pub fn rule(state: &GameState, who: Entity, pick: impl Fn(Rule) -> Option<u32>) -> u32 {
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
pub fn attuning(state: &GameState) -> Option<crate::base::skill::SkillId> {
    on_dive(state).and_then(|phase| attunement(state, phase))
}

/// The phase of the dive the player is on; `None` at camp, which is in no
/// phase yet. What the character systems read (attunement, thriving styles,
/// discoveries), where `current` is what the world's rules read.
pub fn on_dive(state: &GameState) -> Option<&Phase> {
    match state.place {
        Place::Floor { .. } => current(state),
        Place::Camp => None,
    }
}

/// `value` grown by `pct` percent.
pub fn grown(value: i64, pct: u32) -> i64 {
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
pub fn check(phases: &[Phase]) -> Result<(), BlueprintError> {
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
pub fn current(state: &GameState) -> Option<&Phase> {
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
pub fn leaned(state: &GameState, amount: i32, types: DamageTypes) -> i32 {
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
pub fn turn(state: &mut GameState, places: usize) -> Option<String> {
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
