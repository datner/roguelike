//! Prints tellings of the named fact sets (`telling::samples`), grouped by angle, with the
//! fragment ids beside each line, as Markdown: `scripts/tell.sh` writes it to
//! `docs/telling/samples.md` for the owner to read (docs/plans/telling.md, The owner reads
//! samples). For the tired archer it also finds the seeds that give the owner's examples.
//!
//! Usage: `cargo run -q -p game --example tell [TELLINGS]` (default 200 a set), or
//! `... --example tell proof`: the floor bot's deaths, told (`scripts/tell.sh proof`).

use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::path::Path;

use game::Blueprints;
use game::balance::{Act, Build, Dive, Level, dive_death};

use game::telling::samples::{self, Sample};
use game::telling::{
    Facts, Key, Know, Occasion, Speaker, State, Stumble, Telling, Weighed, Words, say, tell, traces,
};

/// The owner's two examples, and the angle each is told under.
const OWNER: [(&str, &str); 2] = [
    (
        "slow-decline",
        "Ana had been tired since well before the third floor of the Caves. Tired is how two \
         goblins happen. One of them landed the blow.",
    ),
    (
        "ironic",
        "Ana could put an arrow wherever she liked. The goblin that killed her was close \
         enough to touch. There had been two of them, and she had been tired a while.",
    ),
];
/// Distinct tellings shown for each angle.
const SHOWN: usize = 6;
/// Seeds searched for an owner's example.
const SEARCH: u64 = 200_000;

fn ids(telling: &Telling) -> String {
    let ornament = telling.ornament.iter().map(|id| format!("({id})"));
    telling
        .lines
        .iter()
        .filter(|line| !line.told.is_empty())
        .map(|line| {
            line.told
                .iter()
                .map(|told| told.fragment.as_str())
                .collect::<Vec<_>>()
                .join(" + ")
        })
        .chain(ornament)
        .collect::<Vec<_>>()
        .join(" · ")
}

fn show(
    words: &Words,
    occasion: Occasion,
    sample: &Sample,
    count: u64,
    mut speaker: Speaker,
    title: &str,
) {
    println!("## {title}\n");
    let known = speaker.know.filter(&sample.facts);
    let facts: Vec<String> = known
        .0
        .iter()
        .map(|weighed| format!("{:?} {}", weighed.fact.key(), weighed.weight))
        .collect();
    println!("Facts the teller knows: {}.\n", facts.join(", "));
    let candidates: Vec<String> = game::telling::tell::candidates(words, occasion, &known)
        .iter()
        .map(|(angle, fit)| format!("{} {fit}", angle.name))
        .collect();
    println!("Angles that fit: {}.\n", candidates.join(", "));
    if !speaker.tics.is_empty() {
        println!("Tics: {}.\n", speaker.tics.join(", "));
    }

    let mut by_angle: BTreeMap<String, (u64, Vec<Telling>)> = BTreeMap::new();
    let mut ornaments = 0;
    for seed in 0..count {
        let telling = tell(
            words,
            occasion,
            &sample.about,
            &sample.facts,
            &speaker,
            seed,
        );
        ornaments += u64::from(telling.ornament.is_some());
        game::telling::tell::used(&mut speaker, &telling);
        let entry = by_angle.entry(telling.angle.clone()).or_default();
        entry.0 += 1;
        if entry.1.len() < SHOWN && !entry.1.iter().any(|t| t.text() == telling.text()) {
            entry.1.push(telling);
        }
    }
    println!("Ornaments: {ornaments} of {count} tellings.\n");
    for (angle, (times, tellings)) in &by_angle {
        println!("### {angle} ({times} of {count})\n");
        for telling in tellings {
            println!("- {}  \n  `{}`", telling.text(), ids(telling));
        }
        println!();
    }
}

fn owner(words: &Words) {
    let sample = samples::tired_archer();
    println!("## The owner's examples\n");
    println!("The tired archer's facts, told by the narrator with no history.\n");
    for (angle, text) in OWNER {
        let found = (0..SEARCH).find_map(|seed| {
            let telling = tell(
                words,
                Occasion::Death,
                &sample.about,
                &sample.facts,
                &Speaker::narrator(),
                seed,
            );
            (telling.angle == angle && telling.text() == text).then_some((seed, telling))
        });
        match found {
            Some((seed, telling)) => {
                println!(
                    "- {angle}, seed {seed}: {}  \n  `{}`",
                    telling.text(),
                    ids(&telling)
                );
            }
            None => println!("- {angle}: NOT REACHED: {text}"),
        }
    }
    println!();
}

/// Deaths asked of each origin.
const DEATHS: usize = 50;
/// Seeds tried for an origin before giving up on its deaths.
const SEEDS: u64 = 600;
/// Floors a dive plays at most.
const FLOORS: u32 = 20;

/// The policy of the origin's bench build (`bench/builds/`), the naive floor bot.
fn policy(origin: &str) -> Vec<Act> {
    let trip = || Act::Perform("Trip".into());
    match origin {
        "Wanderer" => vec![trip(), Act::Draw { far: 4 }, Act::Fire, Act::Bump],
        "Duelist" => vec![trip(), Act::Bump],
        "HedgeMage" => vec![
            Act::Cast("Firebolt".into()),
            Act::Cast("ArcaneLance".into()),
            Act::Cast("MagicMissile".into()),
            Act::Bump,
        ],
        "PitFighter" => vec![Act::Perform("Headbutt".into()), trip(), Act::Bump],
        _ => vec![Act::Bump],
    }
}

/// How often each angle fired and each fact was present and told, over some deaths.
#[derive(Default)]
struct Tally {
    deaths: u64,
    angles: BTreeMap<String, u64>,
    /// By angle: deaths where it was a candidate (fit 40 or more).
    fits: BTreeMap<String, u64>,
    /// By fact: deaths where it was present, deaths where the telling stated it.
    facts: BTreeMap<String, (u64, u64)>,
}

fn pct(part: u64, whole: u64) -> String {
    if whole == 0 {
        return "-".into();
    }
    format!("{:.0}%", part as f64 * 100.0 / whole as f64)
}

/// The floor bot's deaths, told: `scripts/tell.sh proof` writes `docs/telling/proof.md`.
fn proof(blueprints: &Blueprints, words: &Words) {
    let mut out = String::new();
    let origins = game::origins(blueprints);
    let mut tallies: Vec<(String, Tally)> = Vec::new();
    let mut notes = String::new();
    for origin in &origins {
        let build = Build {
            name: origin.key.clone(),
            note: String::new(),
            extends: None,
            origin: Some(origin.key.clone()),
            skills: BTreeMap::new(),
            stats: None,
            equipment: None,
            techniques: Vec::new(),
            spells: Vec::new(),
            style: None,
            policy: policy(&origin.key),
            crafts: Vec::new(),
            tactics: Vec::new(),
            after: None,
            tier: game::balance::Tier::Naive,
        };
        let route = Dive {
            name: "Caves".into(),
            dungeon: "Caves".into(),
            phase: None,
            floors: FLOORS,
        };
        let mut tally = Tally::default();
        let mut dives = 0u64;
        for seed in 1..=SEEDS {
            if tally.deaths as usize >= DEATHS {
                break;
            }
            dives += 1;
            let death = match dive_death(blueprints, (&build, Level::Start), &route, seed, false) {
                Ok((_, Some(death))) => death,
                Ok(_) => continue,
                Err(err) => {
                    eprintln!("{err}");
                    std::process::exit(1);
                }
            };
            let about = game::About {
                name: "Ana".into(),
                pronoun: game::entity::Pronoun::She,
                dungeon: Some("the Caves".into()),
            };
            let telling = tell(
                words,
                Occasion::Death,
                &about,
                &death.facts,
                &Speaker::narrator(),
                seed,
            );
            tally.deaths += 1;
            *tally.angles.entry(telling.angle.clone()).or_default() += 1;
            let fits = game::telling::tell::candidates(words, Occasion::Death, &death.facts);
            for (angle, _) in &fits {
                *tally.fits.entry(angle.name.clone()).or_default() += 1;
            }
            let told: Vec<_> = telling.lines.iter().flat_map(|line| line.facts()).collect();
            let mut present = Vec::new();
            for weighed in &death.facts.0 {
                let key = weighed.fact.key();
                if !present.contains(&key) {
                    present.push(key);
                }
            }
            for key in present {
                let entry = tally.facts.entry(format!("{key:?}")).or_default();
                entry.0 += 1;
                entry.1 += u64::from(told.contains(&key));
            }
        }
        let _ = writeln!(
            notes,
            "- {}: {} deaths in {dives} dives (seeds 1 to {dives}).",
            origin.key, tally.deaths
        );
        tallies.push((origin.key.clone(), tally));
    }
    let mut all = Tally::default();
    for (_, tally) in &tallies {
        all.deaths += tally.deaths;
        for (angle, n) in &tally.angles {
            *all.angles.entry(angle.clone()).or_default() += n;
        }
        for (angle, n) in &tally.fits {
            *all.fits.entry(angle.clone()).or_default() += n;
        }
        for (fact, (present, told)) in &tally.facts {
            let entry = all.facts.entry(fact.clone()).or_default();
            entry.0 += present;
            entry.1 += told;
        }
    }
    tallies.insert(0, ("All".into(), all));

    let _ = writeln!(
        out,
        "---\ntitle: Telling proof\ntype: note\npermalink: roguelike/telling/proof\n---\n"
    );
    let _ = writeln!(
        out,
        "# Telling proof\n\nWritten by `scripts/tell.sh proof`: up to {DEATHS} deaths of the naive \
         floor bot (the policy of each origin's bench build, no tactics) in the Caves, on seeds \
         1 up, each told once by the narrator for the Death occasion, with the seed of its dive. \
         Fixed seeds and the game's streams only, so a rerun gives the same page.\n\n{notes}"
    );
    let header: Vec<&str> = tallies.iter().map(|(name, _)| name.as_str()).collect();
    let rule = "---|".repeat(header.len() + 1);
    let _ = writeln!(
        out,
        "## Angles fired\n\nPer angle: how often the telling took it, and how often it fitted \
         (fit 40 or more, a candidate): the second figure.\n"
    );
    let _ = writeln!(
        out,
        "| angle | {} |\n|{rule}",
        header
            .iter()
            .map(|name| format!("{name} told / fit"))
            .collect::<Vec<_>>()
            .join(" | ")
    );
    let angles: Vec<&str> = words
        .angles
        .iter()
        .filter(|angle| angle.occasion == Occasion::Death)
        .map(|angle| angle.name.as_str())
        .collect();
    for angle in &angles {
        let cells: Vec<String> = tallies
            .iter()
            .map(|(_, tally)| {
                let n = tally.angles.get(*angle).copied().unwrap_or(0);
                let fit = tally.fits.get(*angle).copied().unwrap_or(0);
                format!(
                    "{} ({n}) / {}",
                    pct(n, tally.deaths),
                    pct(fit, tally.deaths)
                )
            })
            .collect();
        let _ = writeln!(out, "| {angle} | {} |", cells.join(" | "));
    }
    let deaths: Vec<String> = tallies.iter().map(|(_, t)| t.deaths.to_string()).collect();
    let _ = writeln!(out, "| deaths | {} |\n", deaths.join(" | "));
    let mut keys: Vec<&String> = tallies
        .iter()
        .flat_map(|(_, tally)| tally.facts.keys())
        .collect();
    keys.sort();
    keys.dedup();
    let _ = writeln!(
        out,
        "## Facts\n\nPer fact: how often it was present among the death's facts, and how often \
         the telling stated it (of the deaths where it was present: the second figure).\n"
    );
    let _ = writeln!(
        out,
        "| fact | {} |\n|{rule}",
        header
            .iter()
            .map(|name| format!("{name} present / told"))
            .collect::<Vec<_>>()
            .join(" | ")
    );
    for key in keys {
        let cells: Vec<String> = tallies
            .iter()
            .map(|(_, tally)| {
                let (present, told) = tally.facts.get(key).copied().unwrap_or((0, 0));
                format!("{} / {}", pct(present, tally.deaths), pct(told, present))
            })
            .collect();
        let _ = writeln!(out, "| {key} | {} |", cells.join(" | "));
    }
    print!("{out}");
}

fn main() {
    if std::env::args().nth(1).as_deref() == Some("proof") {
        let data = Path::new(env!("CARGO_MANIFEST_DIR")).join("../data");
        let blueprints = match game::assembly::content::load(&data) {
            Ok(blueprints) => blueprints,
            Err(err) => {
                eprintln!("{err}");
                std::process::exit(1);
            }
        };
        proof(&blueprints, game::telling::telling(&blueprints));
        return;
    }
    let count = std::env::args()
        .nth(1)
        .and_then(|arg| arg.parse().ok())
        .unwrap_or(200);
    let data = Path::new(env!("CARGO_MANIFEST_DIR")).join("../data");
    let words = match Words::load(&data) {
        Ok(words) => words,
        Err(err) => {
            eprintln!("{err}");
            std::process::exit(1);
        }
    };
    println!(
        "---\ntitle: Telling samples\ntype: note\npermalink: roguelike/telling/samples\n---\n"
    );
    println!("# Telling samples\n");
    println!(
        "Written by `scripts/tell.sh`: the narrator's tellings of named deaths, {count} each, \
         grouped by angle, at most {SHOWN} distinct a angle. Beside each line, the fragment \
         ids it was built from; strike a line by its id. [Claude]: none of these words are \
         the owner's yet.\n"
    );
    owner(&words);
    for sample in samples::all() {
        show(
            &words,
            Occasion::Death,
            &sample,
            count,
            Speaker::narrator(),
            sample.name,
        );
    }
    // A ruin's epitaph, told by a person of each temper, who knows only what camp knew.
    let ruin = samples::ruin();
    println!(
        "# Epitaphs\n\nThe ruin of a life that ended below, years ago, told by someone at camp \
         of each temper, with every tic the temper has (a person has up to three).\n"
    );
    for temper in &words.tempers {
        let tics = temper.tics.iter().map(|tic| tic.id.clone()).collect();
        let know = Know::Only(game::telling::facts::CAMP_KNOWS.to_vec());
        let speaker = Speaker::person(&temper.name, know, tics);
        show(
            &words,
            Occasion::Ruin,
            &ruin,
            count,
            speaker,
            &format!("{}, {}", ruin.name, temper.name),
        );
    }
    lives(&words, count);
    stumbles(&words, count);
    arrivals(&words, count);
}

/// The life line after each sample's account: the narrator tells the account, then what it
/// left of `Depth` and `Skill` as the `Life` occasion, on the one ornament bar, as
/// `legacy::life_of` does.
fn lives(words: &Words, count: u64) {
    println!(
        "# Lives\n\nThe line after a death's account: the `Depth` and `Skill` the account \
         left out, in one sentence, the narrator's ornament bar shared with the account.\n"
    );
    for sample in samples::all() {
        let mut narrator = Speaker::narrator();
        let (mut told, mut ornaments, mut worth) = (0u64, 0u64, 0u64);
        let mut shown: Vec<(String, String)> = Vec::new();
        for seed in 0..count {
            let account = tell(
                words,
                Occasion::Death,
                &sample.about,
                &sample.facts,
                &narrator,
                seed,
            );
            let stated = account.stated();
            let left = Facts(
                sample
                    .facts
                    .0
                    .iter()
                    .filter(|w| matches!(w.fact.key(), Key::Depth | Key::Skill))
                    .filter(|w| !stated.contains(&w.fact.key()))
                    .map(|w| Weighed {
                        fact: w.fact.clone(),
                        weight: 100,
                    })
                    .collect(),
            );
            let mut after = narrator.clone();
            game::telling::tell::used(&mut after, &account);
            let life = tell(
                words,
                Occasion::Life,
                &sample.about,
                &left,
                &after,
                seed.wrapping_add(0x9E37_79B9_7F4A_7C15),
            );
            game::telling::tell::used(&mut narrator, &account);
            if life.lines.is_empty() {
                continue;
            }
            let recent = narrator.recent.clone();
            game::telling::tell::used(&mut narrator, &life);
            narrator.recent = recent;
            told += 1;
            ornaments += u64::from(life.ornament.is_some());
            worth += u64::from(life.ornament.as_deref() == Some("ornament-worth"));
            if shown.len() < SHOWN && !shown.iter().any(|(_, text)| *text == life.text()) {
                shown.push((ids(&life), life.text()));
            }
        }
        println!(
            "## {}\n\nA life line after {told} of {count} accounts; {ornaments} with an \
             ornament, {worth} of them \"for what that was worth\".\n",
            sample.name
        );
        for (ids, text) in shown {
            println!("- {text}  \n  `{ids}`");
        }
        println!();
    }
}

/// A floor's traces, as the visitor arriving notices them, from each sample floor's facts.
fn arrivals(words: &Words, count: u64) {
    println!(
        "# Arrivals\n\nWhat the visitor notices on reaching a floor, told from its families' \
         traces (`data/telling/traces/`; a family without a file is worded by `_.ron`, which \
         names nothing). In play this follows the place's own words.\n"
    );
    let speaker = Speaker::visitor();
    for sample in samples::arrivals() {
        println!("## {}\n", sample.name);
        let facts: Vec<String> = sample
            .facts
            .0
            .iter()
            .map(|weighed| format!("{:?} {}", weighed.fact, weighed.weight))
            .collect();
        println!("Facts: {}.\n", facts.join(", "));
        let candidates: Vec<String> =
            game::telling::tell::candidates(words, Occasion::Arrival, &sample.facts)
                .iter()
                .map(|(angle, fit)| format!("{} {fit}", angle.name))
                .collect();
        println!("Angles that fit: {}.\n", candidates.join(", "));
        let mut by_angle: BTreeMap<String, (u64, Vec<Telling>)> = BTreeMap::new();
        for seed in 0..count {
            let telling = traces::tell(words, &sample.facts, &speaker, seed);
            let entry = by_angle.entry(telling.angle.clone()).or_default();
            entry.0 += 1;
            if entry.1.len() < SHOWN && !entry.1.iter().any(|t| t.text() == telling.text()) {
                entry.1.push(telling);
            }
        }
        for (angle, (times, tellings)) in &by_angle {
            println!("### {angle} ({times} of {count})\n");
            for telling in tellings {
                println!("- {}  \n  `{}`", telling.text(), ids(telling));
            }
            println!();
        }
    }
}

/// A kind of stumble: how often, and some tellings with the plain one beside each.
type Shown = (u64, Vec<(Telling, Telling)>);

/// Spoken tellings of a shaken, a grieving and a failing speaker: one in three stumbles, once
/// at most, in one of three ways; the narrator, told by `tell`, never does.
fn stumbles(words: &Words, count: u64) {
    println!(
        "# Disfluency\n\nSpoken by a person who was there (`say`), with their state set; a \
         speaker who is not steady stumbles in about one telling in three, once at most: a \
         number said wrong and put right, a telling that trails off, a word said twice. The \
         narrator and written text never do. {SHOWN} of each kind shown, with the plain \
         telling beneath for comparison.\n"
    );
    let sample = samples::rich();
    let Some(temper) = words.tempers.first() else {
        return;
    };
    for (state, title) in [
        (State::Shaken, "a shaken speaker"),
        (State::Grieving, "a grieving speaker"),
        (State::Failing, "a failing speaker"),
    ] {
        let mut speaker = Speaker::person(&temper.name, Know::All, Vec::new());
        speaker.state = state;
        let mut kinds: BTreeMap<&str, Shown> = BTreeMap::new();
        let mut stumbled = 0;
        for seed in 0..count {
            let args = (&sample.about, &sample.facts, &speaker, seed);
            let said = say(words, Occasion::Death, args.0, args.1, args.2, args.3);
            let plain = tell(words, Occasion::Death, args.0, args.1, args.2, args.3);
            let kind = match said.stumble {
                None => continue,
                Some(Stumble::Corrected(_)) => "self-correction",
                Some(Stumble::Trailed) => "trailing off",
                Some(Stumble::Repeated) => "a word repeated",
            };
            stumbled += 1;
            let entry = kinds.entry(kind).or_default();
            entry.0 += 1;
            if entry.1.len() < SHOWN && !entry.1.iter().any(|(t, _)| t.text() == said.text()) {
                entry.1.push((said, plain));
            }
        }
        println!("## {title}\n\nStumbled: {stumbled} of {count} tellings.\n");
        for (kind, (times, tellings)) in &kinds {
            println!("### {kind} ({times} of {count})\n");
            for (said, plain) in tellings {
                println!("- {}  \n  was: {}", said.text(), plain.text());
            }
            println!();
        }
    }
    let narrator = Speaker::narrator();
    let stumbles = (0..count)
        .filter(|&seed| {
            say(
                words,
                Occasion::Death,
                &sample.about,
                &sample.facts,
                &narrator,
                seed,
            )
            .stumble
            .is_some()
        })
        .count();
    println!("The narrator, through `say`: {stumbles} of {count} stumbled.\n");
}
